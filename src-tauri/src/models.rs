use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum LoopMode {
    #[default]
    None,
    All,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum LyricsSource {
    Embedded,
    Lrc,
    Lrclib,
    #[default]
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: i64,
    pub path: String,
    pub file_name: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album_title: String,
    pub album_artists: Vec<String>,
    pub album_key: String,
    pub genres: Vec<String>,
    pub track_number: u32,
    pub track_count: u32,
    pub disc_number: u32,
    pub disc_count: u32,
    pub duration_ms: u64,
    pub year: u32,
    pub bit_rate: u32,
    pub sample_rate: u32,
    pub file_size: u64,
    pub mime_type: String,
    pub rating: i32,
    pub love: i32,
    pub play_count: i32,
    pub skip_count: i32,
    pub date_added: i64,
    pub date_last_played: i64,
    pub has_lyrics: bool,
    pub artwork_id: Option<String>,
    pub replay_gain_track_gain: Option<f64>,
    pub replay_gain_track_peak: Option<f64>,
    pub replay_gain_album_gain: Option<f64>,
    pub replay_gain_album_peak: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub album_key: String,
    pub title: String,
    pub album_artists: Vec<String>,
    pub artists: Vec<String>,
    pub year: u32,
    pub genres: Vec<String>,
    pub track_count: u32,
    pub duration_ms: u64,
    pub date_added: i64,
    pub artwork_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub name: String,
    pub album_count: u32,
    pub track_count: u32,
    pub artwork_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Genre {
    pub name: String,
    pub album_count: u32,
    pub track_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: i64,
    pub path: String,
    pub show_in_collection: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEntry {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryListing {
    pub current_path: String,
    pub parent_path: Option<String>,
    pub entries: Vec<DirectoryEntry>,
    pub quick_paths: Vec<DirectoryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub name: String,
    pub path: String,
    pub folder_name: String,
    pub track_count: u32,
    pub image_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub is_playing: bool,
    pub is_paused: bool,
    pub current_track: Option<Track>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub is_muted: bool,
    pub is_shuffled: bool,
    pub loop_mode: LoopMode,
    pub queue: Vec<Track>,
    pub queue_index: Option<usize>,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            is_playing: false,
            is_paused: false,
            current_track: None,
            position_ms: 0,
            duration_ms: 0,
            volume: 0.75,
            is_muted: false,
            is_shuffled: false,
            loop_mode: LoopMode::None,
            queue: Vec::new(),
            queue_index: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VisualizerData {
    pub bins: Vec<f32>,
    pub rms: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricsLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub source: LyricsSource,
    pub text: String,
    pub is_synced: bool,
    pub lines: Vec<LyricsLine>,
    pub saved_lrc_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SimilarArtist {
    pub name: String,
    pub url: String,
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ArtistInfo {
    pub name: String,
    pub biography: String,
    pub url: String,
    pub image_url: String,
    pub similar_artists: Vec<SimilarArtist>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqSettings {
    pub enabled: bool,
    pub preset: String,
    pub bands: [f32; 10],
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: "flat".to_string(),
            bands: [0.0; 10],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub accent_color: String,
    pub follow_album_cover_color: bool,
    pub volume: f32,
    pub enable_discord_rich_presence: bool,
    pub download_lyrics_online: bool,
    pub save_lyrics_to_lrc: bool,
    pub download_artist_information: bool,
    pub show_visualizer: bool,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub gapless_playback: bool,
    pub replay_gain_mode: String,
    #[serde(default)]
    pub equalizer: EqSettings,
    #[serde(default)]
    pub crossfade_seconds: u32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            accent_color: "#1d7dd4".to_string(),
            follow_album_cover_color: false,
            volume: 0.75,
            enable_discord_rich_presence: true,
            download_lyrics_online: true,
            save_lyrics_to_lrc: true,
            download_artist_information: true,
            show_visualizer: true,
            minimize_to_tray: false,
            close_to_tray: false,
            gapless_playback: true,
            replay_gain_mode: "off".to_string(),
            equalizer: EqSettings::default(),
            crossfade_seconds: 0,
        }
    }
}
