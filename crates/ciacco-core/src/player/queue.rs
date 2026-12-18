//! Pure queue arithmetic, next/prev/preload state machine, and deterministic shuffle order.

use crate::contracts::{LoopMode, QueueItem, SleepTimerMode};

pub const MAX_STORED_QUEUE: usize = 4000;

/// Normalizes a file path identically to the legacy queue store (separator and case insensitive).
pub fn queue_path_key(path: &str) -> String {
    // Plugin IDs are validated as lowercase slugs on installation. Everything
    // after that slug is an opaque provider ID, not a filesystem path.
    if path.starts_with("plugin://") {
        path.to_owned()
    } else {
        path.replace('\\', "/").to_lowercase()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextPlan {
    SleepStop,
    Play { index: usize },
    Stop,
}

pub fn plan_next(
    manual: bool,
    sleep_timer_mode: SleepTimerMode,
    track_id: i64,
    queue_index: usize,
    queue_length: usize,
    loop_mode: LoopMode,
) -> NextPlan {
    if queue_length == 0 {
        return NextPlan::Stop;
    }
    // Sleep timer only stops at a natural finish of a real track, never on a manual skip.
    if !manual && track_id > 0 && sleep_timer_mode == SleepTimerMode::EndOfTrack {
        return NextPlan::SleepStop;
    }
    if loop_mode == LoopMode::One {
        return NextPlan::Play {
            index: queue_index.min(queue_length - 1),
        };
    }
    let next_index = queue_index + 1;
    if next_index < queue_length {
        return NextPlan::Play { index: next_index };
    }
    if loop_mode == LoopMode::All {
        return NextPlan::Play { index: 0 };
    }
    NextPlan::Stop
}

/// Continues past a row that failed to start during a list transition. The
/// queue is unchanged; a wrapping loop never retries the failed row forever.
pub fn plan_after_failure(index: usize, queue_length: usize, loop_mode: LoopMode) -> NextPlan {
    if queue_length == 0 {
        return NextPlan::Stop;
    }
    if index + 1 < queue_length {
        return NextPlan::Play { index: index + 1 };
    }
    if loop_mode != LoopMode::Off && queue_length > 1 {
        return NextPlan::Play { index: 0 };
    }
    NextPlan::Stop
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrevPlan {
    Restart,
    Play { index: usize },
}

pub fn plan_prev(
    position_ms: u64,
    queue_index: usize,
    queue_length: usize,
    loop_mode: LoopMode,
) -> PrevPlan {
    if queue_length == 0 || position_ms > 3000 {
        return PrevPlan::Restart;
    }
    if let Some(prev_index) = queue_index.checked_sub(1) {
        return PrevPlan::Play { index: prev_index };
    }
    if loop_mode == LoopMode::All {
        return PrevPlan::Play {
            index: queue_length - 1,
        };
    }
    PrevPlan::Restart
}

/// Prefer the slot selected for preload, then match the actual incoming path.
/// The loop mode may have changed after the audio engine committed the transition.
pub fn resolve_queue_advance<S: AsRef<str>>(
    incoming_path: &str,
    queue_paths: &[S],
    queue_index: Option<usize>,
    loop_mode: LoopMode,
) -> Option<usize> {
    let incoming = queue_path_key(incoming_path);
    if let Some(idx) = queue_index.filter(|&idx| idx < queue_paths.len()) {
        if loop_mode == LoopMode::One && queue_path_key(queue_paths[idx].as_ref()) == incoming {
            return Some(idx);
        }
        if idx + 1 < queue_paths.len() && queue_path_key(queue_paths[idx + 1].as_ref()) == incoming
        {
            return Some(idx + 1);
        }
        if loop_mode == LoopMode::All
            && !queue_paths.is_empty()
            && queue_path_key(queue_paths[0].as_ref()) == incoming
        {
            return Some(0);
        }
    }
    queue_paths
        .iter()
        .position(|p| queue_path_key(p.as_ref()) == incoming)
}

pub fn preload_index(
    queue_index: Option<usize>,
    queue_length: usize,
    loop_mode: LoopMode,
    gapless_playback: bool,
    crossfade_seconds: u32,
    sleep_timer_mode: SleepTimerMode,
) -> Option<usize> {
    // Crossfade also needs the next track preloaded even with gapless off.
    if !gapless_playback && crossfade_seconds == 0 {
        return None;
    }
    if sleep_timer_mode == SleepTimerMode::EndOfTrack {
        return None;
    }
    if queue_length == 0 {
        return None;
    }
    let idx = queue_index?;
    if loop_mode == LoopMode::One {
        return Some(idx.min(queue_length - 1));
    }
    if idx + 1 < queue_length {
        return Some(idx + 1);
    }
    if loop_mode == LoopMode::All {
        return Some(0);
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueRemoval<T> {
    pub changed: bool,
    pub queue: Vec<T>,
    pub queue_index: Option<usize>,
    pub removed_current: bool,
    /// Queue slot to keep playing after a current-item removal; `None` means stop.
    pub play_index: Option<usize>,
}

pub fn remove_queue_index<T>(
    mut queue: Vec<T>,
    queue_index: Option<usize>,
    index: usize,
) -> QueueRemoval<T> {
    if index >= queue.len() {
        return QueueRemoval {
            changed: false,
            queue,
            queue_index,
            removed_current: false,
            play_index: None,
        };
    }
    queue.remove(index);
    let removed_current = queue_index == Some(index);
    let next_index = match queue_index {
        Some(cur) if index < cur => Some(cur - 1),
        Some(cur) if removed_current => {
            if queue.is_empty() {
                None
            } else {
                Some(cur.min(queue.len() - 1))
            }
        }
        other => other,
    };
    let play_index = if removed_current && next_index.is_some() && index < queue.len() {
        next_index
    } else {
        None
    };
    QueueRemoval {
        changed: true,
        queue,
        queue_index: next_index,
        removed_current,
        play_index,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueMove<T> {
    pub changed: bool,
    pub queue: Vec<T>,
    pub queue_index: Option<usize>,
}

pub fn move_queue_index<T>(
    mut queue: Vec<T>,
    queue_index: Option<usize>,
    from_index: usize,
    to_index: usize,
) -> QueueMove<T> {
    let len = queue.len();
    if from_index >= len || to_index >= len || from_index == to_index {
        return QueueMove {
            changed: false,
            queue,
            queue_index,
        };
    }
    let moved = queue.remove(from_index);
    queue.insert(to_index, moved);

    let next_index = queue_index.map(|cur| {
        if cur == from_index {
            to_index
        } else if from_index < cur && to_index >= cur {
            cur - 1
        } else if from_index > cur && to_index <= cur {
            cur + 1
        } else {
            cur
        }
    });
    QueueMove {
        changed: true,
        queue,
        queue_index: next_index,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueWindow<T> {
    pub items: Vec<T>,
    pub index: usize,
}

/// Keeps the playing item inside the stored slice and points `index` at it.
pub fn queue_window<T: Clone>(items: &[T], index: usize, max: usize) -> QueueWindow<T> {
    if items.len() <= max || max == 0 {
        return QueueWindow {
            items: items.to_vec(),
            index,
        };
    }
    let current = index.min(items.len() - 1);
    let start = current.saturating_sub(max / 2).min(items.len() - max);
    QueueWindow {
        items: items[start..start + max].to_vec(),
        index: current - start,
    }
}

pub fn restored_queue_index(
    queue_length: usize,
    match_index: Option<usize>,
    stored_index: usize,
) -> Option<usize> {
    if queue_length == 0 {
        return None;
    }
    match match_index {
        Some(idx) => Some(idx.min(queue_length - 1)),
        None => Some(stored_index.min(queue_length - 1)),
    }
}

pub(crate) fn same_queue_item(a: &QueueItem, b: &QueueItem) -> bool {
    if !a.entry_id.is_empty() && !b.entry_id.is_empty() {
        a.entry_id == b.entry_id
    } else {
        a.track_id == b.track_id && queue_path_key(&a.path) == queue_path_key(&b.path)
    }
}

/// Shuffles `items` in place with a deterministic SplitMix64 seed (keeping the item at
/// `keep_first`, if any, at index `0` and returning its new index).
pub fn shuffle_preserving_current<T>(
    items: &mut Vec<T>,
    keep_first: Option<usize>,
    seed: u64,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let current = keep_first
        .filter(|&idx| idx < items.len())
        .map(|idx| items.remove(idx));
    fisher_yates(items, seed);
    if let Some(cur) = current {
        items.insert(0, cur);
        Some(0)
    } else {
        keep_first
    }
}

pub(crate) fn entropy_seed() -> u64 {
    let mut buf = [0u8; 8];
    if getrandom::fill(&mut buf).is_ok() {
        return u64::from_le_bytes(buf);
    }
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
}

fn fisher_yates<T>(items: &mut [T], mut state: u64) {
    if items.len() <= 1 {
        return;
    }
    for i in (1..items.len()).rev() {
        state = splitmix64(state);
        let j = (state as usize) % (i + 1);
        items.swap(i, j);
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_identity_preserves_provider_and_opaque_remote_id() {
        assert_ne!(
            queue_path_key("plugin://first-provider/Song"),
            queue_path_key("plugin://second-provider/Song"),
        );
        assert_ne!(
            queue_path_key("plugin://first-provider/Song"),
            queue_path_key("plugin://first-provider/song"),
        );
        assert_ne!(
            queue_path_key(r"plugin://first-provider/Part\A"),
            queue_path_key("plugin://first-provider/Part/A"),
        );
        assert_eq!(
            queue_path_key(r"C:\Music\Folder\Song.flac"),
            queue_path_key("c:/music/folder/song.flac"),
        );
    }

    fn item(id: i64, path: &str) -> QueueItem {
        QueueItem {
            entry_id: String::new(),
            track_id: id,
            path: path.to_string(),
            title: format!("Track {id}"),
            artist: String::new(),
            album: String::new(),
            duration_ms: 1000,
            artwork_id: None,
            artwork_url: None,
            mime_type: String::new(),
            bit_rate: 0,
            sample_rate: 0,
            lossless: false,
        }
    }

    #[test]
    fn plan_next_covers_normal_loop_and_sleep_cases() {
        assert_eq!(
            plan_next(false, SleepTimerMode::Off, 7, 0, 3, LoopMode::Off),
            NextPlan::Play { index: 1 }
        );
        assert_eq!(
            plan_next(false, SleepTimerMode::Off, 7, 2, 3, LoopMode::Off),
            NextPlan::Stop
        );
        assert_eq!(
            plan_next(false, SleepTimerMode::Off, 7, 2, 3, LoopMode::All),
            NextPlan::Play { index: 0 }
        );
        assert_eq!(
            plan_next(false, SleepTimerMode::Off, 7, 2, 3, LoopMode::One),
            NextPlan::Play { index: 2 }
        );
        assert_eq!(
            plan_next(false, SleepTimerMode::EndOfTrack, 7, 0, 3, LoopMode::Off),
            NextPlan::SleepStop
        );
        assert_eq!(
            plan_next(true, SleepTimerMode::EndOfTrack, 7, 0, 3, LoopMode::Off),
            NextPlan::Play { index: 1 }
        );
        assert_eq!(
            plan_next(false, SleepTimerMode::EndOfTrack, 0, 0, 3, LoopMode::Off),
            NextPlan::Play { index: 1 }
        );
    }

    #[test]
    fn plan_after_failure_moves_forward_and_only_wraps_when_looping() {
        assert_eq!(
            plan_after_failure(0, 3, LoopMode::Off),
            NextPlan::Play { index: 1 }
        );
        assert_eq!(plan_after_failure(2, 3, LoopMode::Off), NextPlan::Stop);
        assert_eq!(
            plan_after_failure(2, 3, LoopMode::All),
            NextPlan::Play { index: 0 }
        );
        assert_eq!(
            plan_after_failure(2, 3, LoopMode::One),
            NextPlan::Play { index: 0 }
        );
        assert_eq!(plan_after_failure(0, 1, LoopMode::One), NextPlan::Stop);
        assert_eq!(plan_after_failure(0, 0, LoopMode::All), NextPlan::Stop);
    }

    #[test]
    fn plan_prev_honors_3s_threshold_and_wrap() {
        assert_eq!(
            plan_prev(0, 2, 3, LoopMode::Off),
            PrevPlan::Play { index: 1 }
        );
        assert_eq!(plan_prev(3001, 2, 3, LoopMode::Off), PrevPlan::Restart);
        assert_eq!(
            plan_prev(3000, 2, 3, LoopMode::Off),
            PrevPlan::Play { index: 1 }
        );
        assert_eq!(
            plan_prev(0, 0, 3, LoopMode::All),
            PrevPlan::Play { index: 2 }
        );
        assert_eq!(plan_prev(0, 0, 3, LoopMode::Off), PrevPlan::Restart);
        assert_eq!(
            plan_prev(0, 0, 1, LoopMode::All),
            PrevPlan::Play { index: 0 }
        );
    }

    #[test]
    fn preload_index_covers_gapless_crossfade_and_sleep() {
        assert_eq!(
            preload_index(Some(0), 3, LoopMode::Off, true, 0, SleepTimerMode::Off),
            Some(1)
        );
        assert_eq!(
            preload_index(Some(1), 3, LoopMode::One, true, 0, SleepTimerMode::Off),
            Some(1)
        );
        assert_eq!(
            preload_index(Some(2), 3, LoopMode::All, true, 0, SleepTimerMode::Off),
            Some(0)
        );
        assert_eq!(
            preload_index(Some(2), 3, LoopMode::Off, true, 0, SleepTimerMode::Off),
            None
        );
        assert_eq!(
            preload_index(Some(0), 3, LoopMode::Off, false, 0, SleepTimerMode::Off),
            None
        );
        assert_eq!(
            preload_index(Some(0), 3, LoopMode::Off, false, 4, SleepTimerMode::Off),
            Some(1)
        );
        assert_eq!(
            preload_index(
                Some(0),
                3,
                LoopMode::Off,
                true,
                0,
                SleepTimerMode::EndOfTrack
            ),
            None
        );
        assert_eq!(
            preload_index(None, 3, LoopMode::Off, true, 0, SleepTimerMode::Off),
            None
        );
    }

    #[test]
    fn repeat_one_gapless_keeps_the_current_duplicate() {
        let paths = ["song.wav", "song.wav", "song.wav", "other.wav"];
        assert_eq!(
            resolve_queue_advance("song.wav", &paths, Some(1), LoopMode::One),
            Some(1)
        );
        assert_eq!(
            resolve_queue_advance("song.wav", &paths, Some(1), LoopMode::Off),
            Some(2)
        );
        // A different transition may have been committed before the mode changed.
        assert_eq!(
            resolve_queue_advance("other.wav", &paths, Some(2), LoopMode::One),
            Some(3)
        );
    }

    #[test]
    fn resolve_queue_advance_normalizes_paths_and_wraps() {
        let queue = ["C:\\Music\\One.flac", "c:/music/two.flac", "a/3.flac"];
        assert_eq!(
            resolve_queue_advance("c:\\MUSIC\\TWO.flac", &queue, Some(0), LoopMode::Off),
            Some(1)
        );
        assert_eq!(
            resolve_queue_advance("c:/music/one.flac", &queue, Some(2), LoopMode::All),
            Some(0)
        );
        assert_eq!(
            resolve_queue_advance("a/3.flac", &queue, Some(0), LoopMode::Off),
            Some(2)
        );
        assert_eq!(
            resolve_queue_advance("x.flac", &queue, Some(0), LoopMode::All),
            None
        );
    }

    #[test]
    fn remove_and_move_queue_index_match_legacy_arithmetic() {
        let rem_before = remove_queue_index(vec!["A", "B", "C"], Some(1), 0);
        assert_eq!(rem_before.queue, vec!["B", "C"]);
        assert_eq!(rem_before.queue_index, Some(0));
        assert!(!rem_before.removed_current);
        assert_eq!(rem_before.play_index, None);

        let rem_mid = remove_queue_index(vec!["A", "B", "C"], Some(1), 1);
        assert_eq!(rem_mid.queue, vec!["A", "C"]);
        assert_eq!(rem_mid.queue_index, Some(1));
        assert!(rem_mid.removed_current);
        assert_eq!(rem_mid.play_index, Some(1));

        let rem_last = remove_queue_index(vec!["A", "B", "C"], Some(2), 2);
        assert_eq!(rem_last.queue, vec!["A", "B"]);
        assert_eq!(rem_last.queue_index, Some(1));
        assert!(rem_last.removed_current);
        assert_eq!(rem_last.play_index, None);

        let mv_down = move_queue_index(vec!["A", "B", "C"], Some(1), 0, 1);
        assert_eq!(mv_down.queue, vec!["B", "A", "C"]);
        assert_eq!(mv_down.queue_index, Some(0));

        let mv_up = move_queue_index(vec!["A", "B", "C"], Some(1), 2, 0);
        assert_eq!(mv_up.queue, vec!["C", "A", "B"]);
        assert_eq!(mv_up.queue_index, Some(2));
    }

    #[test]
    fn queue_window_and_restored_index_clamp_correctly() {
        let items: Vec<usize> = (0..100).collect();
        let win = queue_window(&items, 50, 10);
        assert_eq!(win.items, (45..55).collect::<Vec<_>>());
        assert_eq!(win.items[win.index], 50);

        let tail = queue_window(&items, 99, 10);
        assert_eq!(tail.items, (90..100).collect::<Vec<_>>());
        assert_eq!(tail.items[tail.index], 99);

        assert_eq!(restored_queue_index(5, Some(3), 0), Some(3));
        assert_eq!(restored_queue_index(5, None, 99), Some(4));
        assert_eq!(restored_queue_index(0, None, 0), None);
    }

    #[test]
    fn deterministic_shuffle_keeps_current_first() {
        let mut q = vec![
            item(1, "1.flac"),
            item(2, "2.flac"),
            item(3, "3.flac"),
            item(4, "4.flac"),
        ];
        let next_idx = shuffle_preserving_current(&mut q, Some(2), 12345);
        assert_eq!(next_idx, Some(0));
        assert_eq!(q[0].track_id, 3);
        assert_eq!(q.len(), 4);

        let mut q2 = vec![
            item(1, "1.flac"),
            item(2, "2.flac"),
            item(3, "3.flac"),
            item(4, "4.flac"),
        ];
        shuffle_preserving_current(&mut q2, Some(2), 12345);
        assert_eq!(q, q2);
    }
}
