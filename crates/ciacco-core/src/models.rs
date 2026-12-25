//! Domain models shared across `ciacco-core`, CLI, desktop FFI, and Android FFI.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum LyricsSource {
    Embedded,
    Lrc,
    Lrclib,
    Plugin,
    #[default]
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccentPalette {
    pub accent: String,
    pub secondary: Option<String>,
    pub tertiary: Option<String>,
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
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub lossless: bool,
    pub replay_gain_track_gain: Option<f64>,
    pub replay_gain_track_peak: Option<f64>,
    pub replay_gain_album_gain: Option<f64>,
    pub replay_gain_album_peak: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisFeatures {
    pub spectral_centroid: f32,
    pub spectral_rolloff: f32,
    pub spectral_flux: f32,
    pub zero_crossing_rate: f32,
    pub rms_db: f32,
    pub tempo_confidence: f32,
    pub key_confidence: f32,
    pub analyzed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackAnalysis {
    pub audio_hash: String,
    pub track_path: String,
    pub file_size: i64,
    pub file_mtime: i64,
    pub bpm: f32,
    pub key_root: u8,
    pub mode: String,
    pub key: String,
    pub energy: f32,
    pub valence: f32,
    pub arousal: f32,
    #[serde(default)]
    pub instrumentalness: f32,
    pub mood_label: String,
    pub mood_source: String,
    pub mood_confidence: f32,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub clap_embedding: Vec<f32>,
    pub sampled: bool,
    pub analyzer_version: u32,
    pub analyzed_at: i64,
    pub features: AnalysisFeatures,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarTrack {
    pub track: Track,
    pub score: f32,
}

pub fn key_label(key_root: u8, mode: &str) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{} {}", NAMES[(key_root % 12) as usize], mode)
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
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CustomPlaylist {
    pub name: String,
    #[serde(rename = "id")]
    pub path: String,
    pub track_paths: Vec<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RemoteLibraryTrack {
    pub plugin_id: String,
    pub remote_id: String,
    pub plugin_uri: String,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub mime_type: String,
    #[serde(default)]
    pub bitrate: u32,
    #[serde(default)]
    pub lossless: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySnapshot {
    pub folders: Vec<Folder>,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub genres: Vec<Genre>,
    pub playlists: Vec<Playlist>,
    pub custom_playlists: Vec<CustomPlaylist>,
    #[serde(default)]
    pub mood_track_count: u64,
    #[serde(default)]
    pub remote_tracks: Vec<RemoteLibraryTrack>,
}

/// Lock-free meter snapshot including instrument separation channels for Bokeh.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioMeters {
    pub level: f32,
    pub level_low: f32,
    pub level_mid: f32,
    pub level_high: f32,
    pub stereo_pan: f32,
    pub kick_impulse: f32,
    pub mid_level: f32,
    pub side_level: f32,
    pub transient_strength: f32,
    pub spectral_centroid: f32,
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
    pub level: f32,
    pub level_low: f32,
    pub level_mid: f32,
    pub level_high: f32,
    pub stereo_pan: f32,
    #[serde(default)]
    pub kick_impulse: f32,
    #[serde(default)]
    pub meters: AudioMeters,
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
            level: 0.0,
            level_low: 0.0,
            level_mid: 0.0,
            level_high: 0.0,
            stereo_pan: 0.0,
            kick_impulse: 0.0,
            meters: AudioMeters::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackProgress {
    pub is_playing: bool,
    pub is_paused: bool,
    pub track_id: Option<i64>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub level: f32,
    pub level_low: f32,
    pub level_mid: f32,
    pub level_high: f32,
    pub stereo_pan: f32,
    #[serde(default)]
    pub kick_impulse: f32,
    #[serde(default)]
    pub meters: AudioMeters,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub time_ms: u64,
    #[serde(default)]
    pub end_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub end_inferred: bool,
    pub text: String,
    #[serde(default)]
    pub synthetic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricsLine {
    pub time_ms: u64,
    pub text: String,
    #[serde(default)]
    pub words: Vec<LyricWord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub source: LyricsSource,
    pub text: String,
    pub is_synced: bool,
    pub lines: Vec<LyricsLine>,
    pub saved_lrc_path: Option<String>,
    #[serde(default)]
    pub has_word_timing: bool,
    #[serde(default)]
    pub alignment_quality: Option<f32>,
    #[serde(default)]
    pub created_lyrics: bool,
    #[serde(default)]
    pub used_plan: Option<LocalSyncPlan>,
    /// Texto LRC original cuando la fuente era un archivo editable, para no
    /// perder líneas sin marca de tiempo al reabrir el editor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_lrc: Option<String>,
}

/// A provider recording candidate. Looking it up never changes the active lyric.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsCandidate {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: Option<u64>,
    /// Original validated timing file; not reconstructed from display guesses.
    pub lrc: Option<String>,
    pub lyrics: LyricsResult,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LocalSyncPlan {
    #[default]
    Lite,
    Basic,
    Medium,
    Auto,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LocalAlignStatus {
    pub supported: bool,
    pub ready: bool,
    pub state: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub free_disk_bytes: u64,
    pub error: Option<String>,
    #[serde(default)]
    pub gpu_name: Option<String>,
    #[serde(default)]
    pub gpu_vram_bytes: u64,
    #[serde(default)]
    pub gpu_cuda: bool,
    #[serde(default)]
    pub medium_supported: bool,
    #[serde(default)]
    pub whisper_backend: String,
    #[serde(default)]
    pub gpu_integrated: Option<String>,
    #[serde(default)]
    pub gpu_integrated_shared_bytes: u64,
    #[serde(default)]
    pub system_ram_bytes: u64,
    #[serde(default)]
    pub whisper_models: Vec<WhisperModelOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelOption {
    pub id: String,
    pub label: String,
    pub size_bytes: u64,
    pub downloaded: bool,
    pub selected: bool,
    pub allowed: bool,
    #[serde(default)]
    pub reason: Option<String>,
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
    /// Attribution URL of the Wikipedia excerpt. Not the artist profile.
    #[serde(default)]
    pub biography_source: String,
    /// Canonical MusicBrainz profile, not an official artist website.
    pub url: String,
    #[serde(default)]
    pub musicbrainz_id: String,
    #[serde(default)]
    pub artist_type: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub releases: Vec<String>,
    /// Joint release credits are not algorithmic recommendations.
    #[serde(default)]
    pub collaborators: Vec<SimilarArtist>,
    pub image_url: String,
    #[serde(default)]
    pub image_path: String,
    #[serde(default)]
    pub image_credit: String,
    #[serde(default)]
    pub image_source: String,
    #[serde(default)]
    pub image_license: String,
    #[serde(default)]
    pub image_license_url: String,
    pub similar_artists: Vec<SimilarArtist>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterKind {
    #[default]
    #[serde(alias = "PK", alias = "pk")]
    Peak,
    #[serde(alias = "LSC", alias = "lsc")]
    LowShelf,
    #[serde(alias = "HSC", alias = "hsc")]
    HighShelf,
    #[serde(alias = "LP", alias = "lp")]
    LowPass,
    #[serde(alias = "HP", alias = "hp")]
    HighPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametricFilter {
    pub kind: FilterKind,
    pub frequency: f32,
    pub gain_db: f32,
    pub q: f32,
}

impl Default for ParametricFilter {
    fn default() -> Self {
        Self {
            kind: FilterKind::Peak,
            frequency: 1000.0,
            gain_db: 0.0,
            q: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqProfile {
    pub name: String,
    pub preamp_db: f32,
    pub filters: Vec<ParametricFilter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqModel {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultibandBandConfig {
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

impl Default for MultibandBandConfig {
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 2.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            makeup_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultibandConfig {
    pub enabled: bool,
    pub low_crossover_hz: f32,
    pub high_crossover_hz: f32,
    pub low: MultibandBandConfig,
    pub mid: MultibandBandConfig,
    pub high: MultibandBandConfig,
}

impl Default for MultibandConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            low_crossover_hz: 220.0,
            high_crossover_hz: 2_800.0,
            low: MultibandBandConfig::default(),
            mid: MultibandBandConfig::default(),
            high: MultibandBandConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqSettings {
    pub enabled: bool,
    pub preset: String,
    pub bands: [f32; 10],
    #[serde(default)]
    pub parametric_bands: Vec<ParametricFilter>,
    #[serde(default)]
    pub multiband: MultibandConfig,
    #[serde(default)]
    pub auto_eq: Option<AutoEqProfile>,
    #[serde(default)]
    pub auto_eq_enabled: bool,
    #[serde(default)]
    pub bass_gain_db: f32,
    #[serde(default = "default_bass_frequency_hz")]
    pub bass_frequency_hz: f32,
    #[serde(default)]
    pub balance: f32,
    #[serde(default = "default_loudness_enabled")]
    pub loudness: bool,
}

fn default_bass_frequency_hz() -> f32 {
    105.0
}

fn default_loudness_enabled() -> bool {
    true
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: "Flat".to_string(),
            bands: [0.0; 10],
            parametric_bands: Vec::new(),
            multiband: MultibandConfig::default(),
            auto_eq: None,
            auto_eq_enabled: false,
            bass_gain_db: 0.0,
            bass_frequency_hz: default_bass_frequency_hz(),
            balance: 0.0,
            loudness: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReplayGainMode {
    #[default]
    Off,
    Track,
    Album,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BloomIntensity {
    Off,
    Subtle,
    #[default]
    Intense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DiscordStatusDisplay {
    #[default]
    Details,
    State,
    Name,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedArtist {
    pub name: String,
    #[serde(default)]
    pub provider_id: String,
    #[serde(default)]
    pub remote_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub accent_color: String,
    #[serde(default = "default_fallback_accent_color")]
    pub fallback_accent_color: String,
    pub follow_album_cover_color: bool,
    pub volume: f32,
    #[serde(default = "default_ambient_volume")]
    pub ambient_volume: f32,
    #[serde(default)]
    pub ambient_mode: bool,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub controls_layout: Vec<String>,
    pub enable_discord_rich_presence: bool,
    #[serde(default = "default_true")]
    pub discord_show_cover: bool,
    #[serde(default = "default_true")]
    pub discord_show_technical: bool,
    #[serde(default = "default_true")]
    pub discord_show_buttons: bool,
    #[serde(default)]
    pub discord_status_display: DiscordStatusDisplay,
    #[serde(default)]
    pub discord_idle_presence: bool,
    pub download_lyrics_online: bool,
    pub save_lyrics_to_lrc: bool,
    #[serde(default)]
    pub local_sync_plan: LocalSyncPlan,
    #[serde(default)]
    pub whisper_model_id: String,
    #[serde(default = "default_true")]
    pub local_lyrics_repair: bool,
    #[serde(default = "default_true")]
    pub karaoke_heuristic: bool,
    pub download_artist_information: bool,
    #[serde(default = "default_artist_info_refresh")]
    pub artist_info_refresh: String,
    pub gapless_playback: bool,
    #[serde(default = "default_true")]
    pub infinite_queue: bool,
    #[serde(default)]
    pub equalizer: EqSettings,
    #[serde(default)]
    pub eq_profiles_by_device: HashMap<String, EqSettings>,
    #[serde(default)]
    pub crossfade_seconds: u32,
    #[serde(default)]
    pub replay_gain_mode: ReplayGainMode,
    #[serde(default)]
    pub bloom_intensity: BloomIntensity,
    #[serde(default = "default_bloom_style")]
    pub bloom_style: String,
    #[serde(default)]
    pub lite_mode: bool,
    /// Desktop opt-in: compute Mood and similarity after a library scan.
    #[serde(default)]
    pub auto_analyze_library: bool,
    pub library_auto_watch: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// Master permission for Ciacco's external network access; independent of LAN.
    #[serde(default = "default_true")]
    pub internet_enabled: bool,
    #[serde(default)]
    pub output_device: Option<String>,
    #[serde(default)]
    pub sync_enabled: bool,
    #[serde(default)]
    pub sync_profile: SyncProfile,
    #[serde(default = "default_sync_port")]
    pub sync_port: u16,
    #[serde(default)]
    pub sync_token: String,
    #[serde(default)]
    pub onboarding_version: u32,
    #[serde(default)]
    pub floating_player_enabled: bool,
    /// Fetch public plugin indexes when opening catalogue discovery.
    #[serde(default = "default_true")]
    pub plugin_catalogue_online: bool,
    #[serde(default)]
    pub plugin_registries: Vec<String>,
    /// Last time Inicio suggested exploring Plugins (Unix epoch milliseconds).
    #[serde(default)]
    pub plugin_nudge_last_shown_ms: u64,
    /// Per-profile bookmarks, separate from provider accounts and track votes.
    #[serde(default)]
    pub saved_artists: Vec<SavedArtist>,
    /// Local artists hidden from the Artists collection without deleting audio files.
    #[serde(default)]
    pub hidden_artists: Vec<String>,
    /// Cached public/loopback artist portrait URLs resolved from connected plugins.
    #[serde(default)]
    pub plugin_artist_photos: std::collections::BTreeMap<String, String>,
}

impl AppSettings {
    pub fn playback_volume(&self) -> f32 {
        if self.ambient_mode {
            self.ambient_volume
        } else {
            self.volume
        }
    }
}

pub(crate) fn default_ambient_volume() -> f32 {
    0.05
}

fn default_bloom_style() -> String {
    "bokeh".to_string()
}

fn default_artist_info_refresh() -> String {
    "monthly".to_string()
}

fn default_fallback_accent_color() -> String {
    "#8a8a8a".to_string()
}

fn default_sync_port() -> u16 {
    47_823
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            accent_color: "#ededed".to_string(),
            fallback_accent_color: default_fallback_accent_color(),
            follow_album_cover_color: true,
            volume: 0.75,
            ambient_volume: default_ambient_volume(),
            ambient_mode: false,
            reduced_motion: false,
            controls_layout: Vec::new(),
            enable_discord_rich_presence: true,
            discord_show_cover: true,
            discord_show_technical: true,
            discord_show_buttons: true,
            discord_status_display: DiscordStatusDisplay::Details,
            discord_idle_presence: false,
            download_lyrics_online: true,
            save_lyrics_to_lrc: true,
            local_sync_plan: LocalSyncPlan::Lite,
            whisper_model_id: String::new(),
            local_lyrics_repair: true,
            karaoke_heuristic: true,
            download_artist_information: true,
            artist_info_refresh: default_artist_info_refresh(),
            gapless_playback: true,
            infinite_queue: true,
            equalizer: EqSettings::default(),
            eq_profiles_by_device: HashMap::new(),
            crossfade_seconds: 0,
            replay_gain_mode: ReplayGainMode::Off,
            bloom_intensity: BloomIntensity::Intense,
            bloom_style: default_bloom_style(),
            lite_mode: false,
            auto_analyze_library: false,
            library_auto_watch: false,
            auto_check_updates: true,
            internet_enabled: true,
            output_device: None,
            sync_enabled: false,
            sync_profile: SyncProfile::Original,
            sync_port: default_sync_port(),
            sync_token: String::new(),
            onboarding_version: 0,
            floating_player_enabled: false,
            plugin_catalogue_online: true,
            plugin_registries: Vec::new(),
            plugin_nudge_last_shown_ms: 0,
            saved_artists: Vec::new(),
            hidden_artists: Vec::new(),
            plugin_artist_photos: std::collections::BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,
    pub release_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
    pub can_auto_install: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SyncProfile {
    #[default]
    Original,
    Compact192,
    Compact256,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredSyncServer {
    pub name: String,
    pub url: String,
    pub token: String,
    pub version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncNowPlaying {
    pub device: String,
    pub is_playing: bool,
    pub is_paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncGatewayInfo {
    pub available: bool,
    pub url: Option<String>,
    pub external_ip: Option<String>,
    pub external_port: u16,
    pub local_port: u16,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncServerInfo {
    pub running: bool,
    pub url: Option<String>,
    pub token: Option<String>,
    pub qr_svg: Option<String>,
    pub profile: SyncProfile,
    pub track_count: usize,
    pub port: u16,
    #[serde(default)]
    pub wan_url: Option<String>,
    #[serde(default)]
    pub wan_qr_svg: Option<String>,
    #[serde(default)]
    pub gateway: SyncGatewayInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncControlRequest {
    pub action: String,
    #[serde(default)]
    pub position_ms: Option<u64>,
    #[serde(default)]
    pub volume: Option<f32>,
    #[serde(default)]
    pub serve_rel_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncProgress {
    pub running: bool,
    pub stage: String,
    pub completed_files: usize,
    pub total_files: usize,
    pub bytes_transferred: u64,
    pub bytes_per_sec: f64,
    pub current_file: Option<String>,
    pub error: Option<String>,
}

impl Default for SyncProgress {
    fn default() -> Self {
        Self {
            running: false,
            stage: "idle".to_string(),
            completed_files: 0,
            total_files: 0,
            bytes_transferred: 0,
            bytes_per_sec: 0.0,
            current_file: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub copied: usize,
    pub skipped: usize,
    pub deleted: usize,
    pub playlists_applied: usize,
    pub stats_applied: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncTrackStats {
    pub rating: i32,
    pub love: i32,
    pub play_count: i32,
    pub skip_count: i32,
    pub date_last_played: i64,
}
