//! Thread-safe, atomically persisted application settings store.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::audio::eq::normalize_eq_settings;
use crate::audio::sanitize_volume;
use crate::contracts::{AppPaths, CoreError, CoreEvent, CoreResult, EventSink, SettingsPatch};
use crate::models::{AppSettings, EqSettings, SavedArtist};
use crate::network::InternetAccess;

mod validation;
pub use validation::{SettingsApplyResult, SettingsCapabilities};

static TMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);
const MAX_CROSSFADE_SECONDS: u32 = 10;
const MAX_CONTROLS: usize = 32;
const MAX_CONTROL_ID_LEN: usize = 64;
const MAX_PLUGIN_REGISTRIES: usize = 16;
const MAX_SAVED_ARTISTS: usize = 256;
const MAX_PLUGIN_ARTIST_PHOTOS: usize = 250;

pub struct SettingsStore {
    paths: AppPaths,
    settings: Mutex<AppSettings>,
    internet: InternetAccess,
    /// Name of the output device the audio engine actually opened (runtime only,
    /// never persisted). Used to route per-device EQ while a fallback is active.
    active_output_device: Mutex<Option<String>>,
    internet_disabled_hooks: Mutex<Vec<Arc<dyn Fn() + Send + Sync>>>,
    sink: Arc<dyn EventSink>,
}

impl SettingsStore {
    pub fn load_or_default(paths: &AppPaths, sink: Arc<dyn EventSink>) -> Self {
        let mut loaded = read_settings_file(&paths.settings_path());
        sanitize_app_settings(&mut loaded);
        Self {
            paths: paths.clone(),
            internet: InternetAccess::new(loaded.internet_enabled),
            settings: Mutex::new(loaded),
            active_output_device: Mutex::new(None),
            internet_disabled_hooks: Mutex::new(Vec::new()),
            sink,
        }
    }

    pub fn on_internet_disabled(&self, hook: impl Fn() + Send + Sync + 'static) {
        self.internet_disabled_hooks
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(Arc::new(hook));
    }

    fn notify_internet_disabled(&self) {
        let hooks: Vec<Arc<dyn Fn() + Send + Sync>> = self
            .internet_disabled_hooks
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        for hook in hooks {
            hook();
        }
    }

    pub fn get(&self) -> AppSettings {
        self.lock_settings().clone()
    }

    pub fn internet(&self) -> &InternetAccess {
        &self.internet
    }

    pub(crate) fn plugin_catalogue_online(&self) -> bool {
        self.lock_settings().plugin_catalogue_online
    }

    pub(crate) fn plugin_registries(&self) -> Vec<String> {
        self.lock_settings().plugin_registries.clone()
    }

    pub fn replace(&self, mut next: AppSettings) -> CoreResult<AppSettings> {
        sanitize_app_settings(&mut next);
        let disabled = {
            let mut guard = self.lock_settings();
            // Only the explicit desktop control may grant or revoke background watching.
            next.library_auto_watch = guard.library_auto_watch;
            // Bookmarks are changed only by the dedicated local action.
            next.saved_artists = guard.saved_artists.clone();
            write_settings_atomic(&self.paths.settings_path(), &next)?;
            let disabled = guard.internet_enabled && !next.internet_enabled;
            self.internet.set_enabled(next.internet_enabled);
            *guard = next.clone();
            disabled
        };
        if disabled {
            self.notify_internet_disabled();
        }
        self.sink.emit(CoreEvent::SettingsChanged);
        Ok(next)
    }

    pub fn patch(&self, patch: SettingsPatch) -> CoreResult<AppSettings> {
        validation::validate_sync_settings(&patch)?;
        let active_device = self.active_output_device();
        let (updated, disabled) = {
            let mut guard = self.lock_settings();
            let mut next = guard.clone();
            apply_patch(&mut next, patch, active_device.as_deref());
            sanitize_app_settings(&mut next);
            write_settings_atomic(&self.paths.settings_path(), &next)?;
            let disabled = guard.internet_enabled && !next.internet_enabled;
            self.internet.set_enabled(next.internet_enabled);
            *guard = next.clone();
            (next, disabled)
        };
        if disabled {
            self.notify_internet_disabled();
        }
        self.sink.emit(CoreEvent::SettingsChanged);
        Ok(updated)
    }

