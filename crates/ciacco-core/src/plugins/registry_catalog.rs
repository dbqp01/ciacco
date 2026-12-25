//! Catalog lookup only. Reading a registry does not install any plugin.
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{ACCEPT, ETAG, IF_NONE_MATCH, USER_AGENT};
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};

use crate::contracts::{CoreError, CoreResult};

use super::registry::{sha256_hex, RegistryEntry};
use super::run_plugin_async;

pub(super) const CIACCO_REGISTRY: &str = "https://github.com/dbqp01/ciacco-plugin-catalog";
/// Keep aligned with `settings::MAX_PLUGIN_REGISTRIES`; settings persists the
/// normalized list returned by these helpers.
pub const MAX_CONFIGURED_REPOSITORIES: usize = 16;
const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_META_BYTES: usize = 4096;
const OPEN_TTL_SECS: u64 = 20 * 60;
const MAX_IN_FLIGHT: usize = 4;
static CACHE_TMP_ID: AtomicU64 = AtomicU64::new(0);
static HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static LOOPBACK_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

#[derive(Clone, Debug)]
struct RegistryAddress {
    canonical: String,
    endpoint: Url,
    github_contents: bool,
    loopback: bool,
}

/// Canonical, credential-free address that may be saved to user settings.
/// This function only parses the user's input; it never contacts a host.
pub fn normalize_registry_address(input: &str) -> CoreResult<String> {
    Ok(RegistryAddress::parse(input)?.canonical)
}

/// Adds one validated repository to an already configured list and returns
/// the canonical result. The caller persists the returned list.
pub fn add_registry_address(configured: &[String], input: &str) -> CoreResult<Vec<String>> {
    let mut out = Vec::with_capacity(configured.len() + 1);
    for raw in configured {
        let canonical = normalize_registry_address(raw)?;
        if !out.contains(&canonical) {
            out.push(canonical);
        }
    }
    let candidate = normalize_registry_address(input)?;
    if out.contains(&candidate) {
        return Err(CoreError::Conflict(
            "Ese repositorio ya está en la lista de catálogos".into(),
        ));
    }
    if out.len() >= MAX_CONFIGURED_REPOSITORIES {
        return Err(CoreError::Conflict(format!(
            "La lista admite como máximo {MAX_CONFIGURED_REPOSITORIES} repositorios de plugins"
        )));
    }
    out.push(candidate);
    Ok(out)
}

/// Removes one configured repository (accepting any canonicalizable alias) and
/// returns the canonical remaining list.
pub fn remove_registry_address(configured: &[String], input: &str) -> CoreResult<Vec<String>> {
    let target = normalize_registry_address(input)?;
    let mut out = Vec::with_capacity(configured.len());
    let mut removed = false;
    for raw in configured {
        let canonical = normalize_registry_address(raw)?;
        if canonical == target {
            removed = true;
        } else if !out.contains(&canonical) {
            out.push(canonical);
        }
    }
    if !removed {
        return Err(CoreError::NotFound(
            "El repositorio no está en la lista de catálogos".into(),
        ));
    }
    Ok(out)
}

