//! Decentralized plugin marketplace (`registry.json`) fetch, ETag disk cache,
//! SHA-256 verification, and safe zip extraction.

use std::fs::{self, File};
use std::io::{self, Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::contracts::{CoreError, CoreResult};

use super::manifest::{
    PluginAccountRequirements, PluginCapability, PluginManifest, PluginRuntimeKind,
    PluginServiceSpec,
};
use super::{load_manifest, run_plugin_async};

const MAX_PACKAGE_BYTES: usize = 20 * 1024 * 1024;
/// Extraction caps: a 20 MiB package must not expand into an unbounded tree.
const MAX_UNCOMPRESSED_BYTES: u64 = 100 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 10_000;

static STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);
static REGISTRY_HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static CATALOGUE_ZIP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static LOOPBACK_ZIP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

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
    #[serde(default)]
    pub lossless: bool,
    pub download_url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub account_requirements: Option<PluginAccountRequirements>,
    #[serde(default)]
    pub service: Option<PluginServiceSpec>,
}

impl RegistryEntry {
    pub(super) fn validate_pinned_download(&self) -> CoreResult<()> {
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(CoreError::InvalidArgument(
                "El catálogo no publicó un SHA-256 válido".into(),
            ));
        }
        catalogue_package_url(&self.download_url).map(|_| ())
    }

    pub(super) fn check_reviewed_manifest(&self, manifest: &PluginManifest) -> CoreResult<()> {
        fn domains(values: &[String]) -> std::collections::HashSet<String> {
            values
                .iter()
                .map(|x| x.trim().to_ascii_lowercase())
                .collect()
        }
        let caps = |values: &[PluginCapability]| {
            values
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
        };
        if manifest.id != self.id
            || manifest.version != self.version
            || manifest.runtime != self.runtime
            || manifest.session_only != self.session_only
            || manifest.allow_localhost != self.allow_localhost
            || manifest.lossless != self.lossless
            || manifest.service != self.service
            || domains(&manifest.allowed_domains) != domains(&self.allowed_domains)
            || caps(&manifest.capabilities) != caps(&self.capabilities)
        {
            return Err(CoreError::Conflict(
                "El paquete no coincide con la versión o los permisos revisados".into(),
            ));
        }
        Ok(())
    }
}

/// Catalogue packages are direct ZIP links. Do not follow redirects: the
/// location approved on the card must remain the actual destination.
fn catalogue_package_url(input: &str) -> CoreResult<(reqwest::Url, bool)> {
    let invalid = || {
        CoreError::InvalidArgument(
            "El catálogo requiere un enlace directo HTTPS a un ZIP, sin credenciales".into(),
        )
    };
    if input.len() > 2048
        || input.contains(['\\', '#', '?', '%'])
        || input.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(invalid());
    }
    let (_, rest) = input.split_once("://").ok_or_else(invalid)?;
    let (authority, path) = rest.split_once('/').ok_or_else(invalid)?;
    let url = reqwest::Url::parse(input).map_err(|_| invalid())?;
    let host = url.host_str().ok_or_else(invalid)?;
    let loopback = ["127.0.0.1", "[::1]"].iter().any(|literal| {
        if host != *literal {
            return false;
        }
        authority.strip_prefix(literal).is_some_and(|tail| {
            tail.is_empty()
                || tail
                    .strip_prefix(':')
                    .and_then(|port| port.parse::<u16>().ok())
                    .is_some_and(|port| port > 0)
        })
    });
    let host_ok = loopback
        || (host.contains('.')
            && !host.ends_with('.')
            && !host.ends_with(".localhost")
            && !host.ends_with(".local")
            && host.parse::<std::net::IpAddr>().is_err());
    let scheme_ok = url.scheme() == "https" || (loopback && url.scheme() == "http");
    if !host_ok
        || !scheme_ok
        || authority.contains('@')
        || !url.username().is_empty()
        || url.password().is_some()
        || path.split('/').any(|part| matches!(part, "" | "." | ".."))
        || !path.to_ascii_lowercase().ends_with(".zip")
    {
        return Err(invalid());
    }
    Ok((url, loopback))
}