    /// Applies a partial settings update with strict validation, persistence
    /// before publication and an effective-state result for UI reconciliation.
    ///
    /// Omitted fields remain untouched (including concurrent updates), and any
    /// validation or write failure leaves both memory and `SettingsChanged`
    /// unchanged. `patch` remains the permissive compatibility path for
    /// unrelated fields, while sync port/profile validation is shared.
    pub fn patch_validated(
        &self,
        mut patch: SettingsPatch,
        capabilities: &SettingsCapabilities,
    ) -> CoreResult<SettingsApplyResult> {
        let active_device = self.active_output_device();
        let (updated, disabled, player_changed) = {
            let mut guard = self.lock_settings();
            validation::validate_patch(&mut patch, capabilities)?;
            let previous = guard.clone();
            let mut next = previous.clone();
            apply_patch(&mut next, patch, active_device.as_deref());
            sanitize_app_settings(&mut next);
            let player_changed = validation::playback_changed(&previous, &next);
            write_settings_atomic(&self.paths.settings_path(), &next)?;
            let disabled = previous.internet_enabled && !next.internet_enabled;
            self.internet.set_enabled(next.internet_enabled);
            *guard = next.clone();
            (next, disabled, player_changed)
        };
        if disabled {
            self.notify_internet_disabled();
        }
        self.sink.emit(CoreEvent::SettingsChanged);
        Ok(SettingsApplyResult {
            settings: updated,
            player_changed,
        })
    }

    pub fn toggle_saved_artist(&self, bookmark: SavedArtist) -> CoreResult<AppSettings> {
        let bookmark = normalize_saved_artist(bookmark)
            .ok_or_else(|| CoreError::InvalidArgument("Artista no válido".into()))?;
        let updated = {
            let mut guard = self.lock_settings();
            let mut next = guard.clone();
            if let Some(index) = next
                .saved_artists
                .iter()
                .position(|item| same_saved_artist(item, &bookmark))
            {
                next.saved_artists.remove(index);
            } else {
                if next.saved_artists.len() >= MAX_SAVED_ARTISTS {
                    return Err(CoreError::Conflict(
                        "La lista de artistas guardados está llena".into(),
                    ));
                }
                next.saved_artists.push(bookmark);
            }
            write_settings_atomic(&self.paths.settings_path(), &next)?;
            *guard = next.clone();
            next
        };
        self.sink.emit(CoreEvent::SettingsChanged);
        Ok(updated)
    }

    /// Generates and persists the LAN sync token only when none is stored yet.
    /// Only the token field is touched, so a concurrent settings change survives.
    pub fn ensure_sync_token(&self) -> CoreResult<AppSettings> {
        let updated = {
            let mut guard = self.lock_settings();
            if !guard.sync_token.trim().is_empty() {
                return Ok(guard.clone());
            }
            let mut next = guard.clone();
            next.sync_token = crate::sync::server::generate_sync_token();
            write_settings_atomic(&self.paths.settings_path(), &next)?;
            *guard = next.clone();
            next
        };
        self.sink.emit(CoreEvent::SettingsChanged);
        Ok(updated)
    }

    /// Used only by the Windows desktop preference after its runtime preflight.
    #[cfg(any(windows, test))]
    pub fn set_library_auto_watch(&self, enabled: bool) -> CoreResult<()> {
        {
            let mut guard = self.lock_settings();
            if guard.library_auto_watch == enabled {
                return Ok(());
            }
            let mut next = guard.clone();
            next.library_auto_watch = enabled;
            write_settings_atomic(&self.paths.settings_path(), &next)?;
            *guard = next;
        }
        self.sink.emit(CoreEvent::SettingsChanged);
        Ok(())
    }

    pub fn set_device_eq(&self, device: &str, eq: EqSettings) -> CoreResult<AppSettings> {
        let updated = {
            let mut guard = self.lock_settings();
            let mut next = guard.clone();
            set_eq_profile(&mut next, Some(device), eq);
            write_settings_atomic(&self.paths.settings_path(), &next)?;
            *guard = next.clone();
            next
        };
        self.sink.emit(CoreEvent::SettingsChanged);
        Ok(updated)
    }

    pub fn get_device_eq(&self, device: Option<&str>) -> EqSettings {
        let guard = self.lock_settings();
        if let Some(name) = device.map(str::trim).filter(|name| !name.is_empty()) {
            if let Some(profile) = guard.eq_profiles_by_device.get(name) {
                return profile.clone();
            }
        }
        guard.equalizer.clone()
    }

    /// Records the output device the audio engine really opened; the profile of
    /// that device is the one patches and playback must use.
    pub fn set_active_output_device(&self, device: Option<String>) {
        let normalized = device
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty());
        let mut guard = self
            .active_output_device
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = normalized;
    }

    pub fn active_output_device(&self) -> Option<String> {
        self.active_output_device
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Device whose profile applies now: the opened one, else the persisted choice.
    pub fn effective_output_device(&self) -> Option<String> {
        self.active_output_device()
            .or_else(|| self.get().output_device)
    }

    fn lock_settings(&self) -> MutexGuard<'_, AppSettings> {
        self.settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn sanitize_ambient_volume(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        crate::models::default_ambient_volume()
    }
}

