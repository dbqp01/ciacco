//! Desktop in-app updater:
//! - Queries GitHub Releases (`dbqp01/ciacco`) with SemVer 2.0.0 comparison and
//!   platform/architecture asset selection (`ciacco_core::models::UpdateInfo`).
//! - Verifies Minisign manifests/artifacts using `minisign-verify`.

use std::cmp::Ordering;
use std::sync::OnceLock;
use std::time::Duration;

use ciacco_core::models::UpdateInfo;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/dbqp01/ciacco/releases/latest";
pub const UPDATER_USER_AGENT: &str = "ciacco-updater";

const MAX_RELEASE_JSON_BYTES: usize = 2 * 1024 * 1024;

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct GitHubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreIdentifier {
    Numeric(u64),
    Alpha(String),
}

impl Ord for PreIdentifier {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(a), Self::Numeric(b)) => a.cmp(b),
            (Self::Alpha(a), Self::Alpha(b)) => a.cmp(b),
            // SemVer 2.0.0 §11.4.3: numeric identifiers always have lower precedence than non-numeric.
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
pub(crate) struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    prerelease: Option<Vec<PreIdentifier>>,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        let core =
            (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch));
        if core != Ordering::Equal {
            return core;
        }
        match (&self.prerelease, &other.prerelease) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => {
                for (left, right) in a.iter().zip(b.iter()) {
                    let ord = left.cmp(right);
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                a.len().cmp(&b.len())
            }
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Strips a leading `v`/`V` and surrounding whitespace from a version string.
pub fn normalize_version(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .to_string()
}

/// Parses `major.minor.patch[-prerelease][+build]`, ignoring an optional leading `v`.
pub(crate) fn parse_semver(raw: &str) -> Option<SemVer> {
    let normalized = normalize_version(raw);
    let without_build = normalized.split('+').next().unwrap_or("");
    let (core_str, pre_str) = match without_build.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (without_build, None),
    };

    let mut core_parts = core_str.split('.');
    let major = core_parts.next()?.parse::<u64>().ok()?;
    let minor = core_parts.next()?.parse::<u64>().ok()?;
    let patch = core_parts.next()?.parse::<u64>().ok()?;
    if core_parts.next().is_some() {
        return None;
    }

    let prerelease = match pre_str {
        Some(pre) => {
            if pre.is_empty() {
                return None;
            }
            let mut ids = Vec::new();
            for part in pre.split('.') {
                if part.is_empty() {
                    return None;
                }
                if part.bytes().all(|b| b.is_ascii_digit()) {
                    let num = part.parse::<u64>().ok()?;
                    ids.push(PreIdentifier::Numeric(num));
                } else {
                    ids.push(PreIdentifier::Alpha(part.to_string()));
                }
            }
            Some(ids)
        }
        None => None,
    };

    Some(SemVer {
        major,
        minor,
        patch,
        prerelease,
    })
}

/// Returns `true` if `candidate` is strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> Result<bool, String> {
    let curr =
        parse_semver(current).ok_or_else(|| format!("Invalid current version: {current}"))?;
    let cand = parse_semver(candidate)
        .ok_or_else(|| format!("Invalid release version tag: {candidate}"))?;
    Ok(cand > curr)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum TargetPlatform {
    Windows,
    MacOs,
    Linux,
}

impl TargetPlatform {
    pub fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        {
            Self::Linux
        }
    }
}

