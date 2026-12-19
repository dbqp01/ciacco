//! Debounces desktop library changes and serializes manual and automatic scans.
//!
//! The adapter supplies monotonic time and normalized root identifiers. No
//! filesystem work belongs here; dirty roots describe why a scan is due, not
//! which roots the existing global incremental scan may walk or prune.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const QUIET: Duration = Duration::from_millis(900);
const MAX_WAIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ScanGeneration(u64);

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct ScanBatch {
    pub(crate) generation: ScanGeneration,
    pub(crate) dirty_roots: Vec<PathBuf>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScanOutcome {
    Completed,
    Interrupted,
}

#[derive(Clone, Copy)]
struct Dirty {
    first: Instant,
    last: Instant,
}

#[derive(Default)]
struct Root {
    online: bool,
    dirty: Option<Dirty>,
}

impl Root {
    fn mark_dirty(&mut self, now: Instant) {
        if self.online {
            self.dirty
                .get_or_insert(Dirty {
                    first: now,
                    last: now,
                })
                .last = now;
        }
    }
}

#[derive(Default)]
pub(crate) struct LibraryWatchQueue {
    roots: BTreeMap<PathBuf, Root>,
    generation: u64,
    in_flight: Option<ScanGeneration>,
    auto_not_before: Option<Instant>,
}

impl LibraryWatchQueue {
    /// Preserve state for unchanged roots, drop disabled roots and wait for
    /// an availability signal before scheduling newly enabled roots.
    pub(crate) fn set_active_roots(&mut self, roots: impl IntoIterator<Item = PathBuf>) {
        let active: BTreeSet<_> = roots.into_iter().collect();
        self.roots.retain(|path, _| active.contains(path));
        for path in active {
            self.roots.entry(path).or_default();
        }
    }

    /// An offline root cannot cause a retry loop. Reconnection marks it
    /// dirty once to reconcile changes missed while its watcher was absent.
    pub(crate) fn set_root_online(&mut self, path: &Path, online: bool, now: Instant) {
        if let Some(root) = self.roots.get_mut(path) {
            if root.online == online {
                return;
            }
            root.online = online;
            if online {
                root.mark_dirty(now);
            } else {
                root.dirty = None;
            }
        }
    }

    pub(crate) fn mark_dirty(&mut self, path: &Path, now: Instant) {
        if let Some(root) = self.roots.get_mut(path) {
            root.mark_dirty(now);
        }
    }

    /// Call after an overflow of the bounded notification channel.
    pub(crate) fn mark_all_dirty(&mut self, now: Instant) {
        for root in self.roots.values_mut() {
            root.mark_dirty(now);
        }
    }

    pub(crate) fn next_auto_at(&self) -> Option<Instant> {
        if self.in_flight.is_some() {
            return None;
        }
        let mut dirty = self.roots.values().filter_map(|root| root.dirty);
        let first = dirty.next()?;
        let (oldest, newest) = dirty.fold((first.first, first.last), |(oldest, newest), change| {
            (oldest.min(change.first), newest.max(change.last))
        });
        let deadline = (newest + QUIET).min(oldest + MAX_WAIT);
        Some(
            self.auto_not_before
                .map_or(deadline, |floor| deadline.max(floor)),
        )
    }

    pub(crate) fn try_start_auto(&mut self, now: Instant) -> Option<ScanBatch> {
        if now < self.next_auto_at()? {
            return None;
        }
        self.try_start()
    }

    /// An explicit scan can bypass the debounce, but shares the same gate.
    pub(crate) fn try_start_manual(&mut self) -> Option<ScanBatch> {
        self.try_start()
    }

    fn try_start(&mut self) -> Option<ScanBatch> {
        if self.in_flight.is_some() {
            return None;
        }
        self.generation += 1;
        let generation = ScanGeneration(self.generation);
        self.in_flight = Some(generation);
        let dirty_roots = self
            .roots
            .iter_mut()
            .filter_map(|(path, root)| root.dirty.take().map(|_| path.clone()))
            .collect();
        Some(ScanBatch {
            generation,
            dirty_roots,
        })
    }

    /// A completion clears only its own reservation, never later events.
    /// Cancellation/failure does not requeue the consumed snapshot. New
    /// events stay pending, with a short cooldown after an interruption.
    pub(crate) fn finish_scan(
        &mut self,
        generation: ScanGeneration,
        outcome: ScanOutcome,
        now: Instant,
    ) -> bool {
        if self.in_flight != Some(generation) {
            return false;
        }
        self.in_flight = None;
        self.auto_not_before = (outcome == ScanOutcome::Interrupted).then(|| now + QUIET);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn ready_roots(names: &[&str], now: Instant) -> LibraryWatchQueue {
        let mut queue = LibraryWatchQueue::default();
        queue.set_active_roots(roots(names));
        for name in names {
            queue.set_root_online(Path::new(name), true, now);
        }
        let batch = queue.try_start_manual().unwrap();
        assert!(queue.finish_scan(batch.generation, ScanOutcome::Completed, now));
        queue
    }

    #[test]
    fn coalesces_duplicate_events_across_roots_after_quiet() {
        let start = Instant::now();
        let mut queue = ready_roots(&["a", "b"], start);
        queue.mark_dirty(Path::new("a"), start);
        let latest = start + Duration::from_millis(700);
        queue.mark_dirty(Path::new("b"), latest);
        queue.mark_dirty(Path::new("a"), latest);
        assert!(queue.try_start_auto(start + QUIET).is_none());
        assert_eq!(queue.next_auto_at(), Some(latest + QUIET));
        let batch = queue.try_start_auto(latest + QUIET).unwrap();
        assert_eq!(batch.dirty_roots, roots(&["a", "b"]));
    }

    #[test]
    fn continuous_events_cannot_postpone_the_batch_past_the_ceiling() {
        let start = Instant::now();
        let mut queue = ready_roots(&["a"], start);
        let path = Path::new("a");
        for step in 0..25 {
            let now = start + Duration::from_millis(step * 200);
            queue.mark_dirty(path, now);
            assert!(queue.try_start_auto(now).is_none());
        }
        assert_eq!(queue.next_auto_at(), Some(start + MAX_WAIT));
        assert!(queue.try_start_auto(start + MAX_WAIT).is_some());
    }

    #[test]
    fn manual_and_auto_share_gate_and_later_events_survive() {
        let start = Instant::now();
        let mut queue = ready_roots(&["a", "b"], start);
        queue.mark_dirty(Path::new("a"), start);
        let manual = queue.try_start_manual().unwrap();
        assert_eq!(manual.dirty_roots, roots(&["a"]));
        let later = start + Duration::from_millis(400);
        queue.mark_dirty(Path::new("a"), later);
        queue.mark_dirty(Path::new("b"), later);
        let done = later + QUIET;
        assert!(queue.next_auto_at().is_none());
        assert!(queue.try_start_auto(done).is_none());
        assert!(queue.try_start_manual().is_none());
        assert!(queue.finish_scan(manual.generation, ScanOutcome::Completed, done));

        let auto = queue.try_start_auto(done).unwrap();
        assert_eq!(auto.dirty_roots, roots(&["a", "b"]));
        assert_ne!(manual.generation, auto.generation);
        assert!(!queue.finish_scan(manual.generation, ScanOutcome::Completed, done));
        assert!(queue.try_start_manual().is_none());
        assert!(queue.finish_scan(auto.generation, ScanOutcome::Completed, done));
        assert!(queue.next_auto_at().is_none());
    }

    #[test]
    fn interrupted_snapshot_does_not_retry_without_new_work() {
        let start = Instant::now();
        let mut queue = ready_roots(&["a"], start);
        queue.mark_dirty(Path::new("a"), start);
        let batch = queue.try_start_auto(start + QUIET).unwrap();
        assert!(queue.finish_scan(batch.generation, ScanOutcome::Interrupted, start + QUIET));
        assert!(queue.try_start_auto(start + MAX_WAIT).is_none());
    }

    #[test]
    fn new_events_after_interruption_keep_a_short_cooldown() {
        let start = Instant::now();
        let mut queue = ready_roots(&["a", "b"], start);
        queue.mark_dirty(Path::new("a"), start);
        let manual = queue.try_start_manual().unwrap();
        queue.mark_dirty(Path::new("b"), start);
        let later = start + MAX_WAIT;
        assert!(queue.finish_scan(manual.generation, ScanOutcome::Interrupted, later));
        assert!(queue.try_start_auto(later).is_none());
        assert_eq!(
            queue.try_start_auto(later + QUIET).unwrap().dirty_roots,
            roots(&["b"])
        );
    }

    #[test]
    fn offline_root_does_not_schedule_until_it_reconnects() {
        let start = Instant::now();
        let a = Path::new("a");
        let mut queue = ready_roots(&["a"], start);
        queue.mark_dirty(a, start);
        let offline = start + Duration::from_millis(100);
        queue.set_root_online(a, false, offline);
        queue.mark_dirty(a, offline);
        queue.mark_all_dirty(offline);
        assert!(queue.next_auto_at().is_none());
        let back = start + MAX_WAIT;
        queue.set_root_online(a, true, back);
        queue.set_root_online(a, true, back + Duration::from_millis(100));
        assert_eq!(queue.next_auto_at(), Some(back + QUIET));
        assert_eq!(
            queue.try_start_auto(back + QUIET).unwrap().dirty_roots,
            roots(&["a"])
        );
    }

    #[test]
    fn disabling_root_drops_its_pending_events_even_during_a_scan() {
        let start = Instant::now();
        let mut queue = ready_roots(&["a", "b"], start);
        let scan = queue.try_start_manual().unwrap();
        queue.mark_all_dirty(start);
        queue.set_active_roots(roots(&["b", "b"]));
        queue.mark_dirty(Path::new("a"), start);
        assert!(queue.finish_scan(scan.generation, ScanOutcome::Completed, start));
        assert_eq!(
            queue.try_start_auto(start + QUIET).unwrap().dirty_roots,
            roots(&["b"])
        );
    }

    #[test]
    fn overflow_invalidates_every_online_root_but_not_offline_or_disabled_roots() {
        let start = Instant::now();
        let mut queue = ready_roots(&["a", "b", "c", "d"], start);
        queue.set_active_roots(roots(&["a", "b", "c"]));
        queue.set_root_online(Path::new("c"), false, start);
        queue.mark_all_dirty(start);
        let batch = queue.try_start_auto(start + QUIET).unwrap();
        assert_eq!(batch.dirty_roots, roots(&["a", "b"]));
    }
}
