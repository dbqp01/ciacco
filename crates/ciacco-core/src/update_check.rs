//! Read-only release discovery for desktop shells.
//!
//! This module compares versions and reports whether a newer release exists.
//! It never downloads or installs release assets.

use std::cmp::Ordering;
use std::time::Duration;

use serde::Deserialize;

use crate::models::UpdateInfo;

pub const DEFAULT_UPDATE_ENDPOINT: &str =
    "https://api.github.com/repos/dbqp01/ciacco/releases/latest";
pub const UPDATE_USER_AGENT: &str = "ciacco-updater";
const MAX_RELEASE_JSON_BYTES: usize = 2 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    draft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreIdentifier {
    Numeric(u64),
    Alpha(String),
}

impl Ord for PreIdentifier {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(left), Self::Numeric(right)) => left.cmp(right),
            (Self::Alpha(left), Self::Alpha(right)) => left.cmp(right),
            (Self::Numeric(_), Self::Alpha(_)) => Ordering::Less,
            (Self::Alpha(_), Self::Numeric(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for PreIdentifier {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemVer {
    /// Numeric core segments with trailing zeros removed, so `1.2`, `1.2.0`
    /// and `1.2.0.0` compare equal while extra non-zero segments still order.
    core: Vec<u64>,
    prerelease: Option<Vec<PreIdentifier>>,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        let core = self.core.cmp(&other.core);
        if core != Ordering::Equal {
            return core;
        }
        match (&self.prerelease, &other.prerelease) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(left), Some(right)) => {
                for (a, b) in left.iter().zip(right.iter()) {
                    let order = a.cmp(b);
                    if order != Ordering::Equal {
                        return order;
                    }
                }
                left.len().cmp(&right.len())
            }
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn normalize_version(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .to_owned()
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    const MAX_CORE_SEGMENTS: usize = 16;
    let normalized = normalize_version(raw);
    let without_build = normalized.split('+').next()?;
    let (core, prerelease) = match without_build.split_once('-') {
        Some((core, prerelease)) => (core, Some(prerelease)),
        None => (without_build, None),
    };
    let mut segments = Vec::new();
    for part in core.split('.') {
        if part.is_empty()
            || !part.bytes().all(|byte| byte.is_ascii_digit())
            || segments.len() >= MAX_CORE_SEGMENTS
        {
            return None;
        }
        segments.push(part.parse::<u64>().ok()?);
    }
    if segments.is_empty() {
        return None;
    }
    while segments.len() > 1 && segments.last() == Some(&0) {
        segments.pop();
    }
    let prerelease = match prerelease {
        Some("") => return None,
        Some(raw) => {
            let mut identifiers = Vec::new();
            for part in raw.split('.') {
                if part.is_empty() {
                    return None;
                }
                if part.bytes().all(|byte| byte.is_ascii_digit()) {
                    identifiers.push(PreIdentifier::Numeric(part.parse::<u64>().ok()?));
                } else if part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                {
                    identifiers.push(PreIdentifier::Alpha(part.to_owned()));
                } else {
                    return None;
                }
            }
            Some(identifiers)
        }
        None => None,
    };
    Some(SemVer {
        core: segments,
        prerelease,
    })
}

pub fn is_newer_version(current: &str, candidate: &str) -> Result<bool, String> {
    let current =
        parse_semver(current).ok_or_else(|| format!("Versión actual inválida: {current}"))?;
    let candidate = parse_semver(candidate)
        .ok_or_else(|| format!("Versión publicada inválida: {candidate}"))?;
    Ok(candidate > current)
}

pub fn is_safe_update_endpoint(endpoint: &str) -> bool {
    let trimmed = endpoint.trim();
    if trimmed.is_empty()
        || trimmed != endpoint
        || trimmed.len() > 2048
        || trimmed.contains('\\')
        || trimmed
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return false;
    }
    let (secure, rest) = if let Some(rest) = trimmed.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        (false, rest)
    } else {
        return false;
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let Some((inner, suffix)) = rest.split_once(']') else {
            return false;
        };
        if inner.is_empty()
            || !inner.contains(':')
            || !inner
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || matches!(byte, b':' | b'.'))
        {
            return false;
        }
        let port = if suffix.is_empty() {
            None
        } else if let Some(port) = suffix.strip_prefix(':') {
            Some(port)
        } else {
            return false;
        };
        (&authority[..inner.len() + 2], port)
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        if host.contains(':') {
            return false;
        }
        (host, Some(port))
    } else {
        (authority, None)
    };
    if !valid_port(port) {
        return false;
    }
    if secure {
        if host.starts_with('[') {
            return true;
        }
        !host.is_empty()
            && host.len() <= 253
            && !host.starts_with('.')
            && !host.ends_with('.')
            && host.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            })
    } else {
        matches!(host, "127.0.0.1" | "[::1]")
    }
}

fn valid_port(port: Option<&str>) -> bool {
    port.is_none_or(|port| {
        !port.is_empty()
            && port.bytes().all(|byte| byte.is_ascii_digit())
            && port.parse::<u16>().is_ok_and(|value| value != 0)
    })
}

fn parse_release(bytes: &[u8]) -> Result<GitHubRelease, String> {
    serde_json::from_slice::<GitHubRelease>(bytes)
        .map_err(|error| format!("No se pudo interpretar la respuesta de actualizaciones: {error}"))
}

