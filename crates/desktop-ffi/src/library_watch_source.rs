//! Windows notification input. Keep this adapter on the watch/scan worker,
//! never on the Qt thread. Only the worker probes paths or owns watch handles.
//! The caller owns retry/backoff and must not treat a failed watch as a change
//! to the configured library or the availability of its manual scan.

use notify::event::{CreateKind, MetadataKind, ModifyKind, RemoveKind, RenameMode};
use notify::{Config, ErrorKind, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Components, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::Arc;

const MAILBOX_CAPACITY: usize = 128;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

#[derive(Debug)]
pub(crate) enum WatchFailure {
    MissingRoot,
    UnsupportedPath(&'static str),
    UnsupportedBackend(notify::Error),
    Probe(io::Error),
    Backend(notify::Error),
    LostBackendError,
}

impl std::fmt::Display for WatchFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingRoot => f.write_str("library root is absent or no longer a directory"),
            Self::UnsupportedPath(reason) => f.write_str(reason),
            Self::UnsupportedBackend(err) => write!(f, "automatic watch not supported: {err}"),
            Self::Probe(err) => write!(f, "cannot check library watch root: {err}"),
            Self::Backend(err) => write!(f, "library watch failed: {err}"),
            Self::LostBackendError => {
                f.write_str("library watch stopped during notification overflow")
            }
        }
    }
}

impl WatchFailure {
    fn from_notify(err: notify::Error) -> Self {
        match &err.kind {
            ErrorKind::PathNotFound => Self::MissingRoot,
            ErrorKind::Io(io) if path_missing(io) => Self::MissingRoot,
            // Windows ERROR_INVALID_FUNCTION / ERROR_NOT_SUPPORTED.
            ErrorKind::Io(io)
                if io.kind() == io::ErrorKind::Unsupported
                    || matches!(io.raw_os_error(), Some(1 | 50)) =>
            {
                Self::UnsupportedBackend(err)
            }
            _ => Self::Backend(err),
        }
    }
}

fn extended_config() -> Config {
    Config::default().with_windows_extended_information(true)
}

#[derive(Default)]
pub(crate) struct WatchChanges {
    pub(crate) dirty_roots: BTreeSet<PathBuf>,
    /// Kernel or application mailbox overflow. Invalidate the whole active
    /// watch set rather than trusting the surviving subset of notifications.
    pub(crate) reconcile_all: bool,
    pub(crate) failed_roots: Vec<(PathBuf, WatchFailure)>,
}

struct Notice {
    root: Arc<PathBuf>,
    generation: u64,
    event: notify::Result<Event>,
}

#[derive(Default)]
struct Signals {
    overflow: AtomicBool,
    lost_terminal: AtomicBool,
}

struct Watch {
    // Drop requests async native teardown; there is no Qt-side join.
    _watcher: RecommendedWatcher,
    generation: u64,
    signals: Arc<Signals>,
}

/// The adapter's caller sets the scheduler's active roots and reports watch
/// availability separately. Its exclusions must include the app's data/temp
/// roots, if they overlap the library. Pass the shared core audio predicate.
pub(crate) struct LibraryWatchSource {
    active: BTreeMap<PathBuf, Watch>,
    next_generation: u64,
    sender: SyncSender<Notice>,
    inbox: Receiver<Notice>,
    ignored: Arc<[PathBuf]>,
    is_audio: fn(&Path) -> bool,
}

impl LibraryWatchSource {
    pub(crate) fn new(ignored: Vec<PathBuf>, is_audio: fn(&Path) -> bool) -> Self {
        let (sender, inbox) = mpsc::sync_channel(MAILBOX_CAPACITY);
        Self {
            active: BTreeMap::new(),
            next_generation: 0,
            sender,
            inbox,
            ignored: ignored.into(),
            is_audio,
        }
    }

    /// Probe API availability without opening a library path.
    pub(crate) fn preflight_platform() -> Result<(), WatchFailure> {
        RecommendedWatcher::new(|_: notify::Result<Event>| {}, extended_config())
            .map(drop)
            .map_err(WatchFailure::from_notify)
    }

