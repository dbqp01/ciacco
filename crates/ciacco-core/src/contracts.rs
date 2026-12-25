//! Frozen Wave 0 contracts between `ciacco-core` and platform shells / CLI.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::models::{
    BloomIntensity, EqSettings, LocalSyncPlan, ReplayGainMode, SyncProfile, Track,
};

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("path is outside authorized library folders: {0}")]
    UnauthorizedPath(PathBuf),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Internal(String),
}

/// Platform-supplied storage roots; `ciacco-core` never hardcodes OS data paths.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPaths {
    pub app_data: PathBuf,
    pub cache: PathBuf,
    pub playlists: PathBuf,
    pub logs: PathBuf,
}

impl AppPaths {
    pub fn from_root(app_data: impl Into<PathBuf>, playlists: impl Into<PathBuf>) -> Self {
        let app_data = app_data.into();
        let cache = app_data.join("Cache");
        let logs = app_data.join("logs");
        Self {
            app_data,
            cache,
            playlists: playlists.into(),
            logs,
        }
    }

    pub fn ensure_dirs(&self) -> CoreResult<()> {
        std::fs::create_dir_all(&self.app_data)?;
        std::fs::create_dir_all(&self.cache)?;
        std::fs::create_dir_all(&self.playlists)?;
        std::fs::create_dir_all(&self.logs)?;
        std::fs::create_dir_all(self.cover_art_dir())?;
        std::fs::create_dir_all(self.artist_cache_dir())?;
        std::fs::create_dir_all(self.models_dir())?;
        std::fs::create_dir_all(self.plugins_dir())?;
        std::fs::create_dir_all(self.plugin_registry_cache_dir())?;
        Ok(())
    }

    pub fn db_path(&self) -> PathBuf {
        self.app_data.join("ciacco-v5.db")
    }

    pub fn settings_path(&self) -> PathBuf {
        self.app_data.join("v5-settings.json")
    }

    pub fn session_path(&self) -> PathBuf {
        self.app_data.join("v5-session.json")
    }

    pub fn agent_info_path(&self) -> PathBuf {
        self.app_data.join("agent.json")
    }

    pub fn models_dir(&self) -> PathBuf {
        self.app_data.join("models")
    }

    pub fn cover_art_dir(&self) -> PathBuf {
        self.cache.join("Covers")
    }

    pub fn artist_cache_dir(&self) -> PathBuf {
        self.cache.join("Artists")
    }

    pub fn plugins_dir(&self) -> PathBuf {
        self.app_data.join("plugins")
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.app_data.join("downloads")
    }

    pub fn plugin_registry_cache_dir(&self) -> PathBuf {
        self.cache.join("Plugins")
    }
}

/// Controls which subsystems `ciacco-core` initializes at boot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreBootConfig {
    pub enable_audio: bool,
    pub enable_agent_api: bool,
    pub enable_sync: bool,
}

