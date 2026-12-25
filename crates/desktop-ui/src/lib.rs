pub mod layout;
pub mod state;
pub mod theme;

#[cfg(target_os = "windows")]
pub mod app;
#[cfg(target_os = "windows")]
pub mod clipboard;
#[cfg(target_os = "windows")]
pub mod gfx;
pub mod lyrics_editor;
pub mod profile;
#[cfg(target_os = "windows")]
pub mod synesthesia;
#[cfg(target_os = "windows")]
pub mod views;
