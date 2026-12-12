//! In-app updater integration:
//! - Queries GitHub Releases (`dbqp01/ciacco`) with semver comparison and
//!   platform asset matching (Desktop installers + Android APK).
//! - Desktop auto-install via `tauri-plugin-updater` when configured/signed,
//!   returning a clear error otherwise so the UI falls back to `releaseUrl`.
//! - Android self-update by streaming the `.apk` to `<appCache>/Updates/update.apk`
//!   and launching `MainActivity.installApk(path)` via JNI.

use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::OnceLock;
use std::time::Duration;
#[cfg(target_os = "android")]
use std::time::Instant;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
#[cfg(not(target_os = "android"))]
use tauri_plugin_updater::UpdaterExt;

use crate::models::{UpdateInfo, UpdateProgress};

pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/dbqp01/ciacco/releases/latest";
pub const UPDATER_USER_AGENT: &str = "ciacco-updater";
pub const UPDATE_PROGRESS_EVENT: &str = "update-download-progress";

const MAX_RELEASE_JSON_BYTES: usize = 2 * 1024 * 1024;
#[cfg(target_os = "android")]
const MAX_APK_BYTES: u64 = 512 * 1024 * 1024;
#[cfg(target_os = "android")]
/// APK progress cadence: a per-chunk emit floods the WebView with hundreds of IPC
/// events per second at phone download speeds.
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(250);

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static INSTALL_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

/// Marker managed in Tauri state when `plugins.updater` is configured on Desktop.
#[cfg(not(target_os = "android"))]
pub struct DesktopUpdaterReady;

struct InstallGuard;

impl InstallGuard {
    fn acquire() -> Result<Self, String> {
        if INSTALL_IN_PROGRESS
            .compare_exchange(false, true, AtomicOrdering::SeqCst, AtomicOrdering::SeqCst)
            .is_err()
        {
            return Err("An update installation is already in progress.".to_string());
        }
        Ok(Self)
    }
}

impl Drop for InstallGuard {
    fn drop(&mut self) {
        INSTALL_IN_PROGRESS.store(false, AtomicOrdering::SeqCst);
    }
}

fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            // Bounds stalled body reads (APK download, artist info): without it a
            // dropped connection keeps the install guard held forever.
            .read_timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

