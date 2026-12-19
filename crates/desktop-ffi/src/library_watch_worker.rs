//! Windows library watcher lifecycle and a shared gate for desktop scans.
//!
//! FFI manual and automatic jobs must hold the same lease through the entire
//! incremental/full scan. Other entry points (e.g. the core's loopback API)
//! still use the indexer's existing database lock; this gate does not cover
//! them. No watcher or filesystem I/O occurs while the gate is locked.

use super::library_watch_queue::{LibraryWatchQueue, ScanGeneration, ScanOutcome};
use super::library_watch_source::{LibraryWatchSource, WatchChanges, WatchFailure};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

const WATCH_POLL: Duration = Duration::from_millis(150);
const FIRST_RETRY_SECS: u64 = 5;
const MAX_RETRY_SECS: u64 = 60;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RootWatchStatus {
    Pending,
    Watching,
    Missing,
    Unsupported(String),
    Failed(String),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum WatchSupport {
    #[default]
    Pending,
    Available,
    Unsupported,
    Failed,
}

#[derive(Default)]
pub(crate) struct WatchCounts {
    pub(crate) pending: bool,
    pub(crate) watching: usize,
    pub(crate) missing: usize,
    pub(crate) unsupported: usize,
    pub(crate) failed: usize,
}

struct Root {
    revision: u64,
    status: RootWatchStatus,
    retry_at: Option<Instant>,
    failures: u32,
}

#[derive(Default)]
struct State {
    queue: LibraryWatchQueue,
    roots: BTreeMap<PathBuf, Root>,
    next_revision: u64,
    stopped: bool,
    probe_requested: bool,
    support: WatchSupport,
}

impl State {
    fn replace_roots(&mut self, roots: impl IntoIterator<Item = PathBuf>, now: Instant) {
        if self.stopped {
            return;
        }
        let roots: BTreeSet<_> = roots.into_iter().collect();
        self.roots.retain(|path, _| roots.contains(path));
        for path in roots {
            self.roots.entry(path).or_insert_with(|| {
                self.next_revision += 1;
                Root {
                    revision: self.next_revision,
                    status: RootWatchStatus::Pending,
                    retry_at: Some(now),
                    failures: 0,
                }
            });
        }
        self.queue.set_active_roots(self.roots.keys().cloned());
    }

    fn matches_registration(&self, path: &Path, revision: u64) -> bool {
        !self.stopped
            && self
                .roots
                .get(path)
                .is_some_and(|root| root.revision == revision)
    }

    fn record(
        &mut self,
        path: &Path,
        revision: u64,
        result: Result<(), WatchFailure>,
        now: Instant,
    ) -> bool {
        if !self.matches_registration(path, revision) {
            return false;
        }
        let Some(root) = self.roots.get_mut(path) else {
            return false;
        };
        let online = result.is_ok();
        root.status = match result {
            Ok(()) => RootWatchStatus::Watching,
            Err(WatchFailure::MissingRoot) => RootWatchStatus::Missing,
            Err(err @ (WatchFailure::UnsupportedPath(_) | WatchFailure::UnsupportedBackend(_))) => {
                RootWatchStatus::Unsupported(err.to_string())
            }
            Err(err) => RootWatchStatus::Failed(err.to_string()),
        };
        root.retry_at = if online || matches!(root.status, RootWatchStatus::Unsupported(_)) {
            root.failures = 0;
            None
        } else {
            let delay = (FIRST_RETRY_SECS << root.failures.min(4)).min(MAX_RETRY_SECS);
            root.failures = root.failures.saturating_add(1);
            Some(now + Duration::from_secs(delay))
        };
        // This is watchability only, not a filesystem/DB availability update.
        self.queue.set_root_online(path, online, now);
        true
    }

    fn next_wake(&self, now: Instant, watching: bool) -> Option<Duration> {
        let retry = self.roots.values().filter_map(|root| root.retry_at).min();
        let deadline = self.queue.next_auto_at().into_iter().chain(retry).min();
        let wait = deadline.map(|time| time.saturating_duration_since(now));
        if watching {
            Some(wait.map_or(WATCH_POLL, |until| until.min(WATCH_POLL)))
        } else {
            wait
        }
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    worker: OnceLock<Thread>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn wake(&self) {
        if let Some(thread) = self.worker.get() {
            thread.unpark();
        }
    }

    fn reserve_auto(self: &Arc<Self>, now: Instant) -> Option<ScanLease> {
        let mut state = self.state();
        if state.stopped {
            return None;
        }
        let batch = state.queue.try_start_auto(now)?;
        let registered = batch
            .dirty_roots
            .into_iter()
            .filter_map(|path| {
                let revision = state.roots.get(&path)?.revision;
                Some((path, revision))
            })
            .collect();
        Some(ScanLease::new(self, batch.generation, Some(registered)))
    }

    fn reserve_manual(self: &Arc<Self>) -> Result<ScanLease, ManualScanError> {
        let mut state = self.state();
        if state.stopped {
            return Err(ManualScanError::Stopped);
        }
        state
            .queue
            .try_start_manual()
            .map(|batch| ScanLease::new(self, batch.generation, None))
            .ok_or(ManualScanError::Busy)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ManualScanError {
    Busy,
    Stopped,
}

/// Move the lease into the scan job's thread, call `begin` immediately before
/// indexing, and finish after the final result. Dropping a cancelled, rejected
/// or unspawned job frees the reservation without automatic retry.
pub(crate) struct ScanLease {
    shared: Arc<Shared>,
    generation: Option<ScanGeneration>,
    automatic_roots: Option<Vec<(PathBuf, u64)>>,
    begun: bool,
}

impl ScanLease {
    fn new(
        shared: &Arc<Shared>,
        generation: ScanGeneration,
        automatic_roots: Option<Vec<(PathBuf, u64)>>,
    ) -> Self {
        Self {
            shared: Arc::clone(shared),
            generation: Some(generation),
            automatic_roots,
            begun: false,
        }
    }

    pub(crate) fn begin(&mut self) -> bool {
        let state = self.shared.state();
        if self.begun || state.stopped {
            return false;
        }
        if self.automatic_roots.as_ref().is_some_and(|roots| {
            !roots.iter().any(|(path, revision)| {
                state.roots.get(path).is_some_and(|root| {
                    root.revision == *revision && root.status == RootWatchStatus::Watching
                })
            })
        }) {
            return false;
        }
        self.begun = true;
        true
    }

    /// Snapshot of all authorized, presently connected watch roots for the
    /// background traversal. Dirty roots are a trigger, not the scan scope.
    pub(crate) fn watched_roots(&self) -> Option<Vec<PathBuf>> {
        let initiating = self.automatic_roots.as_ref()?;
        let state = self.shared.state();
        if state.stopped
            || !initiating.iter().any(|(path, revision)| {
                state.roots.get(path).is_some_and(|root| {
                    root.revision == *revision && root.status == RootWatchStatus::Watching
                })
            })
        {
            return Some(Vec::new());
        }
        Some(
            state
                .roots
                .iter()
                .filter(|(_, root)| root.status == RootWatchStatus::Watching)
                .map(|(path, _)| path.clone())
                .collect(),
        )
    }

    pub(crate) fn finish(mut self, outcome: ScanOutcome) {
        self.finish_inner(outcome);
    }

    fn finish_inner(&mut self, outcome: ScanOutcome) {
        if let Some(generation) = self.generation.take() {
            self.shared
                .state()
                .queue
                .finish_scan(generation, outcome, Instant::now());
            self.shared.wake();
        }
    }
}

impl Drop for ScanLease {
    fn drop(&mut self) {
        self.finish_inner(ScanOutcome::Interrupted);
    }
}

pub(crate) struct LibraryWatchWorker {
    shared: Arc<Shared>,
}

impl LibraryWatchWorker {
    /// Start disabled (no roots). `launch_auto` must dispatch the existing
    /// async incremental scan and return; it must not run the scanner here.
    /// Capture a weak core reference, to avoid extending the app lifetime.
    pub(crate) fn start(
        ignored: Vec<PathBuf>,
        is_audio: fn(&Path) -> bool,
        launch_auto: impl Fn(ScanLease) + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let actor = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("ciacco-library-watch".to_string())
            .spawn(move || {
                run(
                    actor,
                    LibraryWatchSource::new(ignored, is_audio),
                    launch_auto,
                )
            })?;
        let _ = shared.worker.set(handle.thread().clone());
        // Never join this worker from Qt: the filesystem may be slow/offline.
        Ok(Self { shared })
    }

    /// Pass only roots retained/authorized by the library DB. An empty set
    /// disables auto scans but leaves manual scans available.
    pub(crate) fn replace_roots(&self, roots: impl IntoIterator<Item = PathBuf>) {
        // Materialize caller input before taking the gate.
        let roots: Vec<_> = roots.into_iter().collect();
        self.shared.state().replace_roots(roots, Instant::now());
        self.shared.wake();
    }

    pub(crate) fn request_platform_probe(&self) {
        self.shared.state().probe_requested = true;
        self.shared.wake();
    }

    pub(crate) fn support(&self) -> WatchSupport {
        self.shared.state().support
    }

    pub(crate) fn counts(&self) -> WatchCounts {
        let mut counts = WatchCounts::default();
        for root in self.shared.state().roots.values() {
            match root.status {
                RootWatchStatus::Pending => counts.pending = true,
                RootWatchStatus::Watching => counts.watching += 1,
                RootWatchStatus::Missing => counts.missing += 1,
                RootWatchStatus::Unsupported(_) => counts.unsupported += 1,
                RootWatchStatus::Failed(_) => counts.failed += 1,
            }
        }
        counts
    }

    #[cfg(test)]
    pub(crate) fn with_test_support(support: WatchSupport) -> Self {
        let shared = Arc::new(Shared::default());
        shared.state().support = support;
        Self { shared }
    }

    pub(crate) fn try_start_manual(&self) -> Result<ScanLease, ManualScanError> {
        self.shared.reserve_manual()
    }

    pub(crate) fn stop(&self) {
        self.shared.state().stopped = true;
        self.shared.wake();
    }
}

impl Drop for LibraryWatchWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn apply_changes(
    state: &mut State,
    registered: &mut BTreeMap<PathBuf, u64>,
    changes: WatchChanges,
    now: Instant,
) {
    for (path, error) in changes.failed_roots {
        if let Some(revision) = registered.remove(&path) {
            state.record(&path, revision, Err(error), now);
        }
    }
    if changes.reconcile_all {
        state.queue.mark_all_dirty(now);
    } else {
        for path in changes.dirty_roots {
            if registered
                .get(&path)
                .is_some_and(|&revision| state.matches_registration(&path, revision))
            {
                state.queue.mark_dirty(&path, now);
            }
        }
    }
}

fn run(shared: Arc<Shared>, mut source: LibraryWatchSource, launch_auto: impl Fn(ScanLease)) {
    // Smoke/CLI sessions never request a probe. The shared manual lease works
    // independently of whether Windows supports automatic watching.
    loop {
        let state = shared.state();
        if state.stopped {
            return;
        }
        if state.probe_requested {
            break;
        }
        drop(state);
        thread::park();
    }
    let support = match LibraryWatchSource::preflight_platform() {
        Ok(()) => WatchSupport::Available,
        Err(WatchFailure::UnsupportedBackend(_)) => WatchSupport::Unsupported,
        Err(_) => WatchSupport::Failed,
    };
    shared.state().support = support;
    if support != WatchSupport::Available {
        return;
    }

    let mut registered: BTreeMap<PathBuf, u64> = BTreeMap::new();
    loop {
        let (remove, attach) = {
            let state = shared.state();
            if state.stopped {
                break;
            }
            let now = Instant::now();
            let remove: Vec<_> = registered
                .iter()
                .filter(|(path, revision)| !state.matches_registration(path, **revision))
                .map(|(path, _)| path.clone())
                .collect();
            let attach: Vec<_> = state
                .roots
                .iter()
                .filter(|(_, root)| root.retry_at.is_some_and(|at| at <= now))
                .map(|(path, root)| (path.clone(), root.revision))
                .collect();
            (remove, attach)
        };

        for path in remove {
            source.unwatch_root(&path);
            registered.remove(&path);
        }
        for (path, revision) in attach {
            if !shared.state().matches_registration(&path, revision) {
                continue;
            }
            let result = source.watch_root(&path);
            let watched = result.is_ok();
            let accepted = shared
                .state()
                .record(&path, revision, result, Instant::now());
            if watched && accepted {
                registered.insert(path, revision);
            } else if watched {
                source.unwatch_root(&path);
            }
        }

        let changes = source.drain();
        {
            let mut state = shared.state();
            if state.stopped {
                break;
            }
            apply_changes(&mut state, &mut registered, changes, Instant::now());
        }
        if let Some(lease) = shared.reserve_auto(Instant::now()) {
            launch_auto(lease);
        }

        let wait = shared
            .state()
            .next_wake(Instant::now(), !registered.is_empty());
        if let Some(duration) = wait {
            thread::park_timeout(duration);
        } else {
            thread::park();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_root_backs_off_and_reconnect_marks_it_dirty_once() {
        let now = Instant::now();
        let path = PathBuf::from("fixture");
        let mut state = State::default();
        state.replace_roots([path.clone()], now);
        let revision = state.roots[&path].revision;
        assert!(state.record(&path, revision, Err(WatchFailure::MissingRoot), now));
        assert_eq!(state.roots[&path].status, RootWatchStatus::Missing);
        assert_eq!(state.next_wake(now, false), Some(Duration::from_secs(5)));
        assert!(state
            .queue
            .try_start_auto(now + Duration::from_secs(5))
            .is_none());
        let retry = now + Duration::from_secs(5);
        assert!(state.record(&path, revision, Err(WatchFailure::MissingRoot), retry));
        assert_eq!(state.next_wake(retry, false), Some(Duration::from_secs(10)));
        let online = retry + Duration::from_secs(10);
        assert!(state.record(&path, revision, Ok(()), online));
        let due = state.queue.next_auto_at().unwrap();
        let batch = state.queue.try_start_auto(due).unwrap();
        assert_eq!(batch.dirty_roots, vec![path.clone()]);
        state
            .queue
            .finish_scan(batch.generation, ScanOutcome::Completed, due);
        assert!(state.record(&path, revision, Ok(()), due));
        assert!(state.queue.next_auto_at().is_none());
    }

    #[test]
    fn unsupported_root_stays_visible_but_does_not_retry_or_block_manual() {
        let now = Instant::now();
        let path = PathBuf::from("fixture");
        let shared = Arc::new(Shared::default());
        {
            let mut state = shared.state();
            state.replace_roots([path.clone()], now);
            let revision = state.roots[&path].revision;
            assert!(state.record(
                &path,
                revision,
                Err(WatchFailure::UnsupportedPath("unsupported")),
                now
            ));
            assert_eq!(
                state.roots[&path].status,
                RootWatchStatus::Unsupported("unsupported".into())
            );
            assert!(state.next_wake(now, false).is_none());
        }
        let mut manual = shared.reserve_manual().unwrap();
        assert!(manual.begin());
        manual.finish(ScanOutcome::Completed);
    }

    #[test]
    fn shutdown_while_busy_does_not_join_or_admit_another_scan() {
        let worker = LibraryWatchWorker::start(vec![], |_| false, |_| panic!("no auto")).unwrap();
        worker.replace_roots(vec![]);
        assert_eq!(worker.counts().watching, 0);
        let mut manual = worker.try_start_manual().unwrap();
        assert!(manual.begin());
        assert_eq!(worker.try_start_manual().err(), Some(ManualScanError::Busy));
        worker.stop();
        assert_eq!(
            worker.try_start_manual().err(),
            Some(ManualScanError::Stopped)
        );
        manual.finish(ScanOutcome::Completed);
        assert!(worker.shared.reserve_auto(Instant::now()).is_none());
    }

    #[test]
    fn shutdown_rejects_a_new_job_with_a_reserved_lease() {
        let worker = LibraryWatchWorker::start(vec![], |_| false, |_| panic!("no auto")).unwrap();
        let mut manual = worker.try_start_manual().unwrap();
        worker.stop();
        assert!(!manual.begin());
        drop(manual);
        assert_eq!(
            worker.try_start_manual().err(),
            Some(ManualScanError::Stopped)
        );
    }

    #[test]
    fn old_registration_and_auto_lease_cannot_revive_removed_roots() {
        let now = Instant::now();
        let path = PathBuf::from("fixture");
        let shared = Arc::new(Shared::default());
        let revision = {
            let mut state = shared.state();
            state.replace_roots([path.clone()], now);
            let revision = state.roots[&path].revision;
            assert!(state.record(&path, revision, Ok(()), now));
            revision
        };
        let due = shared.state().queue.next_auto_at().unwrap();
        let mut auto = shared.reserve_auto(due).unwrap();
        {
            let mut state = shared.state();
            state.replace_roots([], due);
            assert!(!state.record(&path, revision, Ok(()), due));
            state.replace_roots([path], due);
            let path = Path::new("fixture");
            assert!(!state.record(path, revision, Ok(()), due));
            let replacement = state.roots[path].revision;
            assert!(state.record(path, replacement, Ok(()), due));
        }
        assert!(!auto.begin());
        drop(auto);
        assert!(shared.reserve_auto(due).is_none());
    }
}
