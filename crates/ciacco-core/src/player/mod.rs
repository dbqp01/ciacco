//! Core playback state machine: owns queue, shuffle/loop order, sleep timer,
//! automatic EOF queue advancement, session persistence, and `PlaybackChanged` events.

mod dislike;
mod identity;
pub mod preferences;
pub mod queue;
mod recommender;
mod recovery;
use recovery::{RecoveryState, RemoteTransition, TransitionStart};

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::audio::{
    sanitize_volume, AudioEngine, HttpStreamOptions, PreparedPlayback, RadioPlayback, RadioSignal,
    RadioSkip, TransportEnd,
};
use crate::contracts::{
    AppPaths, CoreError, CoreEvent, CoreResult, EventSink, LoopMode, PlayerCommand, PlayerSnapshot,
    QueueItem, SettingsPatch, SleepTimerMode,
};
use crate::db::{Database, PluginTrackReaction};
use crate::models::{CustomPlaylist, EqSettings, SyncNowPlaying, Track};
use crate::player::queue::{
    entropy_seed, move_queue_index, plan_next, plan_prev, preload_index, queue_path_key,
    queue_window, remove_queue_index, resolve_queue_advance, same_queue_item,
    shuffle_preserving_current, NextPlan, PrevPlan, MAX_STORED_QUEUE,
};
use crate::plugins::{is_session_only_uri, parse_plugin_uri, PluginCapability, PluginManager};
use crate::settings::SettingsStore;
use crate::sync::server::SyncControlCommand;

static SESSION_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static QUEUE_ENTRY_NONCE: OnceLock<u64> = OnceLock::new();
static QUEUE_ENTRY_COUNTER: AtomicU64 = AtomicU64::new(0);
const PLUGIN_PREFETCH_MIN_TRACK_MS: u64 = 15_000;
const AUTO_RADIO_BATCH: usize = 16;
// A usual provider page has up to 50 rows. Buffer the undisplayed part so
// lowering the visible batch does not skip recommendations or refetch pages.
const AUTO_RADIO_PENDING_MAX: usize = 50;
const AUTO_RADIO_MIN_REMAINING: usize = 8;
const AUTO_RADIO_MAX_PAGES: u32 = 3;
const AUTO_RADIO_RETRY: Duration = Duration::from_secs(45);
const AUTO_RADIO_RECENT_ROWS: usize = 128;
pub const LOCAL_STATION_LIMIT: usize = 16;
const LOCAL_STATION_TARGET: usize = 4;

fn queue_entry_id() -> String {
    let nonce = QUEUE_ENTRY_NONCE.get_or_init(entropy_seed);
    let sequence = QUEUE_ENTRY_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{nonce:016x}{sequence:016x}")
}

fn artist_credit_excluded<'a>(
    credits: impl IntoIterator<Item = &'a str>,
    excluded: &HashSet<String>,
) -> bool {
    !excluded.is_empty()
        && credits
            .into_iter()
            .any(|credit| excluded.contains(&credit.trim().to_lowercase()))
}

fn queue_item(track: &Track) -> QueueItem {
    QueueItem {
        entry_id: queue_entry_id(),
        ..QueueItem::from(track)
    }
}

fn preferred_plugin_stream_quality(plugins: &PluginManager, uri: &str) -> Option<&'static str> {
    let (plugin_id, _) = parse_plugin_uri(uri)?;
    plugins
        .get_plugin(plugin_id)
        .ok()
        .filter(|info| info.manifest.lossless)
        .map(|_| "lossless")
}

fn playback_normalization_gain(loudness_db: Option<f32>) -> f32 {
    let Some(db) = loudness_db.filter(|value| value.is_finite()) else {
        return 1.0;
    };
    let db = db.clamp(0.0, 24.0);
    if db < 0.01 {
        1.0
    } else {
        10f64.powf(-(db as f64) / 20.0) as f32
    }
}

// Start recommendations early only during a continuous session in one source.
// A local track or another provider still queued ahead of us is a deliberate
// transition, not an empty remote queue to refill.
fn remaining_queue_is_from_source(remaining: &[QueueItem], plugin_id: &str) -> bool {
    remaining
        .iter()
        .all(|item| parse_plugin_uri(&item.path).is_some_and(|(id, _)| id == plugin_id))
}

fn plugin_track_model(plugin_id: &str, meta: crate::plugins::PluginTrack) -> Option<Track> {
    let remote_id = meta.remote_id.trim();
    if remote_id.is_empty() || remote_id.len() > 512 || remote_id.chars().any(char::is_control) {
        return None;
    }
    let title = meta.title.trim();
    let title = if title.is_empty() {
        remote_id.to_string()
    } else {
        title.chars().take(512).collect()
    };
    let track = Track {
        id: 0,
        path: crate::plugins::format_plugin_uri(plugin_id, remote_id),
        file_name: remote_id.to_string(),
        title,
        artists: meta
            .artists
            .into_iter()
            .take(16)
            .map(|artist| artist.trim().chars().take(256).collect::<String>())
            .filter(|artist| !artist.is_empty())
            .collect(),
        album_title: meta.album.trim().chars().take(512).collect(),
        duration_ms: meta.duration_ms,
        artwork_url: meta.artwork_url,
        mime_type: meta.mime_type.unwrap_or_default(),
        bit_rate: meta.bitrate.unwrap_or(0),
        lossless: meta.lossless.unwrap_or(false),
        ..Track::default()
    };
    Some(track)
}

fn plugin_queue_item(plugin_id: &str, meta: crate::plugins::PluginTrack) -> Option<QueueItem> {
    plugin_track_model(plugin_id, meta).map(|track| queue_item(&track))
}

#[derive(Debug, Clone)]
struct RecordingFingerprint {
    title: String,
    artist_tokens: Vec<String>,
    duration_ms: u64,
}

fn fold_recording_char(character: char) -> char {
    match character {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'ý' | 'ÿ' => 'y',
        _ => character,
    }
}

fn fold_recording_text(raw: &str) -> String {
    raw.chars()
        .flat_map(char::to_lowercase)
        .map(fold_recording_char)
        .collect()
}

fn normalize_recording_title(raw: &str) -> String {
    let folded = fold_recording_text(raw);
    let mut base = folded.as_str();
    if let Some(index) = folded.find(['(', '[']) {
        if index > 0 && folded[..index].trim().chars().count() >= 2 {
            base = &folded[..index];
        }
    }
    const NOISE_SUFFIXES: &[&str] = &[
        "official",
        "video",
        "audio",
        "lyric",
        "letra",
        "visualizer",
        "remaster",
        "live",
        "en vivo",
        "mv",
        "hd",
        "4k",
    ];
    let mut head = base;
    if let Some((left, right)) = base.rsplit_once(" - ") {
        let suffix = right.trim();
        if NOISE_SUFFIXES.iter().any(|noise| suffix.contains(noise)) {
            head = left;
        }
    }
    let mut words = Vec::new();
    for word in head
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        if !words.is_empty() && matches!(word, "feat" | "ft" | "featuring" | "with") {
            break;
        }
        words.push(word);
    }
    words.join(" ")
}

fn recording_artist_tokens(raw: &str) -> Vec<String> {
    let folded = fold_recording_text(raw);
    let mut tokens: Vec<String> = folded
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.chars().count() >= 2)
        .filter(|word| {
            !matches!(
                *word,
                "the"
                    | "and"
                    | "de"
                    | "del"
                    | "la"
                    | "el"
                    | "los"
                    | "las"
                    | "of"
                    | "feat"
                    | "featuring"
                    | "with"
                    | "vs"
                    | "by"
            )
        })
        .map(str::to_string)
        .collect();
    tokens.sort();
    tokens.dedup();
    tokens
}

fn recording_fingerprint(title: &str, artist: &str, duration_ms: u64) -> RecordingFingerprint {
    RecordingFingerprint {
        title: normalize_recording_title(title),
        artist_tokens: recording_artist_tokens(artist),
        duration_ms,
    }
}

fn same_recording(left: &RecordingFingerprint, right: &RecordingFingerprint) -> bool {
    if left.title.is_empty() || left.title != right.title {
        return false;
    }
    if !left.artist_tokens.is_empty() && !right.artist_tokens.is_empty() {
        let overlap = left
            .artist_tokens
            .iter()
            .filter(|token| right.artist_tokens.contains(token))
            .count();
        if overlap == 0 {
            return false;
        }
        let smallest = left.artist_tokens.len().min(right.artist_tokens.len());
        let union = left.artist_tokens.len() + right.artist_tokens.len() - overlap;
        return overlap == smallest || (overlap >= 2 && overlap * 2 >= union);
    }
    if left.duration_ms > 0 && right.duration_ms > 0 {
        left.duration_ms.abs_diff(right.duration_ms) <= 8_000
    } else {
        true
    }
}

/// Match legacy rows by track/path and occurrence order. Old shuffled
/// sessions did not record which of two identical rows came from where.
fn restore_queue_entry_ids(queue: &mut [QueueItem], original: &mut [QueueItem]) {
    let mut taken = HashSet::new();
    for item in queue.iter_mut() {
        if item.entry_id.is_empty() || !taken.insert(item.entry_id.clone()) {
            item.entry_id = queue_entry_id();
            taken.insert(item.entry_id.clone());
        }
    }
    if original.is_empty() {
        return;
    }

    let mut original_ids = HashSet::new();
    for item in original.iter_mut() {
        if !item.entry_id.is_empty() && !original_ids.insert(item.entry_id.clone()) {
            item.entry_id.clear();
        }
    }

    let mut available: HashMap<_, VecDeque<String>> = HashMap::new();
    for item in queue.iter() {
        if !original_ids.contains(&item.entry_id) {
            available
                .entry((item.track_id, queue_path_key(&item.path)))
                .or_default()
                .push_back(item.entry_id.clone());
        }
    }
    for item in original.iter_mut().filter(|item| item.entry_id.is_empty()) {
        let key = (item.track_id, queue_path_key(&item.path));
        item.entry_id = available
            .get_mut(&key)
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(queue_entry_id);
    }
}

/// Use the active rows as the source of truth, including duplicate occurrences.
/// Old sessions may contain an unrelated prefix of the original queue. Preserve
/// the known order and append any missing rows in their existing playback order.
fn original_order_for(queue: &[QueueItem], original: &[QueueItem]) -> Vec<QueueItem> {
    let mut remaining: HashMap<_, _> = queue
        .iter()
        .map(|item| (item.entry_id.as_str(), item))
        .collect();
    let mut ordered = Vec::with_capacity(queue.len());
    for item in original {
        if let Some(row) = remaining.remove(item.entry_id.as_str()) {
            ordered.push(row.clone());
            if remaining.is_empty() {
                break;
            }
        }
    }
    ordered.extend(
        queue
            .iter()
            .filter(|row| remaining.contains_key(row.entry_id.as_str()))
            .cloned(),
    );
    ordered
}

#[derive(Debug, Default)]
struct PlayerState {
    listening: recommender::ListeningSession,
    queue: Vec<QueueItem>,
    original_queue: Vec<QueueItem>,
    queue_index: Option<usize>,
    radio: QueueRadio,
    shuffle: bool,
    loop_mode: LoopMode,
    sleep_timer_mode: SleepTimerMode,
    sleep_timer_deadline: Option<Instant>,
    playing: bool,
    paused: bool,
    position_ms: u64,
    duration_ms: u64,
    /// Native metadata for the exact downloaded recording currently decoded.
    /// Bound to the occurrence; the persisted/manual queue keeps its provider identity.
    physical_copy: Option<QueueItem>,
    /// Quality of the last resolved provider stream; cleared for local tracks.
    stream_bitrate: Option<u32>,
    stream_mime: Option<String>,
    stream_source: Option<String>,
    volume: f32,
    /// Output-device preference last sent to the engine; `None` = never applied.
    /// Unrelated settings patches must not touch (and reopen) the output stream.
    applied_output_device: Option<Option<String>>,
    sleep_generation: u64,
    restored_pending_seek_ms: Option<(String, u64)>,
    recovery: RecoveryState,
    // A queue/loop edit re-plans an in-flight terminal handoff; an explicit
    // playback command supersedes it instead.
    terminal_owner: Option<u64>,
    sleep_cancel_tx: Option<mpsc::Sender<()>>,
}

impl PlayerState {
    fn bind_physical_copy(&mut self, track: &Track) {
        self.physical_copy = self
            .current_item()
            .filter(|row| {
                parse_plugin_uri(&row.path).is_some() && track.id > 0 && !track.path.contains("://")
            })
            .map(|row| QueueItem {
                entry_id: row.entry_id.clone(),
                ..QueueItem::from(track)
            });
    }

    fn current_item(&self) -> Option<&QueueItem> {
        self.queue_index.and_then(|idx| self.queue.get(idx))
    }

    fn install_queue_rows(&mut self, mut rows: Vec<QueueItem>, index: usize) {
        self.original_queue = if self.shuffle {
            rows.clone()
        } else {
            Vec::new()
        };
        self.queue_index = if self.shuffle && rows.len() > 1 {
            shuffle_preserving_current(&mut rows, Some(index), entropy_seed())
        } else {
            Some(index)
        };
        self.queue = rows;
    }

    fn matching_local_context_index(&self, tracks: &[Track], start_index: usize) -> Option<usize> {
        let programmed = if self.shuffle {
            &self.original_queue
        } else {
            &self.queue
        };
        if programmed.len() < tracks.len()
            || !programmed.iter().zip(tracks).all(|(row, track)| {
                !self.radio.entries.contains(&row.entry_id)
                    && row.track_id == track.id
                    && queue_path_key(&row.path) == queue_path_key(&track.path)
            })
            || programmed[tracks.len()..]
                .iter()
                .any(|row| !self.radio.entries.contains(&row.entry_id))
        {
            return None;
        }
        let entry = &programmed[start_index].entry_id;
        self.queue.iter().position(|row| &row.entry_id == entry)
    }

    fn allows_plugin_queue_extension(&self, infinite_queue: bool) -> bool {
        infinite_queue
            && self.playing
            && !self.paused
            && self.sleep_timer_mode == SleepTimerMode::Off
            && (self.loop_mode == LoopMode::Off
                || (self.loop_mode == LoopMode::All && self.radio.solo))
            && self.current_item().is_some_and(|item| {
                self.radio.suppressed_entry.as_deref() != Some(item.entry_id.as_str())
            })
    }

    fn preload_item(&self, gapless: bool, crossfade: u32) -> Option<&QueueItem> {
        preload_index(
            self.queue_index,
            self.queue.len(),
            self.loop_mode,
            gapless,
            crossfade,
            self.sleep_timer_mode,
        )
        .and_then(|index| self.queue.get(index))
    }

    fn radio_capacity(&self, index: usize) -> usize {
        let free = MAX_STORED_QUEUE.saturating_sub(self.queue.len());
        if free >= AUTO_RADIO_BATCH {
            return free;
        }
        let reclaimable = self.queue[..index.saturating_sub(AUTO_RADIO_RECENT_ROWS)]
            .iter()
            .filter(|row| self.radio.entries.contains(&row.entry_id))
            .count();
        MAX_STORED_QUEUE.saturating_sub(self.queue.len() - reclaimable)
    }

    fn append_radio(&mut self, items: Vec<QueueItem>) {
        let mut need = self
            .queue
            .len()
            .saturating_add(items.len())
            .saturating_sub(MAX_STORED_QUEUE);
        if need > 0 {
            let index = self.queue_index.expect("radio requires a current row");
            let end = index.saturating_sub(AUTO_RADIO_RECENT_ROWS);
            let mut removed = HashSet::new();
            let mut raw = 0;
            self.queue.retain(|row| {
                let prune = raw < end && need > 0 && self.radio.entries.remove(&row.entry_id);
                raw += 1;
                if prune {
                    need -= 1;
                    removed.insert(row.entry_id.clone());
                }
                !prune
            });
            self.queue_index = Some(index - removed.len());
            self.original_queue
                .retain(|row| !removed.contains(&row.entry_id));
        }
        self.radio
            .entries
            .extend(items.iter().map(|row| row.entry_id.clone()));
        self.queue.extend(items.iter().cloned());
        if self.shuffle {
            self.original_queue.extend(items);
        }
    }

    fn reset_selection(&mut self, keep_paused: bool) {
        self.physical_copy = None;
        self.recovery = RecoveryState::default();
        self.playing = false;
        self.paused = keep_paused && self.current_item().is_some();
        self.position_ms = 0;
        self.duration_ms = self.current_item().map_or(0, |item| item.duration_ms);
        self.stream_bitrate = None;
        self.stream_mime = None;
        self.stream_source = None;
        self.restored_pending_seek_ms = if self.paused {
            self.current_item().map(|item| (item.path.clone(), 0))
        } else {
            None
        };
    }

    fn cancel_sleep_watcher(&mut self) {
        self.sleep_generation = self.sleep_generation.wrapping_add(1);
        if let Some(tx) = self.sleep_cancel_tx.take() {
            let _ = tx.send(());
        }
        self.sleep_timer_deadline = None;
    }

    fn remaining_sleep_sec(&self) -> Option<u64> {
        match (self.sleep_timer_mode, self.sleep_timer_deadline) {
            (SleepTimerMode::Minutes(_), Some(deadline)) => {
                let rem = deadline.saturating_duration_since(Instant::now());
                Some((rem.as_millis() as u64).div_ceil(1000))
            }
            _ => None,
        }
    }

    fn snapshot_with_position(&self, live_position_ms: Option<u64>) -> PlayerSnapshot {
        let selected = self.current_item();
        let current = self
            .physical_copy
            .as_ref()
            .filter(|copy| selected.is_some_and(|row| row.entry_id == copy.entry_id))
            .or(selected);
        let position_ms = live_position_ms.unwrap_or(self.position_ms);
        let duration_ms = if self.duration_ms > 0 {
            self.duration_ms
        } else {
            current.map_or(0, |item| item.duration_ms)
        };
        PlayerSnapshot {
            track_id: current.map(|item| item.track_id),
            queue_entry_id: selected
                .map(|item| item.entry_id.clone())
                .filter(|id| !id.is_empty()),
            active_playback: selected
                .zip(current)
                .and_then(|(row, physical)| identity::project(row, physical).map(Box::new)),
            title: current.map(|item| item.title.clone()).unwrap_or_default(),
            artist: current.map(|item| item.artist.clone()).unwrap_or_default(),
            album: current.map(|item| item.album.clone()).unwrap_or_default(),
            artwork_id: current.and_then(|item| item.artwork_id.clone()),
            artwork_url: current.and_then(|item| item.artwork_url.clone()),
            lossless: current.is_some_and(|item| item.lossless),
            playing: self.playing,
            paused: self.paused,
            position_ms: if duration_ms > 0 {
                position_ms.min(duration_ms)
            } else {
                position_ms
            },
            duration_ms,
            volume: self.volume,
            shuffle: self.shuffle,
            loop_mode: self.loop_mode,
            sleep_timer_mode: self.sleep_timer_mode,
            sleep_timer_remaining_sec: self.remaining_sleep_sec(),
            queue_index: self.queue_index.unwrap_or(0),
            queue_len: self.queue.len(),
            stream_bitrate: self.stream_bitrate,
            stream_mime: self.stream_mime.clone(),
            stream_source: self.stream_source.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedSession {
    queue: Vec<QueueItem>,
    #[serde(default)]
    original_queue: Vec<QueueItem>,
    queue_index: usize,
    current_path: String,
    shuffle: bool,
    loop_mode: LoopMode,
    position_ms: u64,
    #[serde(default)]
    sleep_timer_mode: SleepTimerMode,
    #[serde(default)]
    sleep_timer_deadline_unix_ms: Option<u64>,
}

struct SessionWriteView<'a> {
    queue: &'a [QueueItem],
    original_queue: &'a [QueueItem],
    queue_index: Option<usize>,
    shuffle: bool,
    loop_mode: LoopMode,
    playing: bool,
    paused: bool,
    position_ms: u64,
    sleep_timer_mode: SleepTimerMode,
    sleep_timer_deadline_unix_ms: Option<u64>,
}

enum SessionPayload {
    Unchanged,
    Remove,
    Write(PersistedSession),
}

fn unix_time_ms() -> Option<u64> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis()).ok()
}

fn persisted_sleep_deadline(deadline: Option<Instant>) -> Option<u64> {
    let deadline = deadline?;
    let remaining_ms = deadline
        .saturating_duration_since(Instant::now())
        .as_millis();
    let remaining_ms = u64::try_from(remaining_ms).unwrap_or(u64::MAX);
    unix_time_ms()?.checked_add(remaining_ms)
}

fn restore_sleep_schedule(
    mode: SleepTimerMode,
    deadline_unix_ms: Option<u64>,
) -> (SleepTimerMode, Option<Instant>) {
    match mode {
        SleepTimerMode::Off | SleepTimerMode::Minutes(0) => (SleepTimerMode::Off, None),
        SleepTimerMode::EndOfTrack => (SleepTimerMode::EndOfTrack, None),
        SleepTimerMode::Minutes(minutes) => {
            let Some(deadline_unix_ms) = deadline_unix_ms else {
                return (SleepTimerMode::Off, None);
            };
            let Some(now_ms) = unix_time_ms() else {
                return (SleepTimerMode::Off, None);
            };
            let remaining_ms = deadline_unix_ms.saturating_sub(now_ms);
            if remaining_ms == 0 {
                return (SleepTimerMode::Off, None);
            }
            match Instant::now().checked_add(Duration::from_millis(remaining_ms)) {
                Some(deadline) => (SleepTimerMode::Minutes(minutes), Some(deadline)),
                None => (SleepTimerMode::Off, None),
            }
        }
    }
}

fn build_session_payload(
    view: SessionWriteView<'_>,
    live_pos: Option<u64>,
    only_current: bool,
    session_only: &HashSet<String>,
) -> SessionPayload {
    let Some(idx) = view.queue_index else {
        return SessionPayload::Unchanged;
    };
    let Some(current) = view.queue.get(idx) else {
        return SessionPayload::Unchanged;
    };
    let (rows, selected, same_selection) = if only_current {
        if is_session_only_uri(&current.path, session_only) {
            return SessionPayload::Remove;
        }
        (vec![current.clone()], 0, true)
    } else if session_only.is_empty() {
        let win = queue_window(view.queue, idx, MAX_STORED_QUEUE);
        (win.items, win.index, true)
    } else {
        // First project away ephemeral rows; cloning remains bounded
        // to the persisted window, even for large queues.
        let durable: Vec<_> = view
            .queue
            .iter()
            .enumerate()
            .filter(|(_, row)| !is_session_only_uri(&row.path, session_only))
            .collect();
        if durable.is_empty() {
            return SessionPayload::Unchanged;
        }
        let chosen = durable
            .partition_point(|(raw, _)| *raw < idx)
            .min(durable.len() - 1);
        let win = queue_window(&durable, chosen, MAX_STORED_QUEUE);
        let same = win.items[win.index].0 == idx;
        (
            win.items.into_iter().map(|(_, row)| row.clone()).collect(),
            win.index,
            same,
        )
    };
    let original_queue = if view.shuffle {
        original_order_for(&rows, view.original_queue)
    } else {
        Vec::new()
    };
    let position_ms = if !same_selection {
        0
    } else if view.playing && !view.paused {
        live_pos.unwrap_or(view.position_ms)
    } else {
        view.position_ms
    };
    let current_path = if same_selection {
        current.path.clone()
    } else {
        rows[selected].path.clone()
    };
    SessionPayload::Write(PersistedSession {
        queue: rows,
        original_queue,
        queue_index: selected,
        current_path,
        shuffle: view.shuffle,
        loop_mode: view.loop_mode,
        position_ms,
        sleep_timer_mode: view.sleep_timer_mode,
        sleep_timer_deadline_unix_ms: view.sleep_timer_deadline_unix_ms,
    })
}

struct PlayerInner {
    audio: Arc<AudioEngine>,
    db: Arc<Database>,
    settings: Arc<SettingsStore>,
    sink: Arc<dyn EventSink>,
    paths: AppPaths,
    plugins: Mutex<Option<Arc<PluginManager>>>,
    // Serialize complete transport operations (UI, sync, EOF and sleep watcher).
    // The state mutex stays short-lived: never hold it across an audio request
    // because output-device callbacks can read state on the audio worker.
    transport: Mutex<u64>,
    plugin_preparations: AtomicU8,
    plugin_prefetch: Mutex<PluginPrefetchState>,
    prefetch_tx: mpsc::Sender<PluginPrefetchJob>,
    queue_extend: Mutex<PluginExtendState>,
    extend_tx: mpsc::Sender<PluginExtendJob>,
    seek_session_tx: mpsc::Sender<()>,
    state: Mutex<PlayerState>,
}

struct PluginPrefetchJob {
    sequence: u64,
    uri: String,
}

#[derive(Debug, Clone)]
struct RadioCursor {
    plugin_id: String,
    remote_id: String,
    next_page: Option<u32>,
    pending: VecDeque<QueueItem>,
}

#[derive(Debug, Default)]
struct QueueRadio {
    // Repeat All continues a standalone remote session, but deliberately
    // chosen albums or playlists with Repeat All still loop as requested.
    solo: bool,
    cursor: Option<RadioCursor>,
    local_pool: Vec<Track>,
    local_contextual: bool,
    entries: HashSet<String>,
    suppressed_entry: Option<String>,
}

fn before_radio_tail(queue: &[QueueItem], from: usize, radio: &QueueRadio) -> usize {
    queue[from..]
        .iter()
        .rposition(|row| !radio.entries.contains(&row.entry_id))
        .map_or(from, |last_manual| from + last_manual + 1)
}

#[derive(Debug, Clone)]
struct LocalSeedQuery {
    track_id: i64,
    title: String,
    artist: String,
    duration_ms: u64,
    preferred_plugins: Vec<String>,
}

#[derive(Debug, Clone)]
enum ExtendSeed {
    Remote(RadioCursor),
    LocalTrack(LocalSeedQuery),
}

struct PluginExtendJob {
    sequence: u64,
    current_entry_id: String,
    current_index: usize,
    queue_len: usize,
    seed: ExtendSeed,
}

impl PluginExtendJob {
    fn matches(&self, state: &PlayerState, infinite_queue: bool) -> bool {
        if !state.allows_plugin_queue_extension(infinite_queue)
            || state.queue_index != Some(self.current_index)
            || state.queue.len() != self.queue_len
            || !state
                .current_item()
                .is_some_and(|row| row.entry_id == self.current_entry_id)
            || state.queue.len() - self.current_index - 1 > AUTO_RADIO_MIN_REMAINING
        {
            return false;
        }
        let upcoming = &state.queue[self.current_index + 1..];
        match &self.seed {
            ExtendSeed::Remote(cursor) => {
                remaining_queue_is_from_source(upcoming, &cursor.plugin_id)
            }
            ExtendSeed::LocalTrack { .. } => upcoming
                .iter()
                .all(|row| state.radio.entries.contains(&row.entry_id)),
        }
    }
}

struct RadioTrackKey {
    path: String,
    title: String,
    artist: String,
    duration_ms: u64,
}

impl From<&QueueItem> for RadioTrackKey {
    fn from(row: &QueueItem) -> Self {
        Self {
            path: row.path.clone(),
            title: row.title.clone(),
            artist: row.artist.clone(),
            duration_ms: row.duration_ms,
        }
    }
}

struct RadioBatch {
    items: Vec<QueueItem>,
    paths: HashSet<String>,
    // Exact verified copies only, not recording-title fingerprints.
    local_ids: HashSet<i64>,
    local_aliases: HashMap<String, i64>,
    recordings: HashMap<String, Vec<RecordingFingerprint>>,
    limit: usize,
}

impl RadioBatch {
    fn new(queue: Vec<RadioTrackKey>, capacity: usize) -> Self {
        let mut batch = Self {
            items: Vec::new(),
            paths: HashSet::with_capacity(queue.len()),
            local_ids: HashSet::new(),
            local_aliases: HashMap::new(),
            recordings: HashMap::with_capacity(queue.len()),
            limit: AUTO_RADIO_BATCH.min(capacity),
        };
        for row in queue {
            batch.paths.insert(row.path);
            let recording = recording_fingerprint(&row.title, &row.artist, row.duration_ms);
            batch
                .recordings
                .entry(recording.title.clone())
                .or_default()
                .push(recording);
        }
        batch
    }

    fn seed_local_ids(&mut self, db: &Database) -> crate::db::DbResult<()> {
        let keys: Vec<_> = self.paths.iter().map(String::as_str).collect();
        let indexed = db.radio_features(&keys)?;
        // Candidate IDs are accepted only after their file has been verified. If two
        // keys resolve to that same ID, a second filesystem probe per queued row
        // would add thousands of redundant file opens on a large library.
        self.local_ids.extend(indexed.values().map(|f| f.local_id));
        Ok(())
    }

    fn full(&self) -> bool {
        self.items.len() >= self.limit
    }

    fn extend(&mut self, items: impl IntoIterator<Item = QueueItem>) {
        let mut items = items.into_iter();
        while !self.full() {
            let Some(item) = items.next() else { break };
            if !self.paths.insert(item.path.clone()) {
                continue;
            }
            let fingerprint = recording_fingerprint(&item.title, &item.artist, item.duration_ms);
            let versions = self
                .recordings
                .entry(fingerprint.title.clone())
                .or_default();
            if versions
                .iter()
                .any(|seen| same_recording(seen, &fingerprint))
            {
                continue;
            }
            if let Some(id) = self.local_aliases.get(&item.path) {
                if !self.local_ids.insert(*id) {
                    continue;
                }
            }
            versions.push(fingerprint);
            self.items.push(item);
        }
    }
}

fn radio_allowed(plugins: &PluginManager, plugin_id: &str) -> bool {
    plugins
        .check_capability(plugin_id, PluginCapability::Search)
        .is_ok()
        && plugins
            .check_capability(plugin_id, PluginCapability::Stream)
            .is_ok()
}

#[derive(Default)]
struct PluginPrefetchState {
    sequence: u64,
    last_uri: String,
    last_started: Option<Instant>,
}

#[derive(Default)]
struct PluginExtendState {
    sequence: u64,
    last_key: String,
    last_started: Option<Instant>,
}

impl Drop for PlayerInner {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.cancel_sleep_watcher();
        }
    }
}

#[derive(Clone)]
pub struct Player {
    inner: Arc<PlayerInner>,
}