fn sanitize_app_settings(settings: &mut AppSettings) {
    settings.volume = sanitize_volume(settings.volume);
    settings.ambient_volume = sanitize_ambient_volume(settings.ambient_volume);
    settings.crossfade_seconds = settings.crossfade_seconds.min(MAX_CROSSFADE_SECONDS);
    settings.output_device = settings
        .output_device
        .take()
        .map(|dev| dev.trim().to_string())
        .filter(|dev| !dev.is_empty());
    settings.controls_layout =
        sanitize_controls_layout(std::mem::take(&mut settings.controls_layout));
    settings.plugin_registries =
        sanitize_plugin_registries(std::mem::take(&mut settings.plugin_registries));
    let mut saved = Vec::new();
    for artist in std::mem::take(&mut settings.saved_artists)
        .into_iter()
        .filter_map(normalize_saved_artist)
    {
        if !saved.iter().any(|prior| same_saved_artist(prior, &artist)) {
            saved.push(artist);
        }
        if saved.len() >= MAX_SAVED_ARTISTS {
            break;
        }
    }
    settings.saved_artists = saved;
    let mut hidden = Vec::new();
    for raw in std::mem::take(&mut settings.hidden_artists) {
        let name = raw.trim().to_owned();
        if name.is_empty() || name.len() > 480 || name.chars().any(char::is_control) {
            continue;
        }
        if !hidden
            .iter()
            .any(|prior: &String| prior.eq_ignore_ascii_case(&name))
        {
            hidden.push(name);
        }
        if hidden.len() >= MAX_SAVED_ARTISTS {
            break;
        }
    }
    settings.hidden_artists = hidden;
    let mut photos = std::collections::BTreeMap::new();
    for (raw_key, raw_url) in std::mem::take(&mut settings.plugin_artist_photos) {
        let key = raw_key.trim().to_owned();
        let url = raw_url.trim().to_owned();
        if key.is_empty()
            || key.len() > 240
            || key.chars().any(char::is_control)
            || !is_safe_cached_photo_url(&url)
        {
            continue;
        }
        photos.insert(key, url);
        if photos.len() >= MAX_PLUGIN_ARTIST_PHOTOS {
            break;
        }
    }
    settings.plugin_artist_photos = photos;
    normalize_eq_settings(&mut settings.equalizer);
    for profile in settings.eq_profiles_by_device.values_mut() {
        normalize_eq_settings(profile);
    }
}

fn normalize_saved_artist(mut artist: SavedArtist) -> Option<SavedArtist> {
    artist.name = artist.name.trim().to_owned();
    if artist.name.is_empty()
        || artist.name.len() > 480
        || artist.name.chars().any(char::is_control)
    {
        return None;
    }
    if artist.provider_id.is_empty() && artist.remote_id.is_empty() {
        return Some(artist);
    }
    if crate::plugins::validate_plugin_id(&artist.provider_id).is_err()
        || artist.remote_id.is_empty()
        || artist.remote_id.len() > 256
        || artist.remote_id.chars().any(char::is_whitespace)
        || artist.remote_id.chars().any(char::is_control)
    {
        return None;
    }
    Some(artist)
}

fn same_saved_artist(a: &SavedArtist, b: &SavedArtist) -> bool {
    a.provider_id == b.provider_id
        && if a.provider_id.is_empty() {
            a.name.to_lowercase() == b.name.to_lowercase()
        } else {
            a.remote_id == b.remote_id
        }
}

/// Trims, drops empty/oversized ids and duplicates while keeping the user's order.
fn sanitize_controls_layout(layout: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for id in layout {
        let id = id.trim();
        if id.is_empty() || id.len() > MAX_CONTROL_ID_LEN {
            continue;
        }
        if !out.iter().any(|existing: &String| existing == id) {
            out.push(id.to_string());
        }
        if out.len() >= MAX_CONTROLS {
            break;
        }
    }
    out
}

fn is_safe_cached_photo_url(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 1024 || raw.chars().any(char::is_control) {
        return false;
    }
    let Ok(parsed) = reqwest::Url::parse(raw) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
    {
        return false;
    }
    !parsed.query_pairs().any(|(k, _)| {
        let lower = k.to_ascii_lowercase();
        lower.contains("token")
            || lower.contains("auth")
            || lower.contains("cookie")
            || lower.contains("secret")
            || lower.contains("pass")
            || lower.contains("sig")
    })
}

fn sanitize_plugin_registries(urls: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in urls {
        let Ok(canonical) = crate::plugins::normalize_registry_address(&raw) else {
            continue;
        };
        if !out.contains(&canonical) {
            out.push(canonical);
        }
        if out.len() >= MAX_PLUGIN_REGISTRIES {
            break;
        }
    }
    out
}

fn set_eq_profile(settings: &mut AppSettings, device: Option<&str>, mut eq: EqSettings) {
    normalize_eq_settings(&mut eq);
    match device.map(str::trim).filter(|name| !name.is_empty()) {
        Some(device) => {
            settings
                .eq_profiles_by_device
                .insert(device.to_string(), eq);
        }
        None => settings.equalizer = eq,
    }
}