pub(super) fn install_catalogue_from_url<G>(
    entry: &RegistryEntry,
    plugins_dir: &Path,
    internet: crate::network::InternetLease,
    before_publish: impl FnOnce(&PluginManifest) -> CoreResult<G>,
) -> CoreResult<PluginManifest> {
    let (url, loopback) = catalogue_package_url(&entry.download_url)?;
    let bytes = run_plugin_async(crate::network::run_optional(Some(internet), async move {
        let slot = if loopback {
            &LOOPBACK_ZIP_CLIENT
        } else {
            &CATALOGUE_ZIP_CLIENT
        };
        let client = slot
            .get_or_init(|| {
                let builder = reqwest::Client::builder()
                    .connect_timeout(Duration::from_secs(8))
                    .timeout(Duration::from_secs(25))
                    .redirect(reqwest::redirect::Policy::none());
                let builder = if loopback {
                    builder.no_proxy()
                } else {
                    builder
                };
                builder.build().map_err(|err| err.to_string())
            })
            .as_ref()
            .map_err(|_| {
                CoreError::Internal("No se pudo iniciar la descarga del paquete".into())
            })?;
        let response = client.get(url).send().await.map_err(|_| {
            CoreError::Internal("No se pudo descargar el paquete del catálogo".into())
        })?;
        if !response.status().is_success() {
            return Err(CoreError::Internal(format!(
                "El paquete no está disponible (HTTP {})",
                response.status().as_u16()
            )));
        }
        crate::http_util::body_limited(response, MAX_PACKAGE_BYTES)
            .await
            .ok_or_else(|| CoreError::InvalidArgument("El paquete supera 20 MiB".into()))
    }))?;
    if !sha256_hex(&bytes).eq_ignore_ascii_case(&entry.sha256) {
        return Err(CoreError::Conflict(
            "El SHA-256 no coincide con el catálogo".into(),
        ));
    }
    install_zip_bytes(&bytes, plugins_dir, before_publish)
}

/// Downloads a plugin `.zip` package, checks `expected_sha256` (if provided),
/// safely extracts without zip-slip or symlinks, validates `manifest.json`, and
/// installs atomically into `<plugins_dir>/<id>/`.
///
/// Passing the SHA-256 returned by `preview_plugin_from_url` makes acceptance
/// exact: if the server now returns different bytes the call fails with
/// `CoreError::Conflict` before anything is published.
pub fn install_from_url(
    url: &str,
    expected_sha256: Option<&str>,
    plugins_dir: &Path,
) -> CoreResult<PluginManifest> {
    install_from_url_checked(url, expected_sha256, plugins_dir, None, |_| Ok(()))
}

pub(super) fn install_from_url_checked<G>(
    url: &str,
    expected_sha256: Option<&str>,
    plugins_dir: &Path,
    internet: Option<crate::network::InternetLease>,
    before_publish: impl FnOnce(&PluginManifest) -> CoreResult<G>,
) -> CoreResult<PluginManifest> {
    validate_http_url(url)?;
    let url_owned = url.to_string();
    let bytes = run_plugin_async(crate::network::run_optional(internet, async move {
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
    }))?;

    if let Some(expected) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
        let actual = sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(CoreError::Conflict(format!(
                "El paquete descargado cambió tras la vista previa: SHA-256 esperado {expected}, obtenido {actual}"
            )));
        }
    }

    install_zip_bytes(&bytes, plugins_dir, before_publish)
}

/// Downloads and strictly validates a plugin package without extracting or
/// installing it, so a caller can show its manifest and permissions first.
pub(super) fn preview_from_url(
    url: &str,
    expected_sha256: Option<&str>,
    internet: Option<crate::network::InternetLease>,
) -> CoreResult<(super::install_preview::PluginInstallPreview, String)> {
    validate_http_url(url)?;
    let url_owned = url.to_string();
    let bytes = run_plugin_async(crate::network::run_optional(internet, async move {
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
    }))?;
    let actual = sha256_hex(&bytes);
    if let Some(expected) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(CoreError::Conflict(format!(
                "El paquete descargado no coincide con el SHA-256 indicado (esperado {expected}, obtenido {actual})"
            )));
        }
    }
    let preview = super::install_preview::inspect_zip_bytes(&bytes)?;
    Ok((preview, actual))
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