/// A desktop request whose generation is captured at the user's action, not
/// when a background worker happens to start.
pub struct PluginPlayRequest {
    player: Player,
    track: Track,
    source_uri: String,
    plan: PluginPlayPlan,
    generation: u64,
    epoch: u64,
    terminal_at_begin: bool,
    cancellation: PluginPlayCancellation,
}

/// An album selection reserves transport at the tap, before resolving its
/// catalogue. The worker resolves/opens only the selected track; unplayed
/// rows are lightweight metadata and resolve lazily as playback advances.
pub struct PluginAlbumPlayRequest {
    player: Player,
    plugin_id: String,
    remote_id: String,
    index: usize,
    expected_track: Option<String>,
    generation: u64,
    epoch: u64,
    terminal_at_begin: bool,
    cancellation: PluginPlayCancellation,
    foreground: Option<crate::plugins::ForegroundPlayback>,
    warmup_handoff: Option<crate::plugins::AlbumWarmupHandoff>,
}

impl PluginAlbumPlayRequest {
    pub fn cancellation(&self) -> PluginPlayCancellation {
        self.cancellation.clone()
    }

    /// Call outside the UI and queue locks. A newer transport action wins
    /// over catalogue loading, HTTP resolution and decoder preparation.
    pub fn finish(self) -> CoreResult<PlayerSnapshot> {
        let Self {
            player,
            plugin_id,
            remote_id,
            index,
            expected_track,
            generation,
            epoch,
            terminal_at_begin,
            cancellation,
            foreground: _foreground,
            warmup_handoff: _warmup_handoff,
        } = self;
        cancellation.check()?;
        player.check_plugin_play(generation)?;
        let plugins = player
            .inner
            .plugins
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
            .ok_or_else(|| CoreError::Internal("No se puede consultar la fuente".into()))?;
        let worker = player.clone();
        let cancelled = cancellation.clone();
        let current: crate::plugins::PluginWarmupCurrent = Arc::new(move || {
            cancelled.check().is_ok()
                && match worker.inner.transport.try_lock() {
                    Ok(active) => *active == generation,
                    Err(TryLockError::Poisoned(err)) => *err.into_inner() == generation,
                    // Never block an HTTP worker on a transient transport lock:
                    // the final generation check prevents obsolete commit.
                    Err(TryLockError::WouldBlock) => true,
                }
        });
        let timing = crate::playback_timing::start();
        // A truly cold album may still need catalogue I/O before the first
        // track is known. The output format depends on the device, not the
        // catalogue, so allow preparation to overlap even this step.
        player.inner.audio.prepare_remote_output(
            epoch,
            timing,
            player.remote_output_prime_current(generation, cancellation.clone()),
        );
        let detail = plugins.album_detail(&plugin_id, &remote_id, current)?;
        crate::playback_timing::mark(timing, "album_catalogue_ready");
        cancellation.check()?;
        player.check_plugin_play(generation)?;
        if detail.tracks.len() > MAX_STORED_QUEUE || index >= detail.tracks.len() {
            return Err(CoreError::InvalidArgument(
                "No se puede iniciar esa posición del álbum".into(),
            ));
        }
        if expected_track
            .as_deref()
            .is_some_and(|id| detail.tracks[index].remote_id != id)
        {
            return Err(CoreError::Conflict(
                "El orden del álbum cambió; vuelve a abrirlo.".into(),
            ));
        }
        let track = plugin_track_model(&plugin_id, detail.tracks[index].clone())
            .ok_or_else(|| CoreError::InvalidArgument("Pista del álbum no válida".into()))?;
        let queue = detail
            .tracks
            .iter()
            .cloned()
            .map(|row| {
                plugin_queue_item(&plugin_id, row)
                    .ok_or_else(|| CoreError::InvalidArgument("Pista del álbum no válida".into()))
            })
            .collect::<CoreResult<Vec<_>>>()?;
        // Avoid serializing the entire catalogue across FFI and creating a
        // second transport generation. Publish an ordered full queue only
        // when the selected track has prepared successfully.
        PluginPlayRequest {
            player,
            source_uri: track.path.clone(),
            track,
            plan: PluginPlayPlan::New {
                queue,
                index,
                solo: false,
            },
            generation,
            epoch,
            terminal_at_begin,
            cancellation,
        }
        .finish()
    }
}

enum PluginPlayPlan {
    New {
        queue: Vec<QueueItem>,
        index: usize,
        solo: bool,
    },
    Insert(Box<QueueItem>),
    Existing {
        index: usize,
        entry_id: String,
        advance: Option<Box<PluginAdvance>>,
    },
}

struct PluginAdvance {
    previous: QueueItem,
    count_as_play: bool,
    manual_skip: Option<RadioSkip>,
}

struct PluginPreparation<'a>(&'a AtomicU8);

impl<'a> PluginPreparation<'a> {
    fn try_reserve(attempts: &'a AtomicU8) -> Option<Self> {
        let mut count = attempts.load(Ordering::Acquire);
        while count < 2 {
            match attempts.compare_exchange_weak(
                count,
                count + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Some(Self(attempts)),
                Err(observed) => count = observed,
            }
        }
        None
    }
}

impl Drop for PluginPreparation<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

const PLUGIN_PLAY_PENDING: u8 = 0;
const PLUGIN_PLAY_CANCELLED: u8 = 1;
const PLUGIN_PLAY_COMMITTING: u8 = 2;

#[derive(Debug, Clone, Default)]
struct StreamQuality {
    bitrate: Option<u32>,
    mime: Option<String>,
    source: Option<String>,
}

#[derive(Clone, Default)]
pub struct PluginPlayCancellation(Arc<AtomicU8>);