fn is_ignored_metadata_asset(name_lower: &str) -> bool {
    name_lower.ends_with(".sig")
        || name_lower.ends_with(".sha256")
        || name_lower.ends_with(".json")
        || name_lower.ends_with(".txt")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssetArch {
    X86_64,
    Aarch64,
    X86,
    Arm32,
    Universal,
    Unspecified,
}

fn detect_asset_arch(name_lower: &str) -> AssetArch {
    let tokens: Vec<&str> = name_lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();

    if tokens.contains(&"universal") {
        return AssetArch::Universal;
    }
    if name_lower.contains("x86_64")
        || name_lower.contains("x86-64")
        || tokens.contains(&"amd64")
        || tokens.contains(&"x64")
    {
        return AssetArch::X86_64;
    }
    if tokens.contains(&"aarch64") || tokens.contains(&"arm64") {
        return AssetArch::Aarch64;
    }
    if name_lower.contains("armeabi") || tokens.contains(&"armv7") || tokens.contains(&"armhf") {
        return AssetArch::Arm32;
    }
    if tokens.contains(&"x86") || tokens.contains(&"i686") || tokens.contains(&"i386") {
        return AssetArch::X86;
    }
    AssetArch::Unspecified
}

fn host_arch_tag(arch: &str) -> Option<AssetArch> {
    match arch {
        "x86_64" => Some(AssetArch::X86_64),
        "aarch64" => Some(AssetArch::Aarch64),
        "x86" => Some(AssetArch::X86),
        "arm" => Some(AssetArch::Arm32),
        _ => None,
    }
}

/// Picks the best matching desktop release asset for the given platform and CPU arch,
/// never falling back to a wrong-arch build.
pub fn select_platform_asset<'a>(
    assets: &'a [GitHubAsset],
    platform: TargetPlatform,
    arch: &str,
) -> Option<&'a GitHubAsset> {
    let suffixes: &[&str] = match platform {
        TargetPlatform::Windows => &[".exe", ".msi"],
        TargetPlatform::MacOs => &[".dmg"],
        TargetPlatform::Linux => &[".appimage", ".deb", ".rpm"],
    };
    let expected_arch = host_arch_tag(arch);

    for suffix in suffixes {
        let matches: Vec<&GitHubAsset> = assets
            .iter()
            .filter(|asset| {
                let lower = asset.name.to_ascii_lowercase();
                !is_ignored_metadata_asset(&lower) && lower.ends_with(suffix)
            })
            .collect();

        if matches.is_empty() {
            continue;
        }
        if let Some(target_arch) = expected_arch {
            if let Some(arch_match) = matches
                .iter()
                .copied()
                .find(|asset| detect_asset_arch(&asset.name.to_ascii_lowercase()) == target_arch)
            {
                return Some(arch_match);
            }
        }
        if let Some(universal_match) = matches.iter().copied().find(|asset| {
            detect_asset_arch(&asset.name.to_ascii_lowercase()) == AssetArch::Universal
        }) {
            return Some(universal_match);
        }
        if let Some(neutral_match) = matches.iter().copied().find(|asset| {
            detect_asset_arch(&asset.name.to_ascii_lowercase()) == AssetArch::Unspecified
        }) {
            return Some(neutral_match);
        }
    }

    None
}

pub fn parse_github_release(bytes: &[u8]) -> Result<GitHubRelease, String> {
    serde_json::from_slice::<GitHubRelease>(bytes)
        .map_err(|e| format!("Failed to parse GitHub release JSON: {e}"))
}

async fn fetch_latest_release() -> Result<GitHubRelease, String> {
    let resp = http_client()
        .get(GITHUB_LATEST_RELEASE_URL)
        .header(reqwest::header::USER_AGENT, UPDATER_USER_AGENT)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("Failed to check for updates: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub release check failed with HTTP {}",
            resp.status()
        ));
    }

    crate::read_json_limited(resp, MAX_RELEASE_JSON_BYTES).await
}

pub fn build_update_info(
    release: &GitHubRelease,
    current_version: &str,
    platform: TargetPlatform,
    can_auto_install_configured: bool,
) -> Result<UpdateInfo, String> {
    build_update_info_for_arch(
        release,
        current_version,
        platform,
        can_auto_install_configured,
        std::env::consts::ARCH,
    )
}

pub fn build_update_info_for_arch(
    release: &GitHubRelease,
    current_version: &str,
    platform: TargetPlatform,
    can_auto_install_configured: bool,
    arch: &str,
) -> Result<UpdateInfo, String> {
    let latest_version = normalize_version(&release.tag_name);
    let available = !release.draft && is_newer_version(current_version, &latest_version)?;
    let asset = select_platform_asset(&release.assets, platform, arch);
    let download_url = asset.map(|a| a.browser_download_url.clone());
    let asset_name = asset.map(|a| a.name.clone());
    let asset_size = asset.and_then(|a| a.size);
    let can_auto_install = available && download_url.is_some() && can_auto_install_configured;

    Ok(UpdateInfo {
        available,
        current_version: normalize_version(current_version),
        latest_version,
        release_notes: release.body.clone().unwrap_or_default(),
        release_url: release.html_url.clone(),
        download_url,
        asset_name,
        asset_size,
        can_auto_install,
    })
}