    /// Only extended mode is used: no reparse-point traversal and no silent
    /// fallback to the legacy Windows backend on unsupported filesystems.
    pub(crate) fn watch_root(&mut self, root: &Path) -> Result<(), WatchFailure> {
        if self.active.contains_key(root) {
            return Ok(());
        }
        if self
            .ignored
            .iter()
            .any(|path| relative_to(root, path).is_some())
        {
            return Err(WatchFailure::UnsupportedPath(
                "library watch root overlaps an internal path",
            ));
        }
        check_directory(root)?;

        self.next_generation += 1;
        let generation = self.next_generation;
        let signals = Arc::new(Signals::default());
        let callback_signals = Arc::clone(&signals);
        let callback_sender = self.sender.clone();
        let callback_root = Arc::new(root.to_owned());
        let callback_ignored = Arc::clone(&self.ignored);
        let is_audio = self.is_audio;
        let mut watcher = RecommendedWatcher::new(
            move |event: notify::Result<Event>| {
                // Keep unrelated file activity from filling the mailbox.
                // Possible directory mutations are checked on the worker.
                if event.as_ref().is_ok_and(|event| {
                    !needs_delivery(&callback_root, &callback_ignored, is_audio, event)
                }) {
                    return;
                }
                enqueue(
                    &callback_sender,
                    &callback_signals,
                    Notice {
                        root: Arc::clone(&callback_root),
                        generation,
                        event,
                    },
                );
            },
            extended_config(),
        )
        .map_err(WatchFailure::from_notify)?;
        watcher
            .watch(root, RecursiveMode::Recursive)
            .map_err(WatchFailure::from_notify)?;
        self.active.insert(
            root.to_owned(),
            Watch {
                _watcher: watcher,
                generation,
                signals,
            },
        );
        Ok(())
    }

    pub(crate) fn unwatch_root(&mut self, root: &Path) {
        self.active.remove(root);
    }

    /// Run on the worker. Bound each drain so continued callback activity
    /// cannot starve the debounce timer or the manual/auto scan gate.
    pub(crate) fn drain(&mut self) -> WatchChanges {
        let mut changes = WatchChanges::default();
        for _ in 0..MAILBOX_CAPACITY {
            let Ok(notice) = self.inbox.try_recv() else {
                break;
            };
            let root = notice.root.as_path();
            if !self
                .active
                .get(root)
                .is_some_and(|watch| watch.generation == notice.generation)
            {
                continue;
            }

            match notice.event {
                Err(err) => self.fail(root, WatchFailure::from_notify(err), &mut changes),
                Ok(event) if removes_root(root, &event) => {
                    self.fail(root, WatchFailure::MissingRoot, &mut changes);
                }
                Ok(event) if event.need_rescan() => changes.reconcile_all = true,
                Ok(event)
                    if scan_relevant(root, &self.ignored, self.is_audio, &event, |path| {
                        check_directory(path).is_ok()
                    }) =>
                {
                    changes.dirty_roots.insert(root.to_owned());
                }
                Ok(_) => {}
            }
        }
        let mut lost_roots = Vec::new();
        for (root, watch) in &self.active {
            changes.reconcile_all |= watch.signals.overflow.swap(false, Ordering::AcqRel);
            if watch.signals.lost_terminal.swap(false, Ordering::AcqRel) {
                lost_roots.push(root.clone());
            }
        }
        for root in lost_roots {
            self.fail(&root, WatchFailure::LostBackendError, &mut changes);
        }
        changes
    }

    fn fail(&mut self, root: &Path, failure: WatchFailure, changes: &mut WatchChanges) {
        self.unwatch_root(root);
        changes.dirty_roots.remove(root);
        changes.failed_roots.push((root.to_owned(), failure));
    }
}

fn enqueue(sender: &SyncSender<Notice>, signals: &Signals, notice: Notice) {
    if let Err(TrySendError::Full(notice)) = sender.try_send(notice) {
        // Preserve the fact the watch died even if its error cannot fit.
        let terminal = match &notice.event {
            Err(_) => true,
            Ok(event) => removes_root(&notice.root, event),
        };
        if terminal {
            signals.lost_terminal.store(true, Ordering::Release);
        }
        signals.overflow.store(true, Ordering::Release);
    }
}