impl PluginPlayCancellation {
    /// Returns true only while the prepared selection can still be discarded.
    pub fn cancel(&self) -> bool {
        self.0
            .compare_exchange(
                PLUGIN_PLAY_PENDING,
                PLUGIN_PLAY_CANCELLED,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    fn check(&self) -> CoreResult<()> {
        if self.0.load(Ordering::Acquire) == PLUGIN_PLAY_CANCELLED {
            Err(plugin_play_cancelled())
        } else {
            Ok(())
        }
    }

    fn claim_commit(&self) -> CoreResult<()> {
        self.0
            .compare_exchange(
                PLUGIN_PLAY_PENDING,
                PLUGIN_PLAY_COMMITTING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map(|_| ())
            .map_err(|_| plugin_play_cancelled())
    }
}

impl PluginPlayRequest {
    pub fn cancellation(&self) -> PluginPlayCancellation {
        self.cancellation.clone()
    }

    pub fn source_id(&self) -> &str {
        crate::plugins::parse_plugin_uri(&self.source_uri)
            .map(|(id, _)| id)
            .unwrap_or("")
    }

    /// Call on a worker that may block on provider and media I/O.
    pub fn finish(self) -> CoreResult<PlayerSnapshot> {
        let Self {
            player,
            track,
            source_uri,
            plan,
            generation,
            epoch,
            terminal_at_begin,
            cancellation,
        } = self;
        cancellation.check()?;
        player.check_plugin_play(generation)?;
        // Explicit Play owns foreground provider capacity through the actual
        // media preparation, not just through catalog resolution.
        let _foreground = {
            let guard = player.transport_guard();
            if *guard != generation {
                return Err(plugin_play_conflict());
            }
            cancellation.check()?;
            let manager = player
                .inner
                .plugins
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            manager.map(|manager| {
                manager.cancel_unrelated_album_warmup(generation);
                manager.foreground_playback()
            })
        };
        if let PluginPlayPlan::Existing {
            index,
            entry_id,
            advance: Some(advance),
        } = plan
        {
            return player.run_remote_transition(
                RemoteTransition {
                    generation,
                    epoch,
                    cancellation,
                    advance: Some(advance),
                    terminal: terminal_at_begin,
                },
                index,
                entry_id,
                TransitionStart::Open,
            );
        }
        // Cancellation suppresses the commit immediately, even if a socket
        // is still within its timeout. Never stack more than two opens.
        let _attempt = PluginPreparation::try_reserve(&player.inner.plugin_preparations)
            .ok_or_else(|| {
                CoreError::Conflict(
                    "La fuente todavía está preparando una pista. Vuelve a intentarlo.".into(),
                )
            })?;
        let timing = crate::playback_timing::start();
        let mark = |stage| crate::playback_timing::mark(timing, stage);
        mark("prepare_begin");
        // Android output preparation runs on the audio worker while the
        // caller resolves and reads media. Input format is not needed yet:
        // the existing resampler adapts the decoder to the opened device.
        player.inner.audio.prepare_remote_output(
            epoch,
            timing,
            player.remote_output_prime_current(generation, cancellation.clone()),
        );
        let resolve = (|| {
            let resolved = player.resolve_playback_input(track, false);
            mark("source_resolved");
            cancellation.check()?;
            player.check_plugin_play(generation)?;
            let (track, options, quality) = resolved?;
            let needs_provider = options.is_some();
            let result = PreparedPlayback::open(&track.path, options);
            if result.is_ok() {
                mark("first_packet_decoded");
            }
            cancellation.check()?;
            player.check_plugin_play(generation)?;
            let prepared = result.map_err(|err| CoreError::Internal(err.to_string()))?;
            if needs_provider {
                player.check_remote_playback(&source_uri)?;
            }
            Ok((track, prepared, quality))
        })();
        match resolve {
            Ok((track, mut prepared, quality)) => {
                prepared.terminal_handoff = terminal_at_begin;
                let result = player.commit_plugin_play(
                    generation,
                    epoch,
                    plan,
                    track,
                    prepared,
                    quality,
                    cancellation,
                    RecoveryState::default(),
                );
                if result.is_ok() {
                    mark("transport_committed");
                }
                result
            }
            Err(err) => Err(err),
        }
    }
}

fn plugin_play_cancelled() -> CoreError {
    CoreError::Conflict("Se canceló la preparación de la pista.".into())
}

fn plugin_play_conflict() -> CoreError {
    CoreError::Conflict(
        "La reproducción cambió mientras se preparaba la pista. Vuelve a intentarlo.".into(),
    )
}

fn validate_queue_entry_id(entry_id: &str) -> CoreResult<()> {
    if entry_id.is_empty() || entry_id.trim() != entry_id || entry_id.chars().any(char::is_control)
    {
        return Err(CoreError::InvalidArgument(
            "El identificador de la fila de cola no es válido".into(),
        ));
    }
    Ok(())
}

fn validate_queue_playlist_path(path: &str, session_only: &HashSet<String>) -> CoreResult<()> {
    if path.trim().is_empty()
        || path != path.trim()
        || path.starts_with('#')
        || path.starts_with("plugin://")
        || path.contains(['\n', '\r', '\0'])
        || is_session_only_uri(path, session_only)
    {
        return Err(CoreError::InvalidArgument(
            "La cola contiene una ruta que no se puede guardar en una lista editable".into(),
        ));
    }
    Ok(())
}

fn stale_queue_entry_error() -> CoreError {
    CoreError::Conflict(
        "La cola cambió; la fila seleccionada ya no está disponible. Actualiza la vista e inténtalo de nuevo."
            .into(),
    )
}

fn require_queue_entry(queue: &[QueueItem], index: usize, entry_id: &str) -> CoreResult<()> {
    queue
        .get(index)
        .filter(|item| item.entry_id == entry_id)
        .map(|_| ())
        .ok_or_else(stale_queue_entry_error)
}

impl Player {
    pub fn new(
        audio: Arc<AudioEngine>,
        db: Arc<Database>,
        settings: Arc<SettingsStore>,
        sink: Arc<dyn EventSink>,
        paths: AppPaths,
    ) -> Self {
        let cfg = settings.get();
        let state = PlayerState {
            volume: sanitize_volume(cfg.playback_volume()),
            // No persisted device means "system default", which the engine opens lazily.
            applied_output_device: if cfg.output_device.is_none() {
                Some(None)
            } else {
                None
            },
            ..PlayerState::default()
        };
        let (prefetch_tx, prefetch_rx) = mpsc::channel::<PluginPrefetchJob>();
        let (extend_tx, extend_rx) = mpsc::channel::<PluginExtendJob>();
        let (seek_session_tx, seek_session_rx) = mpsc::channel::<()>();
        let inner = Arc::new(PlayerInner {
            audio: Arc::clone(&audio),
            db,
            settings,
            sink,
            paths,
            plugins: Mutex::new(None),
            transport: Mutex::new(0),
            plugin_preparations: AtomicU8::new(0),
            plugin_prefetch: Mutex::new(PluginPrefetchState::default()),
            prefetch_tx,
            queue_extend: Mutex::new(PluginExtendState::default()),
            extend_tx,
            seek_session_tx,
            state: Mutex::new(state),
        });

        let weak = Arc::downgrade(&inner);
        let _ = std::thread::Builder::new()
            .name("ciacco-plugin-prefetch".into())
            .spawn(move || {
                while let Ok(job) = prefetch_rx.recv() {
                    let Some(inner) = weak.upgrade() else {
                        break;
                    };
                    Player { inner }.run_plugin_prefetch(job);
                }
            });

        let weak = Arc::downgrade(&inner);
        let _ = std::thread::Builder::new()
            .name("ciacco-plugin-radio".into())
            .spawn(move || {
                while let Ok(job) = extend_rx.recv() {
                    let Some(inner) = weak.upgrade() else {
                        break;
                    };
                    Player { inner }.run_plugin_queue_extend(job);
                }
            });

        // Seek writes are coalesced: dragging the scrubber must not persist
        // the whole session on every request, but a crash after a seek still
        // resumes at the last seeked position.
        let weak = Arc::downgrade(&inner);
        let _ = std::thread::Builder::new()
            .name("ciacco-seek-session".into())
            .spawn(move || {
                while seek_session_rx.recv().is_ok() {
                    loop {
                        match seek_session_rx.recv_timeout(Duration::from_millis(250)) {
                            Ok(()) => {}
                            Err(mpsc::RecvTimeoutError::Timeout) => break,
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    let Some(inner) = weak.upgrade() else {
                        break;
                    };
                    Player { inner }.save_session();
                }
            });

        let weak = Arc::downgrade(&inner);
        audio.set_transport_eof_callback(Arc::new(move |epoch, end| {
            if let Some(inner) = weak.upgrade() {
                let player = Self { inner };
                if let Err(err) = player.handle_engine_eof(epoch, end) {
                    log::warn!("[Player] EOF advance failed: {err}");
                }
            }
        }));

        // The engine reports the device it really opened (including fallbacks and
        // hotplug default changes); the matching EQ profile must follow it.
        let weak = Arc::downgrade(&inner);
        audio.set_output_device_callback(Arc::new(move |device| {
            if let Some(inner) = weak.upgrade() {
                Self { inner }.handle_output_device_changed(device);
            }
        }));

        let weak = Arc::downgrade(&inner);
        audio.set_radio_observer(Arc::new(move |row, signal| {
            if let Some(inner) = weak.upgrade() {
                let mapped = match signal {
                    RadioSignal::Completed => recommender::Signal::Completed,
                    RadioSignal::QuickSkip => recommender::Signal::QuickSkip,
                };
                Self { inner }.observe_radio_signal(row, mapped);
            }
        }));

        let player = Self { inner };
        player.sync_settings();
        player
    }

    pub fn set_plugins(&self, plugins: Arc<PluginManager>) {
        if let Ok(mut guard) = self.inner.plugins.lock() {
            *guard = Some(plugins);
        }
    }

    fn handle_output_device_changed(&self, device: Option<String>) {
        self.inner.settings.set_active_output_device(device);
        self.inner
            .audio
            .set_equalizer(self.equalizer_for_current_track());
    }

    /// Re-applies current `SettingsStore` audio preferences (volume, crossfade,
    /// ReplayGain, device EQ) to `AudioEngine` and updates `PlayerState.volume`.
    pub fn sync_settings(&self) {
        let _transport = self.transport_guard();
        let cfg = self.inner.settings.get();
        let vol = sanitize_volume(cfg.playback_volume());

        let apply_device = {
            let mut guard = self.lock_state();
            let changed = guard.applied_output_device.as_ref() != Some(&cfg.output_device);
            if changed {
                guard.applied_output_device = Some(cfg.output_device.clone());
            }
            changed
        };
        if apply_device {
            // Only a real selection change reaches the engine; headless engines
            // reject it without touching hardware.
            if let Err(err) = self
                .inner
                .audio
                .set_output_device(cfg.output_device.clone())
            {
                log::debug!("[Player] Output device not applied: {err}");
            }
        }

        let _ = self.inner.audio.set_volume(vol);
        self.inner.audio.set_crossfade(cfg.crossfade_seconds);
        self.inner.audio.set_replay_gain_mode(cfg.replay_gain_mode);
        self.inner
            .audio
            .set_equalizer(self.equalizer_for_current_track());
        {
            let mut guard = self.lock_state();
            guard.volume = vol;
        }
        self.refresh_preload();
    }

    /// Per-track override wins; otherwise the profile of the device the engine
    /// actually opened is used, falling back to the default profile.
    fn equalizer_for_current_track(&self) -> EqSettings {
        // Queue IDs can be recycled by reindexing while the selected
        // occurrence still refers to its original path.
        let item = self.lock_state().current_item().cloned();
        let track_id = item.map_or(0, |item| self.resolve_track(&item).id);
        self.equalizer_for_track_id(track_id)
    }

    fn equalizer_for_track_id(&self, track_id: i64) -> EqSettings {
        if track_id > 0 {
            if let Ok(Some(hash)) = self.inner.db.get_audio_hash(track_id) {
                if let Ok(Some(eq)) = self.inner.db.get_track_eq_override(&hash) {
                    return eq;
                }
            }
        }
        let device = self.inner.settings.effective_output_device();
        self.inner.settings.get_device_eq(device.as_deref())
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        let live_pos = self.live_audio_position();
        let guard = self.lock_state();
        let pos = if guard.playing && !guard.paused {
            live_pos.or(Some(guard.position_ms))
        } else {
            Some(guard.position_ms)
        };
        guard.snapshot_with_position(pos)
    }

    /// Android progress must not associate a previous remote recording's
    /// clock with a newly selected row (all such tracks have id zero).
    /// Try the transport guard without waiting on network or decoder work;
    /// omit the identity while a transition is committing or the audio and
    /// player states disagree. The ordinary progress values remain available.
    pub fn progress_with_queue_entry(
        &self,
    ) -> crate::audio::AudioResult<(crate::models::PlaybackProgress, Option<String>)> {
        let transport = self.inner.transport.try_lock().ok();
        let progress = self.inner.audio.get_progress()?;
        let entry_id = if transport.is_some() {
            let state = self.lock_state();
            if state.playing == progress.is_playing && state.paused == progress.is_paused {
                let selected = state.current_item();
                let current = state
                    .physical_copy
                    .as_ref()
                    .filter(|copy| selected.is_some_and(|row| row.entry_id == copy.entry_id))
                    .or(selected);
                selected
                    .filter(|row| !row.entry_id.is_empty())
                    .filter(|_| current.map(|row| row.track_id) == progress.track_id)
                    .map(|row| row.entry_id.clone())
            } else {
                None
            }
        } else {
            None
        };
        Ok((progress, entry_id))
    }

    /// Public recording metadata for the *current* remote occurrence only.
    /// Its path is an internal guard, never part of the returned metadata.
    pub fn current_remote_recording_metadata(&self, expected_path: &str) -> Option<Track> {
        let guard = self.lock_state();
        let item = guard.current_item()?;
        if item.track_id != 0
            || item.path != expected_path
            || !item.path.starts_with("plugin://")
            || item.duration_ms < 1_000
            || item.title.trim().is_empty()
            || item.artist.trim().is_empty()
            || [&item.title, &item.artist, &item.album]
                .iter()
                .any(|s| s.len() > 512 || s.chars().any(char::is_control))
        {
            return None;
        }
        Some(Track {
            title: item.title.clone(),
            artists: item.artist.split(", ").map(str::to_owned).collect(),
            album_title: item.album.clone(),
            duration_ms: item.duration_ms,
            ..Default::default()
        })
    }

    /// The current remote occurrence as a minimal track for local audio
    /// analysis. Unlike lyric-provider matching, generation does not require
    /// complete title/artist/duration metadata.
    pub fn current_remote_playback_track(&self, expected_path: &str) -> Option<Track> {
        let guard = self.lock_state();
        let item = guard.current_item()?;
        if item.track_id != 0 || item.path != expected_path || !item.path.starts_with("plugin://") {
            return None;
        }
        let clean = |value: &str| {
            value
                .chars()
                .filter(|character| !character.is_control())
                .take(512)
                .collect::<String>()
        };
        let artist = clean(&item.artist);
        Some(Track {
            title: clean(&item.title),
            artists: artist
                .split(", ")
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect(),
            album_title: clean(&item.album),
            duration_ms: item.duration_ms,
            ..Default::default()
        })
    }

    pub fn queue(&self) -> Vec<QueueItem> {
        self.lock_state().queue.clone()
    }

    pub fn queue_radio_entries(&self) -> HashSet<String> {
        self.lock_state().radio.entries.clone()
    }

    /// Saves the live queue as an editable app-managed playlist without
    /// changing playback or the persisted playback session. Exact duplicate
    /// paths keep their first occurrence. Stream/session-only rows, M3U
    /// directives and malformed paths are rejected before touching disk.
    pub fn save_queue_as_playlist(&self, name: &str) -> CoreResult<CustomPlaylist> {
        let items = self.queue();
        if items.is_empty() {
            return Err(CoreError::InvalidArgument(
                "La cola está vacía; no hay pistas para guardar".into(),
            ));
        }
        let session_only = self.session_only_sources();
        let mut seen = HashSet::new();
        let mut paths = Vec::new();
        for item in &items {
            validate_queue_playlist_path(&item.path, &session_only)?;
            if seen.insert(item.path.clone()) {
                paths.push(item.path.clone());
            }
        }
        let requested = name.trim();
        let name = if requested.is_empty() {
            "Cola guardada"
        } else {
            requested
        };
        let playlist = self.inner.db.create_custom_playlist(name, &paths, None)?;
        self.inner.sink.emit(CoreEvent::LibraryUpdated);
        Ok(playlist)
    }

    pub fn dispatch(&self, cmd: PlayerCommand) -> CoreResult<PlayerSnapshot> {
        let _transport = if matches!(cmd, PlayerCommand::SetVolume { .. }) {
            self.transport_guard()
        } else if matches!(
            cmd,
            PlayerCommand::SetShuffle { .. }
                | PlayerCommand::SetLoop { .. }
                | PlayerCommand::SetSleepTimer { .. }
        ) {
            self.lock_queue_edit()
        } else {
            self.lock_transport()
        };
        match cmd {
            PlayerCommand::PlayTrack { track_id } => {
                let track = self
                    .inner
                    .db
                    .get_track_by_id(track_id)
                    .map_err(CoreError::from)?
                    .ok_or_else(|| CoreError::NotFound(format!("No track with id {track_id}")))?;
                self.replace_queue(vec![track], 0)
            }
            PlayerCommand::Pause => self.pause(),
            PlayerCommand::Resume => self.resume(),
            PlayerCommand::Toggle => {
                let is_playing = {
                    let guard = self.lock_state();
                    guard.playing && !guard.paused
                };
                if is_playing {
                    self.pause()
                } else {
                    self.resume()
                }
            }
            PlayerCommand::Stop => self.stop(),
            PlayerCommand::Next => self.advance_next(true, _transport),
            PlayerCommand::Previous => self.previous(),
            PlayerCommand::Seek { position_ms } => self.seek(position_ms),
            PlayerCommand::SetVolume { volume } => self.set_volume(volume),
            PlayerCommand::SetShuffle { enabled } => self.set_shuffle(enabled),
            PlayerCommand::SetLoop { mode } => self.set_loop_mode(mode),
            PlayerCommand::SetSleepTimer { mode } => self.set_sleep_timer(mode),
        }
    }

    pub fn play_queue(&self, tracks: Vec<Track>, start_index: usize) -> CoreResult<PlayerSnapshot> {
        let _transport = self.lock_transport();
        self.replace_queue(tracks, start_index)
    }

    /// A row chosen on its own can start a local station without replacing
    /// an existing queue. Collection playback uses the separate play_queue route.
    pub fn play_local_station(&self, track: Track, pool: Vec<Track>) -> CoreResult<PlayerSnapshot> {
        self.play_local_station_from_row(vec![track], 0, pool)
    }

    /// A track row from a browsed local context preserves that program and only
    /// extends after its last manual successor. It is distinct from Play All.
    pub fn play_local_station_from_row(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        mut pool: Vec<Track>,
    ) -> CoreResult<PlayerSnapshot> {
        let is_local = |t: &Track| t.id > 0 && !t.path.is_empty() && !t.path.contains("://");
        let Some(track) = tracks.get(start_index).cloned() else {
            return Err(CoreError::InvalidArgument(
                "La pista seleccionada ya no existe".into(),
            ));
        };
        if tracks.len() > MAX_STORED_QUEUE
            || pool.len() >= LOCAL_STATION_LIMIT
            || tracks.iter().any(|item| !is_local(item))
        {
            return Err(CoreError::InvalidArgument("Cola local no válida".into()));
        }
        let contextual = tracks.len() > 1;
        let mut seen = HashSet::from([queue_path_key(&track.path)]);
        pool.retain(|candidate| {
            is_local(candidate) && seen.insert(queue_path_key(&candidate.path))
        });
        // Backfill a truly exhausted small library without placing the current
        // occurrence or anything already upcoming in the automatic tail.
        pool.push(track.clone());

        let _transport = self.lock_transport();
        {
            let mut state = self.lock_state();
            let from = state.queue_index.map_or(0, |index| index + 1);
            let manual_tail = state.queue[from..]
                .iter()
                .any(|row| !state.radio.entries.contains(&row.entry_id));
            let matching_context = contextual
                .then(|| state.matching_local_context_index(&tracks, start_index))
                .flatten();
            if let Some(index) = matching_context {
                state.queue_index = Some(index);
            } else if contextual && !manual_tail {
                state.install_queue_rows(tracks.iter().map(queue_item).collect(), start_index);
                state.radio = QueueRadio::default();
            } else {
                let current = state.queue_index.zip(state.current_item());
                let same_path =
                    |row: &QueueItem| queue_path_key(&row.path) == queue_path_key(&track.path);
                let index = if let Some((index, _)) = current.filter(|(_, row)| same_path(row)) {
                    index
                } else if state.queue.get(from).is_some_and(|row| {
                    same_path(row) && !state.radio.entries.contains(&row.entry_id)
                }) {
                    // This row is already next; choosing it does not jump
                    // over or duplicate any of the user's programmed songs.
                    from
                } else {
                    if state.queue.len() >= MAX_STORED_QUEUE {
                        return Err(CoreError::Conflict("La cola está llena".into()));
                    }
                    let item = queue_item(&track);
                    if state.shuffle {
                        let original_index = current
                            .and_then(|(_, row)| {
                                state
                                    .original_queue
                                    .iter()
                                    .position(|item| item.entry_id == row.entry_id)
                            })
                            .map_or(0, |index| index + 1);
                        state.original_queue.insert(original_index, item.clone());
                    }
                    state.queue.insert(from, item);
                    from
                };
                state.queue_index = Some(index);
            }
            if let Some(entry_id) = state.current_item().map(|item| item.entry_id.clone()) {
                state.radio.entries.remove(&entry_id);
            }
            state.radio.cursor = None;
            state.radio.suppressed_entry = None;
            state.radio.solo = !contextual;
            state.radio.local_contextual = contextual;
            state.radio.local_pool = pool;
            state.reset_selection(false);
        }
        self.start_track(track, 0)
    }

    /// Reserve a remote album selection before any catalogue/network work.
    pub fn begin_plugin_album(
        &self,
        plugin_id: &str,
        remote_id: &str,
        start_index: usize,
    ) -> CoreResult<PluginAlbumPlayRequest> {
        self.begin_plugin_album_with_expected_track(plugin_id, remote_id, start_index, None)
    }

    /// Verify the exact track at a displayed occurrence index after cache refresh.
    pub fn begin_plugin_album_with_expected_track(
        &self,
        plugin_id: &str,
        remote_id: &str,
        start_index: usize,
        expected_track: Option<&str>,
    ) -> CoreResult<PluginAlbumPlayRequest> {
        crate::plugins::validate_plugin_id(plugin_id)?;
        if remote_id.is_empty()
            || remote_id.trim() != remote_id
            || remote_id.len() > 1024
            || remote_id.chars().any(char::is_control)
            || start_index >= MAX_STORED_QUEUE
            || expected_track.is_some_and(|id| {
                id.is_empty()
                    || id.trim() != id
                    || id.len() > 512
                    || id.chars().any(char::is_control)
            })
        {
            return Err(CoreError::InvalidArgument(
                "Identidad de álbum no válida".into(),
            ));
        }
        let plugins = self
            .inner
            .plugins
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        let mut transport = self.try_plugin_transport()?;
        *transport = transport.wrapping_add(1);
        let generation = *transport;
        let epoch = self.inner.audio.transport_epoch();
        let cancellation = PluginPlayCancellation::default();
        let foreground = plugins
            .as_ref()
            .map(|manager| manager.foreground_playback());
        let warmup_handoff = plugins.as_ref().and_then(|manager| {
            let worker = Arc::downgrade(&self.inner);
            let cancelled = cancellation.clone();
            let current: crate::plugins::PluginWarmupCurrent = Arc::new(move || {
                cancelled.check().is_ok()
                    && worker
                        .upgrade()
                        .is_some_and(|inner| match inner.transport.try_lock() {
                            Ok(active) => *active == generation,
                            Err(TryLockError::Poisoned(err)) => *err.into_inner() == generation,
                            Err(TryLockError::WouldBlock) => true,
                        })
            });
            manager.handoff_album_warmup(plugin_id, remote_id, start_index, generation, current)
        });
        Ok(PluginAlbumPlayRequest {
            player: self.clone(),
            plugin_id: plugin_id.to_owned(),
            remote_id: remote_id.to_owned(),
            index: start_index,
            expected_track: expected_track.map(str::to_owned),
            generation,
            epoch,
            terminal_at_begin: self.inner.audio.is_terminal_epoch(epoch),
            cancellation,
            foreground,
            warmup_handoff,
        })
    }

    pub fn begin_plugin_play(&self, track: Track) -> CoreResult<PluginPlayRequest> {
        self.begin_plugin_queue_with_seed(vec![track], 0, true)
    }

    /// The selected row is opened before replacing the queue. The remaining
    /// rows carry catalogue metadata only and resolve on demand.
    pub fn begin_plugin_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
    ) -> CoreResult<PluginPlayRequest> {
        self.begin_plugin_queue_with_seed(tracks, start_index, false)
    }

    fn begin_plugin_queue_with_seed(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        solo: bool,
    ) -> CoreResult<PluginPlayRequest> {
        let Some(track) = tracks.get(start_index) else {
            return Err(CoreError::InvalidArgument(
                "La pista no está en esta lista".into(),
            ));
        };
        let valid_rows = tracks.iter().all(|t| {
            if let Some((plugin_id, remote_id)) = crate::plugins::parse_plugin_uri(&t.path) {
                crate::plugins::validate_plugin_id(plugin_id).is_ok()
                    && !remote_id.trim().is_empty()
            } else {
                !t.path.trim().is_empty()
            }
        });
        if tracks.len() > MAX_STORED_QUEUE
            || crate::plugins::parse_plugin_uri(&track.path).is_none()
            || !valid_rows
        {
            return Err(CoreError::InvalidArgument(
                "Elige una lista de pistas válida".into(),
            ));
        }
        let mut transport = self.try_plugin_transport()?;
        *transport = transport.wrapping_add(1);
        Ok(PluginPlayRequest {
            player: self.clone(),
            track: track.clone(),
            source_uri: track.path.clone(),
            plan: PluginPlayPlan::New {
                queue: tracks.iter().map(queue_item).collect(),
                index: start_index,
                solo,
            },
            generation: *transport,
            epoch: self.inner.audio.transport_epoch(),
            terminal_at_begin: self
                .inner
                .audio
                .is_terminal_epoch(self.inner.audio.transport_epoch()),
            cancellation: PluginPlayCancellation::default(),
        })
    }

    /// Play one search result now, without replacing the queue. Insert only
    /// after preparation succeeds, so errors/cancellation leave all rows intact.
    pub fn begin_plugin_play_now(&self, track: Track) -> CoreResult<PluginPlayRequest> {
        if crate::plugins::parse_plugin_uri(&track.path).is_none() {
            return Err(CoreError::InvalidArgument(
                "Elige una pista remota válida".into(),
            ));
        }
        let mut transport = self.try_plugin_transport()?;
        let state = self.lock_state();
        let plan = if let Some((index, item)) = state
            .queue_index
            .zip(state.current_item())
            .filter(|(_, item)| item.path == track.path)
        {
            PluginPlayPlan::Existing {
                index,
                entry_id: item.entry_id.clone(),
                advance: None,
            }
        } else {
            if state.queue.len() >= MAX_STORED_QUEUE {
                return Err(CoreError::Conflict("La cola está llena".into()));
            }
            PluginPlayPlan::Insert(Box::new(queue_item(&track)))
        };
        *transport = transport.wrapping_add(1);
        Ok(PluginPlayRequest {
            player: self.clone(),
            source_uri: track.path.clone(),
            track,
            plan,
            generation: *transport,
            epoch: self.inner.audio.transport_epoch(),
            terminal_at_begin: self
                .inner
                .audio
                .is_terminal_epoch(self.inner.audio.transport_epoch()),
            cancellation: PluginPlayCancellation::default(),
        })
    }

    /// Prepares an existing occurrence without discarding local audio if the
    /// remote row is down, and refuses a stale selection after move/remove.
    pub fn begin_plugin_queue_index(
        &self,
        index: usize,
        entry_id: &str,
    ) -> CoreResult<PluginPlayRequest> {
        let mut transport = self.try_plugin_transport()?;
        let item =
            self.lock_state().queue.get(index).cloned().ok_or_else(|| {
                CoreError::InvalidArgument("La fila ya no existe en la cola".into())
            })?;
        if entry_id.is_empty() || entry_id != item.entry_id {
            return Err(plugin_play_conflict());
        }
        let track = self.resolve_track(&item);
        *transport = transport.wrapping_add(1);
        Ok(PluginPlayRequest {
            player: self.clone(),
            track,
            source_uri: item.path,
            plan: PluginPlayPlan::Existing {
                index,
                entry_id: item.entry_id,
                advance: None,
            },
            generation: *transport,
            epoch: self.inner.audio.transport_epoch(),
            terminal_at_begin: self
                .inner
                .audio
                .is_terminal_epoch(self.inner.audio.transport_epoch()),
            cancellation: PluginPlayCancellation::default(),
        })
    }

    /// Only a planned remote successor uses deferred preparation. When the
    /// normal policy selects local audio, stop, or sleep, the caller must
    /// take the unchanged local transport path.
    pub fn begin_plugin_next(&self) -> CoreResult<Option<PluginPlayRequest>> {
        if Self::remote_next_index(&self.lock_state()).is_none() {
            return Ok(None);
        }
        let mut transport = self.try_plugin_transport()?;
        let live = self.live_audio_position();
        let selected = {
            let state = self.lock_state();
            Self::remote_next_index(&state)
                .zip(state.current_item())
                .map(|(index, prior)| {
                    let at = live.unwrap_or(state.position_ms);
                    let count_as_play = if state.duration_ms > 0 {
                        at >= (state.duration_ms as f64 * 0.3) as u64
                    } else {
                        at >= 30_000
                    };
                    (
                        index,
                        state.queue[index].clone(),
                        PluginAdvance {
                            previous: prior.clone(),
                            count_as_play,
                            manual_skip: None,
                        },
                    )
                })
        };
        let Some((index, item, mut advance)) = selected else {
            return Ok(None);
        };
        let track = self.resolve_track(&item);
        if !track.path.starts_with("plugin://") {
            // A downloaded copy is already local. Keep the original local
            // transport and do not ask the provider to play that file.
            return Ok(None);
        }
        advance.manual_skip = self
            .inner
            .audio
            .capture_radio_skip(&advance.previous.entry_id);
        *transport = transport.wrapping_add(1);
        Ok(Some(PluginPlayRequest {
            player: self.clone(),
            track,
            source_uri: item.path,
            plan: PluginPlayPlan::Existing {
                index,
                entry_id: item.entry_id,
                advance: Some(Box::new(advance)),
            },
            generation: *transport,
            epoch: self.inner.audio.transport_epoch(),
            terminal_at_begin: self
                .inner
                .audio
                .is_terminal_epoch(self.inner.audio.transport_epoch()),
            cancellation: PluginPlayCancellation::default(),
        }))
    }

    /// A failed remote Previous is like a failed explicit row selection,
    /// not a failed Next (which is allowed to skip a broken occurrence).
    pub fn begin_plugin_previous(&self) -> CoreResult<Option<PluginPlayRequest>> {
        let live = self.live_audio_position();
        let mut transport = self.try_plugin_transport()?;
        let selected = {
            let state = self.lock_state();
            Self::previous_plan(&state, live).and_then(|plan| match plan {
                PrevPlan::Play { index } => {
                    state.queue.get(index).cloned().map(|item| (index, item))
                }
                PrevPlan::Restart => None,
            })
        };
        let Some((index, item)) = selected else {
            return Ok(None);
        };
        if !item.path.starts_with("plugin://") {
            return Ok(None);
        }
        let track = self.resolve_track(&item);
        if !track.path.starts_with("plugin://") {
            return Ok(None);
        }
        *transport = transport.wrapping_add(1);
        Ok(Some(PluginPlayRequest {
            player: self.clone(),
            track,
            source_uri: item.path,
            plan: PluginPlayPlan::Existing {
                index,
                entry_id: item.entry_id,
                advance: None,
            },
            generation: *transport,
            epoch: self.inner.audio.transport_epoch(),
            terminal_at_begin: self
                .inner
                .audio
                .is_terminal_epoch(self.inner.audio.transport_epoch()),
            cancellation: PluginPlayCancellation::default(),
        }))
    }

    fn remote_next_index(state: &PlayerState) -> Option<usize> {
        let index = state.queue_index?;
        state.current_item()?;
        match plan_next(
            true,
            state.sleep_timer_mode,
            index,
            state.queue.len(),
            state.loop_mode,
        ) {
            NextPlan::Play { index }
                if state
                    .queue
                    .get(index)
                    .is_some_and(|item| item.path.starts_with("plugin://")) =>
            {
                Some(index)
            }
            _ => None,
        }
    }

    fn try_plugin_transport(&self) -> CoreResult<MutexGuard<'_, u64>> {
        match self.inner.transport.try_lock() {
            Ok(guard) => Ok(guard),
            Err(TryLockError::Poisoned(err)) => Ok(err.into_inner()),
            Err(TryLockError::WouldBlock) => Err(plugin_play_conflict()),
        }
    }

    fn check_remote_playback(&self, path: &str) -> CoreResult<()> {
        let (plugin_id, _) = crate::plugins::parse_plugin_uri(path)
            .ok_or_else(|| CoreError::InvalidArgument("La pista remota no es válida".into()))?;
        self.inner
            .plugins
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
            .ok_or_else(|| CoreError::Internal("No se puede consultar la fuente".into()))?
            .check_capability(plugin_id, crate::plugins::PluginCapability::Stream)
    }

    /// The idle audio worker must never block on the transport mutex: a
    /// commit or Stop may already own it while waiting on an engine reply.
    /// Speculative output is optional, so fail closed while it is contended.
    fn remote_output_prime_current(
        &self,
        generation: u64,
        cancellation: PluginPlayCancellation,
    ) -> crate::plugins::PluginWarmupCurrent {
        let weak = Arc::downgrade(&self.inner);
        Arc::new(move || {
            cancellation.check().is_ok()
                && weak.upgrade().is_some_and(|inner| {
                    inner
                        .transport
                        .try_lock()
                        .is_ok_and(|active| *active == generation)
                })
        })
    }

    fn check_plugin_play(&self, generation: u64) -> CoreResult<()> {
        let transport = self
            .inner
            .transport
            .try_lock()
            .map_err(|_| plugin_play_conflict())?;
        if *transport == generation {
            Ok(())
        } else {
            Err(plugin_play_conflict())
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_plugin_play(
        &self,
        generation: u64,
        epoch: u64,
        plan: PluginPlayPlan,
        track: Track,
        prepared: PreparedPlayback,
        quality: Option<StreamQuality>,
        cancellation: PluginPlayCancellation,
        recovery: RecoveryState,
    ) -> CoreResult<PlayerSnapshot> {
        // A stale completion must not bump the counter and invalidate a newer
        // request that has not completed yet.
        let mut transport = self
            .inner
            .transport
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if *transport != generation {
            return Err(plugin_play_conflict());
        }
        let (source_path, radio) = match &plan {
            PluginPlayPlan::New { queue, index, .. } => {
                let item = &queue[*index];
                (
                    item.path.clone(),
                    Some(RadioPlayback {
                        row: item.clone(),
                        manual_skip: None,
                    }),
                )
            }
            PluginPlayPlan::Insert(item) => (
                item.path.clone(),
                Some(RadioPlayback {
                    row: (**item).clone(),
                    manual_skip: None,
                }),
            ),
            PluginPlayPlan::Existing {
                index,
                entry_id,
                advance,
            } => {
                let state = self.lock_state();
                let item = state
                    .queue
                    .get(*index)
                    .filter(|i| &i.entry_id == entry_id)
                    .ok_or_else(plugin_play_conflict)?;
                (
                    item.path.clone(),
                    Some(RadioPlayback {
                        row: item.clone(),
                        manual_skip: advance.as_ref().and_then(|a| a.manual_skip),
                    }),
                )
            }
        };
        // A slow media open must not commit playback after permissions were
        // withdrawn. No secret or resolved URL is persisted in queue rows.
        if track.path.starts_with("https://") || track.path.starts_with("http://") {
            self.check_remote_playback(&source_path)?;
        }
        cancellation.claim_commit()?;
        let fallback_duration = if track.duration_ms > 0 {
            track.duration_ms
        } else {
            prepared.duration_ms()
        };
        let physical_copy = if parse_plugin_uri(&source_path).is_some()
            && track.id > 0
            && !track.path.contains("://")
        {
            Some(QueueItem::from(&track))
        } else {
            None
        };
        let track_id = track.id;
        let position_ms = prepared.position_ms;
        let (playing, paused, duration_ms) = match self
            .inner
            .audio
            .play_prepared(track, prepared, epoch, radio)
        {
            Ok(Some(state)) => (state.is_playing, state.is_paused, state.duration_ms),
            Ok(None) => return Err(plugin_play_conflict()),
            // Headless runs validate the stream but never open an audio device.
            Err(err) if err.to_string().contains("Audio output is disabled") => {
                (true, false, fallback_duration)
            }
            Err(err) => return Err(CoreError::Internal(err.to_string())),
        };
        *transport = transport.wrapping_add(1);
        self.apply_track_audio_settings(track_id);
        if let PluginPlayPlan::Existing {
            advance: Some(a), ..
        } = &plan
        {
            self.record_transition(&a.previous.path, a.previous.track_id, a.count_as_play);
        }
        {
            let mut state = self.lock_state();
            let selected = match plan {
                PluginPlayPlan::New {
                    mut queue,
                    index,
                    solo,
                } => {
                    if queue[index].duration_ms == 0 {
                        queue[index].duration_ms = duration_ms;
                    }
                    state.radio = QueueRadio {
                        solo,
                        ..QueueRadio::default()
                    };
                    if state.shuffle {
                        state.original_queue = queue.clone();
                        let selected =
                            shuffle_preserving_current(&mut queue, Some(index), entropy_seed());
                        state.queue = queue;
                        selected
                    } else {
                        state.original_queue.clear();
                        state.queue = queue;
                        Some(index)
                    }
                }
                PluginPlayPlan::Insert(mut item) => {
                    if item.duration_ms == 0 {
                        item.duration_ms = duration_ms;
                    }
                    let item = *item;
                    state.radio.solo |= state.queue.is_empty();
                    state.radio.cursor = None;
                    state.radio.local_pool.clear();
                    let index = state.queue_index.map_or(0, |index| index + 1);
                    if state.shuffle {
                        let anchor = state.current_item().map(|item| item.entry_id.clone());
                        let original_index = anchor
                            .as_ref()
                            .and_then(|id| {
                                state
                                    .original_queue
                                    .iter()
                                    .position(|row| &row.entry_id == id)
                            })
                            .map_or(0, |index| index + 1);
                        state.original_queue.insert(original_index, item.clone());
                    }
                    state.queue.insert(index, item);
                    Some(index)
                }
                PluginPlayPlan::Existing { index, .. } => {
                    if state.queue[index].duration_ms == 0 {
                        state.queue[index].duration_ms = duration_ms;
                    }
                    Some(index)
                }
            };
            state.queue_index = selected;
            state.physical_copy = physical_copy
                .zip(state.current_item())
                .map(|(mut copy, row)| {
                    copy.entry_id.clone_from(&row.entry_id);
                    copy
                });
            state.playing = playing;
            state.paused = paused;
            state.position_ms = position_ms;
            state.recovery = recovery;
            state.duration_ms = duration_ms;
            state.stream_bitrate = quality.as_ref().and_then(|q| q.bitrate);
            state.stream_mime = quality.as_ref().and_then(|q| q.mime.clone());
            state.stream_source = quality.as_ref().and_then(|q| q.source.clone());
            state.restored_pending_seek_ms = None;
        }
        // Preload local successors in the engine and warm remote successors in
        // the background without changing the commit/cancellation contract.
        self.refresh_preload();
        self.persist_session();
        Ok(self.emit_snapshot())
    }

    fn replace_queue(&self, tracks: Vec<Track>, start_index: usize) -> CoreResult<PlayerSnapshot> {
        self.replace_queue_inner(tracks, start_index, false)
    }

    fn replace_queue_inner(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        suppress_current: bool,
    ) -> CoreResult<PlayerSnapshot> {
        if tracks.is_empty() {
            return self.clear_queue_locked();
        }
        let start = start_index.min(tracks.len() - 1);
        let items: Vec<QueueItem> = tracks.iter().map(queue_item).collect();
        let first_track = tracks[start].clone();

        {
            let mut guard = self.lock_state();
            guard.radio = QueueRadio::default();
            guard.install_queue_rows(items, start);
            if suppress_current {
                guard.radio.suppressed_entry =
                    guard.current_item().map(|item| item.entry_id.clone());
            }
            guard.reset_selection(false);
        }

        self.start_track(first_track, 0)
    }

    /// Starts the selected row of the live queue without rebuilding or reshuffling it.
    pub fn play_queue_index(&self, index: usize) -> CoreResult<PlayerSnapshot> {
        let _transport = self.lock_transport();
        self.play_index(index)
    }

    /// Starts a live queue occurrence only if both its current row and unique
    /// `entry_id` still match. A stale click cannot select a shifted duplicate.
    pub fn play_queue_entry(&self, index: usize, entry_id: &str) -> CoreResult<PlayerSnapshot> {
        validate_queue_entry_id(entry_id)?;
        let _transport = self.lock_transport();
        {
            let guard = self.lock_state();
            require_queue_entry(&guard.queue, index, entry_id)?;
        }
        self.play_index_with_skip(index, None)
    }

    fn play_index(&self, index: usize) -> CoreResult<PlayerSnapshot> {
        self.play_index_with_skip(index, None)
    }

    fn play_index_with_skip(
        &self,
        index: usize,
        manual_skip: Option<RadioSkip>,
    ) -> CoreResult<PlayerSnapshot> {
        let item = {
            let mut guard = self.lock_state();
            let item = guard.queue.get(index).cloned().ok_or_else(|| {
                CoreError::InvalidArgument("La fila ya no existe en la cola".into())
            })?;
            guard.queue_index = Some(index);
            guard.reset_selection(false);
            item
        };
        let track = self.resolve_track(&item);
        self.start_track_with_skip(track, 0, manual_skip)
    }

    pub fn enqueue(&self, tracks: Vec<Track>) -> CoreResult<PlayerSnapshot> {
        self.enqueue_checked(tracks, true)
    }

    #[cfg(feature = "jam-loopback")]
    pub(crate) fn enqueue_jam_offer(&self, track: Track) -> CoreResult<PlayerSnapshot> {
        self.enqueue_checked(vec![track], false)
    }

    fn enqueue_checked(
        &self,
        tracks: Vec<Track>,
        allow_autoplay: bool,
    ) -> CoreResult<PlayerSnapshot> {
        let _transport = self.lock_queue_edit();
        if tracks.is_empty() {
            return Ok(self.snapshot());
        }
        let empty = self.lock_state().queue.is_empty();
        if empty {
            if !allow_autoplay {
                return Err(CoreError::Conflict(
                    "Start the host queue before approving requests".into(),
                ));
            }
            // "Reproducir solo esta pista" uses enqueue on an empty queue.
            return self.replace_queue_inner(tracks, 0, true);
        }

        let new_items: Vec<QueueItem> = tracks.iter().map(queue_item).collect();
        {
            let mut guard = self.lock_state();
            let from = guard.queue_index.map_or(0, |index| index + 1);
            let insert = before_radio_tail(&guard.queue, from, &guard.radio);
            guard
                .queue
                .splice(insert..insert, new_items.iter().cloned());
            if guard.shuffle {
                let current_id = guard.current_item().map(|row| row.entry_id.as_str());
                let from = guard
                    .original_queue
                    .iter()
                    .position(|row| Some(row.entry_id.as_str()) == current_id)
                    .map_or(0, |index| index + 1);
                let insert = before_radio_tail(&guard.original_queue, from, &guard.radio);
                guard.original_queue.splice(insert..insert, new_items);
            }
        }

        self.refresh_preload();
        self.persist_session();
        Ok(self.emit_snapshot())
    }

    pub fn remove_from_queue(&self, index: usize) -> CoreResult<PlayerSnapshot> {
        self.remove_queue_row(index, None)
    }

    /// Removes one occurrence only if the live row at `index` still carries
    /// the expected `entry_id`. The queue and session remain unchanged on a
    /// stale selection or persistence failure.
    pub fn remove_queue_entry(&self, index: usize, entry_id: &str) -> CoreResult<PlayerSnapshot> {
        validate_queue_entry_id(entry_id)?;
        self.remove_queue_row(index, Some(entry_id))
    }

    fn remove_queue_row(
        &self,
        index: usize,
        expected_entry_id: Option<&str>,
    ) -> CoreResult<PlayerSnapshot> {
        let _transport = self.lock_queue_edit();
        let (missing_legacy, single_row) = {
            let guard = self.lock_state();
            match guard.queue.get(index) {
                None => {
                    if expected_entry_id.is_some() {
                        return Err(stale_queue_entry_error());
                    }
                    (true, false)
                }
                Some(item) => {
                    if expected_entry_id.is_some_and(|entry_id| item.entry_id != entry_id) {
                        return Err(stale_queue_entry_error());
                    }
                    (false, guard.queue.len() == 1)
                }
            }
        };
        if missing_legacy {
            return Ok(self.snapshot());
        }
        if single_row {
            return self.clear_queue_locked();
        }

        let live_pos = self.live_audio_position();
        let candidate = {
            let guard = self.lock_state();
            let removed = guard.queue[index].clone();
            let res = remove_queue_index(guard.queue.clone(), guard.queue_index, index);
            let mut original_queue = guard.original_queue.clone();
            if !original_queue.is_empty() {
                if let Some(pos) = original_queue
                    .iter()
                    .position(|item| same_queue_item(item, &removed))
                {
                    original_queue.remove(pos);
                }
            }
            let mut radio_entries = guard.radio.entries.clone();
            radio_entries.remove(&removed.entry_id);
            (
                res.queue,
                original_queue,
                res.queue_index,
                radio_entries,
                res.removed_current,
                res.play_index,
                guard.playing,
                guard.paused,
                guard.position_ms,
                guard.shuffle,
                guard.loop_mode,
                guard.sleep_timer_mode,
                guard.sleep_timer_deadline,
            )
        };
        let (
            queue,
            original_queue,
            queue_index,
            radio_entries,
            removed_current,
            play_index,
            was_playing,
            paused,
            position_ms,
            shuffle,
            loop_mode,
            sleep_timer_mode,
            sleep_timer_deadline,
        ) = candidate;
        let has_current = queue_index.is_some_and(|idx| queue.get(idx).is_some());
        let payload = self.candidate_session_payload(
            SessionWriteView {
                queue: &queue,
                original_queue: &original_queue,
                queue_index,
                shuffle,
                loop_mode,
                playing: if removed_current { false } else { was_playing },
                paused: if removed_current {
                    paused && has_current
                } else {
                    paused
                },
                position_ms: if removed_current { 0 } else { position_ms },
                sleep_timer_mode,
                sleep_timer_deadline_unix_ms: persisted_sleep_deadline(sleep_timer_deadline),
            },
            if removed_current { None } else { live_pos },
        );
        self.apply_session_payload(payload)?;

        enum Action {
            PlayNext(Box<QueueItem>),
            Stopped,
            Updated,
        }
        let action = {
            let mut guard = self.lock_state();
            guard.queue = queue;
            guard.original_queue = original_queue;
            guard.queue_index = queue_index;
            guard.radio.entries = radio_entries;
            if removed_current {
                guard.reset_selection(paused);
                if let Some(play_idx) = play_index.filter(|_| was_playing && !paused) {
                    Action::PlayNext(Box::new(guard.queue[play_idx].clone()))
                } else {
                    Action::Stopped
                }
            } else {
                Action::Updated
            }
        };
        match action {
            Action::PlayNext(item) => {
                let track = self.resolve_track(&item);
                self.start_track(track, 0)
            }
            Action::Stopped => self.finish_stop(),
            Action::Updated => {
                self.refresh_preload();
                Ok(self.emit_snapshot())
            }
        }
    }

    pub fn move_in_queue(&self, from: usize, to: usize) -> CoreResult<PlayerSnapshot> {
        self.move_queue_row(from, to, None, None)
    }

    /// Moves one occurrence only if the live row still matches `entry_id`.
    /// The persisted queue is confirmed before memory is updated.
    pub fn move_queue_entry(
        &self,
        from: usize,
        entry_id: &str,
        to: usize,
    ) -> CoreResult<PlayerSnapshot> {
        validate_queue_entry_id(entry_id)?;
        self.move_queue_row(from, to, Some(entry_id), None)
    }

    /// Guard both ends of an explicitly selected queue move. They must still
    /// refer to the rendered occurrences when the transport lock is acquired.
    pub fn move_queue_entries(
        &self,
        from: usize,
        entry_id: &str,
        to: usize,
        target_entry_id: &str,
    ) -> CoreResult<PlayerSnapshot> {
        validate_queue_entry_id(entry_id)?;
        validate_queue_entry_id(target_entry_id)?;
        self.move_queue_row(from, to, Some(entry_id), Some(target_entry_id))
    }

    fn move_queue_row(
        &self,
        from: usize,
        to: usize,
        expected_entry_id: Option<&str>,
        target_entry_id: Option<&str>,
    ) -> CoreResult<PlayerSnapshot> {
        let _transport = self.lock_queue_edit();
        let proceed = {
            let guard = self.lock_state();
            if target_entry_id.is_some_and(|expected| {
                guard
                    .queue
                    .get(to)
                    .is_none_or(|item| item.entry_id != expected)
            }) {
                return Err(stale_queue_entry_error());
            }
            match guard.queue.get(from) {
                None => {
                    if expected_entry_id.is_some() {
                        return Err(stale_queue_entry_error());
                    }
                    false
                }
                Some(item) => {
                    if expected_entry_id.is_some_and(|entry_id| item.entry_id != entry_id) {
                        return Err(stale_queue_entry_error());
                    }
                    if to >= guard.queue.len() {
                        if expected_entry_id.is_some() {
                            return Err(CoreError::Conflict(
                                "La cola cambió; el destino de la fila ya no está disponible"
                                    .into(),
                            ));
                        }
                        false
                    } else {
                        from != to
                    }
                }
            }
        };
        if !proceed {
            return Ok(self.snapshot());
        }

        let live_pos = self.live_audio_position();
        let candidate = {
            let guard = self.lock_state();
            let res = move_queue_index(guard.queue.clone(), guard.queue_index, from, to);
            let mut original_queue = guard.original_queue.clone();
            let mut radio_entries = guard.radio.entries.clone();
            if res.changed {
                let moved = res.queue[to].clone();
                radio_entries.remove(&moved.entry_id);
                if !original_queue.is_empty() {
                    let neighbor = to
                        .checked_sub(1)
                        .and_then(|idx| res.queue.get(idx))
                        .cloned();
                    if let Some(old_pos) = original_queue
                        .iter()
                        .position(|item| same_queue_item(item, &moved))
                    {
                        original_queue.remove(old_pos);
                    }
                    let insert_at = neighbor
                        .and_then(|neighbor| {
                            original_queue
                                .iter()
                                .position(|item| same_queue_item(item, &neighbor))
                                .map(|idx| idx + 1)
                        })
                        .unwrap_or(0);
                    original_queue.insert(insert_at, moved);
                }
            }
            (
                res.changed,
                res.queue,
                original_queue,
                res.queue_index,
                radio_entries,
                guard.shuffle,
                guard.loop_mode,
                guard.playing,
                guard.paused,
                guard.position_ms,
                guard.sleep_timer_mode,
                guard.sleep_timer_deadline,
            )
        };
        let (
            changed,
            queue,
            original_queue,
            queue_index,
            radio_entries,
            shuffle,
            loop_mode,
            playing,
            paused,
            position_ms,
            sleep_timer_mode,
            sleep_timer_deadline,
        ) = candidate;
        if !changed {
            return Ok(self.snapshot());
        }
        let payload = self.candidate_session_payload(
            SessionWriteView {
                queue: &queue,
                original_queue: &original_queue,
                queue_index,
                shuffle,
                loop_mode,
                playing,
                paused,
                position_ms,
                sleep_timer_mode,
                sleep_timer_deadline_unix_ms: persisted_sleep_deadline(sleep_timer_deadline),
            },
            live_pos,
        );
        self.apply_session_payload(payload)?;
        {
            let mut guard = self.lock_state();
            guard.queue = queue;
            guard.original_queue = original_queue;
            guard.queue_index = queue_index;
            guard.radio.entries = radio_entries;
        }
        self.refresh_preload();
        Ok(self.emit_snapshot())
    }

    pub fn clear_queue(&self) -> CoreResult<PlayerSnapshot> {
        let _transport = self.lock_transport();
        self.clear_queue_locked()
    }

    /// Keeps the selected occurrence without seeking, stopping, or restarting
    /// its audio. The queue and snapshot in the reply describe the same edit.
    pub fn clear_queue_except_current(&self) -> CoreResult<(PlayerSnapshot, Vec<QueueItem>)> {
        self.clear_queue_except_current_checked(None)
    }

    /// Keeps the selected occurrence only when it still matches `entry_id`.
    /// A stale duplicate or changed selection leaves audio, queue and session
    /// untouched.
    pub fn clear_queue_except_entry(
        &self,
        entry_id: &str,
    ) -> CoreResult<(PlayerSnapshot, Vec<QueueItem>)> {
        validate_queue_entry_id(entry_id)?;
        self.clear_queue_except_current_checked(Some(entry_id))
    }

    fn clear_queue_except_current_checked(
        &self,
        expected_entry_id: Option<&str>,
    ) -> CoreResult<(PlayerSnapshot, Vec<QueueItem>)> {
        let _transport = self.lock_queue_edit();
        let (current, unchanged) = {
            let state = self.lock_state();
            let current = state.current_item().cloned();
            let expected_original = if state.shuffle {
                current.as_slice()
            } else {
                &[]
            };
            let unchanged = state.queue.len() == current.as_slice().len()
                && state.original_queue.as_slice() == expected_original;
            (current, unchanged)
        };
        if let Some(expected_entry_id) = expected_entry_id {
            let Some(current) = current.as_ref() else {
                return Err(stale_queue_entry_error());
            };
            if current.entry_id != expected_entry_id {
                return Err(stale_queue_entry_error());
            }
        }
        if unchanged {
            if let Some(row) = &current {
                self.persist_session_with_prune(true)?;
                self.lock_state().radio.suppressed_entry = Some(row.entry_id.clone());
                self.invalidate_queue_extension();
            } else {
                self.remove_saved_session()?;
            }
            return Ok((self.snapshot(), current.into_iter().collect()));
        }

        // We own the Player transport, but the audio worker can promote its
        // next decoder independently. Do not wait for an EOF callback under
        // this lock: the worker either cancels its preload or rejects the edit.
        if !self
            .inner
            .audio
            .discard_uncommitted_preload()
            .map_err(|err| CoreError::Internal(err.to_string()))?
        {
            return Err(CoreError::Conflict(
                "La canción está cambiando. Vuelve a vaciar la cola cuando termine la transición."
                    .into(),
            ));
        }
        let Some(current) = current else {
            return self
                .clear_queue_locked()
                .map(|snapshot| (snapshot, Vec::new()));
        };

        // Commit the projected queue first, so an I/O error leaves the old
        // queue visible and the same action can be retried.
        if let Err(error) = self.persist_session_with_prune(true) {
            self.refresh_preload();
            return Err(error);
        }
        {
            let mut state = self.lock_state();
            state.radio = QueueRadio {
                suppressed_entry: Some(current.entry_id.clone()),
                ..QueueRadio::default()
            };
            state.queue = vec![current.clone()];
            state.queue_index = Some(0);
            state.original_queue = if state.shuffle {
                vec![current.clone()]
            } else {
                Vec::new()
            };
        }
        // Repeat modes may now preload the retained song, never a removed row.
        self.refresh_preload();
        Ok((self.emit_snapshot(), vec![current]))
    }

    fn clear_queue_locked(&self) -> CoreResult<PlayerSnapshot> {
        self.remove_saved_session()?;
        {
            let mut guard = self.lock_state();
            guard.radio = QueueRadio::default();
            guard.queue.clear();
            guard.original_queue.clear();
            guard.queue_index = None;
            guard.reset_selection(false);
        }
        self.finish_stop()
    }

    fn remove_saved_session(&self) -> CoreResult<()> {
        match fs::remove_file(self.inner.paths.session_path()) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(CoreError::Internal(format!(
                "Could not clear session: {err}"
            ))),
        }
    }

    pub fn restore_session(&self) -> CoreResult<PlayerSnapshot> {
        let _transport = self.lock_transport();
        let path = self.inner.paths.session_path();
        if !path.is_file() {
            return Ok(self.snapshot());
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            return Ok(self.snapshot());
        };
        let Ok(stored) = serde_json::from_str::<PersistedSession>(&raw) else {
            log::warn!(
                "[Player] Corrupt session file at {}; ignoring",
                path.display()
            );
            return Ok(self.snapshot());
        };
        let restored_sleep =
            restore_sleep_schedule(stored.sleep_timer_mode, stored.sleep_timer_deadline_unix_ms);

        if stored.current_path.trim().is_empty() || !session_item_restorable(&stored.current_path) {
            return Ok(self.snapshot());
        }

        let current_key = queue_path_key(&stored.current_path);
        let session_only = self.session_only_sources();
        let dropped_current = is_session_only_uri(&stored.current_path, &session_only);
        let mut queue = Vec::new();
        let mut restored_idx = None;
        let mut first_match = None;
        let mut fallback = None;
        for (raw_idx, item) in stored.queue.into_iter().enumerate() {
            if item.path.trim().is_empty()
                || !session_item_restorable(&item.path)
                || is_session_only_uri(&item.path, &session_only)
            {
                continue;
            }
            if raw_idx >= stored.queue_index {
                fallback.get_or_insert(queue.len());
            }
            if queue_path_key(&item.path) == current_key {
                first_match.get_or_insert(queue.len());
                // The stored index is relative to the unfiltered snapshot.
                // Prefer that occurrence instead of the first duplicate path.
                if raw_idx == stored.queue_index {
                    restored_idx = Some(queue.len());
                }
            }
            queue.push(item);
        }
        let restored_idx = if dropped_current {
            fallback.or_else(|| queue.len().checked_sub(1))
        } else {
            restored_idx.or(first_match)
        };
        let Some(restored_idx) = restored_idx else {
            return Ok(self.snapshot());
        };
        let mut original_queue = if stored.shuffle {
            stored
                .original_queue
                .into_iter()
                .filter(|item| !is_session_only_uri(&item.path, &session_only))
                .collect()
        } else {
            Vec::new()
        };
        restore_queue_entry_ids(&mut queue, &mut original_queue);
        let original_queue = if stored.shuffle {
            original_order_for(&queue, &original_queue)
        } else {
            Vec::new()
        };
        let current_item = queue[restored_idx].clone();
        let clamped_pos = if dropped_current {
            0
        } else {
            clamp_restored_position(stored.position_ms, current_item.duration_ms)
        };

        {
            let mut guard = self.lock_state();
            guard.radio = QueueRadio::default();
            guard.queue = queue;
            guard.original_queue = original_queue;
            guard.queue_index = Some(restored_idx);
            guard.shuffle = stored.shuffle;
            guard.loop_mode = stored.loop_mode;
            guard.playing = false;
            guard.paused = true;
            guard.position_ms = clamped_pos;
            guard.duration_ms = current_item.duration_ms;
            guard.restored_pending_seek_ms = Some((current_item.path.clone(), clamped_pos));
            if let Err(error) =
                self.apply_sleep_timer(&mut guard, restored_sleep.0, restored_sleep.1)
            {
                log::warn!("[Player] Could not restore sleep timer: {error}");
            }
        }

        let track = self.resolve_track(&current_item);
        let _ = self.inner.audio.set_restored_track(track, clamped_pos);
        Ok(self.emit_snapshot())
    }

    pub fn sync_now_playing(&self, device: &str) -> SyncNowPlaying {
        let snap = self.snapshot();
        let title = (!snap.title.trim().is_empty()).then_some(snap.title);
        let artist = (!snap.artist.trim().is_empty()).then_some(snap.artist);
        let album = (!snap.album.trim().is_empty()).then_some(snap.album);
        SyncNowPlaying {
            device: device.to_string(),
            is_playing: snap.playing && !snap.paused,
            is_paused: snap.paused && title.is_some(),
            title,
            artist,
            album,
            position_ms: snap.position_ms,
            duration_ms: snap.duration_ms,
            updated_at: 0,
        }
    }

    pub fn apply_sync_control(&self, cmd: SyncControlCommand) -> CoreResult<PlayerSnapshot> {
        match cmd.action.as_str() {
            "toggle" => self.dispatch(PlayerCommand::Toggle),
            "play" => {
                let is_playing = {
                    let guard = self.lock_state();
                    guard.playing && !guard.paused
                };
                if is_playing {
                    Ok(self.snapshot())
                } else {
                    self.dispatch(PlayerCommand::Resume)
                }
            }
            "pause" => {
                let is_playing = {
                    let guard = self.lock_state();
                    guard.playing && !guard.paused
                };
                if is_playing {
                    self.dispatch(PlayerCommand::Pause)
                } else {
                    Ok(self.snapshot())
                }
            }
            "stop" => self.dispatch(PlayerCommand::Stop),
            "next" => self.dispatch(PlayerCommand::Next),
            "previous" => self.dispatch(PlayerCommand::Previous),
            "seek" => {
                let position_ms = cmd.position_ms.ok_or_else(|| {
                    CoreError::InvalidArgument("seek command requires position_ms".into())
                })?;
                self.dispatch(PlayerCommand::Seek { position_ms })
            }
            "volume" => {
                let volume = cmd.volume.ok_or_else(|| {
                    CoreError::InvalidArgument("volume command requires volume".into())
                })?;
                self.dispatch(PlayerCommand::SetVolume { volume })
            }
            "play-track" => {
                let path = cmd.source_path.ok_or_else(|| {
                    CoreError::InvalidArgument("play-track command requires source_path".into())
                })?;
                let track = self
                    .inner
                    .db
                    .get_track_by_path(&path)
                    .map_err(CoreError::from)?
                    .ok_or_else(|| {
                        CoreError::NotFound(format!("Track path not in library: {path}"))
                    })?;
                self.play_queue(vec![track], 0)
            }
            other => Err(CoreError::InvalidArgument(format!(
                "Unknown sync control action '{other}'"
            ))),
        }
    }

    /// Handles natural EOF from the engine or a simulated EOF in headless tests.
    pub fn handle_eof(&self) -> CoreResult<PlayerSnapshot> {
        self.handle_engine_eof(self.inner.audio.transport_epoch(), TransportEnd::Eof)
    }

    fn handle_engine_eof(&self, epoch: u64, end: TransportEnd) -> CoreResult<PlayerSnapshot> {
        let mut transport = self.transport_guard();
        loop {
            // An old notice must not cancel a newer open before being discarded.
            if epoch != self.inner.audio.transport_epoch() {
                return Ok(self.snapshot());
            }
            *transport = transport.wrapping_add(1);
            let generation = *transport;
            self.lock_state().terminal_owner = Some(generation);
            let result = self.handle_current_eof(epoch, end, transport);
            transport = self.transport_guard();
            let mut state = self.lock_state();
            if result.is_err()
                && self.inner.audio.transport_epoch() == epoch
                && state.terminal_owner == Some(*transport)
                && generation != *transport
                && state.playing
                && !state.paused
            {
                // Policy changed during provider I/O. Plan from the edited queue.
                drop(state);
                continue;
            }
            if state.terminal_owner == Some(generation) {
                state.terminal_owner = None;
                // A superseding click may still be preparing audio. If it
                // fails, do not leave an exhausted decoder painted as playing.
                let interrupted = result.is_err() && state.playing && !state.paused;
                drop(state);
                if interrupted && self.inner.audio.acknowledge_terminal(epoch) {
                    self.lock_state().playing = false;
                    self.emit_snapshot();
                }
            }
            return result;
        }
    }

    fn handle_current_eof(
        &self,
        epoch: u64,
        end: TransportEnd,
        transport: MutexGuard<'_, u64>,
    ) -> CoreResult<PlayerSnapshot> {
        if end == TransportEnd::DecodeError {
            let mut state = self.lock_state();
            let Some((index, item)) = state.queue_index.zip(state.current_item().cloned()) else {
                return Ok(state.snapshot_with_position(None));
            };
            if !state.playing || state.paused {
                return Ok(state.snapshot_with_position(None));
            }
            if state.sleep_timer_mode == SleepTimerMode::EndOfTrack {
                state.cancel_sleep_watcher();
                state.sleep_timer_mode = SleepTimerMode::Off;
                drop(state);
                return self.stop();
            }
            let recovery = state.recovery;
            let fallback_pos = state.position_ms;
            drop(state);
            let remote = parse_plugin_uri(&self.resolve_track(&item).path).is_some();
            if !remote {
                // A decode failure on a local file keeps the previous local-only policy.
                let next = {
                    let state = self.lock_state();
                    (state.loop_mode != LoopMode::One)
                        .then(|| state.queue.get(index + 1))
                        .flatten()
                        .filter(|row| parse_plugin_uri(&row.path).is_none())
                        .map(|_| index + 1)
                };
                self.warn_failed_row(&item, next.is_some());
                return if let Some(next) = next {
                    self.play_index(next)
                } else {
                    self.stop()
                };
            }
            let position_ms = self
                .inner
                .audio
                .get_state()
                .ok()
                .filter(|s| s.current_track.is_some())
                .map_or(fallback_pos, |s| s.position_ms);
            let transition = RemoteTransition::new(*transport, epoch, true);
            drop(transport);
            return self.run_remote_transition(
                transition,
                index,
                item.entry_id,
                TransitionStart::Decode {
                    position_ms,
                    recovery,
                },
            );
        }
        self.advance_next(false, transport)
    }

    fn pause(&self) -> CoreResult<PlayerSnapshot> {
        {
            let state = self.lock_state();
            if !state.playing {
                return Ok(state.snapshot_with_position(None));
            }
        }
        let engine_has_track = self
            .inner
            .audio
            .get_state()
            .ok()
            .is_some_and(|st| st.current_track.is_some());
        let engine_pos = self
            .inner
            .audio
            .pause()
            .ok()
            .filter(|_| engine_has_track)
            .map(|st| st.position_ms);

        {
            let mut guard = self.lock_state();
            if guard.current_item().is_some() {
                guard.playing = false;
                guard.paused = true;
                if let Some(pos) = engine_pos {
                    guard.position_ms = pos;
                }
            } else {
                guard.playing = false;
                guard.paused = false;
                guard.position_ms = 0;
            }
        }
        self.invalidate_queue_extension();
        self.persist_session();
        Ok(self.emit_snapshot())
    }

    fn resume(&self) -> CoreResult<PlayerSnapshot> {
        let pending_start = {
            let mut guard = self.lock_state();
            let Some(item) = guard.current_item().cloned() else {
                return Ok(guard.snapshot_with_position(Some(guard.position_ms)));
            };
            if let Some((path, pos_ms)) = guard.restored_pending_seek_ms.take() {
                if queue_path_key(&path) == queue_path_key(&item.path) {
                    Some((item, pos_ms))
                } else {
                    Some((item, 0))
                }
            } else {
                None
            }
        };

        if let Some((item, seek_ms)) = pending_start {
            let track = self.resolve_track(&item);
            return self.start_track(track, seek_ms);
        }

        let engine_has_track = self
            .inner
            .audio
            .get_state()
            .ok()
            .is_some_and(|st| st.current_track.is_some());

        if engine_has_track {
            let state = self
                .inner
                .audio
                .resume()
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            if state.current_track.is_some() {
                {
                    let mut guard = self.lock_state();
                    guard.playing = true;
                    guard.paused = false;
                    guard.position_ms = state.position_ms;
                }
                self.refresh_preload();
                self.persist_session();
                return Ok(self.emit_snapshot());
            }
        }

        let (current_item, resume_ms) = {
            let guard = self.lock_state();
            let resume = if guard.position_ms > 0
                && (guard.duration_ms == 0 || guard.position_ms < guard.duration_ms)
            {
                guard.position_ms
            } else {
                0
            };
            (guard.current_item().cloned(), resume)
        };
        if let Some(item) = current_item {
            let track = self.resolve_track(&item);
            return self.start_track(track, resume_ms);
        }

        Ok(self.snapshot())
    }

    fn stop(&self) -> CoreResult<PlayerSnapshot> {
        self.lock_state().reset_selection(false);
        self.finish_stop()
    }

    fn finish_stop(&self) -> CoreResult<PlayerSnapshot> {
        self.invalidate_queue_extension();
        let _ = self.inner.audio.stop();
        let _ = self.inner.audio.preload_next(None);
        self.schedule_plugin_prefetch(None);
        self.persist_session();
        Ok(self.emit_snapshot())
    }

    /// Manual skips and natural ends share the same serialized transition. A
    /// gapless promotion has already happened on the audio worker, so adopt it
    /// without restarting the decoder when the row still exists.
    fn advance_next(
        &self,
        manual: bool,
        transport: MutexGuard<'_, u64>,
    ) -> CoreResult<PlayerSnapshot> {
        let audio = self.inner.audio.get_state().ok();
        let promoted = audio.as_ref().filter(|st| !manual && st.is_playing);
        if promoted.is_some_and(|st| st.current_track.is_none()) {
            return Ok(self.snapshot());
        }
        let (previous, plan, count_as_play) = {
            let state = self.lock_state();
            let Some((idx, current)) = state.queue_index.zip(state.current_item()) else {
                return Ok(state.snapshot_with_position(None));
            };
            if !manual && (!state.playing || state.paused) {
                return Ok(state.snapshot_with_position(None));
            }
            let plan = plan_next(
                manual,
                state.sleep_timer_mode,
                idx,
                state.queue.len(),
                state.loop_mode,
            );
            let active = audio.as_ref().filter(|st| st.current_track.is_some());
            let position = active.map_or(state.position_ms, |st| st.position_ms);
            let duration = active
                .filter(|st| st.duration_ms > 0)
                .map_or(state.duration_ms, |st| st.duration_ms);
            let threshold = if duration == 0 {
                30_000
            } else {
                (duration as f64 * 0.3) as u64
            };
            (current.clone(), plan, !manual || position >= threshold)
        };

        let record = || self.record_transition(&previous.path, previous.track_id, count_as_play);

        if plan == NextPlan::SleepStop {
            let mut state = self.lock_state();
            state.cancel_sleep_watcher();
            state.sleep_timer_mode = SleepTimerMode::Off;
        } else if let Some(st) = promoted {
            if let Some(track) = &st.current_track {
                if self.adopt_promotion(track, st.position_ms) {
                    record();
                    self.inner
                        .audio
                        .set_equalizer(self.equalizer_for_current_track());
                    self.refresh_preload();
                    self.persist_session();
                    return Ok(self.emit_snapshot());
                }
            }
        }

        match plan {
            NextPlan::SleepStop | NextPlan::Stop => {
                record();
                self.stop()
            }
            NextPlan::Play { index } => {
                let manual_skip = if manual {
                    self.inner.audio.capture_radio_skip(&previous.entry_id)
                } else {
                    None
                };
                self.play_next_index(
                    index,
                    transport,
                    !manual,
                    Some(Box::new(PluginAdvance {
                        previous,
                        count_as_play,
                        manual_skip,
                    })),
                )
            }
        }
    }

    fn record_transition(&self, track_path: &str, track_id: i64, count_as_play: bool) {
        if track_id > 0 {
            match self
                .inner
                .db
                .record_playback_outcome(track_id, Some(track_path), count_as_play)
            {
                Ok(true) => self
                    .inner
                    .sink
                    .emit(CoreEvent::TrackStatisticsChanged { track_id }),
                Ok(false) => {}
                Err(err) => {
                    log::warn!("[Player] Could not record statistics for track {track_id}: {err}")
                }
            }
        }
    }

    fn play_next_index(
        &self,
        index: usize,
        transport: MutexGuard<'_, u64>,
        terminal: bool,
        advance: Option<Box<PluginAdvance>>,
    ) -> CoreResult<PlayerSnapshot> {
        let item =
            self.lock_state().queue.get(index).cloned().ok_or_else(|| {
                CoreError::InvalidArgument("La fila ya no existe en la cola".into())
            })?;
        if parse_plugin_uri(&self.resolve_track(&item).path).is_none() {
            let manual_skip = advance.as_ref().and_then(|a| a.manual_skip);
            if let Some(a) = advance {
                self.record_transition(&a.previous.path, a.previous.track_id, a.count_as_play);
            }
            return self.play_index_with_skip(index, manual_skip);
        }
        let mut transition =
            RemoteTransition::new(*transport, self.inner.audio.transport_epoch(), terminal);
        transition.terminal |= self.inner.audio.is_terminal_epoch(transition.epoch);
        transition.advance = advance;
        drop(transport);
        self.run_remote_transition(transition, index, item.entry_id, TransitionStart::Open)
    }

    fn adopt_promotion(&self, incoming: &Track, position_ms: u64) -> bool {
        // The engine has already promoted a physical file. The logical occurrence
        // being preloaded may still be a provider URI; check that exact map outside
        // the state lock, before considering another occurrence of the same file.
        let expected = {
            let state = self.lock_state();
            state
                .preload_item(true, 0)
                .filter(|row| parse_plugin_uri(&row.path).is_some())
                .cloned()
        };
        let mapped = expected.filter(|row| {
            self.resolve_plugin_local_track(&row.path)
                .is_some_and(|local| local.id == incoming.id && local.path == incoming.path)
        });
        let mut state = self.lock_state();
        let mapped_index = mapped.as_ref().and_then(|expected| {
            let idx = preload_index(
                state.queue_index,
                state.queue.len(),
                state.loop_mode,
                true,
                0,
                state.sleep_timer_mode,
            )?;
            (state.queue[idx].entry_id == expected.entry_id).then_some(idx)
        });
        let paths: Vec<_> = state.queue.iter().map(|row| row.path.as_str()).collect();
        let Some(idx) = mapped_index.or_else(|| {
            resolve_queue_advance(&incoming.path, &paths, state.queue_index, state.loop_mode)
        }) else {
            // The preloaded row was removed before the callback. Use the
            // normal plan rather than relabelling audio as the old selection.
            return false;
        };
        state.queue_index = Some(idx);
        state.bind_physical_copy(incoming);
        state.recovery = RecoveryState::default();
        state.playing = true;
        state.paused = false;
        state.position_ms = position_ms;
        state.duration_ms = if incoming.duration_ms > 0 {
            incoming.duration_ms
        } else {
            state.queue[idx].duration_ms
        };
        // Gapless promotion only preloads local files; drop the remote stream's label.
        state.stream_bitrate = None;
        state.stream_mime = None;
        state.stream_source = None;
        state.restored_pending_seek_ms = None;
        true
    }

    fn previous(&self) -> CoreResult<PlayerSnapshot> {
        let live_pos = self.live_audio_position();
        let plan = {
            let guard = self.lock_state();
            let Some(plan) = Self::previous_plan(&guard, live_pos) else {
                return Ok(guard.snapshot_with_position(Some(guard.position_ms)));
            };
            plan
        };

        match plan {
            PrevPlan::Restart => self.seek(0),
            PrevPlan::Play { index } => self.play_index(index),
        }
    }

    fn previous_plan(state: &PlayerState, live_pos: Option<u64>) -> Option<PrevPlan> {
        let idx = state.queue_index?;
        let pos = if state.playing && !state.paused {
            live_pos.unwrap_or(state.position_ms)
        } else {
            state.position_ms
        };
        Some(plan_prev(pos, idx, state.queue.len(), state.loop_mode))
    }

    fn seek(&self, position_ms: u64) -> CoreResult<PlayerSnapshot> {
        let clamped = {
            let guard = self.lock_state();
            if guard.current_item().is_none() {
                return Ok(guard.snapshot_with_position(None));
            }
            let dur = guard.duration_ms;
            if dur > 0 {
                position_ms.min(dur)
            } else {
                position_ms
            }
        };

        // Do not report a position the engine could not reach
        // (e.g. a non-seekable sequential HTTP stream).
        let reached = self
            .inner
            .audio
            .seek(clamped)
            .map_err(|err| CoreError::Internal(err.to_string()))?;

        {
            let mut guard = self.lock_state();
            // Restored rows have no open decoder. An active/paused decoder can
            // return a nearby frame rather than the exact requested time.
            if let Some((_, pending)) = &mut guard.restored_pending_seek_ms {
                *pending = clamped;
                guard.position_ms = clamped;
            } else if reached.current_track.is_some() && (guard.playing || guard.paused) {
                guard.position_ms = reached.position_ms;
            } else {
                guard.position_ms = clamped;
            }
        }
        // A seek discards the engine's committed transition, so rebuild the
        // preload or the track ends with a hard gap instead of a crossfade.
        self.refresh_preload();
        let _ = self.inner.seek_session_tx.send(());
        Ok(self.emit_snapshot())
    }

    fn set_volume(&self, volume: f32) -> CoreResult<PlayerSnapshot> {
        let clamped = sanitize_volume(volume);
        let updated = self.inner.settings.patch(SettingsPatch {
            volume: Some(clamped),
            ..Default::default()
        })?;
        let clamped = updated.playback_volume();
        let _ = self.inner.audio.set_volume(clamped);
        {
            let mut guard = self.lock_state();
            guard.volume = clamped;
        }
        Ok(self.emit_snapshot())
    }

    fn set_shuffle(&self, enabled: bool) -> CoreResult<PlayerSnapshot> {
        {
            let mut state = self.lock_state();
            if state.shuffle == enabled {
                drop(state);
                return Ok(self.snapshot());
            }
            state.shuffle = enabled;
            if enabled {
                state.original_queue = state.queue.clone();
                let current = state.queue_index;
                state.queue_index =
                    shuffle_preserving_current(&mut state.queue, current, entropy_seed());
            } else {
                let current = state.current_item().cloned();
                state.queue = original_order_for(&state.queue, &state.original_queue);
                state.original_queue.clear();
                state.queue_index = current.and_then(|item| {
                    state
                        .queue
                        .iter()
                        .position(|row| same_queue_item(row, &item))
                });
            }
        }
        self.refresh_preload();
        self.persist_session();
        Ok(self.emit_snapshot())
    }

    fn set_loop_mode(&self, mode: LoopMode) -> CoreResult<PlayerSnapshot> {
        {
            let mut guard = self.lock_state();
            guard.loop_mode = mode;
        }
        self.refresh_preload();
        self.persist_session();
        Ok(self.emit_snapshot())
    }

    fn set_sleep_timer(&self, mode: SleepTimerMode) -> CoreResult<PlayerSnapshot> {
        {
            let mut guard = self.lock_state();
            self.apply_sleep_timer(&mut guard, mode, None)?;
        }
        self.refresh_preload();
        self.persist_session();
        Ok(self.emit_snapshot())
    }

    fn apply_sleep_timer(
        &self,
        guard: &mut PlayerState,
        mode: SleepTimerMode,
        restored_deadline: Option<Instant>,
    ) -> CoreResult<()> {
        guard.cancel_sleep_watcher();
        match mode {
            SleepTimerMode::Off | SleepTimerMode::Minutes(0) => {
                guard.sleep_timer_mode = SleepTimerMode::Off;
            }
            SleepTimerMode::EndOfTrack => {
                guard.sleep_timer_mode = SleepTimerMode::EndOfTrack;
            }
            SleepTimerMode::Minutes(minutes) => {
                let duration = Duration::from_secs(u64::from(minutes) * 60);
                let deadline = restored_deadline.unwrap_or_else(|| Instant::now() + duration);
                let remaining = deadline.saturating_duration_since(Instant::now());
                let generation = guard.sleep_generation;
                guard.sleep_timer_mode = SleepTimerMode::Minutes(minutes);
                guard.sleep_timer_deadline = Some(deadline);
                let (cancel_tx, cancel_rx) = mpsc::channel();
                guard.sleep_cancel_tx = Some(cancel_tx);
                let weak = Arc::downgrade(&self.inner);
                let watcher = std::thread::Builder::new()
                    .name("ciacco-sleep-timer".into())
                    .spawn(move || {
                        if cancel_rx.recv_timeout(remaining) == Err(mpsc::RecvTimeoutError::Timeout)
                        {
                            if let Some(inner) = weak.upgrade() {
                                Self { inner }.expire_sleep_timer(generation);
                            }
                        }
                    });
                if let Err(err) = watcher {
                    guard.cancel_sleep_watcher();
                    guard.sleep_timer_mode = SleepTimerMode::Off;
                    return Err(CoreError::Internal(format!("Sleep timer failed: {err}")));
                }
            }
        }
        Ok(())
    }

    fn expire_sleep_timer(&self, generation: u64) {
        let _transport = self.lock_transport();
        let playing = {
            let mut guard = self.lock_state();
            if guard.sleep_generation != generation || guard.sleep_timer_deadline.is_none() {
                return;
            }
            guard.cancel_sleep_watcher();
            guard.sleep_timer_mode = SleepTimerMode::Off;
            guard.playing
        };
        self.persist_session();
        if playing {
            let _ = self.pause();
        } else {
            self.emit_snapshot();
        }
    }

    fn start_track(&self, track: Track, seek_ms: u64) -> CoreResult<PlayerSnapshot> {
        self.start_track_with_skip(track, seek_ms, None)
    }

    fn start_track_with_skip(
        &self,
        track: Track,
        seek_ms: u64,
        manual_skip: Option<RadioSkip>,
    ) -> CoreResult<PlayerSnapshot> {
        let result = self.try_start_track(track, seek_ms, manual_skip);
        if result.is_err() {
            // Resolution can fail before the engine sees the new command. Stop
            // the previous decoder and publish the actual inactive selection.
            let _ = self.stop();
        }
        result
    }

    fn resolve_playback_input(
        &self,
        mut track: Track,
        fresh: bool,
    ) -> CoreResult<(Track, Option<HttpStreamOptions>, Option<StreamQuality>)> {
        let mut http_options = None;
        let mut quality = None;
        if track.path.starts_with("plugin://") {
            let resolved_local = self.resolve_plugin_local_track(&track.path);
            if let Some(local) = resolved_local {
                track = local;
            } else {
                let internet = self.inner.settings.internet().lease()?;
                let plugins = self
                    .inner
                    .plugins
                    .lock()
                    .ok()
                    .and_then(|guard| guard.clone())
                    .ok_or_else(|| {
                        CoreError::Internal(
                            "Plugin manager unavailable for plugin:// stream".into(),
                        )
                    })?;
                self.check_remote_playback(&track.path)?;
                let preferred = preferred_plugin_stream_quality(plugins.as_ref(), &track.path);
                let resolved = plugins.resolve_playback_uri(&track.path, preferred, fresh);
                // A slow or failed provider can race with an explicit download.
                // Check once more before opening any transport URL or surfacing its error.
                if let Some(local) = self.resolve_plugin_local_track(&track.path) {
                    return Ok((local, None, None));
                }
                let resolved = resolved?;
                internet.check()?;
                self.check_remote_playback(&track.path)?;
                let normalization_gain = playback_normalization_gain(resolved.loudness_db);
                if track.duration_ms == 0 {
                    if let Some(duration_ms) = resolved.duration_ms {
                        track.duration_ms = duration_ms;
                    }
                }
                quality = Some(StreamQuality {
                    bitrate: resolved.bitrate,
                    mime: resolved.mime.clone(),
                    source: resolved.source,
                });
                track.path = resolved.url;
                http_options = Some(HttpStreamOptions {
                    headers: resolved.headers.into_iter().collect(),
                    mime_hint: resolved.mime,
                    extension_hint: None,
                    internet: Some(internet),
                    normalization_gain,
                });
            }
        }

        Ok((track, http_options, quality))
    }

    fn apply_track_audio_settings(&self, track_id: i64) {
        let cfg = self.inner.settings.get();
        let eq = self.equalizer_for_track_id(track_id);
        self.inner.audio.set_equalizer(eq);
        self.inner.audio.set_crossfade(cfg.crossfade_seconds);
        self.inner.audio.set_replay_gain_mode(cfg.replay_gain_mode);
    }

    fn try_start_track(
        &self,
        track: Track,
        seek_ms: u64,
        manual_skip: Option<RadioSkip>,
    ) -> CoreResult<PlayerSnapshot> {
        static TIMING_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let timing = *TIMING_ENABLED
            .get_or_init(|| std::env::var_os("CIACCO_QA_LOCAL_TIMING").is_some_and(|v| v == "1"));
        let t_total = timing.then(Instant::now);
        let (track, http_options, quality) = self.resolve_playback_input(track, false)?;
        let radio = self
            .lock_state()
            .current_item()
            .cloned()
            .map(|row| RadioPlayback { row, manual_skip });
        self.apply_track_audio_settings(track.id);
        let t_play = timing.then(Instant::now);
        let (playing, paused, position_ms, duration_ms) =
            match self
                .inner
                .audio
                .play_with_radio(track.clone(), http_options, radio)
            {
                Ok(mut engine_state) => {
                    if seek_ms > 0 {
                        if let Ok(seeked) = self.inner.audio.seek(seek_ms) {
                            engine_state = seeked;
                        }
                    }
                    let dur = if engine_state.duration_ms > 0 {
                        engine_state.duration_ms
                    } else {
                        track.duration_ms
                    };
                    let pos = if seek_ms > 0 {
                        engine_state.position_ms
                    } else {
                        0
                    };
                    (engine_state.is_playing, engine_state.is_paused, pos, dur)
                }
                // Headless / `enable_audio = false`: keep software queue state without hardware output.
                Err(err) if err.to_string().contains("Audio output is disabled") => {
                    let dur = track.duration_ms;
                    let pos = if dur > 0 { seek_ms.min(dur) } else { seek_ms };
                    (true, false, pos, dur)
                }
                Err(err) => return Err(CoreError::Internal(err.to_string())),
            };
        let play_ms = t_play.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0);

        {
            let mut guard = self.lock_state();
            guard.playing = playing;
            guard.paused = paused;
            guard.recovery = RecoveryState::default();
            guard.position_ms = position_ms;
            guard.duration_ms = duration_ms;
            guard.bind_physical_copy(&track);
            guard.stream_bitrate = quality.as_ref().and_then(|q| q.bitrate);
            guard.stream_mime = quality.as_ref().and_then(|q| q.mime.clone());
            guard.stream_source = quality.as_ref().and_then(|q| q.source.clone());
            if let Some(idx) = guard.queue_index {
                if let Some(item) = guard.queue.get_mut(idx) {
                    if item.duration_ms == 0 && duration_ms > 0 {
                        item.duration_ms = duration_ms;
                    }
                }
            }
        }

        let t_preload = timing.then(Instant::now);
        self.refresh_preload();
        let preload_ms = t_preload.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0);
        let t_persist = timing.then(Instant::now);
        self.persist_session();
        let persist_ms = t_persist.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0);
        let snap = self.emit_snapshot();
        if let Some(t) = t_total {
            let total_ms = t.elapsed().as_secs_f64() * 1000.0;
            eprintln!(
                "[ciacco-timing] play_ms={play_ms:.2} preload_ms={preload_ms:.2} persist_ms={persist_ms:.2} total_ms={total_ms:.2} track_id={} path={}",
                track.id, track.path
            );
        }
        Ok(snap)
    }

    fn local_bridge_plugins(&self) -> Vec<String> {
        if !self.inner.settings.internet().enabled() {
            return Vec::new();
        }
        let Some(plugins) = self
            .inner
            .plugins
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
        else {
            return Vec::new();
        };
        let Ok(list) = plugins.list_plugins() else {
            return Vec::new();
        };
        list.into_iter()
            .filter(|info| {
                info.enabled
                    && info
                        .manifest
                        .capabilities
                        .contains(&PluginCapability::Search)
                    && info
                        .manifest
                        .capabilities
                        .contains(&PluginCapability::Stream)
            })
            .map(|info| info.manifest.id)
            .collect()
    }

    fn refresh_preload(&self) {
        let cfg = self.inner.settings.get();
        let bridge_plugins = if cfg.infinite_queue {
            self.local_bridge_plugins()
        } else {
            Vec::new()
        };
        let defer_local_fill = cfg.infinite_queue && !bridge_plugins.is_empty() && {
            let state = self.lock_state();
            state
                .queue_index
                .zip(state.current_item())
                .is_some_and(|(index, current)| {
                    current.track_id > 0
                        && parse_plugin_uri(&current.path).is_none()
                        && state.allows_plugin_queue_extension(cfg.infinite_queue)
                        && state.queue.len() - index - 1 <= AUTO_RADIO_MIN_REMAINING
                        && state.queue[index + 1..]
                            .iter()
                            .all(|row| state.radio.entries.contains(&row.entry_id))
                })
        };
        if cfg.infinite_queue && !defer_local_fill {
            self.fill_local_station();
        }
        let (next_item, remote_next_item) = {
            let guard = self.lock_state();
            let next_item = guard
                .preload_item(cfg.gapless_playback, cfg.crossfade_seconds)
                .cloned();
            let current_idx = guard.queue_index;
            let remote_next_item = preload_index(
                guard.queue_index,
                guard.queue.len(),
                guard.loop_mode,
                true,
                0,
                guard.sleep_timer_mode,
            )
            .filter(|idx| Some(*idx) != current_idx)
            .and_then(|idx| guard.queue.get(idx))
            // A recommended successor resolves on demand. Speculatively
            // opening it would compete with the stream currently playing.
            .filter(|row| !guard.radio.entries.contains(&row.entry_id))
            .cloned();
            (next_item, remote_next_item)
        };
        let resolved_next = next_item.as_ref().map(|item| self.resolve_track(item));
        let local_next = resolved_next
            .as_ref()
            .filter(|track| !track.path.starts_with("plugin://"))
            .cloned();
        let preload_row = local_next.as_ref().and(next_item);
        self.inner
            .audio
            .preload_next_background(local_next, preload_row);

        let remote_next = remote_next_item
            .as_ref()
            .map(|item| self.resolve_track(item))
            .filter(|track| track.path.starts_with("plugin://"))
            .map(|track| track.path);
        let prefetch_worthy = {
            let guard = self.lock_state();
            guard.playing
                && guard.current_item().is_some_and(|current| {
                    current.duration_ms == 0 || current.duration_ms >= PLUGIN_PREFETCH_MIN_TRACK_MS
                })
        };
        self.schedule_plugin_prefetch(if prefetch_worthy { remote_next } else { None });
        self.schedule_queue_extension();
    }

    // Runs on serialized player control, not the audio callback. Prefers the
    // host-supplied pool when available, and falls back to SQLite candidates
    // when the pool is empty or exhausted.
    fn fill_local_station(&self) {
        let infinite_queue = self.inner.settings.get().infinite_queue;
        if !infinite_queue {
            return;
        }
        let Some((current_track_id, needs_db_pool)) = ({
            let state = self.lock_state();
            let Some((index, current)) = state.queue_index.zip(state.current_item()) else {
                return;
            };
            if current.track_id <= 0
                || parse_plugin_uri(&current.path).is_some()
                || !state.allows_plugin_queue_extension(infinite_queue)
            {
                return;
            }
            let upcoming = &state.queue[index + 1..];
            let has_manual_upcoming = upcoming
                .iter()
                .any(|row| !state.radio.entries.contains(&row.entry_id));
            // Explicit non-contextual pools (`play_local_station`) may append
            // behind a manual tail; contextual/SQLite fallback waits for it.
            let pool_len = state.radio.local_pool.len();
            if has_manual_upcoming && (pool_len < 2 || state.radio.local_contextual) {
                return;
            }
            if LOCAL_STATION_TARGET
                .saturating_sub(upcoming.len())
                .min(state.radio_capacity(index))
                == 0
            {
                return;
            }
            Some((current.track_id, pool_len < 2))
        }) else {
            return;
        };
        // Don't hold the player state while querying SQLite.
        let Ok(prefs) = self.inner.db.track_preferences() else {
            return;
        };
        let Ok((_, excluded_artists)) = self.inner.db.recommendation_exclusions("") else {
            return;
        };
        let db_candidates = if needs_db_pool {
            self.inner
                .db
                .local_station_candidates(current_track_id, LOCAL_STATION_LIMIT * 2)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let Ok(taste) = self.local_taste_context(&db_candidates) else {
            return;
        };
        let mut items_to_append = Vec::new();
        let need_more_from_db = {
            let mut state = self.lock_state();
            let Some((index, current)) = state.queue_index.zip(state.current_item()) else {
                return;
            };
            if current.track_id != current_track_id
                || parse_plugin_uri(&current.path).is_some()
                || !state.allows_plugin_queue_extension(infinite_queue)
            {
                return;
            }
            let upcoming = &state.queue[index + 1..];
            let has_manual_upcoming = upcoming
                .iter()
                .any(|row| !state.radio.entries.contains(&row.entry_id));
            let pool_len = state.radio.local_pool.len();
            if has_manual_upcoming && (pool_len < 2 || state.radio.local_contextual) {
                return;
            }
            let budget = LOCAL_STATION_TARGET
                .saturating_sub(upcoming.len())
                .min(state.radio_capacity(index));
            if budget == 0 {
                return;
            }
            let excluded: HashSet<_> = state.queue[index..]
                .iter()
                .map(|item| queue_path_key(&item.path))
                .collect();
            let mut recency = HashMap::new();
            for (offset, item) in state.queue[..index]
                .iter()
                .rev()
                .take(AUTO_RADIO_RECENT_ROWS)
                .enumerate()
            {
                recency.entry(item.track_id).or_insert(offset);
            }
            let pick_from = |source: &[Track],
                             already: &mut HashSet<String>,
                             out: &mut Vec<QueueItem>,
                             remaining: usize| {
                if remaining == 0 {
                    return;
                }
                let mut eligible: Vec<_> = source
                    .iter()
                    .filter(|track| {
                        track.id > 0
                            && !track.path.is_empty()
                            && !track.path.contains("://")
                            && !excluded.contains(&queue_path_key(&track.path))
                            && !already.contains(&queue_path_key(&track.path))
                            && !prefs.veto_local(track)
                            && !artist_credit_excluded(
                                track.artists.iter().map(String::as_str),
                                &excluded_artists,
                            )
                    })
                    .collect();
                eligible.sort_by_key(|track| {
                    std::cmp::Reverse(recency.get(&track.id).copied().unwrap_or(usize::MAX))
                });
                dislike::soften_local_traits(&prefs, &mut eligible);
                let tail = recommender::tail_artists(state.queue.iter().chain(out.iter()));
                for track in taste
                    .local(eligible, &prefs, &tail)
                    .into_iter()
                    .take(remaining)
                {
                    already.insert(queue_path_key(&track.path));
                    out.push(queue_item(track));
                }
            };
            let mut already = HashSet::new();
            if pool_len >= 2 {
                pick_from(
                    &state.radio.local_pool,
                    &mut already,
                    &mut items_to_append,
                    budget,
                );
            }
            if !db_candidates.is_empty() && items_to_append.len() < budget {
                let remaining = budget - items_to_append.len();
                pick_from(
                    &db_candidates,
                    &mut already,
                    &mut items_to_append,
                    remaining,
                );
                if !items_to_append.is_empty() {
                    state.append_radio(std::mem::take(&mut items_to_append));
                }
                false
            } else if items_to_append.is_empty() && db_candidates.is_empty() && pool_len >= 2 {
                // Explicit pool was exhausted (e.g. excluded or already queued);
                // top up from SQLite outside the lock.
                true
            } else {
                if !items_to_append.is_empty() {
                    state.append_radio(std::mem::take(&mut items_to_append));
                }
                false
            }
        };
        if need_more_from_db {
            if let Ok(extra) = self
                .inner
                .db
                .local_station_candidates(current_track_id, LOCAL_STATION_LIMIT * 2)
            {
                if !extra.is_empty() {
                    let Ok(taste) = self.local_taste_context(&extra) else {
                        return;
                    };
                    let mut state = self.lock_state();
                    if let Some((index, current)) = state.queue_index.zip(state.current_item()) {
                        let upcoming = &state.queue[index + 1..];
                        let has_manual_upcoming = upcoming
                            .iter()
                            .any(|row| !state.radio.entries.contains(&row.entry_id));
                        let budget = LOCAL_STATION_TARGET
                            .saturating_sub(upcoming.len())
                            .min(state.radio_capacity(index));
                        if current.track_id == current_track_id
                            && parse_plugin_uri(&current.path).is_none()
                            && state.allows_plugin_queue_extension(infinite_queue)
                            && !has_manual_upcoming
                            && budget > 0
                        {
                            let excluded: HashSet<_> = state.queue[index..]
                                .iter()
                                .map(|item| queue_path_key(&item.path))
                                .collect();
                            let mut recency = HashMap::new();
                            for (offset, item) in state.queue[..index]
                                .iter()
                                .rev()
                                .take(AUTO_RADIO_RECENT_ROWS)
                                .enumerate()
                            {
                                recency.entry(item.track_id).or_insert(offset);
                            }
                            let mut eligible: Vec<_> = extra
                                .iter()
                                .filter(|track| {
                                    track.id > 0
                                        && !track.path.is_empty()
                                        && !track.path.contains("://")
                                        && !excluded.contains(&queue_path_key(&track.path))
                                        && !prefs.veto_local(track)
                                        && !artist_credit_excluded(
                                            track.artists.iter().map(String::as_str),
                                            &excluded_artists,
                                        )
                                })
                                .collect();
                            eligible.sort_by_key(|track| {
                                std::cmp::Reverse(
                                    recency.get(&track.id).copied().unwrap_or(usize::MAX),
                                )
                            });
                            dislike::soften_local_traits(&prefs, &mut eligible);
                            let tail = recommender::tail_artists(state.queue.iter());
                            let items: Vec<_> = taste
                                .local(eligible, &prefs, &tail)
                                .into_iter()
                                .take(budget)
                                .map(queue_item)
                                .collect();
                            if !items.is_empty() {
                                state.append_radio(items);
                            }
                        }
                    }
                }
            }
        }
    }

    fn fill_local_station_fallback(&self, job: &PluginExtendJob) {
        let ExtendSeed::LocalTrack(seed) = &job.seed else {
            return;
        };
        let track_id = seed.track_id;
        let cfg = self.inner.settings.get();
        if !cfg.infinite_queue {
            return;
        }
        let Ok(prefs) = self.inner.db.track_preferences() else {
            return;
        };
        let Ok((_, excluded_artists)) = self.inner.db.recommendation_exclusions("") else {
            return;
        };
        let db_candidates = self
            .inner
            .db
            .local_station_candidates(track_id, LOCAL_STATION_LIMIT * 2)
            .unwrap_or_default();
        let Ok(taste) = self.local_taste_context(&db_candidates) else {
            return;
        };
        let transport = self
            .inner
            .transport
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let extend = self
            .inner
            .queue_extend
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if extend.sequence != job.sequence {
            return;
        }
        let (before, after, appended) = {
            let mut state = self.lock_state();
            if !job.matches(&state, cfg.infinite_queue) {
                return;
            }
            let Some((index, current)) = state.queue_index.zip(state.current_item()) else {
                return;
            };
            if current.track_id != track_id {
                return;
            }
            let upcoming = &state.queue[index + 1..];
            let budget = LOCAL_STATION_TARGET
                .saturating_sub(upcoming.len())
                .min(state.radio_capacity(index));
            if budget == 0 {
                return;
            }
            let excluded: HashSet<_> = state.queue[index..]
                .iter()
                .map(|item| queue_path_key(&item.path))
                .collect();
            let mut recency = HashMap::new();
            for (offset, item) in state.queue[..index]
                .iter()
                .rev()
                .take(AUTO_RADIO_RECENT_ROWS)
                .enumerate()
            {
                recency.entry(item.track_id).or_insert(offset);
            }
            let mut already = HashSet::new();
            let mut items = Vec::new();
            let mut append_from = |source: &[Track]| {
                if items.len() >= budget {
                    return;
                }
                let mut eligible: Vec<_> = source
                    .iter()
                    .filter(|track| {
                        track.id > 0
                            && !track.path.is_empty()
                            && !track.path.contains("://")
                            && !excluded.contains(&queue_path_key(&track.path))
                            && !already.contains(&queue_path_key(&track.path))
                            && !prefs.veto_local(track)
                            && !artist_credit_excluded(
                                track.artists.iter().map(String::as_str),
                                &excluded_artists,
                            )
                    })
                    .collect();
                eligible.sort_by_key(|track| {
                    std::cmp::Reverse(recency.get(&track.id).copied().unwrap_or(usize::MAX))
                });
                dislike::soften_local_traits(&prefs, &mut eligible);
                let tail = recommender::tail_artists(state.queue.iter().chain(items.iter()));
                for track in taste
                    .local(eligible, &prefs, &tail)
                    .into_iter()
                    .take(budget - items.len())
                {
                    already.insert(queue_path_key(&track.path));
                    items.push(queue_item(track));
                }
            };
            if state.radio.local_pool.len() >= 2 {
                append_from(&state.radio.local_pool.clone());
            }
            append_from(&db_candidates);
            if items.is_empty() {
                return;
            }
            let before = state
                .preload_item(cfg.gapless_playback, cfg.crossfade_seconds)
                .cloned();
            let count = items.len();
            state.append_radio(items);
            let after = state
                .preload_item(cfg.gapless_playback, cfg.crossfade_seconds)
                .cloned();
            (before, after, count)
        };
        drop(extend);
        drop(transport);
        log::debug!("[Player] Local station fallback appended {appended} rows");
        let _ = self.emit_snapshot();
        self.update_radio_local_preload(&job.current_entry_id, before, after);
    }

    fn schedule_plugin_prefetch(&self, uri: Option<String>) {
        let mut state = match self.inner.plugin_prefetch.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let Some(uri) = uri.filter(|value| value.starts_with("plugin://")) else {
            state.sequence = state.sequence.wrapping_add(1);
            state.last_uri.clear();
            state.last_started = None;
            return;
        };
        if state.last_uri == uri
            && state
                .last_started
                .is_some_and(|started| started.elapsed() < Duration::from_secs(30))
        {
            return;
        }
        state.sequence = state.sequence.wrapping_add(1);
        let sequence = state.sequence;
        state.last_uri = uri.clone();
        state.last_started = Some(Instant::now());
        drop(state);
        let _ = self
            .inner
            .prefetch_tx
            .send(PluginPrefetchJob { sequence, uri });
    }

    fn plugin_prefetch_current(&self, job: &PluginPrefetchJob) -> bool {
        self.inner
            .plugin_prefetch
            .lock()
            .is_ok_and(|state| state.sequence == job.sequence && state.last_uri == job.uri)
    }

    fn run_plugin_prefetch(&self, job: PluginPrefetchJob) {
        if !self.plugin_prefetch_current(&job) {
            return;
        }
        let Some(plugins) = self
            .inner
            .plugins
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
        else {
            return;
        };
        let Some((plugin_id, _)) = parse_plugin_uri(&job.uri) else {
            return;
        };
        if plugins
            .check_capability(plugin_id, PluginCapability::Stream)
            .is_err()
        {
            return;
        }
        let internet = match self.inner.settings.internet().lease() {
            Ok(lease) => lease,
            Err(_) => return,
        };
        if !self.plugin_prefetch_current(&job) {
            return;
        }
        // A download may have completed after this prefetch was queued.
        if self.resolve_plugin_local_track(&job.uri).is_some() {
            return;
        }
        let preferred = preferred_plugin_stream_quality(plugins.as_ref(), &job.uri);
        let Some(preview_epoch) = plugins.available_album_preview_epoch() else {
            return;
        };
        // Only this existing background worker negotiates optional provider
        // warmup. Ordinary resolve (including lyrics) stays side-effect free.
        let epoch = plugins.artist_source_epoch();
        let worker = self.clone();
        let current_job = PluginPrefetchJob {
            sequence: job.sequence,
            uri: job.uri.clone(),
        };
        let current_internet = internet.clone();
        let current_plugins = Arc::clone(&plugins);
        let current: crate::plugins::PluginWarmupCurrent = Arc::new(move || {
            worker.plugin_prefetch_current(&current_job)
                && current_internet.check().is_ok()
                && current_plugins.artist_source_epoch_current(epoch)
                && current_plugins.album_preview_epoch_current(preview_epoch)
        });
        use crate::plugins::PluginWarmupOutcome;
        match plugins.warmup_uri(&job.uri, preferred, Arc::clone(&current)) {
            // The host's legacy Range warmup retains neither decoder, URL nor
            // bytes. A provider receipt confirms its own prefix is ready, so
            // do not spend two more loopback requests resolving/fetching it.
            Ok(PluginWarmupOutcome::Warmed { .. }) => return,
            Ok(PluginWarmupOutcome::Unsupported) => {}
            // Speculation is optional. In particular, never issue another
            // resolve immediately after a provider rate limit or saturation.
            Ok(PluginWarmupOutcome::Unavailable | PluginWarmupOutcome::Skipped) | Err(_) => return,
        }
        if !current() || self.resolve_plugin_local_track(&job.uri).is_some() {
            return;
        }
        let resolved = match plugins.resolve_uri(&job.uri, preferred) {
            Ok(resolved) => resolved,
            Err(err) => {
                log::debug!("[Player] Remote next prefetch could not resolve: {err}");
                return;
            }
        };
        if !current() {
            return;
        }
        if self.resolve_plugin_local_track(&job.uri).is_some() {
            return;
        }
        let options = HttpStreamOptions {
            headers: resolved.headers.into_iter().collect(),
            mime_hint: resolved.mime,
            extension_hint: None,
            internet: Some(internet),
            normalization_gain: playback_normalization_gain(resolved.loudness_db),
        };
        if let Err(err) = crate::audio::http_source::warm_first_chunk(&resolved.url, &options) {
            log::debug!("[Player] Remote next prefetch could not warm audio: {err}");
        }
    }

    /// Refill radio incrementally for both plugin and local tracks. Only the
    /// tail is extended; pending manual or cross-source selections keep precedence.
    fn schedule_queue_extension(&self) {
        let infinite_queue = self.inner.settings.get().infinite_queue;
        if !infinite_queue {
            self.invalidate_queue_extension();
            return;
        }
        let bridge_plugins = self.local_bridge_plugins();
        let seed = {
            let state = self.lock_state();
            state
                .queue_index
                .zip(state.current_item())
                .and_then(|(index, current)| {
                    if !state.allows_plugin_queue_extension(infinite_queue)
                        || state.queue.len() - index - 1 > AUTO_RADIO_MIN_REMAINING
                        || state.radio_capacity(index) == 0
                    {
                        return None;
                    }
                    let upcoming = &state.queue[index + 1..];
                    if let Some((provider, remote_id)) = parse_plugin_uri(&current.path) {
                        if remote_id.trim().is_empty()
                            || !remaining_queue_is_from_source(upcoming, provider)
                        {
                            return None;
                        }
                        let prior = state.radio.cursor.as_ref();
                        // An exhausted station with queued suggestions already
                        // serves this album/list. Re-seed once radio is playing,
                        // not at each transition between programmed tracks.
                        if prior.is_some_and(|cursor| {
                            cursor.plugin_id == provider
                                && cursor.next_page.is_none()
                                && cursor.pending.is_empty()
                        }) && !state.radio.entries.contains(&current.entry_id)
                            && upcoming
                                .iter()
                                .any(|row| state.radio.entries.contains(&row.entry_id))
                        {
                            return None;
                        }
                        let cursor = prior
                            .filter(|cursor| {
                                cursor.plugin_id == provider
                                    && (cursor.next_page.is_some()
                                        || !cursor.pending.is_empty()
                                        || cursor.remote_id == remote_id)
                            })
                            .cloned()
                            .unwrap_or_else(|| RadioCursor {
                                plugin_id: provider.to_string(),
                                remote_id: remote_id.to_string(),
                                next_page: Some(0),
                                pending: VecDeque::new(),
                            });
                        if cursor.next_page.is_none() && cursor.pending.is_empty() {
                            return None;
                        }
                        let key = format!(
                            "remote:{}:{index}:{}:{:?}:{}",
                            current.entry_id,
                            state.queue.len(),
                            cursor.next_page,
                            cursor.pending.len()
                        );
                        Some((
                            key,
                            current.entry_id.clone(),
                            index,
                            state.queue.len(),
                            ExtendSeed::Remote(cursor),
                        ))
                    } else if current.track_id > 0 && !bridge_plugins.is_empty() {
                        // Only bridge a local track once all manual upcoming tracks
                        // have finished so albums, playlists, and mixed queues stay intact.
                        if upcoming
                            .iter()
                            .any(|row| !state.radio.entries.contains(&row.entry_id))
                        {
                            return None;
                        }
                        let key = format!("local:{}:{}", current.entry_id, current.track_id);
                        Some((
                            key,
                            current.entry_id.clone(),
                            index,
                            state.queue.len(),
                            ExtendSeed::LocalTrack(LocalSeedQuery {
                                track_id: current.track_id,
                                title: current.title.clone(),
                                artist: current.artist.clone(),
                                duration_ms: current.duration_ms,
                                preferred_plugins: bridge_plugins.clone(),
                            }),
                        ))
                    } else {
                        None
                    }
                })
        };
        let Some((key, current_entry_id, current_index, queue_len, seed)) = seed else {
            self.invalidate_queue_extension();
            return;
        };
        if let ExtendSeed::Remote(ref cursor) = seed {
            let Some(plugins) = self
                .inner
                .plugins
                .lock()
                .ok()
                .and_then(|guard| guard.clone())
            else {
                return;
            };
            if !radio_allowed(&plugins, &cursor.plugin_id) {
                self.invalidate_queue_extension();
                return;
            }
        }
        let mut extend = self
            .inner
            .queue_extend
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if extend.last_key == key
            && extend
                .last_started
                .is_some_and(|started| started.elapsed() < AUTO_RADIO_RETRY)
        {
            return;
        }
        extend.sequence = extend.sequence.wrapping_add(1);
        let sequence = extend.sequence;
        extend.last_key = key;
        extend.last_started = Some(Instant::now());
        drop(extend);
        let _ = self.inner.extend_tx.send(PluginExtendJob {
            sequence,
            current_entry_id,
            current_index,
            queue_len,
            seed,
        });
    }

    fn invalidate_queue_extension(&self) {
        let mut extend = self
            .inner
            .queue_extend
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if !extend.last_key.is_empty() {
            extend.sequence = extend.sequence.wrapping_add(1);
            extend.last_key.clear();
            extend.last_started = None;
        }
    }

    fn plugin_extend_current(&self, job: &PluginExtendJob) -> bool {
        let infinite_queue = self.inner.settings.get().infinite_queue;
        infinite_queue
            && self
                .inner
                .queue_extend
                .lock()
                .is_ok_and(|state| state.sequence == job.sequence)
            && job.matches(&self.lock_state(), infinite_queue)
    }

    fn resolve_local_remote_seed(
        &self,
        plugins: &PluginManager,
        internet: &crate::network::InternetLease,
        job: &PluginExtendJob,
        query: &LocalSeedQuery,
    ) -> Option<RadioCursor> {
        let LocalSeedQuery {
            track_id,
            title,
            artist,
            duration_ms,
            preferred_plugins,
        } = query;
        let track_id = *track_id;
        let duration_ms = *duration_ms;
        let make_cursor = |plugin_id: &str, remote_id: &str| {
            let remote_id = remote_id.trim();
            if remote_id.is_empty()
                || remote_id.len() > 512
                || remote_id.chars().any(char::is_control)
            {
                return None;
            }
            Some(RadioCursor {
                plugin_id: plugin_id.to_string(),
                remote_id: remote_id.to_string(),
                next_page: Some(0),
                pending: VecDeque::new(),
            })
        };

        // 1. Exact track mapping stored in SQLite (zero network calls).
        if let Ok(uris) = self.inner.db.plugin_uris_for_local_track(track_id) {
            for uri in uris {
                if let Some((plugin_id, remote_id)) = parse_plugin_uri(&uri) {
                    if preferred_plugins.iter().any(|id| id == plugin_id)
                        && radio_allowed(plugins, plugin_id)
                    {
                        if let Some(cursor) = make_cursor(plugin_id, remote_id) {
                            return Some(cursor);
                        }
                    }
                }
            }
        }

        let primary_artist = artist
            .split(',')
            .map(str::trim)
            .find(|name| !name.is_empty())
            .unwrap_or("");
        let target_fp = recording_fingerprint(title, artist, duration_ms);

        // 2. Cached artist enrichment identity if it targets an enabled plugin.
        if !primary_artist.is_empty() {
            if let Ok(Some(cached)) = self
                .inner
                .db
                .get_cached_artist_enrichment(&primary_artist.to_lowercase())
            {
                let plugin_id = cached.plugin_id.trim();
                let artist_remote_id = cached.remote_id.trim();
                if !plugin_id.is_empty()
                    && !artist_remote_id.is_empty()
                    && preferred_plugins.iter().any(|id| id == plugin_id)
                    && radio_allowed(plugins, plugin_id)
                    && self.plugin_extend_current(job)
                    && internet.check().is_ok()
                {
                    if let Ok(page) = plugins.get_artist_tracks(plugin_id, artist_remote_id, 0) {
                        if let Some(first) = page.tracks.into_iter().next() {
                            if let Some(cursor) = make_cursor(plugin_id, &first.remote_id) {
                                return Some(cursor);
                            }
                        }
                    }
                }
            }
        }

        // 3. Quick plugin search by "{artist} {title}", then "{artist}".
        let mut queries = Vec::with_capacity(2);
        let combined = format!("{primary_artist} {}", title.trim())
            .trim()
            .to_string();
        if !combined.is_empty() {
            queries.push(combined);
        }
        if !primary_artist.is_empty()
            && !queries
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(primary_artist))
        {
            queries.push(primary_artist.to_string());
        }

        for plugin_id in preferred_plugins {
            if !self.plugin_extend_current(job) || internet.check().is_err() {
                return None;
            }
            if !radio_allowed(plugins, plugin_id) {
                continue;
            }
            for query in &queries {
                if !self.plugin_extend_current(job) || internet.check().is_err() {
                    return None;
                }
                let Ok(result) = plugins.search(plugin_id, query, "track", 0) else {
                    continue;
                };
                let mut artist_match: Option<String> = None;
                for item in result.items {
                    let crate::plugins::PluginSearchItem::Track(track) = item else {
                        continue;
                    };
                    let remote_id = track.remote_id.trim();
                    if remote_id.is_empty() {
                        continue;
                    }
                    let candidate_artist = track.artists.join(", ");
                    let candidate_fp =
                        recording_fingerprint(&track.title, &candidate_artist, track.duration_ms);
                    if same_recording(&target_fp, &candidate_fp) {
                        if let Some(cursor) = make_cursor(plugin_id, remote_id) {
                            return Some(cursor);
                        }
                    }
                    if artist_match.is_none()
                        && !target_fp.artist_tokens.is_empty()
                        && target_fp
                            .artist_tokens
                            .iter()
                            .any(|token| candidate_fp.artist_tokens.contains(token))
                    {
                        artist_match = Some(remote_id.to_string());
                    }
                }
                if let Some(remote_id) = artist_match {
                    if let Some(cursor) = make_cursor(plugin_id, &remote_id) {
                        return Some(cursor);
                    }
                }
            }
        }
        None
    }

    fn run_plugin_queue_extend(&self, job: PluginExtendJob) {
        let is_local_bridge = matches!(job.seed, ExtendSeed::LocalTrack { .. });
        let fallback_local = || {
            if is_local_bridge {
                self.fill_local_station_fallback(&job);
            }
        };
        let Ok(internet) = self.inner.settings.internet().lease() else {
            fallback_local();
            return;
        };
        if !self.plugin_extend_current(&job) {
            return;
        }
        let Some(plugins) = self
            .inner
            .plugins
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
        else {
            fallback_local();
            return;
        };
        let started = Instant::now();
        let mut cursor = match &job.seed {
            ExtendSeed::Remote(cursor) => cursor.clone(),
            ExtendSeed::LocalTrack(seed) => {
                match self.resolve_local_remote_seed(&plugins, &internet, &job, seed) {
                    Some(cursor) => cursor,
                    None => {
                        fallback_local();
                        return;
                    }
                }
            }
        };
        let (queue_keys, capacity, previous_artists) = {
            let infinite_queue = self.inner.settings.get().infinite_queue;
            let state = self.lock_state();
            if !job.matches(&state, infinite_queue) {
                return;
            }
            (
                state.queue.iter().map(RadioTrackKey::from).collect(),
                state.radio_capacity(job.current_index),
                recommender::tail_artists(state.queue.iter()),
            )
        };
        // Snapshot only the comparison inputs. Unicode folding and the
        // recording index are CPU work, not part of the queue lock.
        let mut batch = RadioBatch::new(queue_keys, capacity);
        // A late download may map a URI that was already queued before the download.
        // Resolve the queued identities once in bounded SQL chunks, never under transport.
        if batch.seed_local_ids(&self.inner.db).is_err() {
            fallback_local();
            return;
        }
        let Ok((_, excluded_artists)) = self.inner.db.recommendation_exclusions(&cursor.plugin_id)
        else {
            fallback_local();
            return;
        };
        // Track metadata from this provider carries credits, not channel IDs.
        // Restrict matching to complete credits within this exact provider.
        let Ok(prefs) = self.inner.db.track_preferences() else {
            fallback_local();
            return;
        };
        let prepare = |batch: &mut RadioBatch, candidates| {
            let mut previous = previous_artists.clone();
            previous.extend(recommender::tail_artists(batch.items.iter()));
            self.rerank_radio_pool(
                dislike::rank_auto_rows(&prefs, candidates),
                &prefs,
                &previous,
                batch,
            )
        };
        let Ok(pending) = prepare(&mut batch, cursor.pending.drain(..).collect()) else {
            fallback_local();
            return;
        };
        let mut pending = pending.into_iter();
        batch.extend(pending.by_ref());
        cursor.pending.extend(pending);
        let needs_successor = job.current_index + 1 == job.queue_len;
        for pages_read in 0..=AUTO_RADIO_MAX_PAGES {
            // One extra look if an isolated track would otherwise get no
            // successor despite the provider offering another cursor page.
            if batch.full()
                || (pages_read == AUTO_RADIO_MAX_PAGES
                    && (!needs_successor || !batch.items.is_empty()))
            {
                break;
            }
            let Some(page) = cursor.next_page else { break };
            if !self.plugin_extend_current(&job)
                || internet.check().is_err()
                || !radio_allowed(&plugins, &cursor.plugin_id)
            {
                if internet.check().is_err() {
                    fallback_local();
                }
                return;
            }
            match plugins.get_radio(&cursor.plugin_id, "track", &cursor.remote_id, page) {
                Ok(result) => {
                    cursor.next_page = result.next_page.filter(|next| *next > page);
                    let Ok(rows) = prepare(
                        &mut batch,
                        result
                            .tracks
                            .into_iter()
                            .filter(|track| {
                                !artist_credit_excluded(
                                    track.artists.iter().map(String::as_str),
                                    &excluded_artists,
                                )
                            })
                            .filter_map(|track| plugin_queue_item(&cursor.plugin_id, track))
                            .collect(),
                    ) else {
                        fallback_local();
                        return;
                    };
                    let mut rows = rows.into_iter();
                    batch.extend(rows.by_ref());
                    cursor.pending.extend(rows.take(AUTO_RADIO_PENDING_MAX));
                }
                Err(err) => {
                    log::debug!("[Player] Auto radio page {page} failed: {err}");
                    break;
                }
            }
        }
        // A non-empty provider page may still be entirely duplicate recordings.
        if batch.items.is_empty() {
            if !self.plugin_extend_current(&job)
                || internet.check().is_err()
                || !radio_allowed(&plugins, &cursor.plugin_id)
            {
                if internet.check().is_err() {
                    fallback_local();
                }
                return;
            }
            if let Ok(related) = plugins.get_related(&cursor.plugin_id, &cursor.remote_id) {
                let Ok(rows) = prepare(
                    &mut batch,
                    related
                        .tracks
                        .into_iter()
                        .filter(|track| {
                            !artist_credit_excluded(
                                track.artists.iter().map(String::as_str),
                                &excluded_artists,
                            )
                        })
                        .filter_map(|track| plugin_queue_item(&cursor.plugin_id, track))
                        .collect(),
                ) else {
                    fallback_local();
                    return;
                };
                batch.extend(rows);
            }
        }
        if !radio_allowed(&plugins, &cursor.plugin_id) {
            fallback_local();
            return;
        }
        if batch.items.is_empty() && is_local_bridge {
            fallback_local();
            return;
        }
        let cfg = self.inner.settings.get();
        if !cfg.infinite_queue {
            return;
        }
        let count = batch.items.len();
        // The sequence, occurrence and queue length reject any work that
        // became stale while paging, without recomputing the recording index.
        // Append only; do not invalidate an explicit stream open in progress.
        let transport = self
            .inner
            .transport
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let commit_started = Instant::now();
        let extend = self
            .inner
            .queue_extend
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if extend.sequence != job.sequence || internet.check().is_err() {
            return;
        }
        let (before, after, len) = {
            let mut state = self.lock_state();
            if !job.matches(&state, cfg.infinite_queue) {
                return;
            }
            state.radio.cursor = Some(cursor);
            if batch.items.is_empty() {
                return;
            }
            let before = state
                .preload_item(cfg.gapless_playback, cfg.crossfade_seconds)
                .cloned();
            state.append_radio(batch.items);
            let after = state
                .preload_item(cfg.gapless_playback, cfg.crossfade_seconds)
                .cloned();
            (before, after, state.queue.len())
        };
        drop(extend);
        drop(transport);
        log::debug!(
            "[Player] Auto radio appended {count} rows (total {len}) in {:?} (commit {:?})",
            started.elapsed(),
            commit_started.elapsed()
        );
        // Recommendations are opportunistic. The normal transport or shutdown
        // save persists the resulting queue, without disk I/O per refill.
        let _ = self.emit_snapshot();
        self.update_radio_local_preload(&job.current_entry_id, before, after);
    }

    /// A remote radio append ordinarily leaves the decoder alone. Only an
    /// actual change in local successor (including a downloaded row) needs
    /// to replace or clear a preload, and this path never waits for decoding.
    fn update_radio_local_preload(
        &self,
        entry_id: &str,
        before: Option<QueueItem>,
        after: Option<QueueItem>,
    ) {
        let before_id = before.as_ref().map(|row| row.entry_id.as_str());
        let after_id = after.as_ref().map(|row| row.entry_id.as_str());
        if before_id == after_id {
            return;
        }
        let local = |row: Option<&QueueItem>| {
            row.map(|row| self.resolve_track(row))
                .filter(|track| !track.path.starts_with("plugin://"))
        };
        let old_local = local(before.as_ref());
        let new_local = local(after.as_ref());
        if old_local.as_ref().map(|row| &row.path) == new_local.as_ref().map(|row| &row.path) {
            return;
        }
        let _transport = self
            .inner
            .transport
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let cfg = self.inner.settings.get();
        let still_current = {
            let state = self.lock_state();
            state.playing
                && !state.paused
                && state
                    .current_item()
                    .is_some_and(|row| row.entry_id == entry_id)
                && state
                    .preload_item(cfg.gapless_playback, cfg.crossfade_seconds)
                    .map(|row| row.entry_id.as_str())
                    == after_id
        };
        if still_current {
            let preload_row = new_local.as_ref().and(after);
            self.inner
                .audio
                .preload_next_background(new_local, preload_row);
        }
    }

    fn resolve_plugin_local_track(&self, plugin_uri: &str) -> Option<Track> {
        let local = self
            .inner
            .db
            .verified_plugin_track(plugin_uri)
            .ok()
            .flatten()?;
        if Path::new(&local.path).is_file() {
            Some(local)
        } else {
            None
        }
    }

    fn resolve_track(&self, item: &QueueItem) -> Track {
        let mut fallback_id = item.track_id;
        if item.track_id > 0 {
            if let Ok(Some(track)) = self.inner.db.get_track_by_id(item.track_id) {
                if item.path.is_empty() || queue_path_key(&track.path) == queue_path_key(&item.path)
                {
                    return track;
                }
                // The library can recycle deleted IDs. Keep the queued path
                // authoritative and don't apply another track's settings.
                fallback_id = 0;
            }
        }
        if item.path.starts_with("plugin://") {
            if let Some(local) = self.resolve_plugin_local_track(&item.path) {
                return local;
            }
        }
        if !item.path.is_empty() {
            if let Ok(Some(track)) = self.inner.db.get_track_by_path(&item.path) {
                return track;
            }
        }
        Track {
            id: fallback_id,
            path: item.path.clone(),
            file_name: Path::new(&item.path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string(),
            title: item.title.clone(),
            artists: if item.artist.is_empty() {
                Vec::new()
            } else {
                item.artist.split(", ").map(str::to_string).collect()
            },
            album_title: item.album.clone(),
            duration_ms: item.duration_ms,
            artwork_id: item.artwork_id.clone(),
            artwork_url: item.artwork_url.clone(),
            mime_type: item.mime_type.clone(),
            bit_rate: item.bit_rate,
            sample_rate: item.sample_rate,
            lossless: item.lossless,
            ..Track::default()
        }
    }

    fn live_audio_position(&self) -> Option<u64> {
        self.inner
            .audio
            .get_state()
            .ok()
            .filter(|st| st.current_track.is_some() && st.is_playing)
            .map(|st| st.position_ms)
    }

    fn emit_snapshot(&self) -> PlayerSnapshot {
        let snap = self.snapshot();
        self.inner
            .sink
            .emit(CoreEvent::PlaybackChanged(Box::new(snap.clone())));
        snap
    }

    /// Persists the queue and current position. Called on exit so a session is
    /// never lost between queue edits.
    pub fn save_session(&self) {
        let _transport = self.transport_guard();
        self.persist_session();
    }

    fn persist_session(&self) {
        if let Err(error) = self.persist_session_with_prune(false) {
            log::warn!("[Player] Could not save session: {error}");
        }
    }

    fn session_only_sources(&self) -> HashSet<String> {
        self.inner
            .plugins
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .map_or_else(HashSet::new, |manager| manager.session_only_sources())
    }

    fn persist_session_with_prune(&self, only_current: bool) -> CoreResult<()> {
        // While playing, the engine owns the position; the cached one is only
        // updated on transport commands and would resume a long track at 0:00.
        let live_pos = self.live_audio_position();
        let session_only = self.session_only_sources();
        let payload = {
            let guard = self.lock_state();
            build_session_payload(
                SessionWriteView {
                    queue: &guard.queue,
                    original_queue: &guard.original_queue,
                    queue_index: guard.queue_index,
                    shuffle: guard.shuffle,
                    loop_mode: guard.loop_mode,
                    playing: guard.playing,
                    paused: guard.paused,
                    position_ms: guard.position_ms,
                    sleep_timer_mode: guard.sleep_timer_mode,
                    sleep_timer_deadline_unix_ms: persisted_sleep_deadline(
                        guard.sleep_timer_deadline,
                    ),
                },
                live_pos,
                only_current,
                &session_only,
            )
        };
        self.apply_session_payload(payload)
    }

    fn candidate_session_payload(
        &self,
        view: SessionWriteView<'_>,
        live_pos: Option<u64>,
    ) -> SessionPayload {
        let session_only = self.session_only_sources();
        if view.queue.is_empty()
            || (!session_only.is_empty()
                && view
                    .queue
                    .iter()
                    .all(|row| is_session_only_uri(&row.path, &session_only)))
        {
            return SessionPayload::Remove;
        }
        build_session_payload(view, live_pos, false, &session_only)
    }

    fn apply_session_payload(&self, payload: SessionPayload) -> CoreResult<()> {
        let payload = match payload {
            SessionPayload::Unchanged => return Ok(()),
            SessionPayload::Remove => return self.remove_saved_session(),
            SessionPayload::Write(payload) => payload,
        };
        let path = self.inner.paths.session_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let seq = SESSION_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_file_name(format!(".v5-session.{}.{seq}.tmp", std::process::id()));
        let json = serde_json::to_vec(&payload)
            .map_err(|e| CoreError::Internal(format!("No se pudo serializar la sesión: {e}")))?;
        if let Err(error) = fs::write(&tmp, json).and_then(|()| fs::rename(&tmp, &path)) {
            let _ = fs::remove_file(&tmp);
            return Err(CoreError::Internal(format!(
                "No se pudo guardar la cola: {error}"
            )));
        }
        Ok(())
    }

    fn transport_guard(&self) -> MutexGuard<'_, u64> {
        self.inner
            .transport
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    fn lock_queue_edit(&self) -> MutexGuard<'_, u64> {
        let mut guard = self.transport_guard();
        let previous = *guard;
        *guard = guard.wrapping_add(1);
        let mut state = self.lock_state();
        if state.terminal_owner == Some(previous) {
            state.terminal_owner = Some(*guard);
        }
        guard
    }

    fn lock_transport(&self) -> MutexGuard<'_, u64> {
        let mut guard = self.transport_guard();
        *guard = guard.wrapping_add(1);
        if let Some(manager) = self
            .inner
            .plugins
            .lock()
            .ok()
            .and_then(|plugins| plugins.clone())
        {
            manager.cancel_unrelated_album_warmup(*guard);
        }
        guard
    }

