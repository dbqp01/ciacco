//! Pure Rust core for Ciacco v5.
//!
//! No Tauri, Qt, HWND, or Android Activity JNI dependencies live here.

pub mod contracts;

pub use contracts::{
    AppPaths, AudioAnalyzer, CoreError, CoreResult, EventSink, LibraryRepository, LoopMode,
    PlayerCommand, PlayerSnapshot, SettingsPatch,
};

pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