impl RegistryAddress {
    fn parse(input: &str) -> CoreResult<Self> {
        let invalid = || {
            CoreError::InvalidArgument(
            "Pega un repositorio HTTPS de GitHub o la URL directa del JSON, sin credenciales ni parámetros".into(),
        )
        };
        let input = input.trim();
        if input.len() > 2048
            || input.chars().any(|c| c.is_whitespace() || c.is_control())
            || input.contains(['\\', '?', '#'])
        {
            return Err(invalid());
        }
        let (_, rest) = input.split_once("://").ok_or_else(invalid)?;
        let (authority, raw_path) = rest.split_once('/').unwrap_or((rest, ""));
        // Inspect raw syntax before Url's normalizer can hide traversal or replace slashes.
        if authority.is_empty()
            || authority.contains(['@', '%'])
            || raw_path.split('/').any(|s| matches!(s, "." | ".."))
            || raw_path.contains('%')
        {
            return Err(invalid());
        }
        let parsed = Url::parse(input).map_err(|_| invalid())?;
        let host = parsed.host_str().ok_or_else(invalid)?;
        let loopback = matches!(host, "127.0.0.1" | "[::1]")
            && ["127.0.0.1", "[::1]"].iter().any(|literal| {
                authority.strip_prefix(literal).is_some_and(|tail| {
                    tail.is_empty()
                        || tail
                            .strip_prefix(':')
                            .and_then(|port| port.parse::<u16>().ok())
                            .is_some_and(|n| n > 0)
                })
            });
        if !parsed.username().is_empty()
            || parsed.password().is_some()
            || host.ends_with('.')
            || host.ends_with(".localhost")
            || host.ends_with(".local")
            || host == "localhost"
            || (!loopback
                && (!host.contains('.') || host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok()))
            || (parsed.scheme() != "https" && !(loopback && parsed.scheme() == "http"))
        {
            return Err(invalid());
        }
        if host == "github.com" {
            if parsed.port().is_some() {
                return Err(invalid());
            }
            let pieces: Vec<_> = raw_path.trim_end_matches('/').split('/').collect();
            let [owner, repo] = pieces.as_slice() else {
                return Err(invalid());
            };
            let repo = repo.to_ascii_lowercase();
            let repo = repo.strip_suffix(".git").unwrap_or(&repo);
            if raw_path.ends_with("//") || !valid_owner(owner) || !valid_repo(repo) {
                return Err(invalid());
            }
            let owner = owner.to_ascii_lowercase();
            let endpoint = Url::parse(&format!(
                "https://api.github.com/repos/{owner}/{repo}/contents/registry.json"
            ))
            .expect("canonical GitHub contents endpoint");
            return Ok(Self {
                canonical: format!("https://github.com/{owner}/{repo}"),
                endpoint,
                github_contents: true,
                loopback: false,
            });
        }
        let github_contents = host == "api.github.com";
        if github_contents {
            let parts: Vec<_> = raw_path.split('/').collect();
            if parsed.port().is_some()
                || !matches!(parts.as_slice(), ["repos", owner, repo, "contents", "registry.json"]
                    if valid_owner(owner) && valid_repo(repo))
            {
                return Err(invalid());
            }
            return Self::parse(&format!("https://github.com/{}/{}", parts[1], parts[2]));
        }
        if host == "raw.githubusercontent.com" {
            let parts: Vec<_> = raw_path.split('/').collect();
            if parsed.port().is_some()
                || parts.len() < 4
                || !valid_owner(parts[0])
                || !valid_repo(parts[1])
                || parts.iter().any(|s| s.is_empty())
                || parts.last() != Some(&"registry.json")
            {
                return Err(invalid());
            }
        }
        if raw_path.is_empty() || raw_path.ends_with('/') || raw_path.starts_with('/') {
            return Err(invalid());
        }
        Ok(Self {
            canonical: parsed.as_str().to_owned(),
            endpoint: parsed,
            github_contents: false,
            loopback,
        })
    }
}