fn relative_to<'a>(path: &'a Path, root: &Path) -> Option<Components<'a>> {
    let mut relative = path.components();
    for base in root.components() {
        let part = relative.next()?;
        if part != base
            && !part
                .as_os_str()
                .to_str()
                .zip(base.as_os_str().to_str())
                .is_some_and(|(part, base)| part.eq_ignore_ascii_case(base))
        {
            return None;
        }
    }
    Some(relative)
}

fn removes_root(root: &Path, event: &Event) -> bool {
    matches!(
        event.kind,
        EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Name(RenameMode::From | RenameMode::Both))
    ) && event
        .paths
        .first()
        .is_some_and(|path| relative_to(path, root).is_some_and(|rest| rest.count() == 0))
}

fn path_missing(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn check_directory(path: &Path) -> Result<(), WatchFailure> {
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return Err(WatchFailure::UnsupportedPath(
            "library watch requires an absolute normalized path",
        ));
    }
    // Check parents before probing children: no new traversal via junctions
    // or symlinks, including a reparse point above the configured root.
    let ancestors: Vec<_> = path.ancestors().filter(|part| part.is_absolute()).collect();
    for part in ancestors.into_iter().rev() {
        let metadata = fs::symlink_metadata(part).map_err(|err| {
            if path_missing(&err) {
                WatchFailure::MissingRoot
            } else {
                WatchFailure::Probe(err)
            }
        })?;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(WatchFailure::UnsupportedPath(
                "library watch does not follow reparse points",
            ));
        }
        if !metadata.is_dir() {
            return Err(WatchFailure::MissingRoot);
        }
    }
    Ok(())
}

fn temporary_component(name: &std::ffi::OsStr) -> bool {
    name.to_str().is_some_and(|name| {
        name.starts_with("~$")
            || name.rsplit_once('.').is_some_and(|(_, ext)| {
                ["tmp", "temp", "part", "partial", "crdownload", "swp"]
                    .into_iter()
                    .any(|ignored| ext.eq_ignore_ascii_case(ignored))
            })
    })
}

fn needs_delivery(
    root: &Path,
    ignored: &[PathBuf],
    audio: fn(&Path) -> bool,
    event: &Event,
) -> bool {
    event.need_rescan()
        || removes_root(root, event)
        || scan_relevant(root, ignored, audio, event, |_| true)
}