    fn lock_state(&self) -> MutexGuard<'_, PlayerState> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Session entries may be local files or `plugin://` streams; both are restorable.
fn session_item_restorable(path: &str) -> bool {
    path.trim().starts_with("plugin://") || Path::new(path).is_file()
}

fn clamp_restored_position(position_ms: u64, duration_ms: u64) -> u64 {
    if duration_ms > 1_000 {
        position_ms.min(duration_ms - 1_000)
    } else if duration_ms > 0 {
        position_ms.min(duration_ms)
    } else {
        position_ms
    }
}

#[cfg(test)]
mod tests {
    mod local_copy;
    mod occurrence;
    mod playlist_session;
    mod radio_session;
    mod streaming;
    use super::*;
    use crate::contracts::NullEventSink;
    use std::f32::consts::PI;
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestEnv {
        root: PathBuf,
        paths: AppPaths,
        db: Arc<Database>,
        settings: Arc<SettingsStore>,
        audio: Arc<AudioEngine>,
        sink: Arc<RecordingSink>,
        player: Player,
    }

    impl Drop for TestEnv {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    struct RecordingSink {
        events: Mutex<Vec<CoreEvent>>,
    }

    impl RecordingSink {
        fn new() -> Self {
            Self {
                events: Mutex::new(Vec::new()),
            }
        }