impl Default for CoreBootConfig {
    fn default() -> Self {
        Self {
            enable_audio: true,
            enable_agent_api: false,
            enable_sync: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopMode {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", content = "minutes", rename_all = "snake_case")]
pub enum SleepTimerMode {
    #[default]
    Off,
    EndOfTrack,
    Minutes(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    /// Identifies this occurrence, not the underlying track. Older sessions omit it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub entry_id: String,
    pub track_id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub artwork_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_url: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mime_type: String,
    #[serde(default)]
    pub bit_rate: u32,
    #[serde(default)]
    pub sample_rate: u32,
    #[serde(default)]
    pub lossless: bool,
}

impl From<&Track> for QueueItem {
    fn from(track: &Track) -> Self {
        Self {
            entry_id: String::new(),
            track_id: track.id,
            path: track.path.clone(),
            title: track.title.clone(),
            artist: track.artists.join(", "),
            album: track.album_title.clone(),
            duration_ms: track.duration_ms,
            artwork_id: track.artwork_id.clone(),
            artwork_url: track.artwork_url.clone(),
            mime_type: track.mime_type.clone(),
            bit_rate: track.bit_rate,
            sample_rate: track.sample_rate,
            lossless: track.lossless,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerCommand {
    PlayTrack { track_id: i64 },
    Pause,
    Resume,
    Toggle,
    Stop,
    Next,
    Previous,
    Seek { position_ms: u64 },
    SetVolume { volume: f32 },
    SetShuffle { enabled: bool },
    SetLoop { mode: LoopMode },
    SetSleepTimer { mode: SleepTimerMode },
}

/// Logical recording identity, independent of transient audio URLs and numeric
/// zero IDs used by providers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PlaybackRecording {
    Local {
        track_id: i64,
    },
    Remote {
        provider_id: String,
        remote_id: String,
    },
}

/// Exact lyrics target and occurrence-scoped key. A verified local copy of a
/// remote recording uses the local lyrics target, not a remote request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsTarget {
    pub key: String,
    pub recording: PlaybackRecording,
}

/// Authoritative active selection, projected within the player's state lock.
/// Engine-only wakeups deliberately omit it: a renderer must not infer a
/// remote recording by combining independent queue and playback snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlayback {
    pub entry_id: String,
    pub recording: PlaybackRecording,
    pub lyrics_target: LyricsTarget,
    /// Local cover identity or exact remote disk-cache content hash.
    pub artwork_key: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSnapshot {
    pub track_id: Option<i64>,
    /// Opaque identity of the selected queue occurrence, including duplicate
    /// remote recordings whose library track id is always zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_entry_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_playback: Option<Box<ActivePlayback>>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub lossless: bool,
    pub playing: bool,
    pub paused: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub shuffle: bool,
    pub loop_mode: LoopMode,
    pub sleep_timer_mode: SleepTimerMode,
    pub sleep_timer_remaining_sec: Option<u64>,
    pub queue_index: usize,
    pub queue_len: usize,
    /// Real stream format reported by the provider for the current remote track;
    /// local files keep their codec/rate in `Track` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_bitrate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_mime: Option<String>,
    /// Actual audio origin when the provider resolves through another service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_source: Option<String>,
}

/// Replaces the equalizer profile of one output device. `device: None` (or an
/// empty name) edits the default profile used when a device has no profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceEqProfilePatch {
    pub device: Option<String>,
    pub equalizer: EqSettings,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub volume: Option<f32>,
    pub ambient_volume: Option<f32>,
    pub ambient_mode: Option<bool>,
    pub crossfade_ms: Option<u32>,
    pub gapless_playback: Option<bool>,
    pub infinite_queue: Option<bool>,
    pub auto_analyze_library: Option<bool>,
    /// Omitted leaves the selection untouched; an explicit JSON `null`
    /// (`Some(None)`) switches back to the system default output.
    #[serde(default, deserialize_with = "deserialize_some")]
    pub output_device: Option<Option<String>>,
    pub replaygain_mode: Option<ReplayGainMode>,
    pub loudness_compensation: Option<bool>,
    pub sync_enabled: Option<bool>,
    pub sync_port: Option<u16>,
    pub sync_profile: Option<SyncProfile>,
    pub internet_enabled: Option<bool>,
    pub eq_enabled: Option<bool>,
    /// Replaces the default EQ profile shared by devices without their own.
    pub equalizer: Option<EqSettings>,
    /// Replaces the EQ profile of a single output device.
    pub device_eq: Option<DeviceEqProfilePatch>,
    /// Player controls the user chose to show; shells own the ids.
    pub controls_layout: Option<Vec<String>>,
    pub theme: Option<String>,
    pub accent_color: Option<String>,
    pub fallback_accent_color: Option<String>,
    pub follow_album_cover_color: Option<bool>,
    pub lite_mode: Option<bool>,
    pub bloom_style: Option<String>,
    pub bloom_intensity: Option<BloomIntensity>,
    pub download_lyrics_online: Option<bool>,
    pub save_lyrics_to_lrc: Option<bool>,
    pub local_lyrics_repair: Option<bool>,
    pub karaoke_heuristic: Option<bool>,
    pub local_sync_plan: Option<LocalSyncPlan>,
    pub whisper_model_id: Option<String>,
    pub auto_check_updates: Option<bool>,
    pub floating_player_enabled: Option<bool>,
    pub plugin_catalogue_online: Option<bool>,
    pub reduced_motion: Option<bool>,
    pub discord_rpc: Option<bool>,
    pub plugin_registries: Option<Vec<String>>,
}

/// Distinguishes an omitted patch field (`None`) from an explicit JSON `null`
/// (`Some(None)`) on `Option<Option<T>>` fields.
fn deserialize_some<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum CoreEvent {
    PlaybackChanged(Box<PlayerSnapshot>),
    SettingsChanged,
    LibraryUpdated,
    /// Invalidate one row's listening history, not the library structure.
    TrackStatisticsChanged {
        track_id: i64,
    },
    SyncProgress {
        stage: String,
        current: u64,
        total: u64,
    },
    JobProgress {
        job_id: String,
        state: String,
        progress: f32,
    },
    MediaControlAction(String),
    /// A failed occurrence keeps its place in the queue. Local decoder
    /// failures use an empty plugin_id.
    PlaybackWarning {
        track_id: i64,
        entry_id: String,
        plugin_id: String,
        title: String,
        skipped: bool,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoodResult {
    pub embedding: Vec<f32>,
    pub valence: f32,
    pub energy: f32,
    pub instrumentalness: f32,
    pub tempo_bpm: Option<f32>,
    pub key: Option<String>,
    pub tags: Vec<String>,
}

/// Sink implemented by desktop (`cxx`), Android (`UniFFI`), headless daemon, or tests.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: CoreEvent);
}

pub struct NullEventSink;

impl EventSink for NullEventSink {
    fn emit(&self, _event: CoreEvent) {}
}

pub trait LibraryRepository: Send + Sync {
    fn ensure_library_path(&self, path: &Path) -> CoreResult<()>;
}

pub trait AudioAnalyzer: Send + Sync {
    fn supports_clap(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_patch_distinguishes_absent_from_explicit_null_device() {
        let absent: SettingsPatch = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.output_device, None);

        let explicit_null: SettingsPatch =
            serde_json::from_str(r#"{"outputDevice":null}"#).unwrap();
        assert_eq!(explicit_null.output_device, Some(None));

        let named: SettingsPatch =
            serde_json::from_str(r#"{"outputDevice":"Studio DAC"}"#).unwrap();
        assert_eq!(named.output_device, Some(Some("Studio DAC".to_string())));
    }

    #[test]
    fn settings_patch_parses_eq_and_controls_payloads() {
        let patch: SettingsPatch = serde_json::from_str(
            r#"{
                "equalizer": {"enabled": true, "preset": "Warm", "bands": [1,2,3,4,5,6,7,8,9,10]},
                "deviceEq": {
                    "device": "Headphones",
                    "equalizer": {"enabled": true, "preset": "HD600", "bands": [0,0,0,0,0,0,0,0,0,0]}
                },
                "controlsLayout": ["shuffle", "play", "next"]
            }"#,
        )
        .unwrap();

        assert_eq!(
            patch.equalizer.as_ref().map(|eq| eq.preset.as_str()),
            Some("Warm")
        );
        let device_eq = patch.device_eq.expect("device profile patch");
        assert_eq!(device_eq.device.as_deref(), Some("Headphones"));
        assert_eq!(device_eq.equalizer.preset, "HD600");
        assert_eq!(
            patch.controls_layout,
            Some(vec!["shuffle".into(), "play".into(), "next".into()])
        );
    }

    #[test]
    fn playback_changed_event_keeps_tagged_json_contract_when_boxed() {
        let snapshot = PlayerSnapshot {
            track_id: Some(7),
            title: "Tema".into(),
            playing: true,
            ..Default::default()
        };
        let value = serde_json::to_value(CoreEvent::PlaybackChanged(Box::new(snapshot))).unwrap();
        assert_eq!(value["event"], "playback_changed");
        assert_eq!(value["trackId"], 7);
        assert_eq!(value["title"], "Tema");
        assert_eq!(value["playing"], true);

        match serde_json::from_value::<CoreEvent>(value).unwrap() {
            CoreEvent::PlaybackChanged(snapshot) => {
                assert_eq!(snapshot.track_id, Some(7));
                assert_eq!(snapshot.title, "Tema");
                assert!(snapshot.playing);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }
}
