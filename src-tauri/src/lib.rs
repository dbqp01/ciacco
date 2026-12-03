pub mod audio;
pub mod db;
pub mod integrations;
pub mod models;

use std::sync::Mutex;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State,
};

use crate::audio::AudioEngine;
use crate::db::{Database, Indexer};
use crate::integrations::Integrations;
use crate::models::{
    Album, AppSettings, Artist, ArtistInfo, Folder, Genre, LyricsResult, PlaybackState, Playlist,
    Track, VisualizerData,
};

pub struct AppState {
    pub db: Database,
    pub indexer: Indexer,
    pub audio: AudioEngine,
    pub integrations: Integrations,
    pub settings: Mutex<AppSettings>,
}

// --- Library / Database IPC commands ---

#[tauri::command]
fn get_folders(state: State<'_, AppState>) -> Result<Vec<Folder>, String> {
    state.db.get_folders().map_err(|e| e.to_string())
}

#[tauri::command]
fn add_folder(state: State<'_, AppState>, path: String) -> Result<Folder, String> {
    state.db.add_folder(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_folder(state: State<'_, AppState>, folder_id: i64) -> Result<(), String> {
    state.db.remove_folder(folder_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn index_library(state: State<'_, AppState>) -> Result<usize, String> {
    state
        .indexer
        .index_all(&state.db)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_tracks(state: State<'_, AppState>, search: Option<String>) -> Result<Vec<Track>, String> {
    state
        .db
        .get_tracks(search.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_albums(state: State<'_, AppState>, search: Option<String>) -> Result<Vec<Album>, String> {
    state
        .db
        .get_albums(search.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_artists(state: State<'_, AppState>, search: Option<String>) -> Result<Vec<Artist>, String> {
    state
        .db
        .get_artists(search.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_genres(state: State<'_, AppState>) -> Result<Vec<Genre>, String> {
    state.db.get_genres().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    state.db.get_playlists().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_track_rating(
    state: State<'_, AppState>,
    track_id: i64,
    rating: i32,
) -> Result<(), String> {
    state
        .db
        .set_track_rating(track_id, rating)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_track_love(state: State<'_, AppState>, track_id: i64, love: i32) -> Result<(), String> {
    state
        .db
        .set_track_love(track_id, love)
        .map_err(|e| e.to_string())
}

// --- Audio Engine IPC commands ---

#[tauri::command]
fn play_track(state: State<'_, AppState>, track: Track) -> Result<PlaybackState, String> {
    state.audio.play(track).map_err(|e| e.to_string())
}

#[tauri::command]
fn pause_playback(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.pause().map_err(|e| e.to_string())
}

#[tauri::command]
fn resume_playback(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.resume().map_err(|e| e.to_string())
}

#[tauri::command]
fn stop_playback(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.stop().map_err(|e| e.to_string())
}

#[tauri::command]
fn seek_playback(state: State<'_, AppState>, position_ms: u64) -> Result<PlaybackState, String> {
    state.audio.seek(position_ms).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_volume(state: State<'_, AppState>, volume: f32) -> Result<PlaybackState, String> {
    state.audio.set_volume(volume).map_err(|e| e.to_string())
}

#[tauri::command]
fn preload_next_track(state: State<'_, AppState>, path: Option<String>) -> Result<(), String> {
    state.audio.preload_next(path).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_playback_state(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.get_state().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_visualizer_data(state: State<'_, AppState>, bin_count: Option<usize>) -> VisualizerData {
    state.audio.get_fft_bins(bin_count.unwrap_or(48))
}

// --- Integrations IPC commands ---

#[tauri::command]
async fn get_lyrics(
    state: State<'_, AppState>,
    track: Track,
    allow_online: bool,
    save_lrc: bool,
) -> Result<LyricsResult, String> {
    state
        .integrations
        .get_lyrics(&track, allow_online, save_lrc)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_artist_info(
    state: State<'_, AppState>,
    artist_name: String,
) -> Result<ArtistInfo, String> {
    state
        .integrations
        .get_artist_info(&artist_name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn extract_accent_color(
    state: State<'_, AppState>,
    artwork_path: String,
) -> Result<Option<String>, String> {
    state
        .integrations
        .extract_accent_color(&artwork_path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_discord_presence(
    state: State<'_, AppState>,
    track: Track,
    is_playing: bool,
    position_ms: u64,
) -> Result<(), String> {
    state
        .integrations
        .update_discord_presence(&track, is_playing, position_ms)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn clear_discord_presence(state: State<'_, AppState>) -> Result<(), String> {
    state
        .integrations
        .clear_discord_presence()
        .await
        .map_err(|e| e.to_string())
}

// --- Settings & Window IPC commands ---

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .map_err(|_| "Settings lock poisoned".to_string())
}

#[tauri::command]
fn update_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    let mut guard = state
        .settings
        .lock()
        .map_err(|_| "Settings lock poisoned".to_string())?;
    *guard = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn window_minimize(window: tauri::Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::Window) -> Result<(), String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn window_close(window: tauri::Window) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show Dopamine", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Dopamine")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();

    let db = Database::open_default().expect("failed to initialize Dopamine database handle");
    let loaded_settings = db.load_settings().unwrap_or_else(|err| {
        log::warn!("Failed to load v2 settings, using defaults: {err}");
        AppSettings::default()
    });
    let audio = AudioEngine::new();
    let _ = audio.init_media_controls();

    let app_state = AppState {
        db,
        indexer: Indexer::new(),
        audio,
        integrations: Integrations::new(),
        settings: Mutex::new(loaded_settings),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .setup(|app| {
            setup_tray(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_folders,
            add_folder,
            remove_folder,
            index_library,
            get_tracks,
            get_albums,
            get_artists,
            get_genres,
            get_playlists,
            set_track_rating,
            set_track_love,
            play_track,
            pause_playback,
            resume_playback,
            stop_playback,
            seek_playback,
            set_volume,
            preload_next_track,
            get_playback_state,
            get_visualizer_data,
            get_lyrics,
            get_artist_info,
            extract_accent_color,
            update_discord_presence,
            clear_discord_presence,
            get_settings,
            update_settings,
            window_minimize,
            window_toggle_maximize,
            window_close,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dopamine");
}