fn update_info_from_release(
    release: &GitHubRelease,
    current_version: &str,
) -> Result<UpdateInfo, String> {
    let latest_version = normalize_version(&release.tag_name);
    let available = !release.draft && is_newer_version(current_version, &latest_version)?;
    Ok(UpdateInfo {
        available,
        current_version: normalize_version(current_version),
        latest_version,
        release_notes: release.body.clone().unwrap_or_default(),
        release_url: release.html_url.clone(),
        download_url: None,
        asset_name: None,
        asset_size: None,
        can_auto_install: false,
    })
}

pub async fn fetch_update_info(
    endpoint: &str,
    current_version: &str,
) -> Result<UpdateInfo, String> {
    if !is_safe_update_endpoint(endpoint) {
        return Err(
            "El endpoint de actualizaciones debe usar HTTPS o HTTP en loopback.".to_owned(),
        );
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| format!("No se pudo crear el cliente de actualizaciones: {error}"))?;
    let response = tokio::time::timeout(
        REQUEST_TIMEOUT,
        client
            .get(endpoint)
            .header(reqwest::header::USER_AGENT, UPDATE_USER_AGENT)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send(),
    )
    .await
    .map_err(|_| "Tiempo agotado al consultar actualizaciones.".to_owned())?
    .map_err(|error| format!("No se pudo consultar actualizaciones: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "La consulta de actualizaciones devolvió HTTP {}.",
            response.status()
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RELEASE_JSON_BYTES as u64)
    {
        return Err("La respuesta de actualizaciones es demasiado grande.".to_owned());
    }
    let mut body = Vec::new();
    let mut response = response;
    tokio::time::timeout(REQUEST_TIMEOUT, async {
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("No se pudo leer la respuesta de actualizaciones: {error}"))?
        {
            if body.len() + chunk.len() > MAX_RELEASE_JSON_BYTES {
                return Err("La respuesta de actualizaciones es demasiado grande.".to_owned());
            }
            body.extend_from_slice(&chunk);
        }
        Ok(())
    })
    .await
    .map_err(|_| "Tiempo agotado al leer actualizaciones.".to_owned())??;
    let release = parse_release(&body)?;
    update_info_from_release(&release, current_version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn semver_compares_prereleases_and_build_metadata() {
        assert!(is_newer_version("5.0.1", "v5.0.2").unwrap());
        assert!(!is_newer_version("5.0.1", "5.0.1+build").unwrap());
        assert!(is_newer_version("5.0.2-alpha.1", "5.0.2").unwrap());
        assert!(!is_newer_version("5.0.2", "5.0.2-rc.1").unwrap());
        assert!(is_newer_version("5.0.2-rc.1", "5.0.2-rc.2").unwrap());
        assert!(!is_newer_version("1.2", "1.2.0").unwrap());
        assert!(!is_newer_version("1.2.3", "1.2.3.0").unwrap());
        assert!(is_newer_version("1.2.3", "1.2.3.1").unwrap());
        assert!(is_newer_version("1.2.3.9", "1.2.4").unwrap());
        assert!(!is_newer_version("1.2.4", "1.2.3.9").unwrap());
        assert!(is_newer_version("2.0.0-beta.1", "2.0.0").unwrap());
        assert!(is_newer_version("2.0.0-alpha", "2.0.0-beta").unwrap());
        assert!(is_newer_version("2.0.0-1", "2.0.0-alpha").unwrap());
        assert!(!is_newer_version("2.0.0", "2.0.0-rc.1").unwrap());
        assert!(is_newer_version("2.0.0", "not-a-version").is_err());
    }

    #[test]
    fn endpoint_validation_allows_https_and_loopback_only() {
        for endpoint in [
            "https://api.github.com/repos/dbqp01/ciacco/releases/latest",
            "http://127.0.0.1:48991/latest",
            "http://[::1]:48991/latest",
        ] {
            assert!(is_safe_update_endpoint(endpoint), "{endpoint}");
        }
        for endpoint in [
            "http://api.github.com/repos/dbqp01/ciacco/releases/latest",
            "http://127.0.0.1.evil.test/latest",
            "https://user@example.com/latest",
            "https://example.com/latest ",
            "ftp://example.com/latest",
        ] {
            assert!(!is_safe_update_endpoint(endpoint), "{endpoint}");
        }
    }

    #[tokio::test]
    async fn fetch_reads_loopback_release_without_redirects() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request).await.unwrap();
            let body = r#"{"tag_name":"v5.0.2","html_url":"https://example.invalid/release","body":"Notas","draft":false}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });
        let info = fetch_update_info(&format!("http://{address}/latest"), "5.0.1")
            .await
            .unwrap();
        assert!(info.available);
        assert_eq!(info.latest_version, "5.0.2");
        assert_eq!(info.release_notes, "Notas");
        assert!(!info.can_auto_install);
        assert!(info.download_url.is_none());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn fetch_rejects_redirects() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request).await.unwrap();
            socket
                .write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
        });
        let error = fetch_update_info(&format!("http://{address}/latest"), "5.0.1")
            .await
            .unwrap_err();
        assert!(error.contains("302"), "{error}");
        server.await.unwrap();
    }
}