/// Checks GitHub Releases synchronously and builds `UpdateInfo` for the current desktop target.
pub fn check_for_updates(current_version: &str) -> Result<UpdateInfo, String> {
    let current = current_version.to_string();
    let run = move || -> Result<UpdateInfo, String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("Failed to initialize updater runtime: {e}"))?;
        let release = rt.block_on(fetch_latest_release())?;
        build_update_info(&release, &current, TargetPlatform::current(), false)
    };

    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::spawn(run)
            .join()
            .map_err(|_| "Updater worker thread panicked".to_string())?
    } else {
        run()
    }
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let cleaned: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if cleaned.is_empty() || !cleaned.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for (chunk_idx, chunk) in cleaned.as_chunks::<4>().0.iter().enumerate() {
        let is_last = (chunk_idx + 1) * 4 == cleaned.len();
        let mut vals = [0u8; 4];
        let mut pad = 0usize;
        for (i, &b) in chunk.iter().enumerate() {
            if b == b'=' {
                if !is_last || i < 2 || (i == 2 && chunk[3] != b'=') {
                    return None;
                }
                pad += 1;
            } else {
                vals[i] = match b {
                    b'A'..=b'Z' => b - b'A',
                    b'a'..=b'z' => b - b'a' + 26,
                    b'0'..=b'9' => b - b'0' + 52,
                    b'+' => 62,
                    b'/' => 63,
                    _ => return None,
                };
            }
        }
        out.push((vals[0] << 2) | (vals[1] >> 4));
        if pad < 2 {
            out.push((vals[1] << 4) | (vals[2] >> 2));
        }
        if pad == 0 {
            out.push((vals[2] << 6) | vals[3]);
        }
    }
    Some(out)
}

fn parse_public_key(raw: &str) -> Result<PublicKey, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Minisign public key is empty".to_string());
    }
    if let Ok(pk) = PublicKey::from_base64(trimmed) {
        return Ok(pk);
    }
    if trimmed.contains('\n') {
        return PublicKey::decode(trimmed).map_err(|e| format!("Invalid minisign public key: {e}"));
    }
    let decoded = decode_base64(trimmed)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| "Invalid minisign public key".to_string())?;
    PublicKey::decode(&decoded).map_err(|e| format!("Invalid minisign public key: {e}"))
}

fn parse_signature(raw: &str) -> Result<Signature, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Minisign signature is empty".to_string());
    }
    if let Ok(sig) = Signature::decode(trimmed) {
        return Ok(sig);
    }
    let decoded = decode_base64(trimmed)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| "Invalid minisign signature".to_string())?;
    Signature::decode(&decoded).map_err(|e| format!("Invalid minisign signature: {e}"))
}