fn apply_patch(settings: &mut AppSettings, patch: SettingsPatch, active_device: Option<&str>) {
    // A patch that changes the output device targets the new device; otherwise
    // mirror EQ toggles onto the device actually open (fallback included).
    let eq_target_device = if patch.output_device.is_some() {
        patch
            .output_device
            .clone()
            .flatten()
            .map(|device| device.trim().to_string())
            .filter(|device| !device.is_empty())
    } else {
        active_device.map(ToOwned::to_owned)
    };

    if let Some(enabled) = patch.ambient_mode {
        settings.ambient_mode = enabled;
    }
    // A single volume change targets the active slider. A pair sets both levels.
    if let Some(volume) = patch.volume {
        if settings.ambient_mode && patch.ambient_volume.is_none() {
            settings.ambient_volume = sanitize_ambient_volume(volume);
        } else {
            settings.volume = sanitize_volume(volume);
        }
    }
    if let Some(ambient_volume) = patch.ambient_volume {
        settings.ambient_volume = sanitize_ambient_volume(ambient_volume);
    }
    if let Some(crossfade_ms) = patch.crossfade_ms {
        let secs = (u64::from(crossfade_ms).saturating_add(500) / 1000)
            .min(u64::from(MAX_CROSSFADE_SECONDS));
        settings.crossfade_seconds = secs as u32;
    }
    if let Some(gapless) = patch.gapless_playback {
        settings.gapless_playback = gapless;
    }
    if let Some(infinite) = patch.infinite_queue {
        settings.infinite_queue = infinite;
    }
    if let Some(auto_analyze) = patch.auto_analyze_library {
        settings.auto_analyze_library = auto_analyze;
    }
    if let Some(output_device) = patch.output_device {
        settings.output_device = output_device
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty());
    }
    if let Some(mode) = patch.replaygain_mode {
        settings.replay_gain_mode = mode;
    }
    if let Some(eq) = patch.equalizer {
        set_eq_profile(settings, None, eq);
    }
    if let Some(profile) = patch.device_eq {
        let device = profile.device.as_deref();
        set_eq_profile(settings, device, profile.equalizer);
    }
    if let Some(loudness) = patch.loudness_compensation {
        let target = eq_target_device
            .as_deref()
            .and_then(|dev| settings.eq_profiles_by_device.get_mut(dev));
        match target {
            Some(profile) => profile.loudness = loudness,
            None => settings.equalizer.loudness = loudness,
        }
    }
    if let Some(sync_enabled) = patch.sync_enabled {
        settings.sync_enabled = sync_enabled;
    }
    if let Some(sync_port) = patch.sync_port {
        settings.sync_port = sync_port;
    }
    if let Some(sync_profile) = patch.sync_profile {
        settings.sync_profile = sync_profile;
    }
    if let Some(enabled) = patch.internet_enabled {
        settings.internet_enabled = enabled;
    }
    if let Some(eq_enabled) = patch.eq_enabled {
        let target = eq_target_device
            .as_deref()
            .and_then(|dev| settings.eq_profiles_by_device.get_mut(dev));
        match target {
            Some(profile) => profile.enabled = eq_enabled,
            None => settings.equalizer.enabled = eq_enabled,
        }
    }
    if let Some(controls_layout) = patch.controls_layout {
        settings.controls_layout = sanitize_controls_layout(controls_layout);
    }
    if let Some(theme) = patch.theme {
        let trimmed = theme.trim();
        if !trimmed.is_empty() {
            settings.theme = trimmed.to_string();
        }
    }
    if let Some(accent_color) = patch.accent_color {
        let trimmed = accent_color.trim();
        if !trimmed.is_empty() {
            settings.accent_color = trimmed.to_string();
        }
    }
    if let Some(fallback_accent_color) = patch.fallback_accent_color {
        let trimmed = fallback_accent_color.trim();
        if !trimmed.is_empty() {
            settings.fallback_accent_color = trimmed.to_string();
        }
    }
    if let Some(follow_album_cover_color) = patch.follow_album_cover_color {
        settings.follow_album_cover_color = follow_album_cover_color;
    }
    if let Some(lite_mode) = patch.lite_mode {
        settings.lite_mode = lite_mode;
    }
    if let Some(bloom_style) = patch.bloom_style {
        let trimmed = bloom_style.trim();
        if !trimmed.is_empty() {
            settings.bloom_style = trimmed.to_string();
        }
    }
    if let Some(bloom_intensity) = patch.bloom_intensity {
        settings.bloom_intensity = bloom_intensity;
    }
    if let Some(enabled) = patch.download_lyrics_online {
        settings.download_lyrics_online = enabled;
    }
    if let Some(enabled) = patch.save_lyrics_to_lrc {
        settings.save_lyrics_to_lrc = enabled;
    }
    if let Some(enabled) = patch.local_lyrics_repair {
        settings.local_lyrics_repair = enabled;
    }
    if let Some(enabled) = patch.karaoke_heuristic {
        settings.karaoke_heuristic = enabled;
    }
    if let Some(plan) = patch.local_sync_plan {
        settings.local_sync_plan = plan;
    }
    if let Some(model) = patch.whisper_model_id {
        settings.whisper_model_id = model;
    }
    if let Some(enabled) = patch.auto_check_updates {
        settings.auto_check_updates = enabled;
    }
    if let Some(enabled) = patch.floating_player_enabled {
        settings.floating_player_enabled = enabled;
    }
    if let Some(enabled) = patch.plugin_catalogue_online {
        settings.plugin_catalogue_online = enabled;
    }
    if let Some(reduced_motion) = patch.reduced_motion {
        settings.reduced_motion = reduced_motion;
    }
    if let Some(discord_rpc) = patch.discord_rpc {
        settings.enable_discord_rich_presence = discord_rpc;
    }
    if let Some(plugin_registries) = patch.plugin_registries {
        settings.plugin_registries = sanitize_plugin_registries(plugin_registries);
    }
}

