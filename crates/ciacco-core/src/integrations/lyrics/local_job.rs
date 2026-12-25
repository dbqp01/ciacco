//! JobManager facade for local lyric alignment using already-installed models.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::integrations::{align_track_local, align_track_local_detached};
use crate::jobs::{Job, JobManager};
use crate::models::{LocalSyncPlan, LyricsLine, LyricsResult, Track};

#[derive(Debug, Clone)]
pub struct LocalLyricsAlignRequest {
    pub track: Track,
    pub reference_text: String,
    pub reference_lines: Vec<LyricsLine>,
    pub save_sidecar: bool,
    pub plan: LocalSyncPlan,
    pub repair: bool,
    pub selected_whisper_model: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalLyricsAlignTicket {
    pub job_id: String,
    pub track_id: i64,
    pub audio_hash: Option<String>,
}

/// Register a queued alignment job. The caller owns the async task and should
/// await [`run_local_lyrics_alignment`] inside it.
pub fn queue_local_lyrics_alignment(
    jobs: &JobManager,
    track_id: i64,
    audio_hash: Option<String>,
) -> LocalLyricsAlignTicket {
    let (job_id, _) = jobs.create("align", Some(track_id), audio_hash.clone());
    LocalLyricsAlignTicket {
        job_id,
        track_id,
        audio_hash,
    }
}

/// Run an alignment job without calling any model downloader or network path.
///
/// The existing aligner only uses models already present in `app_data` and
/// returns a clear error when they are missing. Cancellation is cooperative:
/// `jobs.cancel(id)` marks the job cancelled and this wrapper signals the
/// aligner's global cancellation flag while the future is running.
pub async fn run_local_lyrics_alignment(
    jobs: &JobManager,
    ticket: &LocalLyricsAlignTicket,
    app_data: &Path,
    db: &Database,
    request: LocalLyricsAlignRequest,
) -> Result<LyricsResult, String> {
    if request.track.id != ticket.track_id {
        let error = "El trabajo de alineado corresponde a otra pista.".to_string();
        jobs.fail(&ticket.job_id, &error);
        return Err(error);
    }
    if !jobs.start(&ticket.job_id) {
        return Err("El trabajo de alineado ya no está en cola.".to_string());
    }
    let LocalLyricsAlignRequest {
        track,
        reference_text,
        reference_lines,
        save_sidecar,
        plan,
        repair,
        selected_whisper_model,
    } = request;
    let alignment = align_track_local(
        app_data,
        db,
        track,
        reference_text,
        reference_lines,
        save_sidecar,
        plan,
        repair,
        &selected_whisper_model,
    );
    tokio::pin!(alignment);
    let result = loop {
        tokio::select! {
            result = &mut alignment => break result,
            _ = tokio::time::sleep(Duration::from_millis(50)) => {
                if jobs.is_cancelled(&ticket.job_id) {
                    signal_alignment_cancel();
                    break Err("Sincronización cancelada.".to_string());
                }
            }
        }
    };
    match result {
        Ok(lyrics) if jobs.complete(&ticket.job_id) => Ok(lyrics),
        Ok(_) if jobs.is_cancelled(&ticket.job_id) => Err("Sincronización cancelada.".to_string()),
        Ok(lyrics) => Ok(lyrics),
        Err(_) if jobs.is_cancelled(&ticket.job_id) => Err("Sincronización cancelada.".to_string()),
        Err(error) => {
            jobs.fail(&ticket.job_id, &error);
            Err(error)
        }
    }
}

pub fn cancel_local_lyrics_alignment(jobs: &JobManager, job_id: &str) -> bool {
    jobs.cancel(job_id)
}

/// Generates a reviewable lyrics draft from the audio without touching the
/// database or writing a sidecar. The caller persists it only after review.
pub async fn run_local_lyrics_generation_proposal(
    jobs: &JobManager,
    ticket: &LocalLyricsAlignTicket,
    app_data: &Path,
    track: Track,
    plan: LocalSyncPlan,
    selected_whisper_model: &str,
) -> Result<LyricsResult, String> {
    if track.id != ticket.track_id {
        let error = "El trabajo de generación corresponde a otra pista.".to_string();
        jobs.fail(&ticket.job_id, &error);
        return Err(error);
    }
    if !jobs.start(&ticket.job_id) {
        return Err("El trabajo de generación ya no está en cola.".to_string());
    }
    let alignment = align_track_local_detached(
        app_data,
        track,
        String::new(),
        Vec::new(),
        plan,
        true,
        selected_whisper_model,
    );
    tokio::pin!(alignment);
    let result = loop {
        tokio::select! {
            result = &mut alignment => break result,
            _ = tokio::time::sleep(Duration::from_millis(50)) => {
                if jobs.is_cancelled(&ticket.job_id) {
                    signal_alignment_cancel();
                    break Err("Sincronización cancelada.".to_string());
                }
            }
        }
    };
    match result {
        Ok(lyrics) if jobs.complete(&ticket.job_id) => Ok(lyrics),
        Ok(_) if jobs.is_cancelled(&ticket.job_id) => Err("Sincronización cancelada.".to_string()),
        Ok(lyrics) => Ok(lyrics),
        Err(_) if jobs.is_cancelled(&ticket.job_id) => Err("Sincronización cancelada.".to_string()),
        Err(error) => {
            jobs.fail(&ticket.job_id, &error);
            Err(error)
        }
    }
}

pub fn local_lyrics_alignment_job(jobs: &JobManager, job_id: &str) -> Option<Job> {
    jobs.get(job_id)
}

#[cfg(target_os = "windows")]
fn signal_alignment_cancel() {
    crate::integrations::local_align::request_cancel();
}

#[cfg(not(target_os = "windows"))]
fn signal_alignment_cancel() {}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::jobs::JobState;

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "ciacco-lyrics-align-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn request(track_id: i64) -> LocalLyricsAlignRequest {
        LocalLyricsAlignRequest {
            track: Track {
                id: track_id,
                path: "Z:\\no-existe\\pista.wav".into(),
                title: "Prueba".into(),
                ..Track::default()
            },
            reference_text: "[00:01.00]Hola".into(),
            reference_lines: Vec::new(),
            save_sidecar: false,
            plan: LocalSyncPlan::Lite,
            repair: false,
            selected_whisper_model: String::new(),
        }
    }

    #[test]
    fn queues_queries_and_cancels_before_the_worker_starts() {
        let jobs = JobManager::new();
        let ticket = queue_local_lyrics_alignment(&jobs, 42, Some("hash-demo".into()));
        let queued = local_lyrics_alignment_job(&jobs, &ticket.job_id).unwrap();
        assert_eq!(queued.state, JobState::Queued);
        assert_eq!(queued.track_id, Some(42));
        assert_eq!(queued.audio_hash.as_deref(), Some("hash-demo"));
        assert!(cancel_local_lyrics_alignment(&jobs, &ticket.job_id));
        let cancelled = local_lyrics_alignment_job(&jobs, &ticket.job_id).unwrap();
        assert_eq!(cancelled.state, JobState::Cancelled);
        assert!(!cancel_local_lyrics_alignment(&jobs, &ticket.job_id));
    }

    #[tokio::test]
    async fn missing_local_models_fail_the_job_without_downloading() {
        let root = temp_dir("missing-models");
        let db = Database::open_in_memory(root.join("profile"), root.join("playlists")).unwrap();
        let jobs = JobManager::new();
        let ticket = queue_local_lyrics_alignment(&jobs, 7, None);
        let error = run_local_lyrics_alignment(&jobs, &ticket, &root, &db, request(7))
            .await
            .unwrap_err();
        assert!(!error.trim().is_empty());
        let failed = local_lyrics_alignment_job(&jobs, &ticket.job_id).unwrap();
        assert_eq!(failed.state, JobState::Failed);
        assert_eq!(failed.error.as_deref(), Some(error.as_str()));
        assert!(fs::read_dir(&root).unwrap().next().is_none());
        drop(db);
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn generation_proposal_fails_without_writing_when_models_are_missing() {
        let root = temp_dir("proposal-missing");
        let jobs = JobManager::new();
        let ticket = queue_local_lyrics_alignment(&jobs, 9, None);
        let track = Track {
            id: 9,
            path: "Z:\\no-existe\\generar.wav".into(),
            title: "Generar".into(),
            ..Track::default()
        };
        let error = run_local_lyrics_generation_proposal(
            &jobs,
            &ticket,
            &root,
            track,
            LocalSyncPlan::Lite,
            "",
        )
        .await
        .unwrap_err();
        assert!(!error.trim().is_empty());
        let failed = local_lyrics_alignment_job(&jobs, &ticket.job_id).unwrap();
        assert_eq!(failed.state, JobState::Failed);
        assert_eq!(failed.error.as_deref(), Some(error.as_str()));
        assert!(fs::read_dir(&root).unwrap().next().is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn generation_proposal_rejects_another_track_before_analysis() {
        let root = temp_dir("proposal-identity");
        let jobs = JobManager::new();
        let ticket = queue_local_lyrics_alignment(&jobs, 3, None);
        let error = run_local_lyrics_generation_proposal(
            &jobs,
            &ticket,
            &root,
            Track {
                id: 4,
                ..Track::default()
            },
            LocalSyncPlan::Lite,
            "",
        )
        .await
        .unwrap_err();
        assert!(error.contains("otra pista"));
        assert_eq!(
            local_lyrics_alignment_job(&jobs, &ticket.job_id)
                .unwrap()
                .state,
            JobState::Failed
        );
        assert!(fs::read_dir(&root).unwrap().next().is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn mismatched_track_or_cancelled_ticket_does_not_start_alignment() {
        let root = temp_dir("identity");
        let db = Database::open_in_memory(root.join("profile"), root.join("playlists")).unwrap();
        let jobs = JobManager::new();
        let mismatched = queue_local_lyrics_alignment(&jobs, 1, None);
        let error = run_local_lyrics_alignment(&jobs, &mismatched, &root, &db, request(2))
            .await
            .unwrap_err();
        assert!(error.contains("otra pista"));
        assert_eq!(
            local_lyrics_alignment_job(&jobs, &mismatched.job_id)
                .unwrap()
                .state,
            JobState::Failed
        );

        let cancelled = queue_local_lyrics_alignment(&jobs, 3, None);
        assert!(cancel_local_lyrics_alignment(&jobs, &cancelled.job_id));
        let error = run_local_lyrics_alignment(&jobs, &cancelled, &root, &db, request(3))
            .await
            .unwrap_err();
        assert!(error.contains("ya no está en cola"));
        assert_eq!(
            local_lyrics_alignment_job(&jobs, &cancelled.job_id)
                .unwrap()
                .state,
            JobState::Cancelled
        );
        drop(db);
        let _ = fs::remove_dir_all(&root);
    }
}