/// Verifies `payload` against a Minisign `signature_str` using `pubkey_base64`.
/// Accepts raw minisign base64 public keys, multi-line `minisign.pub`, or base64-wrapped Tauri keys/signatures.
pub fn verify_minisign_manifest(
    pubkey_base64: &str,
    payload: &[u8],
    signature_str: &str,
) -> Result<(), String> {
    let public_key = parse_public_key(pubkey_base64)?;
    let signature = parse_signature(signature_str)?;
    public_key
        .verify(payload, &signature, true)
        .map_err(|e| format!("Minisign signature verification failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_PUBKEY_B64: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const OTHER_PUBKEY_B64: &str = "RWSBhHnIBv2yKJOBaNKL3WZ2S2ueDw6UDcJWB5cmhGynykdq85qqnARd";
    const TEST_SIG_PREHASHED: &str = "untrusted comment: signature from minisign secret key\n\
RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n\
trusted comment: timestamp:1556193335\tfile:test\n\
y/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";
    const TEST_SIG_LEGACY: &str = "untrusted comment: signature from minisign secret key\n\
RWQf6LRCGA9i59SLOFxz6NxvASXDJeRtuZykwQepbDEGt87ig1BNpWaVWuNrm73YiIiJbq71Wi+dP9eKL8OC351vwIasSSbXxwA=\n\
trusted comment: timestamp:1555779966\tfile:test\n\
QtKMXWyYcwdpZAlPF7tE2ENJkRd1ujvKjlj1m9RtHTBnZPa5WKU5uWRs5GoP5M/VqE81QFuMKI5k/SfNQUaOAA==";

    fn encode_base64(input: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
        for chunk in input.chunks(3) {
            let b0 = chunk[0];
            let b1 = chunk.get(1).copied().unwrap_or(0);
            let b2 = chunk.get(2).copied().unwrap_or(0);
            out.push(TABLE[(b0 >> 2) as usize] as char);
            out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
            out.push(if chunk.len() > 1 {
                TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[(b2 & 0x3f) as usize] as char
            } else {
                '='
            });
        }
        out
    }

    #[test]
    fn semver_comparison_handles_versions_and_prereleases() {
        assert!(is_newer_version("4.6.2", "5.0.0").unwrap());
        assert!(is_newer_version("4.6.2", "v5.0.0").unwrap());
        assert!(!is_newer_version("5.0.0", "5.0.0").unwrap());
        assert!(!is_newer_version("5.0.0", "4.6.2").unwrap());
        assert!(is_newer_version("5.0.0-alpha.0", "5.0.0").unwrap());
        assert!(!is_newer_version("5.0.0", "5.0.0-alpha.0").unwrap());
        assert!(parse_semver("5.0.0-alpha.1").unwrap() < parse_semver("5.0.0-beta.1").unwrap());
    }

    #[test]
    fn parses_github_release_json_and_selects_desktop_assets() {
        let json = br####"{
            "tag_name": "v5.0.0",
            "body": "### Release Notes",
            "html_url": "https://github.com/dbqp01/ciacco/releases/tag/v5.0.0",
            "draft": false,
            "assets": [
                {
                    "name": "latest.json",
                    "browser_download_url": "https://example.com/latest.json",
                    "size": 512
                },
                {
                    "name": "Ciacco_5.0.0_x64-setup.exe.sig",
                    "browser_download_url": "https://example.com/setup.exe.sig",
                    "size": 256
                },
                {
                    "name": "Ciacco_5.0.0_x64-setup.exe",
                    "browser_download_url": "https://example.com/setup.exe",
                    "size": 1000
                },
                {
                    "name": "Ciacco_5.0.0_aarch64.dmg",
                    "browser_download_url": "https://example.com/ciacco-arm64.dmg",
                    "size": 3000
                },
                {
                    "name": "Ciacco_5.0.0_amd64.AppImage",
                    "browser_download_url": "https://example.com/ciacco.AppImage",
                    "size": 4000
                }
            ]
        }"####;

        let release = parse_github_release(json).expect("release JSON");
        let win =
            build_update_info_for_arch(&release, "4.6.2", TargetPlatform::Windows, false, "x86_64")
                .unwrap();
        assert!(win.available);
        assert_eq!(win.latest_version, "5.0.0");
        assert_eq!(
            win.asset_name.as_deref(),
            Some("Ciacco_5.0.0_x64-setup.exe")
        );
        assert!(!win.can_auto_install);

        assert_eq!(
            select_platform_asset(&release.assets, TargetPlatform::MacOs, "aarch64")
                .map(|a| a.name.as_str()),
            Some("Ciacco_5.0.0_aarch64.dmg")
        );
        assert_eq!(
            select_platform_asset(&release.assets, TargetPlatform::MacOs, "x86_64"),
            None
        );
        assert_eq!(
            select_platform_asset(&release.assets, TargetPlatform::Linux, "x86_64")
                .map(|a| a.name.as_str()),
            Some("Ciacco_5.0.0_amd64.AppImage")
        );
    }

    #[test]
    fn verify_minisign_manifest_validates_and_rejects_tampering() {
        verify_minisign_manifest(TEST_PUBKEY_B64, b"test", TEST_SIG_PREHASHED)
            .expect("valid prehashed signature");
        verify_minisign_manifest(TEST_PUBKEY_B64, b"test", TEST_SIG_LEGACY)
            .expect("valid legacy signature");

        // Tauri-style base64-wrapped pubkey file + base64-wrapped .sig file.
        let wrapped_pub = encode_base64(
            format!("untrusted comment: minisign public key\n{TEST_PUBKEY_B64}").as_bytes(),
        );
        let wrapped_sig = encode_base64(TEST_SIG_PREHASHED.as_bytes());
        verify_minisign_manifest(&wrapped_pub, b"test", &wrapped_sig)
            .expect("valid wrapped signature");

        // Tampered payload fails.
        assert!(verify_minisign_manifest(TEST_PUBKEY_B64, b"Test", TEST_SIG_PREHASHED).is_err());

        // Tampered signature byte fails.
        let tampered_sig = TEST_SIG_PREHASHED.replacen("y/rUw", "z/rUw", 1);
        assert!(verify_minisign_manifest(TEST_PUBKEY_B64, b"test", &tampered_sig).is_err());

        // Wrong public key fails.
        assert!(verify_minisign_manifest(OTHER_PUBKEY_B64, b"test", TEST_SIG_PREHASHED).is_err());

        // Empty/malformed inputs fail cleanly.
        assert!(verify_minisign_manifest("", b"test", TEST_SIG_PREHASHED).is_err());
        assert!(verify_minisign_manifest(TEST_PUBKEY_B64, b"test", "not-a-sig").is_err());
    }
}
