//! Frozen Wave 0 contracts between `ciacco-core` and platform shells / CLI.

use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("path is outside authorized library folders: {0}")]
    UnauthorizedPath(PathBuf),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("not found: {0}")]
    NotFound(String),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopMode {
    Off,
    All,
    One,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerSnapshot {
    pub track_id: Option<i64>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub shuffle: bool,
    pub loop_mode: LoopMode,
    pub queue_index: usize,
    pub queue_len: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SettingsPatch {
    pub volume: Option<f32>,
    pub ambient_volume: Option<f32>,
    pub crossfade_ms: Option<u32>,
    pub output_device: Option<Option<String>>,
    pub sync_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum CoreEvent {
    PlaybackChanged(PlayerSnapshot),
    SettingsChanged,
    LibraryUpdated,
    SyncProgress { stage: String, current: u64, total: u64 },
    JobProgress { job_id: String, state: String, progress: f32 },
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
    fn ensure_library_path(&self, path: &std::path::Path) -> CoreResult<()>;
}

pub trait AudioAnalyzer: Send + Sync {
    fn supports_clap(&self) -> bool;
}
