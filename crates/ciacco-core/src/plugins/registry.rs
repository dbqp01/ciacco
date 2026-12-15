//! Decentralized plugin marketplace (`registry.json`) fetch, ETag disk cache,
//! SHA-256 verification, and safe zip extraction.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::header::{ETAG, IF_NONE_MATCH};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::contracts::{CoreError, CoreResult};

use super::manifest::{PluginCapability, PluginManifest, PluginRuntimeKind};
use super::{load_manifest, run_plugin_async};

const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_PACKAGE_BYTES: usize = 20 * 1024 * 1024;
/// Extraction caps: a 20 MiB package must not expand into an unbounded tree.
const MAX_UNCOMPRESSED_BYTES: u64 = 100 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 10_000;

static STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);
static REGISTRY_HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

pub(crate) fn registry_http_client() -> CoreResult<&'static reqwest::Client> {
    let res = REGISTRY_HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|err| format!("Failed creating registry HTTP client: {err}"))
    });
    res.as_ref().map_err(|msg| CoreError::Internal(msg.clone()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
    #[serde(default)]
    pub runtime: PluginRuntimeKind,
    #[serde(default)]
    pub capabilities: Vec<PluginCapability>,
    #[serde(default)]
    pub allowed_domains: Vec<String>,
    #[serde(default)]
    pub allow_localhost: bool,
    #[serde(default)]
    pub session_only: bool,
    pub download_url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub homepage: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RegistryMeta {
    #[serde(default)]
    etag: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RegistryDocument {
    List(Vec<RegistryEntry>),
    Wrapped { plugins: Vec<RegistryEntry> },
}

/// Fetches configured `registry.json` URLs with ETag conditional requests and
/// falls back to the last cached response per registry URL when offline.
pub fn fetch_registries(urls: &[String], cache_dir: &Path) -> CoreResult<Vec<RegistryEntry>> {
    if urls.is_empty() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(cache_dir)?;

    let mut seen_ids = HashSet::new();
    let mut combined = Vec::new();
    for url in urls {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            continue;
        }
        match fetch_single_registry(trimmed, cache_dir) {
            Ok(entries) => {
                for entry in entries {
                    if seen_ids.insert(entry.id.clone()) {
                        combined.push(entry);
                    }
                }
            }
            Err(err) => {
                log::warn!("[Plugins] Failed fetching registry '{trimmed}': {err}");
            }
        }
    }
    Ok(combined)
}

fn fetch_single_registry(url: &str, cache_dir: &Path) -> CoreResult<Vec<RegistryEntry>> {
    validate_http_url(url)?;
    let key = sha256_hex(url.as_bytes());
    let data_path = cache_dir.join(format!("{key}.json"));
    let meta_path = cache_dir.join(format!("{key}.meta.json"));

    let cached_meta: RegistryMeta = fs::read_to_string(&meta_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let url_owned = url.to_string();
    let etag = cached_meta.etag.clone();
    let network_res = run_plugin_async(async move {
        let client = registry_http_client()?;
        let mut req = client.get(&url_owned);
        if let Some(tag) = etag {
            req = req.header(IF_NONE_MATCH, tag);
        }
        let resp = req
            .send()
            .await
            .map_err(|err| CoreError::Internal(format!("Registry HTTP error: {err}")))?;
        let status = resp.status();
        if status == StatusCode::NOT_MODIFIED {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(CoreError::Internal(format!(
                "Registry returned HTTP {}",
                status.as_u16()
            )));
        }
        let new_etag = resp
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(ToOwned::to_owned);
        let bytes = crate::http_util::body_limited(resp, MAX_REGISTRY_BYTES)
            .await
            .ok_or_else(|| {
                CoreError::Internal("Registry JSON exceeds 2 MiB or failed to read".into())
            })?;
        Ok(Some((bytes, new_etag)))
    });

    match network_res {
        Ok(Some((bytes, new_etag))) => {
            let entries = parse_registry_bytes(&bytes)?;
            let _ = fs::write(&data_path, &bytes);
            let meta_bytes =
                serde_json::to_vec(&RegistryMeta { etag: new_etag }).unwrap_or_default();
            let _ = fs::write(&meta_path, meta_bytes);
            Ok(entries)
        }
        Ok(None) => {
            let cached = fs::read(&data_path)?;
            parse_registry_bytes(&cached)
        }
        Err(err) => {
            if let Ok(cached) = fs::read(&data_path) {
                parse_registry_bytes(&cached)
            } else {
                Err(err)
            }
        }
    }
}

fn parse_registry_bytes(bytes: &[u8]) -> CoreResult<Vec<RegistryEntry>> {
    let doc: RegistryDocument = serde_json::from_slice(bytes)
        .map_err(|err| CoreError::InvalidArgument(format!("Invalid registry JSON: {err}")))?;
    Ok(match doc {
        RegistryDocument::List(items) => items,
        RegistryDocument::Wrapped { plugins } => plugins,
    })
}

/// Downloads a plugin `.zip` package, checks `expected_sha256` (if provided),
/// safely extracts without zip-slip or symlinks, validates `manifest.json`, and
/// installs atomically into `<plugins_dir>/<id>/`.
pub fn install_from_url(
    url: &str,
    expected_sha256: Option<&str>,
    plugins_dir: &Path,
) -> CoreResult<PluginManifest> {
    install_from_url_checked(url, expected_sha256, plugins_dir, |_| Ok(()))
}

pub(super) fn install_from_url_checked<G>(
    url: &str,
    expected_sha256: Option<&str>,
    plugins_dir: &Path,
    before_publish: impl FnOnce(&PluginManifest) -> CoreResult<G>,
) -> CoreResult<PluginManifest> {
    validate_http_url(url)?;
    let url_owned = url.to_string();
    let bytes = run_plugin_async(async move {
        let client = registry_http_client()?;
        let resp = client
            .get(&url_owned)
            .send()
            .await
            .map_err(|err| CoreError::Internal(format!("Failed downloading plugin: {err}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::Internal(format!(
                "Plugin download failed with HTTP {}",
                resp.status().as_u16()
            )));
        }
        crate::http_util::body_limited(resp, MAX_PACKAGE_BYTES)
            .await
            .ok_or_else(|| CoreError::InvalidArgument("Plugin package exceeds 20 MiB limit".into()))
    })?;

    if let Some(expected) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
        let actual = sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(CoreError::InvalidArgument(format!(
                "Plugin package SHA-256 mismatch (expected {expected}, got {actual})"
            )));
        }
    }

    install_zip_bytes(&bytes, plugins_dir, before_publish)
}