fn read_settings_file(path: &Path) -> AppSettings {
    if !path.exists() {
        return AppSettings::default();
    }
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(err) => {
            log::warn!(
                "[Settings] Failed to read {}: {err}; falling back to defaults",
                path.display()
            );
            return AppSettings::default();
        }
    };
    match serde_json::from_str::<AppSettings>(&raw) {
        Ok(settings) => settings,
        Err(err) => {
            log::warn!(
                "[Settings] Failed to parse {}: {err}; falling back to defaults",
                path.display()
            );
            AppSettings::default()
        }
    }
}

fn write_settings_atomic(path: &Path, settings: &AppSettings) -> CoreResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("v5-settings.json");
    let seq = TMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = path.with_file_name(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));

    let json = serde_json::to_string_pretty(settings)
        .map_err(|err| CoreError::Internal(format!("Failed to serialize settings: {err}")))?;

    write_private_file(&tmp_path, json.as_bytes())?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

fn write_private_file(path: &Path, bytes: &[u8]) -> CoreResult<()> {
    use std::io::Write as _;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    if let Err(err) = file.write_all(bytes) {
        let _ = fs::remove_file(path);
        return Err(err.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::NullEventSink;
    use crate::models::ReplayGainMode;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let path =
                std::env::temp_dir().join(format!("ciacco-{label}-{}-{stamp}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn paths(&self) -> AppPaths {
            AppPaths::from_root(self.path.join("app_data"), self.path.join("playlists"))
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    struct RecordingSink {
        count: AtomicU64,
    }

    impl RecordingSink {
        fn new() -> Self {
            Self {
                count: AtomicU64::new(0),
            }
        }
    }

    impl EventSink for RecordingSink {
        fn emit(&self, event: CoreEvent) {
            if matches!(event, CoreEvent::SettingsChanged) {
                self.count.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    #[test]
    fn plugin_artist_photos_persist_and_reject_unsafe_urls() {
        let temp = TempDir::new("plugin-artist-photos");
        let paths = temp.paths();
        let sink = Arc::new(RecordingSink::new());
        let store = SettingsStore::load_or_default(&paths, sink.clone());
        let mut settings = store.get();
        settings.plugin_artist_photos.insert(
            "ajay prasanna".into(),
            "http://127.0.0.1:47910/v1/artwork/abc?v=2".into(),
        );
        settings
            .plugin_artist_photos
            .insert("bad-scheme".into(), "file:///etc/passwd".into());
        settings.plugin_artist_photos.insert(
            "bad-token".into(),
            "https://cdn.example/a.jpg?token=secret123".into(),
        );
        settings.plugin_artist_photos.insert(
            "bad-user".into(),
            "https://user:pass@cdn.example/a.jpg".into(),
        );
        store.replace(settings).expect("save settings");

        let reopened = SettingsStore::load_or_default(&paths, sink);
        let photos = &reopened.get().plugin_artist_photos;
        assert_eq!(photos.len(), 1);
        assert_eq!(
            photos.get("ajay prasanna").map(String::as_str),
            Some("http://127.0.0.1:47910/v1/artwork/abc?v=2")
        );
    }

    #[test]
    fn saved_artists_persist_and_do_not_merge_local_or_provider_namesakes() {
        let temp = TempDir::new("saved-artists");
        let paths = temp.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        let bookmark = |name: &str, provider: &str, id: &str| SavedArtist {
            name: name.into(),
            provider_id: provider.into(),
            remote_id: id.into(),
        };
        let local = bookmark(" Testa da Cherry ", "", "");
        let online = bookmark("Testa da Cherry", "yt-music", "Ab");
        let namesake = bookmark("Testa da Cherry", "yt-music", "ab");
        for row in [local, online.clone(), namesake.clone()] {
            store.toggle_saved_artist(row).unwrap();
        }
        assert!(store
            .toggle_saved_artist(bookmark("Nombre", "", "id"))
            .is_err());
        // Updating appearance from an older/full settings payload cannot unset bookmarks.
        store.replace(AppSettings::default()).unwrap();
        let reopened = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        assert_eq!(reopened.get().saved_artists.len(), 3);
        assert_eq!(reopened.get().saved_artists[0].name, "Testa da Cherry");
        reopened
            .toggle_saved_artist(bookmark("testa da cherry", "", ""))
            .unwrap();
        assert_eq!(
            reopened.get().saved_artists,
            [online.clone(), namesake.clone()]
        );
        reopened
            .toggle_saved_artist(bookmark("Otro nombre", "yt-music", "Ab"))
            .unwrap();
        assert_eq!(reopened.get().saved_artists, [namesake]);
    }

    #[test]
    fn partial_profile_honors_offline_privacy_and_keeps_defaults() {
        let temp = TempDir::new("partial-offline");
        let paths = temp.paths();
        fs::create_dir_all(&paths.app_data).unwrap();
        fs::write(
            paths.settings_path(),
            r#"{"internetEnabled":false,"enableDiscordRichPresence":false,"onboardingVersion":1,"liteMode":true,"volume":0.0}"#,
        )
        .unwrap();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        let loaded = store.get();
        assert!(!loaded.internet_enabled);
        assert!(store.internet().lease().is_err());
        assert!(!loaded.enable_discord_rich_presence);
        assert_eq!(loaded.onboarding_version, 1);
        assert!(loaded.lite_mode);
        assert_eq!(loaded.volume, 0.0);
        assert_eq!(loaded.theme, AppSettings::default().theme);
        assert_eq!(loaded.equalizer, AppSettings::default().equalizer);
    }

    #[test]
    fn internet_permission_defaults_on_for_existing_profiles_and_survives_restart() {
        let temp = TempDir::new("settings-internet");
        let paths = temp.paths();
        paths.ensure_dirs().unwrap();
        let mut legacy = serde_json::to_value(AppSettings::default()).unwrap();
        legacy.as_object_mut().unwrap().remove("internetEnabled");
        fs::write(paths.settings_path(), serde_json::to_vec(&legacy).unwrap()).unwrap();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        assert!(store.internet().enabled());
        let old = store.internet().lease().unwrap();
        store
            .patch(SettingsPatch {
                internet_enabled: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert!(old.check().is_err());
        let restarted = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        assert!(!restarted.get().internet_enabled);
        assert!(restarted.internet().lease().is_err());
        assert!(restarted.get().download_lyrics_online);
    }

    #[test]
    fn load_or_default_recovers_from_missing_or_corrupt_file() {
        let dir = TempDir::new("settings-recover");
        let paths = dir.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        assert_eq!(store.get().volume, AppSettings::default().volume);

        fs::create_dir_all(&paths.app_data).unwrap();
        fs::write(paths.settings_path(), "{not valid json").unwrap();
        let recovered = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        assert_eq!(recovered.get().theme, "dark");
    }

    #[test]
    fn patch_updates_fields_persists_atomically_and_emits_event() {
        let dir = TempDir::new("settings-patch");
        let paths = dir.paths();
        let sink = Arc::new(RecordingSink::new());
        let store = SettingsStore::load_or_default(&paths, sink.clone());

        let updated = store
            .patch(SettingsPatch {
                volume: Some(0.42),
                ambient_volume: Some(0.18),
                crossfade_ms: Some(4_000),
                gapless_playback: Some(false),
                output_device: Some(Some("Studio DAC".to_string())),
                replaygain_mode: Some(ReplayGainMode::Album),
                loudness_compensation: Some(false),
                sync_enabled: Some(true),
                eq_enabled: Some(true),
                theme: Some("light".to_string()),
                accent_color: Some("#ff5500".to_string()),
                reduced_motion: Some(true),
                discord_rpc: Some(false),
                ..Default::default()
            })
            .unwrap();

        assert!((updated.volume - 0.42).abs() < 1e-6);
        assert!((updated.ambient_volume - 0.18).abs() < 1e-6);
        assert_eq!(updated.crossfade_seconds, 4);
        assert!(!updated.gapless_playback);
        assert_eq!(updated.output_device.as_deref(), Some("Studio DAC"));
        assert_eq!(updated.replay_gain_mode, ReplayGainMode::Album);
        assert!(!updated.equalizer.loudness);
        assert!(updated.sync_enabled);
        assert!(updated.equalizer.enabled);
        assert_eq!(updated.theme, "light");
        assert_eq!(updated.accent_color, "#ff5500");
        assert!(updated.reduced_motion);
        assert!(!updated.enable_discord_rich_presence);
        assert_eq!(sink.count.load(Ordering::Relaxed), 1);

        let reloaded = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink)).get();
        assert!((reloaded.ambient_volume - 0.18).abs() < 1e-6);
        assert!((reloaded.volume - 0.42).abs() < 1e-6);
        assert!(reloaded.reduced_motion);
        assert_eq!(reloaded.output_device.as_deref(), Some("Studio DAC"));
        assert_eq!(reloaded.crossfade_seconds, 4);

        // No stray .tmp files left beside v5-settings.json
        let entries: Vec<_> = fs::read_dir(&paths.app_data)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["v5-settings.json".to_string()]);
    }

    #[test]
    fn device_eq_profiles_fall_back_to_default() {
        let dir = TempDir::new("settings-eq");
        let paths = dir.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));

        let default_eq = EqSettings {
            enabled: true,
            preset: "Warm".to_string(),
            bands: [3.0, 2.0, 1.0, 0.0, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0],
            ..EqSettings::default()
        };
        store.set_device_eq("", default_eq.clone()).unwrap();

        let headphones = EqSettings {
            enabled: true,
            preset: "HD600".to_string(),
            bands: [4.0, 2.0, 0.0, 0.0, 0.0, 1.0, 0.0, -2.0, 1.0, 2.0],
            ..EqSettings::default()
        };
        store
            .set_device_eq("Headphones", headphones.clone())
            .unwrap();

        assert_eq!(store.get_device_eq(Some("Headphones")), headphones);
        assert_eq!(store.get_device_eq(Some("Unknown DAC")), default_eq);
        assert_eq!(store.get_device_eq(None), default_eq);
    }

    #[test]
    fn library_auto_watch_can_only_change_via_its_explicit_preference() {
        let dir = TempDir::new("watch-preference");
        let paths = dir.paths();
        fs::create_dir_all(paths.settings_path().parent().unwrap()).unwrap();
        // Simulates a pre-existing profile without the new key.
        fs::write(paths.settings_path(), r#"{"autoAnalyzeLibrary":true}"#).unwrap();
        let sink = Arc::new(RecordingSink::new());
        let store = SettingsStore::load_or_default(&paths, sink.clone());
        assert!(!store.get().library_auto_watch);

        // Agent API patch and imported full settings cannot grant consent.
        let patch = serde_json::from_str(r#"{"libraryAutoWatch":true}"#).unwrap();
        assert!(!store.patch(patch).unwrap().library_auto_watch);
        let mut imported = store.get();
        imported.library_auto_watch = true;
        assert!(!store.replace(imported).unwrap().library_auto_watch);

        store.set_library_auto_watch(true).unwrap();
        let reloaded = SettingsStore::load_or_default(&paths, sink.clone());
        assert!(reloaded.get().library_auto_watch);
        assert!(
            store
                .replace(AppSettings::default())
                .unwrap()
                .library_auto_watch
        );
        store.set_library_auto_watch(false).unwrap();
        let reloaded = SettingsStore::load_or_default(&paths, sink);
        assert!(!reloaded.get().library_auto_watch);
    }

    #[test]
    fn replace_sanitizes_and_persists() {
        let dir = TempDir::new("settings-replace");
        let paths = dir.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        let next = AppSettings {
            volume: f32::NAN,
            ambient_volume: 4.5,
            crossfade_seconds: 99,
            reduced_motion: true,
            ..AppSettings::default()
        };
        let saved = store.replace(next).unwrap();
        assert_eq!(saved.volume, 0.75);
        assert_eq!(saved.ambient_volume, 1.0);
        assert_eq!(saved.crossfade_seconds, 10);
        assert!(saved.reduced_motion);
    }

    #[test]
    fn explicit_null_output_device_switches_back_to_default() {
        let dir = TempDir::new("settings-null-device");
        let paths = dir.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));

        let selected = store
            .patch(SettingsPatch {
                output_device: Some(Some(" Studio DAC ".to_string())),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(selected.output_device.as_deref(), Some("Studio DAC"));

        let reset: SettingsPatch = serde_json::from_str(r#"{"outputDevice":null}"#).unwrap();
        let plain = store.patch(reset).unwrap();
        assert_eq!(plain.output_device, None);

        // The omitted field leaves the current selection untouched.
        let untouched = store
            .patch(SettingsPatch {
                theme: Some("light".to_string()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(untouched.output_device, None);
        let reloaded = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink)).get();
        assert_eq!(reloaded.output_device, None);
    }

    #[test]
    fn eq_patches_target_default_and_active_device_profiles() {
        let dir = TempDir::new("settings-eq-patch");
        let paths = dir.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));

        let other = EqSettings {
            enabled: true,
            preset: "Other".to_string(),
            ..EqSettings::default()
        };
        store.set_device_eq("Other DAC", other.clone()).unwrap();

        let headphones = EqSettings {
            enabled: false,
            preset: "HD600".to_string(),
            loudness: true,
            ..EqSettings::default()
        };
        let saved = store
            .patch(SettingsPatch {
                device_eq: Some(crate::contracts::DeviceEqProfilePatch {
                    device: Some("Headphones".to_string()),
                    equalizer: headphones.clone(),
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            saved.eq_profiles_by_device.get("Headphones"),
            Some(&headphones)
        );

        // Toggles follow the device that is actually open, not the requested one.
        store.set_active_output_device(Some("Headphones".to_string()));
        store
            .patch(SettingsPatch {
                eq_enabled: Some(true),
                loudness_compensation: Some(false),
                ..Default::default()
            })
            .unwrap();

        let active = store.get_device_eq(Some("Headphones"));
        assert!(active.enabled);
        assert!(!active.loudness);
        assert_eq!(active.preset, "HD600");
        let untouched = store.get_device_eq(Some("Other DAC"));
        assert_eq!(untouched, other);

        // A padded device name selects the same (trimmed) profile.
        store
            .patch(SettingsPatch {
                output_device: Some(Some(" Headphones ".to_string())),
                eq_enabled: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert!(!store.get_device_eq(Some("Headphones")).enabled);
        assert_eq!(store.get().equalizer, EqSettings::default());
        assert_eq!(
            store.get().equalizer,
            EqSettings::default(),
            "a device profile toggle must not touch the default curve"
        );
    }

    #[test]
    fn equalizer_patch_replaces_default_profile_and_normalizes_values() {
        let dir = TempDir::new("settings-eq-default");
        let paths = dir.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));

        let mut eq = EqSettings {
            enabled: true,
            preset: "Loud".to_string(),
            ..EqSettings::default()
        };
        eq.bands[0] = 99.0;
        let saved = store
            .patch(SettingsPatch {
                equalizer: Some(eq),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(saved.equalizer.preset, "Loud");
        assert_eq!(saved.equalizer.bands[0], 12.0);
        assert_eq!(store.get_device_eq(Some("Unknown")), saved.equalizer);
    }

    #[test]
    fn ensure_sync_token_generates_once_and_keeps_other_settings() {
        let dir = TempDir::new("settings-sync-token");
        let paths = dir.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));

        store
            .patch(SettingsPatch {
                volume: Some(0.31),
                theme: Some("light".to_string()),
                ..Default::default()
            })
            .unwrap();

        let first = store.ensure_sync_token().unwrap();
        assert!(!first.sync_token.trim().is_empty());
        assert_eq!(first.theme, "light");
        assert!((first.volume - 0.31).abs() < 1e-6);

        let second = store.ensure_sync_token().unwrap();
        assert_eq!(second.sync_token, first.sync_token);

        let patched = store
            .patch(SettingsPatch {
                volume: Some(0.4),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(patched.sync_token, first.sync_token);
        let reloaded = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink)).get();
        assert_eq!(reloaded.sync_token, first.sync_token);
    }

    #[test]
    fn controls_layout_patch_dedupes_trims_and_persists() {
        let dir = TempDir::new("settings-controls");
        let paths = dir.paths();
        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));

        let patch: SettingsPatch =
            serde_json::from_str(r#"{"controlsLayout":[" shuffle ","play","shuffle","","next"]}"#)
                .unwrap();
        let saved = store.patch(patch).unwrap();
        assert_eq!(saved.controls_layout, vec!["shuffle", "play", "next"]);

        let reloaded = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink)).get();
        assert_eq!(reloaded.controls_layout, vec!["shuffle", "play", "next"]);
    }

    #[test]
    fn stored_profiles_are_normalized_on_load() {
        let dir = TempDir::new("settings-eq-load");
        let paths = dir.paths();
        fs::create_dir_all(&paths.app_data).unwrap();
        let raw = r##"{
            "theme": "dark",
            "accentColor": "#ededed",
            "followAlbumCoverColor": true,
            "volume": 0.5,
            "enableDiscordRichPresence": true,
            "downloadLyricsOnline": true,
            "saveLyricsToLrc": true,
            "downloadArtistInformation": true,
            "gaplessPlayback": true,
            "equalizer": {"enabled": true, "preset": "Flat", "bands": [99,0,0,0,0,0,0,0,0,0]},
            "eqProfilesByDevice": {
                "DAC": {"enabled": true, "preset": "DAC", "bands": [0,0,0,0,0,0,0,0,0,-99]}
            }
        }"##;
        fs::write(paths.settings_path(), raw).unwrap();

        let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
        let settings = store.get();
        assert_eq!(settings.equalizer.bands[0], 12.0);
        assert_eq!(store.get_device_eq(Some("DAC")).bands[9], -12.0);
    }
}

#[cfg(test)]
mod validation_tests;