        fn playback_events(&self) -> Vec<PlayerSnapshot> {
            self.events
                .lock()
                .unwrap()
                .iter()
                .filter_map(|e| match e {
                    CoreEvent::PlaybackChanged(snap) => Some(snap.as_ref().clone()),
                    _ => None,
                })
                .collect()
        }
    }

    impl EventSink for RecordingSink {
        fn emit(&self, event: CoreEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    fn write_test_wav(dir: &Path, name: &str, duration_secs: f32) -> PathBuf {
        let sample_rate = 48_000u32;
        let channels = 2u16;
        let path = dir.join(name);
        let num_frames = (sample_rate as f32 * duration_secs) as u32;
        let bits_per_sample: u16 = 16;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        let block_align = channels * (bits_per_sample / 8);
        let data_size = num_frames * block_align as u32;
        let riff_size = 36 + data_size;

        let mut f = fs::File::create(&path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&riff_size.to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&channels.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&byte_rate.to_le_bytes()).unwrap();
        f.write_all(&block_align.to_le_bytes()).unwrap();
        f.write_all(&bits_per_sample.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_size.to_le_bytes()).unwrap();
        for i in 0..num_frames {
            let s = (2.0 * PI * 440.0 * i as f32 / sample_rate as f32).sin();
            let sample_i16 = (s * 12_000.0) as i16;
            for _ in 0..channels {
                f.write_all(&sample_i16.to_le_bytes()).unwrap();
            }
        }
        path
    }

    fn setup_env(label: &str) -> TestEnv {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "ciacco-player-{label}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        let paths = AppPaths::from_root(root.join("app_data"), root.join("playlists"));
        paths.ensure_dirs().unwrap();
        let db = Arc::new(Database::open_with_paths(&paths).unwrap());
        let sink = Arc::new(RecordingSink::new());
        let settings = Arc::new(SettingsStore::load_or_default(&paths, sink.clone()));
        let audio = Arc::new(AudioEngine::new_with_options(
            Arc::new(NullEventSink),
            false,
        ));
        let player = Player::new(
            Arc::clone(&audio),
            Arc::clone(&db),
            Arc::clone(&settings),
            sink.clone(),
            paths.clone(),
        );
        TestEnv {
            root,
            paths,
            db,
            settings,
            audio,
            sink,
            player,
        }
    }

    #[test]
    fn snapshot_identifies_duplicate_remote_occurrences_and_progress_fails_closed() {
        let env = setup_env("remote-occurrence-snapshot");
        let track = Track {
            path: "plugin://fixture/identical".into(),
            title: "Identical".into(),
            ..Default::default()
        };
        let one = queue_item(&track);
        let two = queue_item(&track);
        {
            let mut state = env.player.lock_state();
            state.queue = vec![one.clone(), two.clone()];
            state.queue_index = Some(0);
        }
        assert_eq!(
            env.player.snapshot().queue_entry_id.as_deref(),
            Some(one.entry_id.as_str())
        );
        env.player.lock_state().queue_index = Some(1);
        assert_eq!(
            env.player.snapshot().queue_entry_id.as_deref(),
            Some(two.entry_id.as_str())
        );
        assert_eq!(env.player.snapshot().track_id, Some(0));
        // No decoder exists in this headless setup, so no progress can claim
        // the selected remote occurrence. A held transport also omits identity.
        assert_eq!(env.player.progress_with_queue_entry().unwrap().1, None);
        let _transport = env.player.transport_guard();
        assert_eq!(env.player.progress_with_queue_entry().unwrap().1, None);
    }

    #[test]
    fn remote_comparison_only_reads_metadata_for_the_current_recording() {
        let env = setup_env("remote-recording-metadata");
        let item = QueueItem::from(&Track {
            path: "plugin://fixture/one".into(),
            title: "Public title".into(),
            artists: vec!["Public artist".into()],
            album_title: "Public album".into(),
            duration_ms: 120_000,
            ..Default::default()
        });
        {
            let mut state = env.player.lock_state();
            state.queue = vec![item];
            state.queue_index = Some(0);
        }
        assert!(env
            .player
            .current_remote_recording_metadata("plugin://fixture/two")
            .is_none());
        let info = env
            .player
            .current_remote_recording_metadata("plugin://fixture/one")
            .unwrap();
        assert!(info.path.is_empty() && info.file_name.is_empty());
        assert_eq!(info.artists, vec!["Public artist"]);
        assert_eq!(info.duration_ms, 120_000);
    }

    fn insert_db_tracks(env: &TestEnv, count: usize) -> Vec<Track> {
        let music = env.root.join("music");
        fs::create_dir_all(&music).unwrap();
        env.db.add_folder(&music.to_string_lossy()).unwrap();
        for idx in 1..=count {
            write_test_wav(&music, &format!("track_{idx}.wav"), 0.2);
        }
        crate::db::Indexer::new().index_all_sync(&env.db).unwrap();
        env.db.get_tracks(None).unwrap()
    }

    #[test]
    fn dislike_during_committed_repeat_one_advances_past_the_same_recording() {
        let env = setup_env("dislike-promotion");
        env.settings
            .patch(SettingsPatch {
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();
        let tracks = insert_db_tracks(&env, 2);
        env.player.play_queue(tracks.clone(), 0).unwrap();
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::One,
            })
            .unwrap();
        let (entered, at_notice) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        env.audio.set_eof_callback(Arc::new(move || {
            let _ = entered.send(());
            let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(5));
        }));
        env.audio.simulate_promotion_notice().unwrap();
        at_notice.recv_timeout(Duration::from_secs(2)).unwrap();
        env.player
            .set_recommendation_exclusion("track", "", &tracks[0].path, "", true)
            .unwrap();
        let _ = release.send(());
        assert_eq!(env.player.snapshot().track_id, Some(tracks[1].id));
        assert!(env.player.snapshot().playing);
    }