pub(super) fn install_zip_bytes<G>(
    bytes: &[u8],
    plugins_dir: &Path,
    before_publish: impl FnOnce(&PluginManifest) -> CoreResult<G>,
) -> CoreResult<PluginManifest> {
    fs::create_dir_all(plugins_dir)?;
    let seq = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    let staging = plugins_dir.join(format!(".zip-staging-{}-{seq}", std::process::id()));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir_all(&staging)?;

    let res = (|| -> CoreResult<PluginManifest> {
        extract_zip_safely(bytes, &staging)?;
        let root = locate_manifest_root(&staging)?;
        let manifest = load_manifest(&root)?;
        // Hold the manager's scope check across the atomic publication, never
        // across the download or extraction of untrusted bytes.
        let _guard = before_publish(&manifest)?;
        let dest = plugins_dir.join(&manifest.id);
        let backup = plugins_dir.join(format!(".zip-backup-{}-{seq}", std::process::id()));
        if backup.exists() {
            let _ = fs::remove_dir_all(&backup);
        }
        let had_dest = dest.exists();
        if had_dest {
            fs::rename(&dest, &backup)?;
        }
        if let Err(err) = fs::rename(&root, &dest) {
            if had_dest && backup.exists() {
                let _ = fs::rename(&backup, &dest);
            }
            return Err(err.into());
        }
        if backup.exists() {
            let _ = fs::remove_dir_all(&backup);
        }
        Ok(manifest)
    })();

    let _ = fs::remove_dir_all(&staging);
    res
}

fn extract_zip_safely(bytes: &[u8], staging: &Path) -> CoreResult<()> {
    let reader = Cursor::new(bytes);
    let mut archive = ZipArchive::new(reader)
        .map_err(|err| CoreError::InvalidArgument(format!("Invalid plugin zip archive: {err}")))?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(CoreError::InvalidArgument(
            "Plugin archive contains too many entries".into(),
        ));
    }

    let mut uncompressed: u64 = 0;
    for idx in 0..archive.len() {
        let mut file = archive.by_index(idx).map_err(|err| {
            CoreError::InvalidArgument(format!("Corrupt zip entry #{idx}: {err}"))
        })?;
        if let Some(mode) = file.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err(CoreError::InvalidArgument(
                    "Plugin archive cannot contain symbolic links".into(),
                ));
            }
        }
        let Some(rel_path) = file.enclosed_name() else {
            return Err(CoreError::InvalidArgument(
                "Plugin archive contains unsafe path traversal".into(),
            ));
        };
        if rel_path.components().any(|c| {
            matches!(
                c,
                Component::Prefix(_) | Component::RootDir | Component::ParentDir
            )
        }) {
            return Err(CoreError::InvalidArgument(
                "Plugin archive contains invalid path components".into(),
            ));
        }

        let target = staging.join(&rel_path);
        if file.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&target)?;
        let remaining = MAX_UNCOMPRESSED_BYTES.saturating_sub(uncompressed);
        let copied = io::copy(&mut (&mut file).take(remaining + 1), &mut out)?;
        uncompressed += copied;
        if uncompressed > MAX_UNCOMPRESSED_BYTES {
            return Err(CoreError::InvalidArgument(
                "Plugin archive expands beyond 100 MiB limit".into(),
            ));
        }
    }
    Ok(())
}

fn locate_manifest_root(staging: &Path) -> CoreResult<PathBuf> {
    if staging.join("manifest.json").is_file() {
        return Ok(staging.to_path_buf());
    }
    let mut subdirs = Vec::new();
    for entry in fs::read_dir(staging)? {
        let entry = entry?;
        if entry.path().is_dir() {
            subdirs.push(entry.path());
        }
    }
    if subdirs.len() == 1 && subdirs[0].join("manifest.json").is_file() {
        return Ok(subdirs.remove(0));
    }
    Err(CoreError::InvalidArgument(
        "Plugin zip archive must contain manifest.json at root or in a single top-level folder"
            .into(),
    ))
}

fn validate_http_url(url: &str) -> CoreResult<()> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|err| CoreError::InvalidArgument(format!("Invalid HTTP URL: {err}")))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(CoreError::InvalidArgument(
            "Only http:// and https:// URLs are allowed".into(),
        ));
    }
    Ok(())
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}