fn scan_relevant(
    root: &Path,
    ignored: &[PathBuf],
    audio: fn(&Path) -> bool,
    event: &Event,
    is_directory: impl Fn(&Path) -> bool,
) -> bool {
    event.paths.iter().enumerate().any(|(index, path)| {
        let Some(relative) = relative_to(path, root) else {
            return false;
        };
        if relative.as_path().as_os_str().is_empty()
            || !relative
                .into_iter()
                .all(|part| matches!(part, Component::Normal(name) if !temporary_component(name)))
            || ignored
                .iter()
                .any(|excluded| relative_to(path, excluded).is_some())
        {
            return false;
        }

        match event.kind {
            EventKind::Create(CreateKind::Folder | CreateKind::Any) => {
                audio(path) || is_directory(path)
            }
            EventKind::Remove(RemoveKind::Folder | RemoveKind::Any) => true,
            EventKind::Modify(ModifyKind::Name(mode)) => {
                // Windows may report the old and new names separately and
                // does not expose rename entry type. An absent old name
                // could be a directory, including names with a suffix.
                audio(path)
                    || matches!(mode, RenameMode::From | RenameMode::Any | RenameMode::Other)
                    || (mode == RenameMode::Both && index == 0)
                    || is_directory(path)
            }
            EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(
                ModifyKind::Any
                | ModifyKind::Data(_)
                | ModifyKind::Other
                | ModifyKind::Metadata(MetadataKind::Any | MetadataKind::WriteTime),
            ) => audio(path),
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(root: &Path, ignored: &[PathBuf], audio: fn(&Path) -> bool, event: &Event) -> bool {
        scan_relevant(root, ignored, audio, event, |_| false)
    }

    fn audio(path: &Path) -> bool {
        // Fixture stand-in. Production passes db::indexer::is_supported_audio_file.
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("flac"))
    }

    #[test]
    fn filters_access_non_audio_temp_internal_and_outside_paths() {
        let root = Path::new(r"C:\Library");
        let valid = root.join("track.FLAC");
        let excluded = [root.join("ciacco")];
        let data = EventKind::Modify(ModifyKind::Any);
        assert!(route(
            root,
            &excluded,
            audio,
            &Event::new(data).add_path(valid.clone())
        ));
        for path in [
            root.join("cover.jpg"),
            root.join("unfinished.tmp").join("track.flac"),
            root.join("CIACCO").join("temp.flac"),
            root.join("..").join("track.flac"),
            PathBuf::from(r"C:\LibraryOther\track.flac"),
        ] {
            assert!(!route(
                root,
                &excluded,
                audio,
                &Event::new(data).add_path(path)
            ));
        }
        let access = Event::new(EventKind::Access(notify::event::AccessKind::Any)).add_path(valid);
        assert!(!route(root, &excluded, audio, &access));
    }

    #[test]
    fn rename_checks_each_side_and_removed_directory_with_suffix_is_relevant() {
        let root = Path::new(r"C:\Library");
        let audio_file = root.join("old.flac");
        let temp = root.join("new.tmp");
        for paths in [[audio_file.clone(), temp.clone()], [temp, audio_file]] {
            let event = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)))
                .add_path(paths[0].clone())
                .add_path(paths[1].clone());
            assert!(route(root, &[], audio, &event));
        }
        let gone = Event::new(EventKind::Remove(RemoveKind::Folder)).add_path(root.join("2027.01"));
        assert!(route(root, &[], audio, &gone));
        let old_dir = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::From)))
            .add_path(root.join("Live.2002"));
        assert!(route(root, &[], audio, &old_dir));
        let removed_root =
            Event::new(EventKind::Remove(RemoveKind::Folder)).add_path(root.to_owned());
        assert!(removes_root(root, &removed_root));
    }

    #[test]
    fn prefilter_keeps_roots_directories_and_rescan_but_not_noise() {
        let root = Path::new(r"C:\Library");
        let noise = Event::new(EventKind::Modify(ModifyKind::Any)).add_path(root.join("cover.jpg"));
        assert!(!needs_delivery(root, &[], audio, &noise));
        let folder = Event::new(EventKind::Create(CreateKind::Folder)).add_path(root.join("Album"));
        assert!(needs_delivery(root, &[], audio, &folder));
        let gone = Event::new(EventKind::Remove(RemoveKind::Folder)).add_path(root.to_owned());
        assert!(needs_delivery(root, &[], audio, &gone));
        let rescan = Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan);
        assert!(needs_delivery(root, &[], audio, &rescan));
    }

    #[test]
    fn unsupported_backend_does_not_report_a_missing_library_root() {
        for code in [1, 50] {
            let err = notify::Error::io(io::Error::from_raw_os_error(code));
            assert!(matches!(
                WatchFailure::from_notify(err),
                WatchFailure::UnsupportedBackend(_)
            ));
        }
        let err = notify::Error::io(io::Error::from_raw_os_error(2));
        assert!(matches!(
            WatchFailure::from_notify(err),
            WatchFailure::MissingRoot
        ));
    }

    #[test]
    fn mailbox_full_keeps_reconciliation_and_terminal_failure_bits() {
        let (tx, rx) = mpsc::sync_channel(1);
        let signals = Signals::default();
        let root = Arc::new(PathBuf::from(r"C:\Library"));
        enqueue(
            &tx,
            &signals,
            Notice {
                root: Arc::clone(&root),
                generation: 1,
                event: Ok(Event::new(EventKind::Modify(ModifyKind::Any))
                    .add_path(root.join("track.flac"))),
            },
        );
        assert!(!signals.overflow.load(Ordering::Acquire));
        enqueue(
            &tx,
            &signals,
            Notice {
                root: Arc::clone(&root),
                generation: 1,
                event: Err(notify::Error::generic("lost")),
            },
        );
        assert!(signals.overflow.load(Ordering::Acquire));
        assert!(signals.lost_terminal.load(Ordering::Acquire));
        assert!(rx.try_recv().unwrap().event.is_ok());
    }
}