    #[test]
    fn disliking_active_local_skips_once_even_on_repeat_one_but_does_not_rewrite_manual_rows() {
        let env = setup_env("dislike-active-local");
        env.settings
            .patch(SettingsPatch {
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();
        let tracks = insert_db_tracks(&env, 3);
        env.player.play_queue(tracks.clone(), 0).unwrap();
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::One,
            })
            .unwrap();
        let manual = env.player.queue();
        env.player
            .set_recommendation_exclusion("track", "", &tracks[0].path, "", true)
            .unwrap();
        assert_eq!(env.player.snapshot().track_id, Some(tracks[1].id));
        assert_eq!(env.player.queue(), manual);
        env.player
            .set_recommendation_exclusion("track", "", &tracks[0].path, "", true)
            .unwrap();
        assert_eq!(env.player.snapshot().track_id, Some(tracks[1].id));
        assert_eq!(
            env.db
                .get_track_by_id(tracks[0].id)
                .unwrap()
                .unwrap()
                .play_count,
            0
        );
        env.player.dispatch(PlayerCommand::Pause).unwrap();
        env.player
            .set_recommendation_exclusion("track", "", &tracks[1].path, "", true)
            .unwrap();
        assert_eq!(env.player.snapshot().track_id, Some(tracks[1].id));
        assert!(env.player.snapshot().paused);
        env.player.play_queue(vec![tracks[2].clone()], 0).unwrap();
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::All,
            })
            .unwrap();
        env.player
            .set_recommendation_exclusion("track", "", &tracks[2].path, "", true)
            .unwrap();
        assert!(!env.player.snapshot().playing);
    }

