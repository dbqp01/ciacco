//! Shared registry for long-running background jobs: queue state, progress,
//! cooperative cancellation, and `EventSink` progress events.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::contracts::{CoreEvent, EventSink, NullEventSink};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            JobState::Done | JobState::Failed | JobState::Cancelled
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::Done => "done",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub kind: String,
    pub state: JobState,
    /// 0.0..=1.0.
    pub progress: f32,
    pub message: String,
    pub error: Option<String>,
    pub track_id: Option<i64>,
    pub audio_hash: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

/// Cooperative cancellation handle handed to the task that runs a job.
#[derive(Debug, Clone)]
pub struct CancelToken(Arc<AtomicU8>);

impl CancelToken {
    const OPEN: u8 = 0;
    const CANCELLED: u8 = 1;
    const COMMITTING: u8 = 2;

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == Self::CANCELLED
    }

    // Cancellation and the catalog's final COMMIT must have exactly one
    // winner. A plain check followed by commit would leave a race in between.
    pub(crate) fn begin_commit(&self) -> bool {
        self.close(Self::COMMITTING)
    }

    fn close(&self, state: u8) -> bool {
        self.0
            .compare_exchange(Self::OPEN, state, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

const HISTORY_LIMIT: usize = 256;

struct JobEntry {
    job: Job,
    cancel: CancelToken,
}

/// Thread-safe job registry. A job starts queued, a worker calls `start` and
/// reports progress, and finishes it. Accepted cancellation is terminal;
/// workers check the shared token before publishing any changes.
pub struct JobManager {
    entries: Mutex<HashMap<String, JobEntry>>,
    seq: AtomicU64,
    sink: Arc<dyn EventSink>,
}

impl Default for JobManager {
    fn default() -> Self {
        Self::with_sink(Arc::new(NullEventSink))
    }
}

impl JobManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_sink(sink: Arc<dyn EventSink>) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            seq: AtomicU64::new(0),
            sink,
        }
    }

    pub fn create(
        &self,
        kind: &str,
        track_id: Option<i64>,
        audio_hash: Option<String>,
    ) -> (String, CancelToken) {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed);
        let now = now_ms();
        let id = format!("job-{now}-{seq:020}");
        let cancel = CancelToken(Arc::new(AtomicU8::new(CancelToken::OPEN)));
        let job = Job {
            id: id.clone(),
            kind: kind.to_string(),
            state: JobState::Queued,
            progress: 0.0,
            message: String::new(),
            error: None,
            track_id,
            audio_hash,
            created_at: now,
            updated_at: now,
        };
        let event = job_progress_event(&job);
        {
            let mut entries = self.lock();
            // Never discard a live cancellation token, even during a bulk import.
            while entries.len() >= HISTORY_LIMIT {
                let oldest = entries
                    .values()
                    .filter(|entry| entry.job.state.is_terminal())
                    .min_by_key(|entry| (entry.job.updated_at, &entry.job.id))
                    .map(|entry| entry.job.id.clone());
                let Some(oldest) = oldest else { break };
                entries.remove(&oldest);
            }
            entries.insert(
                id.clone(),
                JobEntry {
                    job,
                    cancel: cancel.clone(),
                },
            );
        }
        self.sink.emit(event);
        (id, cancel)
    }

    pub fn start(&self, id: &str) -> bool {
        self.update_entry(id, |job| {
            if job.state != JobState::Queued {
                return false;
            }
            job.state = JobState::Running;
            true
        })
    }

    /// Ignores updates for jobs that already finished or were cancelled.
    pub fn progress(&self, id: &str, progress: f32, message: &str) {
        self.update_entry(id, |job| {
            if job.state != JobState::Running {
                return false;
            }
            job.progress = if progress.is_finite() {
                progress.clamp(0.0, 1.0)
            } else {
                0.0
            };
            job.message = message.to_string();
            true
        });
    }

    pub fn complete(&self, id: &str) -> bool {
        self.update_entry(id, |job| {
            if job.state != JobState::Running {
                return false;
            }
            job.state = JobState::Done;
            job.progress = 1.0;
            true
        })
    }

    pub fn fail(&self, id: &str, error: &str) -> bool {
        self.update_entry(id, |job| {
            // A worker which cannot be spawned never reaches Running.
            if job.state.is_terminal() {
                return false;
            }
            job.state = JobState::Failed;
            job.error = Some(error.to_string());
            true
        })
    }

    /// Marks a queued/running job cancelled and flips its token. Returns false
    /// when the job is unknown, terminal or past the point of no return.
    pub fn cancel(&self, id: &str) -> bool {
        let event = {
            let mut entries = self.lock();
            let Some(entry) = entries.get_mut(id) else {
                return false;
            };
            if entry.job.state.is_terminal() || !entry.cancel.close(CancelToken::CANCELLED) {
                return false;
            }
            entry.job.state = JobState::Cancelled;
            entry.job.updated_at = now_ms();
            job_progress_event(&entry.job)
        };
        self.sink.emit(event);
        true
    }

    pub fn is_cancelled(&self, id: &str) -> bool {
        self.lock()
            .get(id)
            .is_some_and(|entry| entry.cancel.is_cancelled())
    }

    pub fn get(&self, id: &str) -> Option<Job> {
        self.lock().get(id).map(|entry| entry.job.clone())
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Job> {
        let mut jobs: Vec<Job> = self
            .lock()
            .values()
            .map(|entry| entry.job.clone())
            .collect();
        jobs.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        jobs
    }

    fn update_entry(&self, id: &str, update: impl FnOnce(&mut Job) -> bool) -> bool {
        let event = {
            let mut entries = self.lock();
            let Some(entry) = entries.get_mut(id) else {
                return false;
            };
            if !update(&mut entry.job) {
                return false;
            }
            entry.job.updated_at = now_ms();
            job_progress_event(&entry.job)
        };
        self.sink.emit(event);
        true
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, JobEntry>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn job_progress_event(job: &Job) -> CoreEvent {
    CoreEvent::JobProgress {
        job_id: job.id.clone(),
        state: job.state.as_str().to_string(),
        progress: job.progress,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingSink {
        events: Mutex<Vec<CoreEvent>>,
    }

    impl RecordingSink {
        fn new() -> Self {
            Self {
                events: Mutex::new(Vec::new()),
            }
        }

        fn events(&self) -> Vec<CoreEvent> {
            self.events.lock().unwrap().clone()
        }
    }

    impl EventSink for RecordingSink {
        fn emit(&self, event: CoreEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    #[test]
    fn job_lifecycle_reports_progress_and_completion() {
        let jobs = JobManager::new();
        let (id, token) = jobs.create("align", Some(7), Some("abc".into()));

        let queued = jobs.get(&id).unwrap();
        assert_eq!(queued.state, JobState::Queued);
        assert_eq!(queued.track_id, Some(7));
        assert!(!token.is_cancelled());

        assert!(jobs.start(&id));
        assert!(!jobs.start(&id), "a running job cannot start twice");
        jobs.progress(&id, 0.5, "half");
        let running = jobs.get(&id).unwrap();
        assert_eq!(running.state, JobState::Running);
        assert_eq!(running.progress, 0.5);
        assert_eq!(running.message, "half");

        assert!(jobs.complete(&id));
        let done = jobs.get(&id).unwrap();
        assert_eq!(done.state, JobState::Done);
        assert_eq!(done.progress, 1.0);
        assert!(!jobs.cancel(&id), "a finished job cannot be cancelled");
    }

    #[test]
    fn cancel_flips_the_token_and_freezes_the_job() {
        let jobs = JobManager::new();
        let (id, token) = jobs.create("analyze", None, None);
        assert!(jobs.start(&id));

        assert!(jobs.cancel(&id));
        assert!(token.is_cancelled());
        assert!(jobs.is_cancelled(&id));
        assert_eq!(jobs.get(&id).unwrap().state, JobState::Cancelled);
        assert!(!jobs.cancel(&id));

        jobs.progress(&id, 0.9, "late");
        assert!(!jobs.complete(&id));
        let job = jobs.get(&id).unwrap();
        assert_eq!(job.state, JobState::Cancelled);
        assert_eq!(job.progress, 0.0);
    }

    #[test]
    fn cancelling_and_claiming_commit_are_mutually_exclusive() {
        let jobs = JobManager::new();
        let (id, token) = jobs.create("index", None, None);
        assert!(jobs.start(&id));
        assert!(jobs.cancel(&id));
        assert!(!token.begin_commit());
        assert!(!jobs.fail(&id, "cancelled"));
        assert_eq!(jobs.get(&id).unwrap().state, JobState::Cancelled);

        let (id, token) = jobs.create("index", None, None);
        assert!(jobs.start(&id));
        assert!(token.begin_commit());
        assert!(!jobs.cancel(&id));
        assert!(!token.is_cancelled());
        assert!(jobs.complete(&id));

        let (id, token) = jobs.create("index", None, None);
        assert!(jobs.start(&id));
        let gate = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                gate.wait();
                token.begin_commit()
            });
            gate.wait();
            let accepted = jobs.cancel(&id);
            assert_ne!(accepted, worker.join().unwrap());
            assert_eq!(accepted, token.is_cancelled());
            assert_ne!(accepted, jobs.complete(&id));
        });

        let (id, _) = jobs.create("index", None, None);
        assert!(jobs.fail(&id, "worker unavailable"));
        assert_eq!(jobs.get(&id).unwrap().state, JobState::Failed);
        assert!(!jobs.start(&id));
    }

    #[test]
    fn failure_keeps_the_error_and_unknown_ids_are_ignored() {
        let jobs = JobManager::new();
        let (id, _) = jobs.create("repair", None, None);
        assert!(jobs.start(&id));
        assert!(jobs.fail(&id, "modelo no disponible"));
        let job = jobs.get(&id).unwrap();
        assert_eq!(job.state, JobState::Failed);
        assert_eq!(job.error.as_deref(), Some("modelo no disponible"));

        assert!(jobs.get("missing").is_none());
        assert!(!jobs.start("missing"));
        assert!(!jobs.cancel("missing"));
        assert!(!jobs.is_cancelled("missing"));
    }

    #[test]
    fn progress_is_clamped_and_non_finite_values_reset_to_zero() {
        let jobs = JobManager::new();
        let (id, _) = jobs.create("analyze", None, None);
        jobs.start(&id);

        jobs.progress(&id, 2.5, "");
        assert_eq!(jobs.get(&id).unwrap().progress, 1.0);
        jobs.progress(&id, -1.0, "");
        assert_eq!(jobs.get(&id).unwrap().progress, 0.0);
        jobs.progress(&id, f32::NAN, "");
        assert_eq!(jobs.get(&id).unwrap().progress, 0.0);
    }

    #[test]
    fn bounded_history_preserves_active_jobs_and_numeric_order() {
        let jobs = JobManager::new();
        let (active, token) = jobs.create("align", None, None);
        let mut last = String::new();
        for _ in 0..HISTORY_LIMIT + 20 {
            (last, _) = jobs.create("mood", None, None);
            jobs.start(&last);
            jobs.complete(&last);
        }
        let listed = jobs.list();
        assert_eq!(listed.len(), HISTORY_LIMIT);
        assert_eq!(listed[0].id, last);
        assert!(jobs.cancel(&active));
        assert!(token.is_cancelled());
    }

    #[test]
    fn list_returns_newest_first() {
        let jobs = JobManager::new();
        let (first, _) = jobs.create("align", None, None);
        let (second, _) = jobs.create("align", None, None);
        let listed = jobs.list();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].id, second);
        assert_eq!(listed[1].id, first);
    }

    #[test]
    fn sink_receives_job_progress_events() {
        let sink = Arc::new(RecordingSink::new());
        let jobs = JobManager::with_sink(sink.clone());
        let (id, _) = jobs.create("analyze", None, None);
        assert!(jobs.start(&id));
        jobs.progress(&id, 0.4, "working");
        assert!(jobs.complete(&id));

        let states: Vec<(String, f32)> = sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                CoreEvent::JobProgress {
                    job_id,
                    state,
                    progress,
                } if job_id == id => Some((state, progress)),
                _ => None,
            })
            .collect();
        assert_eq!(
            states,
            vec![
                ("queued".to_string(), 0.0),
                ("running".to_string(), 0.0),
                ("running".to_string(), 0.4),
                ("done".to_string(), 1.0),
            ]
        );
    }
}