fn valid_owner(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 39
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value.as_bytes()[value.len() - 1].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn valid_repo(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[derive(Clone, Debug)]
pub enum RegistryRefresh {
    /// Display existing cache only, for preview while checking or after removing a source.
    Cached,
    /// Do not repeatedly call a repository just because a page became visible.
    Open,
    /// Explicit user refresh.
    All,
    /// Explicitly added (or requested again) repository, never the other sources.
    One(String),
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryCatalogue {
    pub entries: Vec<RegistryEntry>,
    pub repositories: Vec<RegistryReport>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryReport {
    pub address: String,
    pub title: String,
    pub state: RegistryState,
    pub count: usize,
    pub issue: Option<RegistryIssue>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RegistryState {
    Updated,
    Cached,
    Offline,
    Unavailable,
    Saved,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RegistryIssue {
    NotFound,
    RateLimited,
    Forbidden,
    Redirect,
    Invalid,
    Network,
}

#[derive(Default, Deserialize, Serialize)]
struct CacheMeta {
    #[serde(default)]
    etag: Option<String>,
    #[serde(default)]
    checked_at: u64,
    #[serde(default)]
    issue: Option<RegistryIssue>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RegistryDocument {
    List(Vec<RegistryEntry>),
    Wrapped {
        plugins: Vec<RegistryEntry>,
        // Old clients ignore this field and continue reading the legacy list.
        #[serde(default, rename = "pluginsV2")]
        compatible_releases: serde_json::Value,
    },
}

pub(super) fn load_catalogue(
    configured: &[String],
    cache_dir: &Path,
    refresh: RegistryRefresh,
    still_configured: impl Fn(&str) -> bool + Sync,
    network_permission: impl Fn() -> Option<crate::network::InternetLease> + Sync,
) -> CoreResult<RegistryCatalogue> {
    if let RegistryRefresh::One(address) = &refresh {
        if !configured.contains(address) {
            return Err(CoreError::Conflict(
                "El repositorio no está configurado".into(),
            ));
        }
    }
    if configured.is_empty() {
        return Ok(RegistryCatalogue::default());
    }
    // Only declared addresses are checked. Use a small bounded parallel batch
    // so an offline host can't hold up the rest for a series of timeouts.
    let mut report = RegistryCatalogue::default();
    let mut seen = HashSet::new();
    for batch in configured.chunks(MAX_IN_FLIGHT) {
        let rows = std::thread::scope(|scope| {
            batch
                .iter()
                .map(|address| {
                    let authorized = &still_configured;
                    let can_contact = &network_permission;
                    let mode = &refresh;
                    scope.spawn(move || {
                        let parsed = RegistryAddress::parse(address).ok()?;
                        let network = !matches!(mode, RegistryRefresh::Cached)
                            && !matches!(mode, RegistryRefresh::One(only) if only != address);
                        let force = matches!(mode, RegistryRefresh::All | RegistryRefresh::One(_));
                        if !authorized(address) {
                            return None;
                        }
                        Some(load_entry(
                            parsed,
                            cache_dir,
                            if network { can_contact() } else { None },
                            force,
                        ))
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(|job| job.join().ok().flatten())
                .collect::<Vec<_>>()
        });
        for (repo, entries) in rows {
            if still_configured(&repo.address) {
                report.repositories.push(repo);
                report.entries.extend(
                    entries
                        .into_iter()
                        .filter(|entry| seen.insert(entry.id.clone())),
                );
            }
        }
    }
    Ok(report)
}

fn load_entry(
    address: RegistryAddress,
    cache_dir: &Path,
    network: Option<crate::network::InternetLease>,
    force: bool,
) -> (RegistryReport, Vec<RegistryEntry>) {
    let key = sha256_hex(address.canonical.as_bytes());
    let data_path = cache_dir.join(format!("{key}.json"));
    let meta_path = cache_dir.join(format!("{key}.meta.json"));
    let mut cache =
        read_small(&data_path, MAX_REGISTRY_BYTES).and_then(|bytes| parse_entries(&bytes).ok());
    let mut meta: CacheMeta = read_small(&meta_path, MAX_META_BYTES)
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();

    let now = unix_seconds();
    let recent =
        meta.checked_at != 0 && now >= meta.checked_at && now - meta.checked_at < OPEN_TTL_SECS;
    let mut updated = false;
    if let Some(network) = network.filter(|_| force || !recent) {
        let etag = if cache.is_some() {
            meta.etag.clone()
        } else {
            None
        };
        match fetch_body(&address, etag, network) {
            Ok(Some(RegistryBody { bytes, etag })) => match parse_entries(&bytes) {
                Ok(entries) => {
                    if write_atomic(&data_path, &bytes).is_ok() {
                        meta.etag = etag;
                    } else {
                        meta.etag = None;
                    }
                    cache = Some(entries);
                    meta.issue = None;
                    updated = true;
                }
                Err(issue) => meta.issue = Some(issue),
            },
            Ok(None) if cache.is_some() => {
                updated = true;
                meta.issue = None;
            }
            Ok(None) => meta.issue = Some(RegistryIssue::Invalid),
            Err(issue) => meta.issue = Some(issue),
        }
        meta.checked_at = unix_seconds();
        if let Ok(raw) = serde_json::to_vec(&meta) {
            let _ = write_atomic(&meta_path, &raw);
        }
    }
    let state = match (updated, cache.is_some(), meta.issue.is_some()) {
        (true, _, _) => RegistryState::Updated,
        (_, true, true) => RegistryState::Offline,
        (_, true, false) => RegistryState::Cached,
        (_, false, true) => RegistryState::Unavailable,
        _ => RegistryState::Saved,
    };
    let entries = cache.unwrap_or_default();
    let title = if address.github_contents {
        address
            .canonical
            .strip_prefix("https://github.com/")
            .unwrap_or(&address.canonical)
            .to_owned()
    } else {
        address.endpoint.host_str().unwrap_or_default().to_owned()
    };
    (
        RegistryReport {
            address: address.canonical,
            title,
            state,
            count: entries.len(),
            issue: meta.issue,
        },
        entries,
    )
}

struct RegistryBody {
    bytes: Vec<u8>,
    etag: Option<String>,
}

fn fetch_body(
    address: &RegistryAddress,
    etag: Option<String>,
    internet: crate::network::InternetLease,
) -> Result<Option<RegistryBody>, RegistryIssue> {
    let address = address.clone();
    run_plugin_async(crate::network::run_optional(Some(internet), async move {
        let slot = if address.loopback {
            &LOOPBACK_CLIENT
        } else {
            &HTTP_CLIENT
        };
        let client = slot
            .get_or_init(|| {
                let client = reqwest::Client::builder()
                    .connect_timeout(Duration::from_secs(3))
                    .timeout(Duration::from_secs(6))
                    .redirect(reqwest::redirect::Policy::none());
                let client = if address.loopback {
                    client.no_proxy()
                } else {
                    client
                };
                client.build().map_err(|err| err.to_string())
            })
            .as_ref()
            .map_err(|_| {
                CoreError::Internal("No se pudo iniciar la consulta del catálogo".into())
            })?;
        // Contents API without a ref is the documented repository default
        // branch. Never derive or fetch a user/repository beyond this URL.
        let mut req = client
            .get(address.endpoint)
            .header(
                ACCEPT,
                if address.github_contents {
                    "application/vnd.github.raw+json"
                } else {
                    "application/json"
                },
            )
            .header(USER_AGENT, concat!("Ciacco/", env!("CARGO_PKG_VERSION")));
        if let Some(tag) = etag {
            req = req.header(IF_NONE_MATCH, tag);
        }
        let Ok(response) = req.send().await else {
            return Ok(Err(RegistryIssue::Network));
        };
        let status = response.status();
        let result = match status {
            StatusCode::NOT_MODIFIED => Ok(None),
            StatusCode::NOT_FOUND => Err(RegistryIssue::NotFound),
            StatusCode::TOO_MANY_REQUESTS => Err(RegistryIssue::RateLimited),
            StatusCode::FORBIDDEN
                if response
                    .headers()
                    .get("x-ratelimit-remaining")
                    .is_some_and(|h| h == "0") =>
            {
                Err(RegistryIssue::RateLimited)
            }
            StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => Err(RegistryIssue::Forbidden),
            code if code.is_redirection() => Err(RegistryIssue::Redirect),
            code if code.is_success() => {
                let etag = response
                    .headers()
                    .get(ETAG)
                    .and_then(|h| h.to_str().ok())
                    .filter(|value| value.len() <= 1024)
                    .map(ToOwned::to_owned);
                crate::http_util::body_limited(response, MAX_REGISTRY_BYTES)
                    .await
                    .map(|bytes| Some(RegistryBody { bytes, etag }))
                    .ok_or(RegistryIssue::Invalid)
            }
            _ => Err(RegistryIssue::Network),
        };
        Ok(result)
    }))
    .unwrap_or(Err(RegistryIssue::Network))
}

fn parse_entries(bytes: &[u8]) -> Result<Vec<RegistryEntry>, RegistryIssue> {
    let input = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let doc: RegistryDocument =
        serde_json::from_slice(input).map_err(|_| RegistryIssue::Invalid)?;
    Ok(match doc {
        RegistryDocument::List(items) => items,
        RegistryDocument::Wrapped {
            mut plugins,
            compatible_releases,
        } => {
            if let serde_json::Value::Array(releases) = compatible_releases {
                for release in releases {
                    let Ok(candidate) = serde_json::from_value::<RegistryEntry>(release) else {
                        // An unknown capability in a new release must not hide the legacy list.
                        continue;
                    };
                    let Some(current) = plugins.iter_mut().find(|entry| entry.id == candidate.id)
                    else {
                        continue;
                    };
                    if candidate.validate_pinned_download().is_ok()
                        && crate::update_check::is_newer_version(
                            &current.version,
                            &candidate.version,
                        )
                        .is_ok_and(|newer| newer)
                    {
                        *current = candidate;
                    }
                }
            }
            plugins
        }
    })
}

fn read_small(path: &Path, limit: usize) -> Option<Vec<u8>> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)
        .ok()?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= limit).then_some(bytes)
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("cache directory missing"))?;
    fs::create_dir_all(parent)?;
    let seq = CACHE_TMP_ID.fetch_add(1, Ordering::Relaxed);
    let tmp: PathBuf = parent.join(format!(".catalog-{}-{seq}.tmp", std::process::id()));
    let res = fs::write(&tmp, data).and_then(|_| fs::rename(&tmp, path));
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatible_releases_preserve_legacy_and_ignore_bad_or_unsupported_updates() {
        let entry = |id: &str, version: &str, capabilities: &[&str]| {
            serde_json::json!({
                "id": id, "name": id, "version": version, "runtime": "http",
                "capabilities": capabilities,
                "downloadUrl": "https://example.org/plugin.zip",
                "sha256": "a".repeat(64)
            })
        };
        let legacy = entry("bridge", "0.5.4", &["search"]);
        let other = entry("other", "1.0.0", &["search"]);
        let mut invalid = entry("bridge", "9.0.0", &["search"]);
        invalid["sha256"] = serde_json::json!("invalid");
        let bytes = serde_json::to_vec(&serde_json::json!({
            "plugins": [legacy, other],
            "pluginsV2": [
                entry("bridge", "9.0.0", &["future_capability"]),
                invalid,
                entry("bridge", "0.5.5", &["search", "artist_tracks"]),
                entry("bridge", "0.5.3", &["search"]),
                entry("bridge", "0.6.0-preview", &["search"]),
                entry("bridge", "1.2.3.4", &["search", "artist_tracks"]),
                entry("bridge", "not-a-version", &["search"]),
                entry("unknown", "9.0.0", &["search"])
            ]
        }))
        .unwrap();

        #[derive(Deserialize)]
        struct LegacyReader {
            plugins: Vec<RegistryEntry>,
        }
        let old: LegacyReader = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(old.plugins[0].version, "0.5.4");
        assert_eq!(old.plugins[0].capabilities.len(), 1);
        let resolved = parse_entries(&bytes).unwrap();
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].version, "1.2.3.4");
        assert_eq!(resolved[0].capabilities.len(), 2);
        assert_eq!(resolved[1], old.plugins[1]);

        let malformed_overlay = serde_json::to_vec(&serde_json::json!({
            "plugins": [old.plugins[0]],
            "pluginsV2": {"mistyped": true}
        }))
        .unwrap();
        assert_eq!(
            parse_entries(&malformed_overlay).unwrap()[0].version,
            "0.5.4"
        );
    }

    #[test]
    fn plugins_v2_accepts_prerelease_and_variable_segment_versions() {
        let entry = |version: &str| {
            serde_json::json!({
                "id": "bridge", "name": "Bridge", "version": version, "runtime": "http",
                "capabilities": ["search"],
                "downloadUrl": "https://example.org/plugin.zip",
                "sha256": "a".repeat(64)
            })
        };
        let cases = [
            ("0.5.4", "0.6.0-preview", "0.6.0-preview"),
            ("0.5.4", "0.5.5.1", "0.5.5.1"),
            ("0.5.4", "0.5.4.0", "0.5.4"),
            ("0.6.0", "0.6.0-rc.1", "0.6.0"),
            ("0.5.4", "v0.5.5", "v0.5.5"),
        ];
        for (legacy, candidate, expected) in cases {
            let bytes = serde_json::to_vec(&serde_json::json!({
                "plugins": [entry(legacy)],
                "pluginsV2": [entry(candidate)]
            }))
            .unwrap();
            let resolved = parse_entries(&bytes).unwrap();
            assert_eq!(resolved[0].version, expected, "{legacy} vs {candidate}");
        }
    }

    #[test]
    fn registry_list_operations_validate_normalize_and_bound_sources() {
        let canonical = "https://github.com/owner/repo";
        let added = add_registry_address(&[], " HTTPS://GitHub.COM/Owner/Repo.git/ ").unwrap();
        assert_eq!(added, vec![canonical.to_string()]);

        let duplicate = add_registry_address(&added, canonical).unwrap_err();
        assert!(matches!(duplicate, CoreError::Conflict(_)));
        assert!(matches!(
            add_registry_address(&added, "https://github.com/OWNER/REPO").unwrap_err(),
            CoreError::Conflict(_)
        ));

        let embedded_password = ["synthetic", "pass", "fixture"].concat();
        let embedded_url =
            format!("https://demo-user:{embedded_password}@example.org/registry.json");
        for invalid in [
            "file:///tmp/registry.json".to_string(),
            "http://github.com/owner/repo".to_string(),
            embedded_url,
            "https://example.org/registry.json?token=secret".to_string(),
            "https://example.org/../registry.json".to_string(),
            "not a url".to_string(),
        ] {
            let err = add_registry_address(&[], &invalid).unwrap_err();
            assert!(matches!(err, CoreError::InvalidArgument(_)));
            let message = err.to_string();
            assert!(
                !message.contains(&embedded_password) && !message.contains("secret"),
                "{message}"
            );
        }

        let full: Vec<String> = (0..MAX_CONFIGURED_REPOSITORIES)
            .map(|index| format!("https://catalog{index}.example.org/registry.json"))
            .collect();
        let limit =
            add_registry_address(&full, "https://catalog-overflow.example.org/registry.json")
                .unwrap_err();
        assert!(matches!(limit, CoreError::Conflict(_)));

        let remaining = remove_registry_address(
            &full,
            &format!("  https://catalog0.example.org/registry.json  "),
        )
        .unwrap();
        assert_eq!(remaining.len(), MAX_CONFIGURED_REPOSITORIES - 1);
        assert!(!remaining.contains(&full[0]));
        assert!(matches!(
            remove_registry_address(&remaining, &full[0]).unwrap_err(),
            CoreError::NotFound(_)
        ));
        assert!(matches!(
            remove_registry_address(&remaining, "file:///tmp/registry.json").unwrap_err(),
            CoreError::InvalidArgument(_)
        ));
    }

    #[test]
    fn github_root_uses_contents_without_guessing_default_branch() {
        let url = RegistryAddress::parse(" HTTPS://GitHub.COM/Some-Owner/My.Plugin.git/ ").unwrap();
        assert_eq!(url.canonical, "https://github.com/some-owner/my.plugin");
        assert_eq!(
            url.endpoint.as_str(),
            "https://api.github.com/repos/some-owner/my.plugin/contents/registry.json"
        );
        assert!(url.github_contents);
        assert!(
            url.endpoint.query().is_none(),
            "omitting ref selects the default branch"
        );
        assert_eq!(
            normalize_registry_address(
                "https://api.github.com/repos/Some-Owner/My.Plugin/contents/registry.json"
            )
            .unwrap(),
            url.canonical
        );
    }

    #[test]
    fn exact_index_links_are_preserved_and_credentials_paths_and_private_origins_rejected() {
        for allowed in [
            "https://catalog.example.org/music/index.json",
            "https://raw.githubusercontent.com/Owner/Repo/a-branch/registry.json",
            "http://127.0.0.1:47895/registry.json",
            "http://[::1]:47895/registry.json",
        ] {
            assert_eq!(normalize_registry_address(allowed).unwrap(), allowed);
        }
        for denied in [
            "http://github.com/owner/repo",
            "https://github.com:9123/owner/repo",
            "https://github.com/owner/repo/blob/main/registry.json",
            "https://github.com/owner",
            "https://github.com/owner/../repo",
            "https://github.com/owner/%2e%2e",
            "https://github.com/owner//repo",
            "https://github.com/owner/repo//",
            "https://github.com/owner/repo?x=fake-secret",
            "https://user@github.com/owner/repo",
            "https://@catalog.example.org/registry.json",
            "https://github.com./owner/repo",
            "https://github.com/owner\\repo",
            "https://api.github.com/repos/owner/repo",
            "http://192.168.0.1/registry.json",
            "https://192.168.0.1/registry.json",
            "http://localhost:3000/registry.json",
            "https://server.local/registry.json",
            "http://0177.0.0.1/registry.json",
            "http://2130706433/registry.json",
            "file:///registry.json",
            "ftp://example.org/registry.json",
        ] {
            let err = normalize_registry_address(denied)
                .expect_err(denied)
                .to_string();
            assert!(!err.contains("fake-secret"));
        }
    }
}