    #[test]
    fn active_plugin_vote_advances_to_local_but_stale_or_other_source_vote_does_not() {
        let env = setup_env("dislike-plugin-transition");
        env.settings
            .patch(SettingsPatch {
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();
        let tracks = insert_db_tracks(&env, 2);
        let remote = Track {
            path: "plugin://fixture/X".into(),
            title: "Seed".into(),
            artists: vec!["Act".into()],
            duration_ms: 180_000,
            ..Default::default()
        };
        let rows = vec![
            queue_item(&remote),
            queue_item(&tracks[0]),
            queue_item(&tracks[1]),
        ];
        {
            let mut state = env.player.lock_state();
            state.queue = rows.clone();
            state.queue_index = Some(0);
            state.playing = true;
            state.paused = false;
        }
        env.player
            .set_plugin_track_reaction("other", "X", PluginTrackReaction::Dislike)
            .unwrap();
        assert_eq!(env.player.snapshot().queue_index, 0);
        env.player
            .set_plugin_track_reaction("fixture", "x", PluginTrackReaction::Dislike)
            .unwrap();
        assert_eq!(env.player.snapshot().queue_index, 0);
        env.player
            .set_plugin_track_reaction("fixture", "X", PluginTrackReaction::Dislike)
            .unwrap();
        assert_eq!(env.player.snapshot().queue_index, 1);
        assert!(env.player.snapshot().playing);
        env.player
            .set_plugin_track_reaction("fixture", "X", PluginTrackReaction::Dislike)
            .unwrap();
        assert_eq!(env.player.snapshot().queue_index, 1);
        assert_eq!(env.player.queue(), rows);
    }

    #[test]
    fn feedback_ignores_unverified_map_but_filters_corroborated_remasters_without_artist_ban() {
        use crate::player::preferences::{Candidate, VoteHint};
        let env = setup_env("dislike-evidence");
        let tracks = insert_db_tracks(&env, 2);
        let path = "plugin://fixture/Original";
        let hint = VoteHint {
            title: "Orilla".into(),
            artists: vec!["Act".into()],
            album: "Río".into(),
            duration_ms: 190_000,
        };
        env.db
            .upsert_plugin_track_map(&crate::db::PluginTrackMapRow {
                plugin_uri: path.into(),
                local_track_id: Some(tracks[0].id),
                title: "Original".into(),
                artist: "Act".into(),
                album: "Río".into(),
                duration_ms: 190_000,
                artwork_url: None,
                mime_type: String::new(),
                bitrate: 0,
                lossless: false,
                updated_at: 0,
            })
            .unwrap();
        env.player
            .set_plugin_track_reaction_with_hint(
                "fixture",
                "Original",
                PluginTrackReaction::Dislike,
                Some(&hint),
            )
            .unwrap();
        let p = env.db.track_preferences().unwrap();
        let next = Candidate {
            path: "plugin://fixture/other",
            title: "Otra",
            credit: "Act",
            album: "Río",
            duration_ms: 190_000,
        };
        assert!(
            !p.veto_local(&tracks[0]),
            "legacy map alone must never reject another file"
        );
        assert!(!p.veto(next));
        assert_eq!(p.negative_cost(next, false), 0);
        assert!(p.veto(Candidate {
            title: "Orilla - Remastered 2022",
            ..next
        }));
        assert!(!p.veto(Candidate {
            title: "Orilla (Live)",
            ..next
        }));
        assert!(!p.veto(Candidate {
            title: "Orilla - Remaster",
            credit: "Another Act",
            ..next
        }));
        let more = VoteHint {
            title: "Hay dos".into(),
            ..hint
        };
        env.player
            .set_plugin_track_reaction_with_hint(
                "fixture",
                "OtherDislike",
                PluginTrackReaction::Dislike,
                Some(&more),
            )
            .unwrap();
        let p = env.db.track_preferences().unwrap();
        assert!(p.negative_cost(next, false) > 0);
        assert_eq!(p.negative_cost(next, true), 0);
        assert!(!p.veto(next));
        let liked = VoteHint {
            title: "Favorita".into(),
            ..more
        };
        env.player
            .set_plugin_track_reaction_with_hint(
                "fixture",
                "Love",
                PluginTrackReaction::Like,
                Some(&liked),
            )
            .unwrap();
        assert_eq!(
            env.db
                .track_preferences()
                .unwrap()
                .negative_cost(next, false),
            0
        );
        env.player
            .set_plugin_track_reaction("fixture", "Original", PluginTrackReaction::None)
            .unwrap();
        let p = env.db.track_preferences().unwrap();
        assert!(!p.veto_local(&tracks[0]));
        assert!(!p.veto(Candidate {
            title: "Orilla - Remaster",
            ..next
        }));
        assert!(env
            .db
            .get_plugin_track_map("plugin://fixture/Love")
            .unwrap()
            .is_none());
    }

    #[test]
    fn local_station_preserves_manual_tail_and_refills_without_a_provider() {
        let env = setup_env("local-station");
        let tracks = insert_db_tracks(&env, 4);
        env.player
            .play_queue(vec![tracks[0].clone(), tracks[1].clone()], 0)
            .unwrap();
        let manual = env.player.queue()[1].clone();
        env.player
            .play_local_station(
                tracks[2].clone(),
                vec![tracks[1].clone(), tracks[3].clone(), tracks[3].clone()],
            )
            .unwrap();
        let queue = env.player.queue();
        assert_eq!(queue[1].track_id, tracks[2].id);
        assert_eq!(queue[2], manual);
        assert_eq!(queue[3].track_id, tracks[3].id);
        for _ in 0..8 {
            let before = env.player.snapshot();
            let snapshot = env.player.handle_eof().unwrap();
            assert!(snapshot.playing);
            assert_ne!(before.track_id, snapshot.track_id);
            let queue = env.player.queue();
            let tail = &queue[snapshot.queue_index..];
            assert_eq!(
                tail.iter()
                    .map(|row| row.track_id)
                    .collect::<HashSet<_>>()
                    .len(),
                tail.len()
            );
            assert!(tail.len() >= 2);
        }
        env.player.clear_queue_except_current().unwrap();
        assert_eq!(env.player.queue().len(), 1);
        assert!(!env.player.handle_eof().unwrap().playing);
    }

    #[test]
    fn local_station_respects_deliberate_single_track_and_repeat_one() {
        let env = setup_env("local-station-repeat");
        let tracks = insert_db_tracks(&env, 2);
        // Enqueue on an empty queue corresponds to "Reproducir solo esta pista".
        env.player.enqueue(vec![tracks[0].clone()]).unwrap();
        assert_eq!(env.player.queue().len(), 1);
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::One,
            })
            .unwrap();
        env.player
            .play_local_station(tracks[0].clone(), vec![tracks[1].clone()])
            .unwrap();
        assert_eq!(env.player.queue().len(), 1);
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::Off,
            })
            .unwrap();
        assert_eq!(env.player.queue().len(), 2);
    }

    #[test]
    fn local_context_waits_for_the_manual_tail_then_reuses_a_small_library() {
        let env = setup_env("local-context-tail");
        let tracks = insert_db_tracks(&env, 2);
        env.player
            .play_local_station_from_row(tracks.clone(), 0, tracks.clone())
            .unwrap();
        let queued = env.player.queue();
        assert_eq!(queued.len(), 2);
        assert_eq!(queued[1].track_id, tracks[1].id);

        env.player
            .play_local_station_from_row(tracks.clone(), 1, tracks.clone())
            .unwrap();
        let extended = env.player.queue();
        assert_eq!(extended[..2], queued);
        assert_eq!(env.player.snapshot().queue_index, 1);
        assert_eq!(extended.len(), 3);
        assert_eq!(extended[2].track_id, tracks[0].id);
        assert_ne!(extended[2].entry_id, extended[0].entry_id);
        assert_eq!(
            env.player.handle_eof().unwrap().track_id,
            Some(tracks[0].id)
        );
    }

    #[test]
    fn local_context_choice_leaves_a_different_manual_tail_in_place() {
        let env = setup_env("local-context-manual");
        let tracks = insert_db_tracks(&env, 4);
        env.player.play_queue(tracks[..2].to_vec(), 0).unwrap();
        let manual = env.player.queue()[1].clone();
        env.player
            .play_local_station_from_row(tracks[2..].to_vec(), 1, tracks.clone())
            .unwrap();
        let extended = env.player.queue();
        assert_eq!(
            extended.len(),
            3,
            "do not add recommendations before the manual tail plays"
        );
        assert_eq!(extended[1].track_id, tracks[3].id);
        assert_eq!(extended[2], manual);
        let next = env.player.handle_eof().unwrap();
        assert_eq!(next.track_id, Some(tracks[1].id));
        assert!(env.player.queue().len() > 3);
    }

    #[test]
    fn local_context_repeat_all_and_sleep_preserve_the_program() {
        let env = setup_env("local-context-blocked");
        let tracks = insert_db_tracks(&env, 2);
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::All,
            })
            .unwrap();
        env.player
            .play_local_station_from_row(tracks.clone(), 1, tracks.clone())
            .unwrap();
        assert_eq!(env.player.queue().len(), 2);
        assert_eq!(
            env.player.handle_eof().unwrap().track_id,
            Some(tracks[0].id)
        );

        env.player
            .dispatch(PlayerCommand::SetSleepTimer {
                mode: SleepTimerMode::EndOfTrack,
            })
            .unwrap();
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::Off,
            })
            .unwrap();
        env.player
            .play_local_station_from_row(tracks.clone(), 1, tracks)
            .unwrap();
        assert_eq!(env.player.queue().len(), 2);
        assert!(!env.player.handle_eof().unwrap().playing);
    }

    #[test]
    fn late_eof_after_clear_does_not_lock_the_player() {
        let env = setup_env("late-eof");
        env.player.play_queue(insert_db_tracks(&env, 1), 0).unwrap();
        env.player.clear_queue().unwrap();
        let count = env.sink.playback_events().len();
        let player = env.player.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || tx.send(player.handle_eof().unwrap()).unwrap());
        let snapshot = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("late EOF must not re-enter the queue mutex");
        assert_eq!(snapshot.queue_len, 0);
        assert_eq!(env.sink.playback_events().len(), count);
        let idle = env
            .player
            .dispatch(PlayerCommand::Seek { position_ms: 800 })
            .unwrap();
        assert_eq!(idle.position_ms, 0);
    }

    #[test]
    fn a_queued_eof_cannot_skip_an_explicit_selection_even_with_the_same_path() {
        let env = setup_env("stale-eof");
        let track = insert_db_tracks(&env, 1).remove(0);
        env.player.play_queue(vec![track.clone(); 3], 0).unwrap();
        let previous = env.audio.transport_epoch();
        env.player.play_queue_index(1).unwrap();
        let count = env.sink.playback_events().len();
        let result = env
            .player
            .handle_engine_eof(previous, TransportEnd::Eof)
            .unwrap();
        assert_eq!(result.queue_index, 1);
        assert!(result.playing);
        assert_eq!(env.sink.playback_events().len(), count);
        assert_eq!(
            env.db
                .get_track_by_id(track.id)
                .unwrap()
                .unwrap()
                .play_count,
            0
        );
        assert_eq!(env.player.handle_eof().unwrap().queue_index, 2);
        assert_eq!(
            env.db
                .get_track_by_id(track.id)
                .unwrap()
                .unwrap()
                .play_count,
            1
        );
    }

    #[test]
    fn a_queued_eof_cannot_skip_track_after_a_seek() {
        let env = setup_env("seek-stale-eof");
        let tracks = insert_db_tracks(&env, 2);
        env.player.play_queue(tracks.clone(), 0).unwrap();
        let previous = env.audio.transport_epoch();
        let seeked = env
            .player
            .dispatch(PlayerCommand::Seek { position_ms: 100 })
            .unwrap();
        assert_eq!(seeked.queue_index, 0);
        assert_eq!(seeked.track_id, Some(tracks[0].id));
        assert_eq!(seeked.position_ms, 100);
        assert!(seeked.playing && !seeked.paused);
        let count = env.sink.playback_events().len();
        let result = env
            .player
            .handle_engine_eof(previous, TransportEnd::Eof)
            .unwrap();
        assert_eq!(result.queue_index, 0);
        assert_eq!(result.track_id, Some(tracks[0].id));
        assert_eq!(result.position_ms, 100);
        assert!(result.playing && !result.paused);
        assert_eq!(env.sink.playback_events().len(), count);
        // A fresh EOF for the current transport still advances the queue.
        assert_eq!(env.player.handle_eof().unwrap().queue_index, 1);
    }

    #[test]
    fn old_sleep_watcher_cannot_cancel_a_replacement_timer() {
        let env = setup_env("stale-sleep");
        env.player.play_queue(insert_db_tracks(&env, 1), 0).unwrap();
        for minutes in [1, 2] {
            env.player
                .dispatch(PlayerCommand::SetSleepTimer {
                    mode: SleepTimerMode::Minutes(minutes),
                })
                .unwrap();
        }
        let current = env.player.lock_state().sleep_generation;
        env.player.expire_sleep_timer(current - 1);
        let snapshot = env.player.snapshot();
        assert!(snapshot.playing);
        assert_eq!(snapshot.sleep_timer_mode, SleepTimerMode::Minutes(2));
        env.player.expire_sleep_timer(current);
        let expired = env.player.snapshot();
        assert!(expired.paused && !expired.playing);
        assert_eq!(expired.sleep_timer_mode, SleepTimerMode::Off);
    }

    #[test]
    fn inactive_queue_ignores_eof_and_does_not_count_a_play() {
        let env = setup_env("inactive-eof");
        let tracks = insert_db_tracks(&env, 2);
        env.player.play_queue(tracks.clone(), 0).unwrap();
        for command in [PlayerCommand::Pause, PlayerCommand::Stop] {
            let inactive = env.player.dispatch(command).unwrap();
            let count = env.sink.playback_events().len();
            let after = env.player.handle_eof().unwrap();
            assert_eq!(after.track_id, inactive.track_id);
            assert_eq!(after.paused, inactive.paused);
            assert!(!after.playing);
            assert_eq!(env.sink.playback_events().len(), count);
        }
        assert_eq!(
            env.db
                .get_track_by_id(tracks[0].id)
                .unwrap()
                .unwrap()
                .play_count,
            0
        );
    }

    #[test]
    fn seek_persists_the_session_after_a_short_debounce() {
        let env = setup_env("seek-debounce");
        let tracks = insert_db_tracks(&env, 1);
        env.player.play_queue(tracks, 0).unwrap();
        env.player.dispatch(PlayerCommand::Pause).unwrap();
        env.player
            .dispatch(PlayerCommand::Seek { position_ms: 120 })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Ok(bytes) = fs::read(env.paths.session_path()) {
                if let Ok(stored) = serde_json::from_slice::<PersistedSession>(&bytes) {
                    if stored.position_ms == 120 {
                        break;
                    }
                }
            }
            assert!(Instant::now() < deadline, "seek was never persisted");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn queue_prune_keeps_the_playing_occurrence_and_only_it_can_finish() {
        let env = setup_env("queue-prune-playing");
        let tracks = insert_db_tracks(&env, 2);
        env.player
            .play_queue(
                vec![
                    tracks[0].clone(),
                    tracks[1].clone(),
                    tracks[0].clone(),
                    tracks[1].clone(),
                ],
                2,
            )
            .unwrap();
        env.player
            .dispatch(PlayerCommand::Seek { position_ms: 135 })
            .unwrap();
        let before = env.player.queue();
        assert_ne!(before[0].entry_id, before[2].entry_id);
        let epoch = env.audio.transport_epoch();

        let (snapshot, queue) = env.player.clear_queue_except_current().unwrap();
        assert_eq!(queue, vec![before[2].clone()]);
        assert_eq!(snapshot.queue_index, 0);
        assert_eq!(snapshot.queue_len, 1);
        assert_eq!(snapshot.track_id, Some(tracks[0].id));
        assert_eq!(snapshot.position_ms, 135);
        assert!(snapshot.playing && !snapshot.paused);
        assert_eq!(
            env.audio.transport_epoch(),
            epoch,
            "must not restart or stop"
        );
        let stored: PersistedSession =
            serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
        assert_eq!(stored.queue, queue);
        assert_eq!(stored.queue_index, 0);
        assert_eq!(stored.position_ms, 135);
        assert!(stored.original_queue.is_empty());

        // A normal EOF remains valid after a queue edit. It ends playback
        // without promoting the discarded next row or clearing the selection.
        let ended = env
            .player
            .handle_engine_eof(epoch, TransportEnd::Eof)
            .unwrap();
        assert!(!ended.playing && !ended.paused);
        assert_eq!(ended.track_id, Some(tracks[0].id));
        assert_eq!(env.player.queue(), queue);
        assert_eq!(
            env.db
                .get_track_by_id(tracks[0].id)
                .unwrap()
                .unwrap()
                .play_count,
            1
        );
        assert_eq!(
            env.db
                .get_track_by_id(tracks[1].id)
                .unwrap()
                .unwrap()
                .play_count,
            0
        );
    }

    #[test]
    fn queue_prune_preserves_restored_seek_and_shuffle_order_on_new_insertions() {
        let env = setup_env("queue-prune-restored");
        let tracks = insert_db_tracks(&env, 2);
        env.player
            .play_queue(
                vec![tracks[0].clone(), tracks[1].clone(), tracks[0].clone()],
                2,
            )
            .unwrap();
        let selected = env.player.queue()[2].clone();
        env.player
            .dispatch(PlayerCommand::Seek { position_ms: 165 })
            .unwrap();
        env.player
            .dispatch(PlayerCommand::SetShuffle { enabled: true })
            .unwrap();
        env.player.dispatch(PlayerCommand::Pause).unwrap();

        let restored = Player::new(
            Arc::new(AudioEngine::new_with_options(
                Arc::new(NullEventSink),
                false,
            )),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
            Arc::new(NullEventSink),
            env.paths.clone(),
        );
        let before = restored.restore_session().unwrap();
        assert!(before.shuffle && before.paused && !before.playing);
        assert_eq!(restored.queue()[before.queue_index], selected);
        let epoch = restored.inner.audio.transport_epoch();
        let (paused, queue) = restored.clear_queue_except_current().unwrap();
        assert!(paused.shuffle && paused.paused && !paused.playing);
        assert_eq!(paused.position_ms, 165);
        assert_eq!(queue, vec![selected.clone()]);
        assert_eq!(restored.inner.audio.transport_epoch(), epoch);
        let stored: PersistedSession =
            serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
        assert_eq!(stored.queue, queue);
        assert_eq!(stored.original_queue, queue);
        assert_eq!(stored.position_ms, 165);
        assert!(stored.shuffle);

        restored
            .enqueue(vec![tracks[0].clone(), tracks[1].clone()])
            .unwrap();
        let new_queue = restored.queue();
        restored
            .dispatch(PlayerCommand::SetShuffle { enabled: false })
            .unwrap();
        assert_eq!(restored.queue(), new_queue);
        assert_eq!(new_queue[0], selected);
        assert_eq!(new_queue[1].track_id, selected.track_id);
        assert_ne!(new_queue[1].entry_id, selected.entry_id);
        assert_eq!(new_queue[2].track_id, tracks[1].id);
        let resumed = restored.dispatch(PlayerCommand::Resume).unwrap();
        assert!(resumed.playing && !resumed.paused);
        assert_eq!(resumed.position_ms, 165);
    }

    #[test]
    fn queue_prune_handles_empty_and_unselected_queues_without_starting_anything() {
        let env = setup_env("queue-prune-empty");
        let (empty, queue) = env.player.clear_queue_except_current().unwrap();
        assert!(queue.is_empty() && empty.track_id.is_none() && !empty.playing);
        assert!(!env.paths.session_path().exists());

        let tracks = insert_db_tracks(&env, 2);
        env.player.play_queue(tracks, 1).unwrap();
        let current = env.player.queue()[1].clone();
        env.player.dispatch(PlayerCommand::Stop).unwrap();
        let (stopped, queue) = env.player.clear_queue_except_current().unwrap();
        assert!(!stopped.playing && !stopped.paused);
        assert_eq!(queue, vec![current]);
        assert!(env.paths.session_path().is_file());

        // A queue can exist with no current selection. This operation must
        // not choose an arbitrary row just to keep something.
        env.player.lock_state().queue_index = None;
        let (empty, queue) = env.player.clear_queue_except_current().unwrap();
        assert!(queue.is_empty() && empty.track_id.is_none() && !empty.playing);
        assert!(!env.paths.session_path().exists());
    }

    #[cfg(windows)]
    #[test]
    fn locked_session_keeps_queue_intact_and_allows_retry() {
        use std::os::windows::fs::OpenOptionsExt;

        let env = setup_env("queue-locked-session");
        env.settings
            .patch(SettingsPatch {
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();
        env.player.play_queue(insert_db_tracks(&env, 2), 1).unwrap();
        env.player.dispatch(PlayerCommand::Pause).unwrap();
        let before = env.player.queue();
        let saved = fs::read(env.paths.session_path()).unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(env.paths.session_path())
            .unwrap();
        assert!(env.player.clear_queue_except_current().is_err());
        assert!(env.player.clear_queue().is_err());
        assert_eq!(env.player.queue(), before);
        assert_eq!(fs::read(env.paths.session_path()).unwrap(), saved);
        drop(lock);
        let (_, queue) = env.player.clear_queue_except_current().unwrap();
        assert_eq!(queue, before[1..]);
        let restored: PersistedSession =
            serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
        assert_eq!(restored.queue, queue);
        assert_eq!(restored.queue_index, 0);
    }

    #[test]
    fn queue_prune_conflict_does_not_touch_queue_session_or_playback() {
        let env = setup_env("queue-prune-transition");
        env.player.play_queue(insert_db_tracks(&env, 2), 0).unwrap();
        let before = env.player.queue();
        let prior = fs::read(env.paths.session_path()).unwrap();
        let epoch = env.audio.transport_epoch();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let release_rx = Mutex::new(release_rx);
        env.audio.set_eof_callback(Arc::new(move || {
            let _ = entered_tx.send(());
            let _ = release_rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(3));
        }));
        env.audio.simulate_promotion_notice().unwrap();
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();

        let result = env.player.clear_queue_except_current();
        release_tx.send(()).unwrap();
        assert!(
            matches!(result, Err(CoreError::Conflict(message)) if message.contains("cambiando"))
        );
        assert_eq!(env.player.queue(), before);
        assert_eq!(fs::read(env.paths.session_path()).unwrap(), prior);
        assert_eq!(env.audio.transport_epoch(), epoch);
        assert!(env.player.snapshot().playing);
    }

    #[test]
    fn removing_the_only_row_forgets_the_saved_session() {
        let env = setup_env("remove-final");
        env.player.play_queue(insert_db_tracks(&env, 1), 0).unwrap();
        assert!(env.paths.session_path().is_file());
        let empty = env.player.remove_from_queue(0).unwrap();
        assert_eq!(empty.queue_len, 0);
        env.player.save_session();
        assert!(!env.paths.session_path().exists());
        assert_eq!(env.player.restore_session().unwrap().queue_len, 0);
    }

    #[test]
    fn removing_the_selection_preserves_pause_and_updates_duration() {
        let env = setup_env("remove-selection");
        env.settings
            .patch(SettingsPatch {
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();
        let mut tracks = insert_db_tracks(&env, 2);
        tracks[0].duration_ms = 5_000;
        tracks[1].duration_ms = 7_000;
        env.player.play_queue(tracks.clone(), 0).unwrap();
        env.player.dispatch(PlayerCommand::Pause).unwrap();
        let paused = env.player.remove_from_queue(0).unwrap();
        assert!(!paused.playing && paused.paused);
        assert_eq!(paused.track_id, Some(tracks[1].id));
        assert_eq!(paused.position_ms, 0);
        assert_eq!(paused.duration_ms, 7_000);
        let resumed = env.player.dispatch(PlayerCommand::Resume).unwrap();
        assert!(resumed.playing && !resumed.paused);
        assert_eq!(resumed.track_id, Some(tracks[1].id));

        env.player.play_queue(tracks.clone(), 1).unwrap();
        let stopped = env.player.remove_from_queue(1).unwrap();
        assert!(!stopped.playing && !stopped.paused);
        assert_eq!(stopped.track_id, Some(tracks[0].id));
        assert_eq!(stopped.duration_ms, 5_000);
    }

    #[test]
    fn list_playback_skips_failed_rows_with_warning_and_keeps_queue_intact() {
        let env = setup_env("skip-warning");
        let tracks = insert_db_tracks(&env, 2);
        env.settings
            .patch(SettingsPatch {
                gapless_playback: Some(false),
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();
        let broken = Track {
            path: "plugin://unavailable/row".into(),
            title: "Broken remote".into(),
            duration_ms: 12_000,
            ..Track::default()
        };
        env.player
            .play_queue(vec![tracks[0].clone(), broken, tracks[1].clone()], 0)
            .unwrap();
        let before = env.player.queue();

        let after_eof = env.player.handle_eof().unwrap();
        assert!(after_eof.playing);
        assert_eq!(after_eof.queue_index, 2);
        assert_eq!(after_eof.track_id, Some(tracks[1].id));
        assert_eq!(env.player.queue(), before, "queue order must be untouched");
        let warnings: Vec<_> = env
            .sink
            .events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                CoreEvent::PlaybackWarning { title, skipped, .. } => {
                    Some((title.clone(), *skipped))
                }
                _ => None,
            })
            .collect();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].0, "Broken remote");
        assert!(warnings[0].1);

        // Manual selection still fails loudly and keeps the row selected for retry.
        assert!(env.player.play_queue_index(1).is_err());
        let manual = env.player.snapshot();
        assert!(!manual.playing);
        assert_eq!(manual.queue_index, 1);
        assert_eq!(env.player.queue(), before);
    }

    #[test]
    fn list_playback_stops_when_every_row_fails_without_dropping_rows() {
        let env = setup_env("skip-all-fail");
        let tracks = insert_db_tracks(&env, 1);
        env.player.play_queue(tracks, 0).unwrap();
        let before = env.player.queue();
        {
            let mut state = env.player.lock_state();
            state.loop_mode = LoopMode::All;
            for item in &mut state.queue {
                item.track_id = 0;
                item.path = "plugin://unavailable/row".into();
                item.title = "Broken".into();
            }
            state.playing = true;
            state.paused = false;
        }
        let stopped = env.player.handle_eof().unwrap();
        assert!(!stopped.playing);
        assert_eq!(stopped.queue_len, 1);
        assert_eq!(env.player.queue().len(), before.len());
        let warnings = env
            .sink
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|event| matches!(event, CoreEvent::PlaybackWarning { .. }))
            .count();
        assert_eq!(warnings, 1, "a single failing row is attempted once");
    }

    #[test]
    fn failed_plugin_resolution_publishes_a_stopped_selection() {
        let env = setup_env("failed-plugin");
        env.player.play_queue(insert_db_tracks(&env, 1), 0).unwrap();
        let missing = Track {
            path: "plugin://unavailable/track".into(),
            title: "Unavailable".into(),
            duration_ms: 12_000,
            ..Track::default()
        };
        assert!(env.player.play_queue(vec![missing], 0).is_err());
        let snapshot = env.player.snapshot();
        assert!(!snapshot.playing && !snapshot.paused);
        assert_eq!(snapshot.position_ms, 0);
        let events = env.sink.playback_events();
        let last = events.last().unwrap();
        assert!(!last.playing);
        assert_eq!(last.title, "Unavailable");
    }

    #[test]
    fn last_remote_track_extends_queue_with_unique_radio_tracks() {
        let env = setup_env("auto-radio");
        let package = env.root.join("radio-package");
        fs::create_dir_all(&package).unwrap();
        let manifest = serde_json::json!({
            "id": "radio-fixture",
            "name": "Radio fixture",
            "version": "1.0.0",
            "apiVersion": 1,
            "runtime": "js",
            "entry": "index.js",
            "capabilities": ["search", "stream"]
        });
        fs::write(
            package.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        fs::write(
            package.join("index.js"),
            r#"
            globalThis.plugin = {
                search() { return { items: [] }; },
                getRadio(kind, id, page) {
                    return { tracks: [
                        { remoteId: "seed", title: "Seed again", durationMs: 180000 },
                        { remoteId: "next-1", title: "Next one", artists: ["B"], durationMs: 200000 },
                        { remoteId: "next-1", title: "Duplicate", durationMs: 200000 },
                        { remoteId: "next-2", title: "Next two", artists: ["C"], durationMs: 210000 }
                    ] };
                }
            };
            "#,
        )
        .unwrap();
        let manager = Arc::new(PluginManager::new(
            env.paths.plugins_dir(),
            env.paths.plugin_registry_cache_dir(),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
        ));
        manager.install_from_dir(&package).unwrap();
        manager.set_enabled("radio-fixture", true).unwrap();
        env.player.set_plugins(manager);
        {
            let mut state = env.player.lock_state();
            state.queue = vec![queue_item(&Track {
                path: "plugin://radio-fixture/seed".into(),
                title: "Seed".into(),
                duration_ms: 180_000,
                ..Track::default()
            })];
            state.queue_index = Some(0);
            state.playing = true;
            state.paused = false;
        }
        env.player.refresh_preload();
        let deadline = Instant::now() + Duration::from_secs(5);
        while env.player.queue().len() < 3 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let queue = env.player.queue();
        assert_eq!(queue.len(), 3, "radio should append only new unique tracks");
        assert_eq!(queue[0].path, "plugin://radio-fixture/seed");
        assert_eq!(queue[1].path, "plugin://radio-fixture/next-1");
        assert_eq!(queue[1].title, "Next one");
        assert_eq!(queue[2].path, "plugin://radio-fixture/next-2");
        assert!(queue.iter().all(|item| !item.entry_id.is_empty()));
    }

    #[test]
    fn local_track_bridges_to_plugin_radio_when_online() {
        let env = setup_env("local-to-plugin-radio");
        let tracks = insert_db_tracks(&env, 2);
        let package = env.root.join("bridge-package");
        fs::create_dir_all(&package).unwrap();
        let manifest = serde_json::json!({
            "id": "bridge-fixture",
            "name": "Bridge fixture",
            "version": "1.0.0",
            "apiVersion": 1,
            "runtime": "js",
            "entry": "index.js",
            "capabilities": ["search", "stream"]
        });
        fs::write(
            package.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        let mut local_seed = tracks[0].clone();
        local_seed.artists = vec!["Seed Artist".into()];
        local_seed.duration_ms = 180_000;
        let seed_title = local_seed.title.clone();
        let seed_artist = local_seed.artists.join(", ");
        fs::write(
            package.join("index.js"),
            format!(
                r#"
                globalThis.plugin = {{
                    search(query, kind, page) {{
                        return {{ items: [{{
                            kind: "track",
                            remoteId: "matched-local",
                            title: {seed_title:?},
                            artists: [{seed_artist:?}],
                            durationMs: 180000
                        }}] }};
                    }},
                    getRadio(kind, id, page) {{
                        if (id !== "matched-local") return {{ tracks: [] }};
                        return {{ tracks: [
                            {{ remoteId: "matched-local", title: {seed_title:?}, artists: [{seed_artist:?}], durationMs: 180000 }},
                            {{ remoteId: "bridge-next-1", title: "Bridge One", artists: ["Radio Artist"], durationMs: 200000 }},
                            {{ remoteId: "bridge-next-2", title: "Bridge Two", artists: ["Other Artist"], durationMs: 210000 }}
                        ] }};
                    }}
                }};
                "#
            ),
        )
        .unwrap();
        let manager = Arc::new(PluginManager::new(
            env.paths.plugins_dir(),
            env.paths.plugin_registry_cache_dir(),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
        ));
        manager.install_from_dir(&package).unwrap();
        manager.set_enabled("bridge-fixture", true).unwrap();
        env.player.set_plugins(manager);

        env.player.play_queue(vec![local_seed], 0).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while env.player.queue().len() < 3 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let queue = env.player.queue();
        assert_eq!(queue.len(), 3, "local track should bridge to plugin radio");
        assert_eq!(queue[0].track_id, tracks[0].id);
        assert_eq!(queue[1].path, "plugin://bridge-fixture/bridge-next-1");
        assert_eq!(queue[2].path, "plugin://bridge-fixture/bridge-next-2");
        let auto_entries = env.player.queue_radio_entries();
        assert!(!auto_entries.contains(&queue[0].entry_id));
        assert!(auto_entries.contains(&queue[1].entry_id));
        assert!(auto_entries.contains(&queue[2].entry_id));
    }

    #[test]
    fn local_album_play_falls_back_to_sqlite_when_offline_or_no_plugin() {
        let env = setup_env("local-album-fallback");
        let tracks = insert_db_tracks(&env, 5);
        env.settings
            .patch(SettingsPatch {
                internet_enabled: Some(false),
                ..Default::default()
            })
            .unwrap();
        env.player
            .set_recommendation_exclusion("track", "", &tracks[3].path, "", true)
            .unwrap();

        // Playing a 2-track album leaves the programmed tail untouched while track 0 plays.
        env.player
            .play_queue(vec![tracks[0].clone(), tracks[1].clone()], 0)
            .unwrap();
        assert_eq!(env.player.queue().len(), 2);

        // Moving to the last track of the album triggers automatic SQLite fallback.
        env.player.dispatch(PlayerCommand::Next).unwrap();
        let queue = env.player.queue();
        assert!(
            queue.len() > 2,
            "reaching the end of a local album should auto-append SQLite candidates"
        );
        let auto_entries = env.player.queue_radio_entries();
        let appended: Vec<_> = queue[2..].iter().collect();
        assert!(appended
            .iter()
            .all(|item| auto_entries.contains(&item.entry_id)));
        assert!(appended.iter().all(|item| item.track_id != tracks[1].id));
        assert!(
            appended.iter().all(|item| item.track_id != tracks[3].id),
            "disliked local track must be excluded from automatic fallback"
        );
        assert!(appended
            .iter()
            .any(|item| item.track_id == tracks[2].id || item.track_id == tracks[4].id));
    }

    #[test]
    fn infinite_queue_disabled_blocks_both_local_and_plugin_extension() {
        let env = setup_env("infinite-queue-disabled");
        let tracks = insert_db_tracks(&env, 3);
        env.settings
            .patch(SettingsPatch {
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert!(!env.settings.get().infinite_queue);

        let package = env.root.join("disabled-iq-package");
        fs::create_dir_all(&package).unwrap();
        let manifest = serde_json::json!({
            "id": "disabled-iq-fixture",
            "name": "Disabled IQ fixture",
            "version": "1.0.0",
            "apiVersion": 1,
            "runtime": "js",
            "entry": "index.js",
            "capabilities": ["search", "stream"]
        });
        fs::write(
            package.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        fs::write(
            package.join("index.js"),
            r#"
            globalThis.plugin = {
                search() { return { items: [{ kind: "track", remoteId: "r1", title: "R1", artists: ["A"], durationMs: 180000 }] }; },
                getRadio() { return { tracks: [{ remoteId: "r2", title: "R2", artists: ["B"], durationMs: 180000 }] }; }
            };
            "#,
        )
        .unwrap();
        let manager = Arc::new(PluginManager::new(
            env.paths.plugins_dir(),
            env.paths.plugin_registry_cache_dir(),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
        ));
        manager.install_from_dir(&package).unwrap();
        manager.set_enabled("disabled-iq-fixture", true).unwrap();
        env.player.set_plugins(manager);

        // Local single track must NOT extend via SQLite or plugin.
        env.player.play_queue(vec![tracks[0].clone()], 0).unwrap();
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(env.player.queue().len(), 1);

        // Explicit local station must NOT extend either.
        env.player
            .play_local_station(
                tracks[0].clone(),
                vec![tracks[1].clone(), tracks[2].clone()],
            )
            .unwrap();
        assert_eq!(env.player.queue().len(), 1);

        // Plugin track must NOT extend either.
        {
            let mut state = env.player.lock_state();
            state.queue = vec![queue_item(&Track {
                path: "plugin://disabled-iq-fixture/seed".into(),
                title: "Seed".into(),
                duration_ms: 180_000,
                ..Track::default()
            })];
            state.queue_index = Some(0);
            state.playing = true;
            state.paused = false;
        }
        env.player.refresh_preload();
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(env.player.queue().len(), 1);
    }

    #[test]
    fn local_reactions_rank_only_future_candidates_before_recording_dedup() {
        let env = setup_env("radio-reactions");
        let item = |id: &str, title: &str| {
            queue_item(&Track {
                path: format!("plugin://fixture/{id}"),
                title: title.into(),
                artists: vec!["Artist".into()],
                duration_ms: 60_000,
                ..Track::default()
            })
        };
        let manual = item("Muted", "Already selected");
        {
            let mut state = env.player.lock_state();
            state.queue = vec![manual.clone()];
            state.queue_index = Some(0);
        }
        {
            let mut extend = env.player.inner.queue_extend.lock().unwrap();
            extend.sequence = 4;
            extend.last_key = "in flight".into();
        }
        for (provider, remote, reaction) in [
            ("fixture", "Muted", PluginTrackReaction::Dislike),
            ("fixture", "best", PluginTrackReaction::Like),
            ("other", "muted", PluginTrackReaction::Dislike),
        ] {
            env.player
                .set_plugin_track_reaction(provider, remote, reaction)
                .unwrap();
        }
        assert_eq!(env.player.inner.queue_extend.lock().unwrap().sequence, 5);
        assert_eq!(env.player.queue()[0].entry_id, manual.entry_id);
        let candidates = vec![
            item("Muted", "Case collision"),
            item("muted", "Case collision"),
            item("alternate", "Same Recording"),
            item("best", "Same Recording"),
            item("other", "Neutral end"),
        ];
        let ranked = dislike::rank_auto_rows(&env.db.track_preferences().unwrap(), candidates);
        let mut batch = RadioBatch::new(vec![RadioTrackKey::from(&manual)], 16);
        batch.extend(ranked);
        assert_eq!(
            batch
                .items
                .iter()
                .map(|row| row.path.as_str())
                .collect::<Vec<_>>(),
            [
                "plugin://fixture/best",
                "plugin://fixture/muted",
                "plugin://fixture/other"
            ]
        );
        env.player
            .set_plugin_track_reaction("fixture", "Muted", PluginTrackReaction::None)
            .unwrap();
        let restored = dislike::rank_auto_rows(
            &env.db.track_preferences().unwrap(),
            vec![item("Muted", "Available")],
        );
        assert_eq!(restored.len(), 1);
    }

    #[test]
    fn early_radio_keeps_deliberate_transitions_in_the_remaining_queue() {
        let row = |path: &str| {
            queue_item(&Track {
                path: path.into(),
                ..Track::default()
            })
        };
        assert!(remaining_queue_is_from_source(&[], "playing"));
        assert!(remaining_queue_is_from_source(
            &[row("plugin://playing/album-track")],
            "playing"
        ));
        assert!(!remaining_queue_is_from_source(
            &[row("plugin://playing/album-track"), row("music/next.wav")],
            "playing"
        ));
        assert!(!remaining_queue_is_from_source(
            &[row("plugin://other-source/next")],
            "playing"
        ));
    }

    #[test]
    fn radio_extension_replenishes_early_paginates_and_rejects_duplicate_versions() {
        let env = setup_env("auto-radio-early");
        let package = env.root.join("radio-pagination-package");
        fs::create_dir_all(&package).unwrap();
        let manifest = serde_json::json!({
            "id": "radio-paged",
            "name": "Paged radio fixture",
            "version": "1.0.0",
            "apiVersion": 1,
            "runtime": "js",
            "entry": "index.js",
            "capabilities": ["search", "stream"]
        });
        fs::write(
            package.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        fs::write(
            package.join("index.js"),
            r#"
            globalThis.plugin = {
                search() { return { items: [] }; },
                getRadio(kind, id, page) {
                    if (page === 0) {
                        return {
                            tracks: [
                                { remoteId: "lamb-poolside", title: "Lamb's Wool (with Poolside)",
                                  artists: ["Foster The People", "Poolside"], durationMs: 295000 },
                                { remoteId: "lamb-remaster", title: "Lamb's Wool - Official Audio",
                                  artists: ["Foster The People"], durationMs: 277000 },
                                { remoteId: "unique-1", title: "Unique Song",
                                  artists: ["Other Artist"], durationMs: 200000 }
                            ],
                            nextPage: 1
                        };
                    }
                    return {
                        tracks: [
                            { remoteId: "unique-2", title: "Another Song",
                              artists: ["Third Artist"], durationMs: 210000 }
                        ],
                        nextPage: null
                    };
                }
            };
            "#,
        )
        .unwrap();
        let manager = Arc::new(PluginManager::new(
            env.paths.plugins_dir(),
            env.paths.plugin_registry_cache_dir(),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
        ));
        manager.install_from_dir(&package).unwrap();
        manager.set_enabled("radio-paged", true).unwrap();
        env.player.set_plugins(manager);
        {
            let mut state = env.player.lock_state();
            state.queue = vec![
                queue_item(&Track {
                    path: "plugin://radio-paged/lamb".into(),
                    title: "Lamb's Wool".into(),
                    artists: vec!["Foster The People".into()],
                    duration_ms: 277_000,
                    ..Track::default()
                }),
                queue_item(&Track {
                    path: "plugin://radio-paged/upcoming".into(),
                    title: "Upcoming".into(),
                    artists: vec!["Someone".into()],
                    duration_ms: 180_000,
                    ..Track::default()
                }),
            ];
            state.queue_index = Some(0);
            state.playing = true;
            state.paused = false;
        }
        env.player.refresh_preload();
        let deadline = Instant::now() + Duration::from_secs(5);
        while env.player.queue().len() < 4 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let queue = env.player.queue();
        assert_eq!(
            queue.len(),
            4,
            "early extension should append both unique pages while dropping duplicate versions"
        );
        let paths: Vec<_> = queue.iter().map(|item| item.path.as_str()).collect();
        assert!(paths.contains(&"plugin://radio-paged/unique-1"));
        assert!(paths.contains(&"plugin://radio-paged/unique-2"));
        assert!(!paths.iter().any(|path| path.contains("lamb-")));
    }

    #[test]
    fn radio_reclaims_only_consumed_recommendations_and_keeps_manual_insertions_first() {
        let row = |n| {
            queue_item(&Track {
                path: format!("plugin://fixture/{n}"),
                ..Track::default()
            })
        };
        let queue: Vec<_> = (0..MAX_STORED_QUEUE).map(row).collect();
        let mut state = PlayerState {
            queue_index: Some(MAX_STORED_QUEUE - 2),
            original_queue: queue.clone(),
            radio: QueueRadio {
                entries: queue[1..].iter().map(|row| row.entry_id.clone()).collect(),
                ..QueueRadio::default()
            },
            queue,
            shuffle: true,
            ..PlayerState::default()
        };
        let manual = state.queue[0].entry_id.clone();
        let first_radio = state.queue[1].entry_id.clone();
        let selected = state.current_item().unwrap().entry_id.clone();
        let index = state.queue_index.unwrap();
        assert!(state.radio_capacity(index) > 0);
        assert_eq!(
            before_radio_tail(&state.queue, index + 1, &state.radio),
            index + 1
        );
        state.append_radio(vec![row(MAX_STORED_QUEUE)]);
        assert_eq!(state.queue.len(), MAX_STORED_QUEUE);
        assert_eq!(state.queue[0].entry_id, manual);
        assert_eq!(state.current_item().unwrap().entry_id, selected);
        assert!(!state.radio.entries.contains(&first_radio));
        assert!(state
            .original_queue
            .iter()
            .all(|row| row.entry_id != first_radio));
        assert_eq!(state.original_queue.len(), MAX_STORED_QUEUE);
    }

    #[test]
    fn recording_fingerprint_matches_versions_but_not_unrelated_artists() {
        let studio = recording_fingerprint("Lamb's Wool", "Foster The People", 277_000);
        let collaboration = recording_fingerprint(
            "Lamb's Wool (with Poolside)",
            "Foster The People, Poolside",
            295_000,
        );
        let unrelated = recording_fingerprint("Lamb's Wool", "Another Artist", 277_000);
        assert!(same_recording(&studio, &collaboration));
        assert!(!same_recording(&studio, &unrelated));

        let accented = recording_fingerprint("Canción (Remastered 2011)", "Chino & Nacho", 250_000);
        let plain = recording_fingerprint("Cancion", "Chino y Nacho", 245_000);
        assert!(same_recording(&accented, &plain));

        let different_titles = recording_fingerprint("Lamb's Wool", "Foster The People", 277_000);
        let other_song = recording_fingerprint("Imagination", "Foster The People", 277_000);
        assert!(!same_recording(&different_titles, &other_song));
    }

    #[test]
    fn loudness_db_becomes_playback_attenuation_only() {
        assert_eq!(playback_normalization_gain(None), 1.0);
        assert_eq!(playback_normalization_gain(Some(0.0)), 1.0);
        assert_eq!(playback_normalization_gain(Some(-4.0)), 1.0);
        assert_eq!(playback_normalization_gain(Some(f32::NAN)), 1.0);
        let gain = playback_normalization_gain(Some(9.0));
        assert!(
            (gain - 0.354_813).abs() < 0.0001,
            "9 dB should attenuate to about 0.355, got {gain}"
        );
    }

    #[test]
    fn saved_shuffle_window_keeps_the_same_occurrences_in_both_orders() {
        let env = setup_env("shuffle-window");
        let original: Vec<_> = (0..MAX_STORED_QUEUE + 3)
            .map(|i| {
                queue_item(&Track {
                    path: format!("plugin://fixture/{}", i % 2),
                    ..Track::default()
                })
            })
            .collect();
        {
            let mut state = env.player.lock_state();
            state.original_queue = original.clone();
            state.queue = original.iter().rev().cloned().collect();
            state.queue_index = Some(0);
            state.shuffle = true;
        }
        env.player.save_session();
        assert_eq!(
            env.player.restore_session().unwrap().queue_len,
            MAX_STORED_QUEUE
        );
        let snapshot = env
            .player
            .dispatch(PlayerCommand::SetShuffle { enabled: false })
            .unwrap();
        assert_eq!(snapshot.queue_len, MAX_STORED_QUEUE);
        assert_eq!(snapshot.queue_index, MAX_STORED_QUEUE - 1);
        assert_eq!(env.player.queue(), &original[3..]);
    }

    #[test]
    fn legacy_mismatched_shuffle_order_cannot_resurrect_or_drop_rows() {
        let env = setup_env("legacy-shuffle");
        let tracks = insert_db_tracks(&env, 3);
        env.player.play_queue(tracks.clone(), 1).unwrap();
        let path = env.paths.session_path();
        let mut session: PersistedSession =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        session.shuffle = true;
        session.original_queue = vec![session.queue[1].clone(), queue_item(&tracks[0])];
        let expected = vec![
            session.queue[1].clone(),
            session.queue[0].clone(),
            session.queue[2].clone(),
        ];
        fs::write(&path, serde_json::to_vec(&session).unwrap()).unwrap();
        env.player.restore_session().unwrap();
        let snapshot = env
            .player
            .dispatch(PlayerCommand::SetShuffle { enabled: false })
            .unwrap();
        assert_eq!(snapshot.queue_index, 0);
        assert_eq!(env.player.queue(), expected);
    }

    #[test]
    fn decoder_failure_does_not_credit_a_play_or_loop_over_broken_audio() {
        let env = setup_env("decode-error");
        let tracks = insert_db_tracks(&env, 2);
        env.player.play_queue(tracks.clone(), 0).unwrap();
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::All,
            })
            .unwrap();
        let failed = || {
            env.player
                .handle_engine_eof(env.audio.transport_epoch(), TransportEnd::DecodeError)
                .unwrap()
        };
        let next = failed();
        assert!(next.playing);
        assert_eq!(next.track_id, Some(tracks[1].id));
        assert!(!failed().playing);
        for track in tracks {
            let stored = env.db.get_track_by_id(track.id).unwrap().unwrap();
            assert_eq!((stored.play_count, stored.skip_count), (0, 0));
        }
    }

    #[test]
    fn eof_advances_queue_and_records_play_stats() {
        let env = setup_env("eof-advance");
        let tracks = insert_db_tracks(&env, 3);
        assert_eq!(tracks.len(), 3);

        // Disable gapless so EOF stops and hands off to Player::handle_eof.
        env.settings
            .patch(SettingsPatch {
                gapless_playback: Some(false),
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();

        let snap = env.player.play_queue(tracks.clone(), 0).unwrap();
        assert_eq!(snap.track_id, Some(tracks[0].id));
        assert_eq!(snap.queue_index, 0);
        assert!(snap.playing);

        let _ = env.audio.stop();
        let after_eof = env.player.handle_eof().unwrap();
        assert_eq!(after_eof.track_id, Some(tracks[1].id));
        assert_eq!(after_eof.queue_index, 1);
        assert!(after_eof.playing);

        let updated_first = env.db.get_track_by_id(tracks[0].id).unwrap().unwrap();
        assert_eq!(updated_first.play_count, 1);
        assert!(!env.sink.playback_events().is_empty());
        let events = env.sink.events.lock().unwrap();
        let changed: Vec<_> = events
            .iter()
            .filter_map(|event| {
                if let CoreEvent::TrackStatisticsChanged { track_id } = event {
                    Some(*track_id)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(changed, vec![tracks[0].id]);
        assert!(events
            .iter()
            .all(|event| !matches!(event, CoreEvent::LibraryUpdated)));
    }

    #[test]
    fn removed_queue_row_cannot_resolve_or_count_against_its_recycled_id() {
        let env = setup_env("stats-reused-id");
        let old = insert_db_tracks(&env, 1).remove(0);
        env.player.play_queue(vec![old.clone()], 0).unwrap();
        let folder = env.db.get_folders().unwrap().remove(0);
        env.db.remove_folder(folder.id).unwrap();
        fs::remove_file(&old.path).unwrap();
        write_test_wav(Path::new(&folder.path), "Replacement.wav", 0.2);
        env.db.add_folder(&folder.path).unwrap();
        crate::db::Indexer::new().index_all_sync(&env.db).unwrap();
        let replacement = env.db.get_tracks(None).unwrap().remove(0);
        assert_eq!(replacement.id, old.id);
        assert_ne!(replacement.path, old.path);

        let row = env.player.queue().remove(0);
        let missing = env.player.resolve_track(&row);
        assert_eq!(missing.path, old.path);
        assert_eq!(missing.id, 0);

        write_test_wav(
            Path::new(&folder.path),
            Path::new(&old.path).file_name().unwrap().to_str().unwrap(),
            0.2,
        );
        crate::db::Indexer::new().index_all_sync(&env.db).unwrap();
        let reindexed = env.db.get_track_by_path(&old.path).unwrap().unwrap();
        assert_ne!(reindexed.id, replacement.id);
        let resolved = env.player.resolve_track(&row);
        assert_eq!(resolved.path, reindexed.path);
        assert_eq!(resolved.id, reindexed.id);

        env.player.dispatch(PlayerCommand::Next).unwrap();

        let current = env.db.get_track_by_id(replacement.id).unwrap().unwrap();
        assert_eq!(current.skip_count, 0);
        assert!(env
            .sink
            .events
            .lock()
            .unwrap()
            .iter()
            .all(|event| { !matches!(event, CoreEvent::TrackStatisticsChanged { .. }) }));
    }

    #[test]
    fn repeat_one_all_and_off_behave_accurately_on_eof() {
        let env = setup_env("repeat-modes");
        let tracks = insert_db_tracks(&env, 2);
        env.settings
            .patch(SettingsPatch {
                gapless_playback: Some(false),
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();

        env.player.play_queue(tracks.clone(), 1).unwrap();

        // LoopMode::One repeats index 1
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::One,
            })
            .unwrap();
        let _ = env.audio.stop();
        let repeated = env.player.handle_eof().unwrap();
        assert_eq!(repeated.queue_index, 1);
        assert_eq!(repeated.track_id, Some(tracks[1].id));

        // LoopMode::All wraps from last index (1) to 0
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::All,
            })
            .unwrap();
        let _ = env.audio.stop();
        let wrapped = env.player.handle_eof().unwrap();
        assert_eq!(wrapped.queue_index, 0);
        assert_eq!(wrapped.track_id, Some(tracks[0].id));

        // LoopMode::Off stops at end of queue
        env.player
            .dispatch(PlayerCommand::SetLoop {
                mode: LoopMode::Off,
            })
            .unwrap();
        env.player.dispatch(PlayerCommand::Next).unwrap();
        assert_eq!(env.player.snapshot().queue_index, 1);
        let _ = env.audio.stop();
        let stopped = env.player.handle_eof().unwrap();
        assert!(!stopped.playing);
        assert!(!stopped.paused);
    }

    #[test]
    fn previous_respects_3s_threshold() {
        let env = setup_env("prev-threshold");
        let music = env.root.join("music");
        fs::create_dir_all(&music).unwrap();
        let wav1 = write_test_wav(&music, "long1.wav", 5.0);
        let wav2 = write_test_wav(&music, "long2.wav", 5.0);
        let tracks = vec![
            Track {
                id: 1,
                path: wav1.to_string_lossy().into_owned(),
                title: "One".into(),
                duration_ms: 5_000,
                ..Track::default()
            },
            Track {
                id: 2,
                path: wav2.to_string_lossy().into_owned(),
                title: "Two".into(),
                duration_ms: 5_000,
                ..Track::default()
            },
        ];

        env.player.play_queue(tracks, 1).unwrap();
        env.player
            .dispatch(PlayerCommand::Seek { position_ms: 3_500 })
            .unwrap();
        let restarted = env.player.dispatch(PlayerCommand::Previous).unwrap();
        assert_eq!(restarted.queue_index, 1);
        assert_eq!(restarted.position_ms, 0);

        env.player
            .dispatch(PlayerCommand::Seek { position_ms: 2_500 })
            .unwrap();
        let went_prev = env.player.dispatch(PlayerCommand::Previous).unwrap();
        assert_eq!(went_prev.queue_index, 0);
    }

    #[test]
    fn sleep_timer_end_of_track_stops_on_eof_and_resets() {
        let env = setup_env("sleep-eot");
        let tracks = insert_db_tracks(&env, 3);

        env.player.play_queue(tracks.clone(), 0).unwrap();
        env.player
            .dispatch(PlayerCommand::SetSleepTimer {
                mode: SleepTimerMode::EndOfTrack,
            })
            .unwrap();

        // Manual Next ignores EndOfTrack sleep timer.
        let manual = env.player.dispatch(PlayerCommand::Next).unwrap();
        assert_eq!(manual.queue_index, 1);
        assert!(manual.playing);
        assert_eq!(manual.sleep_timer_mode, SleepTimerMode::EndOfTrack);

        // Natural EOF in the middle of the queue honors EndOfTrack and stops + clears timer.
        let _ = env.audio.stop();
        let stopped = env.player.handle_eof().unwrap();
        assert_eq!(stopped.queue_index, 1);
        assert!(!stopped.playing);
        assert!(!stopped.paused);
        assert_eq!(stopped.sleep_timer_mode, SleepTimerMode::Off);
    }

    #[test]
    fn sleep_timer_end_of_track_stops_after_a_plugin_row_without_a_library_id() {
        let env = setup_env("sleep-eot-plugin");
        let local = insert_db_tracks(&env, 1);
        let remote = Track {
            path: "plugin://fixture/one".into(),
            title: "Remote fixture".into(),
            duration_ms: 120_000,
            ..Track::default()
        };
        {
            let mut state = env.player.lock_state();
            state.queue = vec![queue_item(&remote), queue_item(&local[0])];
            state.queue_index = Some(0);
            state.playing = true;
            state.duration_ms = remote.duration_ms;
        }
        env.player
            .dispatch(PlayerCommand::SetSleepTimer {
                mode: SleepTimerMode::EndOfTrack,
            })
            .unwrap();

        let stopped = env.player.handle_eof().unwrap();
        assert_eq!(stopped.queue_index, 0);
        assert!(!stopped.playing);
        assert_eq!(stopped.sleep_timer_mode, SleepTimerMode::Off);
    }

    #[test]
    fn remove_move_and_clear_queue_update_indices() {
        let env = setup_env("queue-mutations");
        let tracks = insert_db_tracks(&env, 3);
        env.player.play_queue(tracks.clone(), 1).unwrap();

        let moved = env.player.move_in_queue(0, 2).unwrap();
        assert_eq!(moved.queue_index, 0);
        assert_eq!(moved.track_id, Some(tracks[1].id));

        let removed_other = env.player.remove_from_queue(2).unwrap();
        assert_eq!(removed_other.queue_len, 2);
        assert_eq!(removed_other.queue_index, 0);

        let cleared = env.player.clear_queue().unwrap();
        assert_eq!(cleared.queue_len, 0);
        assert_eq!(cleared.track_id, None);
        assert!(!cleared.playing);
    }

    #[test]
    fn playing_existing_queue_rows_preserves_order_index_and_shuffle() {
        let env = setup_env("play-queue-index");
        env.settings
            .patch(SettingsPatch {
                infinite_queue: Some(false),
                ..Default::default()
            })
            .unwrap();
        let tracks = insert_db_tracks(&env, 3);
        let duplicate = tracks[0].clone();
        env.player
            .play_queue(vec![duplicate.clone(), tracks[1].clone(), duplicate], 0)
            .unwrap();
        let picked = env.player.play_queue_index(2).unwrap();
        assert_eq!(picked.track_id, Some(tracks[0].id));
        assert_eq!(picked.queue_index, 2);
        assert!(env.player.play_queue_index(3).is_err());
        assert_eq!(env.player.snapshot().queue_index, 2);

        env.player
            .dispatch(PlayerCommand::SetShuffle { enabled: true })
            .unwrap();
        let before = env.player.queue();
        let picked = env.player.play_queue_index(1).unwrap();
        assert_eq!(picked.queue_index, 1);
        assert_eq!(picked.track_id, Some(before[1].track_id));
        assert!(picked.shuffle);
        assert_eq!(env.player.queue(), before);
    }

    #[test]
    fn duplicate_occurrences_survive_shuffle_and_restore() {
        let env = setup_env("queue-identity");
        let tracks = insert_db_tracks(&env, 2);
        env.player
            .play_queue(
                vec![tracks[0].clone(), tracks[1].clone(), tracks[0].clone()],
                2,
            )
            .unwrap();
        let before = env.player.queue();
        assert_ne!(before[0].entry_id, before[2].entry_id);
        assert!(!before[2].entry_id.is_empty());

        env.player
            .dispatch(PlayerCommand::SetShuffle { enabled: true })
            .unwrap();
        assert_eq!(env.player.queue()[0].entry_id, before[2].entry_id);

        let snapshot = env
            .player
            .dispatch(PlayerCommand::SetShuffle { enabled: false })
            .unwrap();
        assert_eq!(snapshot.queue_index, 2);
        assert_eq!(env.player.queue(), before);

        let restored = env.player.restore_session().unwrap();
        assert_eq!(restored.queue_index, 2);
        assert_eq!(env.player.queue()[2].entry_id, before[2].entry_id);
    }

    #[test]
    fn legacy_session_keeps_second_duplicate_after_missing_row_is_filtered() {
        let env = setup_env("queue-legacy-identity");
        let tracks = insert_db_tracks(&env, 2);
        env.player
            .play_queue(
                vec![tracks[0].clone(), tracks[1].clone(), tracks[0].clone()],
                2,
            )
            .unwrap();
        let path = env.paths.session_path();
        let mut legacy: PersistedSession =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for item in legacy
            .queue
            .iter_mut()
            .chain(legacy.original_queue.iter_mut())
        {
            item.entry_id.clear();
        }
        fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        fs::remove_file(&tracks[1].path).unwrap();

        let restored = env.player.restore_session().unwrap();
        let queue = env.player.queue();
        assert_eq!(restored.queue_index, 1);
        assert_eq!(queue.len(), 2);
        assert!(!queue[1].entry_id.is_empty());
        assert_ne!(queue[0].entry_id, queue[1].entry_id);
    }

    #[test]
    fn session_save_and_missing_file_restore_guard() {
        let env = setup_env("session-restore");
        let music = env.root.join("music");
        fs::create_dir_all(&music).unwrap();
        let wav1 = write_test_wav(&music, "s1.wav", 4.0);
        let wav2 = write_test_wav(&music, "s2.wav", 4.0);
        let tracks = vec![
            Track {
                id: 1,
                path: wav1.to_string_lossy().into_owned(),
                title: "S1".into(),
                duration_ms: 4_000,
                ..Track::default()
            },
            Track {
                id: 2,
                path: wav2.to_string_lossy().into_owned(),
                title: "S2".into(),
                duration_ms: 4_000,
                ..Track::default()
            },
        ];

        env.player.play_queue(tracks, 0).unwrap();
        env.player
            .dispatch(PlayerCommand::Seek { position_ms: 1_500 })
            .unwrap();
        env.player.dispatch(PlayerCommand::Pause).unwrap();
        assert!(env.paths.session_path().is_file());

        // Restore into a fresh Player when files exist.
        let fresh = Player::new(
            Arc::new(AudioEngine::new_with_options(
                Arc::new(NullEventSink),
                false,
            )),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
            Arc::new(NullEventSink),
            env.paths.clone(),
        );
        let restored = fresh.restore_session().unwrap();
        assert_eq!(restored.queue_len, 2);
        assert_eq!(restored.queue_index, 0);
        assert_eq!(restored.position_ms, 1_500);
        assert!(restored.paused);
        assert!(!restored.playing);

        // Delete current file -> refuse to restore missing file.
        fs::remove_file(&wav1).unwrap();
        let guarded = Player::new(
            Arc::new(AudioEngine::new_with_options(
                Arc::new(NullEventSink),
                false,
            )),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
            Arc::new(NullEventSink),
            env.paths.clone(),
        );
        let refused = guarded.restore_session().unwrap();
        assert_eq!(refused.queue_len, 0);
        assert_eq!(refused.track_id, None);
        assert!(!refused.paused);
    }

    #[test]
    fn ambient_mode_preserves_both_volume_levels() {
        let env = setup_env("ambient");
        let normal = env.player.snapshot().volume;
        let toggle = |enabled| {
            env.settings
                .patch(SettingsPatch {
                    ambient_mode: Some(enabled),
                    ..Default::default()
                })
                .unwrap();
            env.player.sync_settings();
            env.player.snapshot().volume
        };
        assert_eq!(toggle(true), 0.05);
        env.player
            .dispatch(PlayerCommand::SetVolume { volume: 0.08 })
            .unwrap();
        assert_eq!(toggle(false), normal);
        assert_eq!(toggle(true), 0.08);
    }

    #[test]
    fn player_applies_persisted_output_device_at_boot_and_only_on_change() {
        let env = setup_env("device-selection");
        assert_eq!(env.player.lock_state().applied_output_device, Some(None));

        let mut settings = env.settings.get();
        settings.output_device = Some("Studio DAC".to_string());
        env.settings.replace(settings).unwrap();

        let fresh = Player::new(
            Arc::new(AudioEngine::new_with_options(
                Arc::new(NullEventSink),
                false,
            )),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
            Arc::new(NullEventSink),
            env.paths.clone(),
        );
        assert_eq!(
            fresh.lock_state().applied_output_device,
            Some(Some("Studio DAC".to_string())),
            "boot must select the persisted device"
        );
        assert!(
            fresh
                .inner
                .audio
                .get_state()
                .unwrap()
                .current_track
                .is_none(),
            "headless engines must stay closed after selecting a device"
        );

        env.settings
            .patch(SettingsPatch {
                volume: Some(0.4),
                ..Default::default()
            })
            .unwrap();
        fresh.sync_settings();
        assert_eq!(
            fresh.lock_state().applied_output_device,
            Some(Some("Studio DAC".to_string())),
            "unrelated patches must not resend the selection"
        );

        env.settings
            .patch(SettingsPatch {
                output_device: Some(None),
                ..Default::default()
            })
            .unwrap();
        fresh.sync_settings();
        assert_eq!(
            fresh.lock_state().applied_output_device,
            Some(None),
            "explicit null must switch back to the system default"
        );
    }

    #[test]
    fn sync_settings_uses_the_device_actually_opened_not_the_requested_one() {
        let env = setup_env("device-eq-fallback");
        let speakers_eq = EqSettings {
            enabled: true,
            preset: "Speakers".to_string(),
            ..EqSettings::default()
        };
        let missing_eq = EqSettings {
            enabled: true,
            preset: "Missing DAC".to_string(),
            ..EqSettings::default()
        };
        let mut settings = env.settings.get();
        settings.output_device = Some("Gone DAC".to_string());
        settings
            .eq_profiles_by_device
            .insert("Gone DAC".to_string(), missing_eq.clone());
        settings
            .eq_profiles_by_device
            .insert("Speakers".to_string(), speakers_eq.clone());
        env.settings.replace(settings).unwrap();
        // Simulates the engine reporting the default fallback after "Gone DAC" vanished.
        env.settings
            .set_active_output_device(Some("Speakers".to_string()));

        env.player.sync_settings();
        assert_eq!(
            env.audio.get_equalizer(),
            speakers_eq,
            "the fallback device profile must win over the missing device curve"
        );
        assert_ne!(env.audio.get_equalizer(), missing_eq);
    }

    #[test]
    fn recycled_queue_id_cannot_apply_another_recording_equalizer() {
        let env = setup_env("eq-recycled-id");
        let old = insert_db_tracks(&env, 1).remove(0);
        env.player.play_queue(vec![old.clone()], 0).unwrap();
        env.player.dispatch(PlayerCommand::Pause).unwrap();
        let expected = env.audio.get_equalizer();
        let folder = env.db.get_folders().unwrap().remove(0);
        env.db.remove_folder(folder.id).unwrap();
        fs::remove_file(&old.path).unwrap();
        write_test_wav(Path::new(&folder.path), "Replacement.wav", 0.2);
        env.db.add_folder(&folder.path).unwrap();
        crate::db::Indexer::new().index_all_sync(&env.db).unwrap();
        let replacement = env.db.get_tracks(None).unwrap().remove(0);
        assert_eq!(replacement.id, old.id);
        assert_ne!(replacement.path, old.path);
        // Different recordings must have distinct EQ identities, regardless of
        // the synthetic WAV helper's otherwise identical PCM content.
        env.db
            .set_audio_hash(replacement.id, "replacement-recording")
            .unwrap();
        let unrelated_eq = EqSettings {
            enabled: true,
            preset: "UnrelatedReplacementOverride".to_string(),
            bands: [5.0; 10],
            ..EqSettings::default()
        };
        env.db
            .save_track_eq_override("replacement-recording", &unrelated_eq)
            .unwrap();
        assert_eq!(env.player.resolve_track(&env.player.queue()[0]).id, 0);
        env.player.sync_settings();
        assert_eq!(
            env.audio.get_equalizer(),
            expected,
            "sync must not apply the replacement recording's EQ to the stale queue item"
        );
    }

    #[test]
    fn per_track_override_survives_unrelated_settings_sync() {
        let env = setup_env("override-sync");
        let tracks = insert_db_tracks(&env, 2);
        let hash = env.db.get_audio_hash(tracks[0].id).unwrap().unwrap();
        let override_eq = EqSettings {
            enabled: true,
            preset: "TrackOverride".to_string(),
            bands: [1.0; 10],
            ..EqSettings::default()
        };
        env.db.save_track_eq_override(&hash, &override_eq).unwrap();

        env.player.play_queue(tracks.clone(), 0).unwrap();
        assert_eq!(env.audio.get_equalizer().preset, "TrackOverride");

        env.settings
            .patch(SettingsPatch {
                volume: Some(0.33),
                ..Default::default()
            })
            .unwrap();
        env.player.sync_settings();
        assert_eq!(
            env.audio.get_equalizer().preset,
            "TrackOverride",
            "a settings sync must not replace the current track override"
        );
    }
}