/// Checks whether `plugins.updater` is configured with both a non-empty `pubkey`
/// and at least one endpoint in `tauri.conf.json`.
#[cfg(not(target_os = "android"))]
pub fn is_desktop_updater_configured(app: &AppHandle) -> bool {
    let Some(updater_cfg) = app.config().plugins.0.get("updater") else {
        return false;
    };
    let Some(pubkey) = updater_cfg.get("pubkey").and_then(|v| v.as_str()) else {
        return false;
    };
    if pubkey.trim().is_empty() {
        return false;
    }
    updater_cfg
        .get("endpoints")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| !arr.is_empty())
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct GitHubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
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
            // SemVer 2.0.0 §11.3: a normal version has higher precedence than a pre-release version.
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
pub(crate) fn normalize_version(raw: &str) -> String {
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
pub(crate) fn is_newer_version(current: &str, candidate: &str) -> Result<bool, String> {
    let curr =
        parse_semver(current).ok_or_else(|| format!("Invalid current version: {current}"))?;
    let cand = parse_semver(candidate)
        .ok_or_else(|| format!("Invalid release version tag: {candidate}"))?;
    Ok(cand > curr)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum TargetPlatform {
    Android,
    Windows,
    MacOs,
    Linux,
}

impl TargetPlatform {
    pub fn current() -> Self {
        #[cfg(target_os = "android")]
        {
            Self::Android
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(all(
            not(target_os = "android"),
            not(target_os = "windows"),
            not(target_os = "macos")
        ))]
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

/// Picks the best matching release asset for the given platform (and CPU arch
/// when multiple installers exist for the same OS), never falling back to a wrong-arch build.
pub(crate) fn select_platform_asset<'a>(
    assets: &'a [GitHubAsset],
    platform: TargetPlatform,
    arch: &str,
) -> Option<&'a GitHubAsset> {
    let suffixes: &[&str] = match platform {
        TargetPlatform::Android => &[".apk"],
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

pub(crate) fn parse_github_release(bytes: &[u8]) -> Result<GitHubRelease, String> {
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

    if resp
        .content_length()
        .is_some_and(|len| len > MAX_RELEASE_JSON_BYTES as u64)
    {
        return Err("GitHub release response exceeded maximum allowed size".to_string());
    }

    let mut body = Vec::new();
    let mut resp = resp;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Failed to read GitHub release response: {e}"))?
    {
        if body.len() + chunk.len() > MAX_RELEASE_JSON_BYTES {
            return Err("GitHub release response exceeded maximum allowed size".to_string());
        }
        body.extend_from_slice(&chunk);
    }

    parse_github_release(&body)
}

pub(crate) fn build_update_info(
    release: &GitHubRelease,
    current_version: &str,
    platform: TargetPlatform,
    desktop_updater_configured: bool,
) -> Result<UpdateInfo, String> {
    build_update_info_for_arch(
        release,
        current_version,
        platform,
        desktop_updater_configured,
        std::env::consts::ARCH,
    )
}

pub(crate) fn build_update_info_for_arch(
    release: &GitHubRelease,
    current_version: &str,
    platform: TargetPlatform,
    desktop_updater_configured: bool,
    arch: &str,
) -> Result<UpdateInfo, String> {
    let latest_version = normalize_version(&release.tag_name);
    let available = !release.draft && is_newer_version(current_version, &latest_version)?;
    let asset = select_platform_asset(&release.assets, platform, arch);
    let download_url = asset.map(|a| a.browser_download_url.clone());
    let asset_name = asset.map(|a| a.name.clone());
    let asset_size = asset.and_then(|a| a.size);

    let can_auto_install = match platform {
        TargetPlatform::Android => available && download_url.is_some(),
        _ => available && download_url.is_some() && desktop_updater_configured,
    };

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

fn emit_progress(app: &AppHandle, downloaded: u64, total: Option<u64>) {
    let percent = total
        .filter(|&t| t > 0)
        .map(|t| ((downloaded as f64 / t as f64) * 100.0).min(100.0));
    let _ = app.emit(
        UPDATE_PROGRESS_EVENT,
        UpdateProgress {
            downloaded,
            total,
            percent,
        },
    );
}

#[tauri::command(async)]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateInfo, String> {
    let release = fetch_latest_release().await?;
    let current_version = env!("CARGO_PKG_VERSION");

    #[cfg(target_os = "android")]
    let desktop_configured = {
        let _ = &app;
        false
    };
    #[cfg(not(target_os = "android"))]
    let desktop_configured = is_desktop_updater_configured(&app);

    build_update_info(
        &release,
        current_version,
        TargetPlatform::current(),
        desktop_configured,
    )
}

#[tauri::command(async)]
pub async fn install_update(app: AppHandle) -> Result<String, String> {
    let _guard = InstallGuard::acquire()?;

    #[cfg(not(target_os = "android"))]
    {
        install_desktop_update(&app).await
    }

    #[cfg(target_os = "android")]
    {
        install_android_update(&app).await
    }
}

#[cfg(not(target_os = "android"))]
async fn install_desktop_update(app: &AppHandle) -> Result<String, String> {
    if app.try_state::<DesktopUpdaterReady>().is_none() {
        return Err(
            "Desktop auto-update is not configured for this build; please download the update from the release page."
                .to_string(),
        );
    }

    let updater = app
        .updater()
        .map_err(|e| format!("Desktop updater unavailable: {e}"))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("Failed to check updater manifest: {e}"))?
        .ok_or_else(|| {
            "No signed auto-update package found for this platform; please download from the release page."
                .to_string()
        })?;

    emit_progress(app, 0, None);

    use std::sync::atomic::AtomicU64;
    use std::sync::Arc;

    let downloaded = Arc::new(AtomicU64::new(0));
    let last_emitted = Arc::new(AtomicU64::new(0));
    let app_for_chunk = app.clone();
    let app_for_finish = app.clone();
    let downloaded_for_chunk = Arc::clone(&downloaded);
    let last_emitted_for_chunk = Arc::clone(&last_emitted);
    let downloaded_for_finish = Arc::clone(&downloaded);
    let last_emitted_for_finish = Arc::clone(&last_emitted);

    update
        .download_and_install(
            move |chunk_len, content_length| {
                let total_downloaded = downloaded_for_chunk
                    .fetch_add(chunk_len as u64, AtomicOrdering::SeqCst)
                    .saturating_add(chunk_len as u64);
                let prev_emitted = last_emitted_for_chunk.load(AtomicOrdering::SeqCst);
                let finished = content_length.is_some_and(|t| total_downloaded >= t);
                if total_downloaded.saturating_sub(prev_emitted) >= 64 * 1024 || finished {
                    last_emitted_for_chunk.store(total_downloaded, AtomicOrdering::SeqCst);
                    emit_progress(&app_for_chunk, total_downloaded, content_length);
                }
            },
            move || {
                let final_bytes = downloaded_for_finish
                    .load(AtomicOrdering::SeqCst)
                    .max(last_emitted_for_finish.load(AtomicOrdering::SeqCst));
                let _ = app_for_finish.emit(
                    UPDATE_PROGRESS_EVENT,
                    UpdateProgress {
                        downloaded: final_bytes,
                        total: Some(final_bytes),
                        percent: Some(100.0),
                    },
                );
            },
        )
        .await
        .map_err(|e| format!("Failed to download or verify update: {e}"))?;

    Ok(
        "Update installed. Restart the application if it does not relaunch automatically."
            .to_string(),
    )
}

#[cfg(target_os = "android")]
async fn install_android_update(app: &AppHandle) -> Result<String, String> {
    use std::io::{BufWriter, Write};
    use std::path::Path;

    let release = fetch_latest_release().await?;
    let info = build_update_info(
        &release,
        env!("CARGO_PKG_VERSION"),
        TargetPlatform::Android,
        false,
    )?;

    if !info.available {
        return Err("No newer Android release is available.".to_string());
    }

    let download_url = info
        .download_url
        .ok_or_else(|| "No .apk asset found in the latest release.".to_string())?;

    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("Failed to resolve Android app cache directory: {e}"))?;
    let updates_dir = cache_dir.join("Updates");
    std::fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Failed to create updates directory: {e}"))?;

    let tmp_path = updates_dir.join("update.apk.tmp");
    let final_path = updates_dir.join("update.apk");
    let _ = std::fs::remove_file(&tmp_path);

    let mut resp = http_client()
        .get(&download_url)
        .header(reqwest::header::USER_AGENT, UPDATER_USER_AGENT)
        .send()
        .await
        .map_err(|e| format!("Failed to download APK: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("APK download failed with HTTP {}", resp.status()));
    }

    let total = resp.content_length().or(info.asset_size);
    emit_progress(app, 0, total);

    let download_result: Result<u64, String> = async {
        let file = std::fs::File::create(&tmp_path)
            .map_err(|e| format!("Failed to create temp APK file: {e}"))?;
        let mut writer = BufWriter::new(file);
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now();

        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("Failed while downloading APK: {e}"))?
        {
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_APK_BYTES {
                return Err("APK download exceeded maximum allowed size".to_string());
            }
            writer
                .write_all(&chunk)
                .map_err(|e| format!("Failed to write APK data: {e}"))?;

            if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL
                || total.is_some_and(|t| downloaded >= t)
            {
                last_emit = Instant::now();
                emit_progress(app, downloaded, total);
            }
        }

        writer
            .flush()
            .map_err(|e| format!("Failed to flush APK file: {e}"))?;
        drop(writer);

        if downloaded == 0 {
            return Err("Downloaded APK file was empty".to_string());
        }

        Ok(downloaded)
    }
    .await;

    let downloaded = match download_result {
        Ok(bytes) => bytes,
        Err(err) => {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err);
        }
    };

    if let Err(err) = std::fs::rename(&tmp_path, &final_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Failed to finalize downloaded APK: {e}", e = err));
    }

    emit_progress(app, downloaded, total.or(Some(downloaded)));
    launch_android_apk_installer(&final_path)?;

    Ok(final_path.to_string_lossy().into_owned())
}

#[cfg(target_os = "android")]
fn launch_android_apk_installer(apk_path: &std::path::Path) -> Result<(), String> {
    use jni::objects::{JClass, JObject, JValue};
    use jni::JavaVM;

    let path_str = apk_path
        .to_str()
        .ok_or_else(|| "Invalid UTF-8 path for APK".to_string())?;

    let ctx = ndk_context::android_context();
    let vm_ptr = ctx.vm();
    let context_ptr = ctx.context();
    if vm_ptr.is_null() || context_ptr.is_null() {
        return Err("Android context is not initialized".to_string());
    }

    let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) }
        .map_err(|e| format!("Failed to obtain JavaVM: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("Failed to attach JNI thread: {e}"))?;

    let context_obj = unsafe { JObject::from_raw(context_ptr.cast()) };
    let class_loader = env
        .call_method(
            &context_obj,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            &[],
        )
        .and_then(|v| v.l())
        .map_err(|e| format!("getClassLoader failed: {e}"))?;

    let class_name = env
        .new_string("com.dbqp01.dafhi.MainActivity")
        .map_err(|e| format!("new_string(MainActivity) failed: {e}"))?;
    let cls_obj = env
        .call_method(
            &class_loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&class_name)],
        )
        .and_then(|v| v.l())
        .map_err(|e| format!("loadClass(MainActivity) failed: {e}"))?;
    let main_activity_cls: JClass<'_> = cls_obj.into();

    let path_j = env
        .new_string(path_str)
        .map_err(|e| format!("new_string(apk_path) failed: {e}"))?;

    let is_activity = env
        .is_instance_of(&context_obj, &main_activity_cls)
        .unwrap_or(false);

    let call_result = if is_activity {
        env.call_method(
            &context_obj,
            "launchApkInstaller",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&path_j)],
        )
    } else {
        env.call_static_method(
            &main_activity_cls,
            "installApk",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&path_j)],
        )
    };

    if let Err(err) = call_result {
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        return Err(format!("MainActivity.installApk failed: {err}"));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_versions_and_prereleases() {
        assert!(is_newer_version("2.8.1", "2.9.0").unwrap());
        assert!(is_newer_version("2.8.1", "v2.9.0").unwrap());
        assert!(is_newer_version("2.8.1", "3.0.0").unwrap());
        assert!(!is_newer_version("2.8.1", "2.8.1").unwrap());
        assert!(!is_newer_version("2.9.0", "2.8.1").unwrap());

        // Pre-release ordering per SemVer 2.0.0
        assert!(parse_semver("3.0.0-alpha.1").unwrap() < parse_semver("3.0.0").unwrap());
        assert!(is_newer_version("3.0.0-alpha.1", "3.0.0").unwrap());
        assert!(!is_newer_version("3.0.0", "3.0.0-alpha.1").unwrap());
        assert!(parse_semver("3.0.0-alpha.1").unwrap() < parse_semver("3.0.0-alpha.2").unwrap());
        assert!(parse_semver("3.0.0-alpha.1").unwrap() < parse_semver("3.0.0-beta.1").unwrap());
        assert!(parse_semver("3.0.0-1").unwrap() < parse_semver("3.0.0-alpha").unwrap());
    }

    #[test]
    fn parses_github_release_json() {
        let json = br####"{
            "tag_name": "v2.9.0",
            "name": "Dafhi v2.9.0",
            "body": "### What's New\n- In-app updater",
            "html_url": "https://github.com/dbqp01/ciacco/releases/tag/v2.9.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "Dafhi_2.9.0_x64-setup.exe",
                    "browser_download_url": "https://github.com/dbqp01/ciacco/releases/download/v2.9.0/Dafhi_2.9.0_x64-setup.exe",
                    "size": 12345678
                },
                {
                    "name": "dafhi-android-arm64.apk",
                    "browser_download_url": "https://github.com/dbqp01/ciacco/releases/download/v2.9.0/dafhi-android-arm64.apk",
                    "size": 23456789
                }
            ]
        }"####;

        let release = parse_github_release(json).expect("release JSON should parse");
        assert_eq!(release.tag_name, "v2.9.0");
        assert_eq!(
            release.body.as_deref(),
            Some("### What's New\n- In-app updater")
        );
        assert_eq!(release.assets.len(), 2);

        let info = build_update_info_for_arch(
            &release,
            "2.8.1",
            TargetPlatform::Android,
            false,
            "aarch64",
        )
        .unwrap();
        assert!(info.available);
        assert_eq!(info.current_version, "2.8.1");
        assert_eq!(info.latest_version, "2.9.0");
        assert_eq!(info.asset_name.as_deref(), Some("dafhi-android-arm64.apk"));
        assert_eq!(info.asset_size, Some(23456789));
        assert!(info.can_auto_install);
    }

    #[test]
    fn matches_desktop_and_android_assets_ignoring_signatures() {
        let assets = vec![
            GitHubAsset {
                name: "latest.json".into(),
                browser_download_url: "https://example.com/latest.json".into(),
                size: Some(512),
            },
            GitHubAsset {
                name: "Dafhi_2.9.0_x64-setup.exe.sig".into(),
                browser_download_url: "https://example.com/setup.exe.sig".into(),
                size: Some(256),
            },
            GitHubAsset {
                name: "Dafhi_2.9.0_x64-setup.exe".into(),
                browser_download_url: "https://example.com/setup.exe".into(),
                size: Some(1000),
            },
            GitHubAsset {
                name: "Dafhi_2.9.0_x64_en-US.msi".into(),
                browser_download_url: "https://example.com/setup.msi".into(),
                size: Some(2000),
            },
            GitHubAsset {
                name: "Dafhi_2.9.0_aarch64.dmg".into(),
                browser_download_url: "https://example.com/dafhi-arm64.dmg".into(),
                size: Some(3000),
            },
            GitHubAsset {
                name: "Dafhi_2.9.0_amd64.AppImage".into(),
                browser_download_url: "https://example.com/dafhi.AppImage".into(),
                size: Some(4000),
            },
            GitHubAsset {
                name: "dafhi-android-arm64.apk".into(),
                browser_download_url: "https://example.com/dafhi.apk".into(),
                size: Some(5000),
            },
        ];

        assert_eq!(
            select_platform_asset(&assets, TargetPlatform::Windows, "x86_64")
                .map(|a| a.name.as_str()),
            Some("Dafhi_2.9.0_x64-setup.exe")
        );
        assert_eq!(
            select_platform_asset(&assets, TargetPlatform::MacOs, "aarch64")
                .map(|a| a.name.as_str()),
            Some("Dafhi_2.9.0_aarch64.dmg")
        );
        // Must never fall back to an aarch64 installer when running on x86_64.
        assert_eq!(
            select_platform_asset(&assets, TargetPlatform::MacOs, "x86_64"),
            None
        );
        assert_eq!(
            select_platform_asset(&assets, TargetPlatform::Linux, "x86_64")
                .map(|a| a.name.as_str()),
            Some("Dafhi_2.9.0_amd64.AppImage")
        );
        assert_eq!(
            select_platform_asset(&assets, TargetPlatform::Android, "aarch64")
                .map(|a| a.name.as_str()),
            Some("dafhi-android-arm64.apk")
        );

        let msi_only = vec![GitHubAsset {
            name: "Dafhi_2.9.0_x64_en-US.msi".into(),
            browser_download_url: "https://example.com/setup.msi".into(),
            size: Some(2000),
        }];
        assert_eq!(
            select_platform_asset(&msi_only, TargetPlatform::Windows, "x86_64")
                .map(|a| a.name.as_str()),
            Some("Dafhi_2.9.0_x64_en-US.msi")
        );

        // Falls back to arch-neutral installer when no arch-specific build exists,
        // while rejecting incompatible arch-specific builds.
        let mixed_windows = vec![
            GitHubAsset {
                name: "Ciacco_3.0.0_arm64-setup.exe".into(),
                browser_download_url: "https://example.com/arm64.exe".into(),
                size: Some(1000),
            },
            GitHubAsset {
                name: "Ciacco_3.0.0_x64_en-US.msi".into(),
                browser_download_url: "https://example.com/x64.msi".into(),
                size: Some(2000),
            },
        ];
        assert_eq!(
            select_platform_asset(&mixed_windows, TargetPlatform::Windows, "x86_64")
                .map(|a| a.name.as_str()),
            Some("Ciacco_3.0.0_x64_en-US.msi")
        );
        let neutral_apk = vec![GitHubAsset {
            name: "ciacco-android.apk".into(),
            browser_download_url: "https://example.com/ciacco.apk".into(),
            size: Some(3000),
        }];
        assert_eq!(
            select_platform_asset(&neutral_apk, TargetPlatform::Android, "aarch64")
                .map(|a| a.name.as_str()),
            Some("ciacco-android.apk")
        );
    }

    #[test]
    fn tauri_conf_enables_updater_artifacts_and_plugin_config() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json"))
            .expect("valid tauri.conf.json");
        assert_eq!(
            conf.get("bundle")
                .and_then(|b| b.get("createUpdaterArtifacts"))
                .and_then(|v| v.as_bool()),
            Some(true)
        );
        let updater = conf
            .get("plugins")
            .and_then(|p| p.get("updater"))
            .expect("plugins.updater configured");
        assert!(updater
            .get("pubkey")
            .and_then(|v| v.as_str())
            .is_some_and(|s| !s.trim().is_empty()));
        assert!(updater
            .get("endpoints")
            .and_then(|v| v.as_array())
            .is_some_and(|arr| !arr.is_empty()));
    }

    #[test]
    fn desktop_can_auto_install_reflects_configuration() {
        let release = GitHubRelease {
            tag_name: "v2.9.0".into(),
            name: None,
            body: None,
            html_url: "https://github.com/dbqp01/ciacco/releases/tag/v2.9.0".into(),
            draft: false,
            prerelease: false,
            assets: vec![GitHubAsset {
                name: "Dafhi_2.9.0_x64-setup.exe".into(),
                browser_download_url: "https://example.com/setup.exe".into(),
                size: Some(1000),
            }],
        };

        let unconfigured =
            build_update_info(&release, "2.8.1", TargetPlatform::Windows, false).unwrap();
        assert!(unconfigured.available);
        assert!(!unconfigured.can_auto_install);

        let configured =
            build_update_info(&release, "2.8.1", TargetPlatform::Windows, true).unwrap();
        assert!(configured.available);
        assert!(configured.can_auto_install);
    }
}
