//! Compact Opus transcoding via `ffmpeg` with atomic `.tmp` rename and disk cache.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use sha2::{Digest, Sha256};
use tokio::process::Command;
use tokio::sync::Mutex;

use crate::models::SyncProfile;

static TRANSCODE_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static IN_FLIGHT_LOCKS: OnceLock<std::sync::Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> =
    OnceLock::new();

pub const fn profile_kbps(profile: SyncProfile) -> Option<u32> {
    match profile {
        SyncProfile::Original => None,
        SyncProfile::Compact192 => Some(192),
        SyncProfile::Compact256 => Some(256),
    }
}

pub fn transcode_cache_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("Cache").join("SyncTranscode")
}

/// Cache identity for a source file. The manifest's partial hash only covers the
/// first/last 64 KiB and size, so two different files can share it; mix in the path
/// to avoid serving one file's Opus audio under another file's name.
pub fn transcode_cache_key(src: &Path, source_hash: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(src.to_string_lossy().as_bytes());
    let digest = hasher.finalize();
    let mut tag = String::with_capacity(16);
    for b in &digest[..8] {
        use std::fmt::Write;
        let _ = write!(&mut tag, "{b:02x}");
    }
    format!("{source_hash}-{tag}")
}

pub fn cached_opus_path(cache_dir: &Path, source_hash: &str, kbps: u32) -> PathBuf {
    let clean_hash: String = source_hash
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let prefix = if clean_hash.is_empty() {
        "track"
    } else {
        clean_hash.as_str()
    };
    cache_dir.join(format!("{prefix}_{kbps}.opus"))
}

fn lock_for_target(out_path: &Path) -> Arc<Mutex<()>> {
    let map = IN_FLIGHT_LOCKS.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(
        guard
            .entry(out_path.to_path_buf())
            .or_insert_with(|| Arc::new(Mutex::new(()))),
    )
}

fn configure_ffmpeg_command(bin: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(bin);
    cmd.kill_on_drop(true);
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

struct TempFileGuard(Option<PathBuf>);

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self(Some(path))
    }

    fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Checks that `ffmpeg` is installed and runnable before starting Compact Opus mode.
pub async fn ensure_ffmpeg_available() -> Result<(), String> {
    ensure_ffmpeg_available_with_bin("ffmpeg").await
}

pub(crate) async fn ensure_ffmpeg_available_with_bin(bin: &str) -> Result<(), String> {
    let output = configure_ffmpeg_command(bin)
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                format!(
                    "ffmpeg is required for Compact Opus mode (Compact192/Compact256), \
                     but '{bin}' was not found in PATH. Install FFmpeg or use Original mode."
                )
            } else {
                format!("Failed to launch '{bin}' for Compact Opus mode: {err}")
            }
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "ffmpeg is required for Compact Opus mode, but '{bin} -version' failed: {}",
            stderr.trim()
        ));
    }
    Ok(())
}

/// Transcodes `src` to `<cache_dir>/<source_hash>_<kbps>.opus` using `ffmpeg` and an atomic
/// rename from a temporary `.opus` file in the same directory.
pub async fn transcode_to_opus(
    src: &Path,
    source_hash: &str,
    profile: SyncProfile,
    cache_dir: &Path,
) -> Result<PathBuf, String> {
    transcode_to_opus_with_bin("ffmpeg", src, source_hash, profile, cache_dir).await
}

pub(crate) async fn transcode_to_opus_with_bin(
    bin: &str,
    src: &Path,
    source_hash: &str,
    profile: SyncProfile,
    cache_dir: &Path,
) -> Result<PathBuf, String> {
    let kbps = profile_kbps(profile)
        .ok_or_else(|| "Compact Opus transcode requested for Original profile".to_string())?;
    let out_path = cached_opus_path(cache_dir, &transcode_cache_key(src, source_hash), kbps);

    if is_nonempty_file(&out_path).await {
        return Ok(out_path);
    }

    let file_lock = lock_for_target(&out_path);
    let _guard = file_lock.lock().await;

    if is_nonempty_file(&out_path).await {
        return Ok(out_path);
    }

    tokio::fs::create_dir_all(cache_dir)
        .await
        .map_err(|e| format!("Failed creating sync transcode cache dir: {e}"))?;

    // Keep `.opus` extension on the temp file so ffmpeg selects the Opus/Ogg muxer automatically.
    let seq = TRANSCODE_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_name = format!(
        "{}.{}.{}.tmp.opus",
        out_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("track"),
        pid,
        seq
    );
    let tmp_path = cache_dir.join(tmp_name);
    let bitrate = format!("{kbps}k");
    let mut tmp_guard = TempFileGuard::new(tmp_path.clone());

    let child = configure_ffmpeg_command(bin)
        .arg("-y")
        .arg("-v")
        .arg("error")
        .arg("-i")
        .arg(src)
        .arg("-vn")
        .arg("-c:a")
        .arg("libopus")
        .arg("-b:a")
        .arg(&bitrate)
        .arg("-map_metadata")
        .arg("0")
        .arg(&tmp_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                format!(
                    "ffmpeg is required for Compact Opus mode (Compact192/Compact256), \
                     but '{bin}' was not found in PATH. Install FFmpeg or use Original mode."
                )
            } else {
                format!("Failed to execute '{bin}' for {}: {err}", src.display())
            }
        })?;

    let output = child
        .wait_with_output()
        .await
        .map_err(|err| format!("Failed waiting on '{bin}' for {}: {err}", src.display()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "ffmpeg failed transcoding {} to Opus ({bitrate}): {}",
            src.display(),
            stderr.trim()
        ));
    }

    if !is_nonempty_file(&tmp_path).await {
        return Err(format!(
            "ffmpeg produced an empty output file for {}",
            src.display()
        ));
    }

    if let Err(err) = tokio::fs::rename(&tmp_path, &out_path).await {
        return Err(format!(
            "Failed finalizing transcoded Opus file {}: {err}",
            out_path.display()
        ));
    }
    tmp_guard.disarm();

    Ok(out_path)
}

async fn is_nonempty_file(path: &Path) -> bool {
    tokio::fs::metadata(path)
        .await
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_file_guard_removes_file_on_drop_unless_disarmed() {
        let dir =
            std::env::temp_dir().join(format!("ciacco-transcode-guard-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dropped_path = dir.join("aborted.tmp.opus");
        let kept_path = dir.join("kept.opus");
        std::fs::write(&dropped_path, b"partial").unwrap();
        std::fs::write(&kept_path, b"final").unwrap();

        {
            let _guard = TempFileGuard::new(dropped_path.clone());
        }
        assert!(!dropped_path.exists());

        {
            let mut guard = TempFileGuard::new(kept_path.clone());
            guard.disarm();
        }
        assert!(kept_path.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
