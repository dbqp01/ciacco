//! Offline track downloader for plugin streams (`JobManager` + `lofty` + `Indexer`).

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::Tag;
use reqwest::header::{
    HeaderMap, HeaderName, HeaderValue, CONTENT_RANGE, CONTENT_TYPE, LOCATION, RANGE,
};
use serde::{Deserialize, Serialize};

use crate::audio::http_source::{infer_extension_hint, HttpStreamOptions};
use crate::contracts::{CoreError, CoreResult};
use crate::db::schema::canonicalize_clean;
use crate::db::{Database, Indexer, PluginTrackMapRow};
use crate::jobs::{CancelToken, JobManager};
use crate::network::InternetLease;

use super::manifest::{is_safe_stream_url, is_url_allowed};
use super::{format_plugin_uri, plugin_runtime, PluginCapability, PluginManager, PluginTrack};

const CHUNK_READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Bounded Range size for downloads. Some CDNs throttle plain GETs or
/// open-ended ranges to a few KB/s but serve bounded chunks at full speed.
const RANGE_CHUNK_BYTES: u64 = 1024 * 1024;
/// A single track download is capped so a hostile or broken host cannot fill
/// the disk.
const MAX_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const MAX_ARTWORK_BYTES: usize = 8 * 1024 * 1024;
const ARTWORK_FETCH_TIMEOUT: Duration = Duration::from_secs(10);
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(15);
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(20);
static RESERVED_DESTINATIONS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
static DOWNLOAD_HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static PART_COUNTER: AtomicU64 = AtomicU64::new(0);

fn download_http_client() -> CoreResult<&'static reqwest::Client> {
    // No total request `.timeout(...)`: large or rate-paced streams use per-chunk timeouts instead.
    // Redirects are followed manually so every hop is re-checked against the
    // plugin's local/private-host policy.
    let res = DOWNLOAD_HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|err| format!("Failed creating download HTTP client: {err}"))
    });
    res.as_ref().map_err(|msg| CoreError::Internal(msg.clone()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    pub plugin_uri: String,
    pub local_path: String,
    pub local_track_id: Option<i64>,
    pub bytes_written: u64,
    pub reused_existing: bool,
    pub job_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDownloadResult {
    pub plugin_id: String,
    pub remote_id: String,
    pub album_title: String,
    pub requested: usize,
    pub downloaded: usize,
    pub reused: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub job_id: Option<String>,
    pub errors: Vec<String>,
}

enum StreamEvent {
    Progress(f32),
    Done(CoreResult<(PathBuf, u64, Option<DownloadedArtwork>)>),
}

#[derive(Clone, Copy)]
struct DownloadCancel<'a> {
    inner: &'a CancelToken,
    parent: Option<&'a CancelToken>,
}

impl<'a> DownloadCancel<'a> {
    fn new(inner: &'a CancelToken) -> Self {
        Self {
            inner,
            parent: None,
        }
    }

    fn with_parent(inner: &'a CancelToken, parent: &'a CancelToken) -> Self {
        Self {
            inner,
            parent: Some(parent),
        }
    }

    fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled() || self.parent.is_some_and(|token| token.is_cancelled())
    }

    async fn wait(&self) {
        while !self.is_cancelled() {
            tokio::time::sleep(CANCEL_POLL_INTERVAL).await;
        }
    }
}

fn any_cancelled(cancel: &CancelToken, parent: Option<&CancelToken>) -> bool {
    cancel.is_cancelled() || parent.is_some_and(|token| token.is_cancelled())
}

fn download_cancelled() -> CoreError {
    CoreError::Internal("Download cancelled".into())
}

struct PartCleanup {
    path: PathBuf,
    keep: bool,
}

impl Drop for PartCleanup {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(&self.path);
        }
    }
}

struct DestReservation {
    path: PathBuf,
}

impl Drop for DestReservation {
    fn drop(&mut self) {
        if let Some(reserved) = RESERVED_DESTINATIONS.get() {
            reserved
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&self.path);
        }
    }
}

#[derive(Clone)]
struct DownloadedArtwork {
    bytes: Vec<u8>,
    mime: String,
}

// The manager owns a profile. Reserve one exact provider URI before checking
// the mapping, and release the reservation on every exit, including errors.
struct TrackDownload<'a> {
    plugins: &'a PluginManager,
    uri: &'a str,
}

impl<'a> TrackDownload<'a> {
    fn start(plugins: &'a PluginManager, uri: &'a str) -> CoreResult<Self> {
        let mut active = plugins
            .active_track_downloads
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if !active.insert(uri.to_owned()) {
            return Err(CoreError::Conflict(
                "Ya se está descargando esta pista".into(),
            ));
        }
        Ok(Self { plugins, uri })
    }
}

impl Drop for TrackDownload<'_> {
    fn drop(&mut self) {
        self.plugins
            .active_track_downloads
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(self.uri);
    }
}

/// Downloads a remote plugin track to `<downloads_dir>/<plugin_id>/<artist>/<album>/<title>.<ext>`,
/// writes basic tags via `lofty`, indexes into `Track`, and links `PluginTrackMap`.
#[allow(clippy::too_many_arguments)]
pub fn download_plugin_track(
    plugins: &PluginManager,
    db: &Database,
    indexer: &Indexer,
    jobs: &JobManager,
    downloads_dir: &Path,
    plugin_id: &str,
    track: &PluginTrack,
    quality: Option<&str>,
) -> CoreResult<DownloadResult> {
    download_plugin_track_with_cancel(
        plugins,
        db,
        indexer,
        jobs,
        downloads_dir,
        plugin_id,
        track,
        quality,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn download_plugin_track_with_cancel(
    plugins: &PluginManager,
    db: &Database,
    indexer: &Indexer,
    jobs: &JobManager,
    downloads_dir: &Path,
    plugin_id: &str,
    track: &PluginTrack,
    quality: Option<&str>,
    parent_cancel: Option<&CancelToken>,
) -> CoreResult<DownloadResult> {
    if parent_cancel.is_some_and(|token| token.is_cancelled()) {
        return Err(download_cancelled());
    }
    let operation = plugins.prepare_operation(plugin_id, PluginCapability::Download)?;
    let remote_id = track.remote_id.trim();
    if remote_id.is_empty() {
        return Err(CoreError::InvalidArgument(
            "remoteId cannot be empty".into(),
        ));
    }

    let plugin_uri = format_plugin_uri(plugin_id, remote_id);
    let _download = TrackDownload::start(plugins, &plugin_uri)?;
    if parent_cancel.is_some_and(|token| token.is_cancelled()) {
        return Err(download_cancelled());
    }
    if let Ok(Some(local)) = db.verified_plugin_track(&plugin_uri) {
        if let Ok(file) = fs::metadata(&local.path) {
            if file.is_file() {
                return Ok(DownloadResult {
                    plugin_uri: plugin_uri.clone(),
                    local_path: local.path,
                    local_track_id: Some(local.id),
                    bytes_written: file.len(),
                    reused_existing: true,
                    job_id: None,
                });
            }
        }
    }

    // Download is an independent grant. The provider's stream resolution
    // transport can also be used for this operation without granting playback.
    let allow_localhost = operation.manifest.allow_localhost;
    let allowed_domains = operation.manifest.allowed_domains.clone();
    let mut artwork_url = track.artwork_url.clone();
    let configured_base_url = operation.configured_base_url();
    super::catalog_artwork_for(
        &operation.manifest,
        configured_base_url.as_deref(),
        &mut artwork_url,
    );
    let internet = operation.internet.clone();
    let resolved = operation
        .into_provider()?
        .resolve_stream(remote_id, quality)?;
    let mut effective_track = track.clone();
    if effective_track.duration_ms == 0 {
        if let Some(duration_ms) = resolved.duration_ms {
            effective_track.duration_ms = duration_ms;
        }
    }
    if effective_track.mime_type.is_none() {
        effective_track.mime_type = resolved.mime.clone();
    }
    if effective_track.bitrate.is_none() {
        effective_track.bitrate = resolved.bitrate;
    }
    let mut header_map = HeaderMap::new();
    for (k, v) in &resolved.headers {
        let name = HeaderName::from_bytes(k.trim().as_bytes())
            .map_err(|_| CoreError::InvalidArgument(format!("Invalid stream header '{k}'")))?;
        let val = HeaderValue::from_str(v)
            .map_err(|_| CoreError::InvalidArgument(format!("Invalid value for '{name}'")))?;
        header_map.insert(name, val);
    }

    if parent_cancel.is_some_and(|token| token.is_cancelled()) {
        return Err(download_cancelled());
    }
    let (job_id, cancel) = jobs.create("plugin_download", None, None);
    jobs.start(&job_id);
    let label = if effective_track.title.trim().is_empty() {
        remote_id
    } else {
        effective_track.title.trim()
    };
    jobs.progress(&job_id, 0.0, &format!("Downloading {label}"));

    let artist_dir = sanitize_segment(
        effective_track
            .artists
            .first()
            .map(String::as_str)
            .unwrap_or("Unknown Artist"),
    );
    let album_dir = sanitize_segment(if effective_track.album.trim().is_empty() {
        "Singles"
    } else {
        effective_track.album.trim()
    });
    let file_stem = sanitize_segment(label);
    let target_dir = downloads_dir
        .join(plugin_id)
        .join(artist_dir)
        .join(album_dir);

    let download_outcome = run_stream_download(
        resolved.url,
        header_map,
        resolved.mime,
        target_dir,
        file_stem,
        allow_localhost,
        artwork_url.clone(),
        allowed_domains,
        internet,
        cancel.clone(),
        parent_cancel.cloned(),
        jobs,
        &job_id,
        label,
    );

    let (dest_path, bytes_written, artwork) = match download_outcome {
        Ok(res) => res,
        Err(err) => {
            if err.to_string().contains("cancelled") || any_cancelled(&cancel, parent_cancel) {
                jobs.cancel(&job_id);
            } else {
                jobs.fail(&job_id, &err.to_string());
            }
            return Err(err);
        }
    };

    if any_cancelled(&cancel, parent_cancel) {
        let _ = fs::remove_file(&dest_path);
        jobs.cancel(&job_id);
        return Err(download_cancelled());
    }

    // Every error past this point must end the job: a Running job is never
    // evicted and keeps the UI stuck on a download that already failed.
    let finalized = (|| -> CoreResult<(String, Option<i64>)> {
        if any_cancelled(&cancel, parent_cancel) {
            return Err(download_cancelled());
        }
        let tagged = write_basic_tags(&dest_path, &effective_track, artwork.as_ref());
        if !tagged {
            if let Some(artwork) = artwork.as_ref() {
                write_folder_cover(&dest_path, artwork);
            }
            write_metadata_sidecar(&dest_path, &effective_track);
        }

        fs::create_dir_all(downloads_dir)?;
        if any_cancelled(&cancel, parent_cancel) {
            return Err(download_cancelled());
        }
        db.add_folder(&downloads_dir.to_string_lossy())
            .map_err(CoreError::from)?;
        if any_cancelled(&cancel, parent_cancel) {
            return Err(download_cancelled());
        }
        indexer
            .index_file_sync(db, &dest_path)
            .map_err(CoreError::from)?;

        let dest_str = dest_path.to_string_lossy().into_owned();
        let lookup_indexed = || -> CoreResult<Option<(i64, String)>> {
            // Both spellings come from the destination we wrote, never from a
            // candidate index row. Reject ambiguous exact paths and case-folded matches.
            if let Some(id) = db.download_index_id(&dest_str)? {
                return Ok(Some((id, dest_str.clone())));
            }
            if let Ok(canon) = canonicalize_clean(&dest_path) {
                let canon = canon.to_string_lossy().into_owned();
                if canon != dest_str {
                    if let Some(id) = db.download_index_id(&canon)? {
                        return Ok(Some((id, canon)));
                    }
                }
            }
            Ok(None)
        };
        let mut indexed = lookup_indexed()?;
        if indexed.is_none() {
            indexer.index_all_sync(db).map_err(CoreError::from)?;
            indexed = lookup_indexed()?;
        }
        let (local_track_id, final_path) =
            indexed.map_or((None, dest_str), |(id, file)| (Some(id), file));

        db.record_plugin_download(
            &PluginTrackMapRow {
                plugin_uri: plugin_uri.clone(),
                local_track_id,
                title: effective_track.title.clone(),
                artist: effective_track.artists.join(", "),
                album: effective_track.album.clone(),
                duration_ms: effective_track.duration_ms,
                artwork_url,
                mime_type: effective_track.mime_type.clone().unwrap_or_default(),
                bitrate: effective_track.bitrate.unwrap_or(0),
                lossless: effective_track.lossless.unwrap_or(false),
                updated_at: 0,
            },
            &final_path,
        )
        .map_err(CoreError::from)?;
        Ok((final_path, local_track_id))
    })();
    let (final_path, local_track_id) = match finalized {
        Ok(result) => result,
        Err(err) => {
            if err.to_string().contains("cancelled") {
                let _ = fs::remove_file(&dest_path);
                jobs.cancel(&job_id);
            } else {
                jobs.fail(&job_id, &err.to_string());
            }
            return Err(err);
        }
    };

    jobs.progress(&job_id, 1.0, &format!("Downloaded {label}"));
    jobs.complete(&job_id);

    Ok(DownloadResult {
        plugin_uri: plugin_uri.clone(),
        local_path: final_path,
        local_track_id,
        bytes_written,
        reused_existing: false,
        job_id: Some(job_id),
    })
}

/// Downloads every track of a provider album sequentially under one visible job.
/// Existing offline copies are reused, duplicate ids in a malformed response are
/// ignored, and one failed track does not discard the others.
#[allow(clippy::too_many_arguments)]
pub fn download_plugin_album(
    plugins: &PluginManager,
    db: &Database,
    indexer: &Indexer,
    jobs: &JobManager,
    downloads_dir: &Path,
    plugin_id: &str,
    remote_id: &str,
    quality: Option<&str>,
) -> CoreResult<AlbumDownloadResult> {
    let remote_id = remote_id.trim();
    if remote_id.is_empty() {
        return Err(CoreError::InvalidArgument("remoteId de álbum vacío".into()));
    }
    plugins.check_capability(plugin_id, PluginCapability::Search)?;
    plugins.check_capability(plugin_id, PluginCapability::Download)?;
    let detail = plugins.get_album(plugin_id, remote_id)?;
    if detail.is_partial() {
        return Err(CoreError::Conflict(
            "La fuente solo devolvió parte del álbum".into(),
        ));
    }
    let album_title = if detail.album.title.trim().is_empty() {
        remote_id.to_string()
    } else {
        detail.album.title.trim().to_string()
    };
    let mut seen = HashSet::new();
    let tracks: Vec<PluginTrack> = detail
        .tracks
        .into_iter()
        .filter(|track| seen.insert(track.remote_id.trim().to_string()))
        .collect();
    if tracks.is_empty() {
        return Err(CoreError::InvalidArgument(
            "El álbum no tiene pistas descargables".into(),
        ));
    }

    let (job_id, cancel) = jobs.create("plugin_album_download", None, None);
    jobs.start(&job_id);
    let total = tracks.len();
    jobs.progress(&job_id, 0.0, &format!("Guardando {album_title}…"));

    let mut downloaded = 0usize;
    let mut reused = 0usize;
    let mut failed = 0usize;
    let mut cancelled = false;
    let mut errors = Vec::new();

    for (index, track) in tracks.iter().enumerate() {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }
        let label = if track.title.trim().is_empty() {
            track.remote_id.as_str()
        } else {
            track.title.trim()
        };
        jobs.progress(
            &job_id,
            index as f32 / total as f32,
            &format!("Guardando {}/{}: {label}", index + 1, total),
        );
        match download_plugin_track_with_cancel(
            plugins,
            db,
            indexer,
            jobs,
            downloads_dir,
            plugin_id,
            track,
            quality,
            Some(&cancel),
        ) {
            Ok(result) if result.reused_existing => reused += 1,
            Ok(_) => downloaded += 1,
            Err(err) => {
                if cancel.is_cancelled() || err.to_string().contains("cancelled") {
                    cancelled = true;
                    break;
                }
                failed += 1;
                errors.push(format!("{label}: {err}"));
            }
        }
    }

    if cancel.is_cancelled() {
        cancelled = true;
    }
    if cancelled {
        jobs.cancel(&job_id);
    } else if downloaded + reused == 0 {
        let summary = errors
            .first()
            .cloned()
            .unwrap_or_else(|| "No se pudo guardar ninguna pista del álbum".into());
        jobs.fail(&job_id, &summary);
        return Err(CoreError::Internal(format!(
            "No se pudo guardar el álbum: {summary}"
        )));
    } else {
        jobs.progress(
            &job_id,
            1.0,
            &format!("Álbum guardado ({}/{})", downloaded + reused, total),
        );
        jobs.complete(&job_id);
    }

    Ok(AlbumDownloadResult {
        plugin_id: plugin_id.to_string(),
        remote_id: remote_id.to_string(),
        album_title,
        requested: total,
        downloaded,
        reused,
        failed,
        cancelled,
        job_id: Some(job_id),
        errors,
    })
}

#[allow(clippy::too_many_arguments)]
fn run_stream_download(
    url: String,
    headers: HeaderMap,
    mime_hint: Option<String>,
    target_dir: PathBuf,
    file_stem: String,
    allow_localhost: bool,
    artwork_url: Option<String>,
    allowed_domains: Vec<String>,
    internet: InternetLease,
    cancel: CancelToken,
    parent_cancel: Option<CancelToken>,
    jobs: &JobManager,
    job_id: &str,
    label: &str,
) -> CoreResult<(PathBuf, u64, Option<DownloadedArtwork>)> {
    let rt = plugin_runtime()?;
    let (tx, rx) = mpsc::channel::<StreamEvent>();
    let handle = rt.handle().spawn({
        let cancel = cancel.clone();
        let parent_cancel = parent_cancel.clone();
        async move {
            let scope = match parent_cancel.as_ref() {
                Some(parent) => DownloadCancel::with_parent(&cancel, parent),
                None => DownloadCancel::new(&cancel),
            };
            let result = stream_to_disk(
                &url,
                headers,
                mime_hint,
                &target_dir,
                &file_stem,
                allow_localhost,
                artwork_url,
                allowed_domains,
                internet,
                scope,
                &tx,
            )
            .await;
            let _ = tx.send(StreamEvent::Done(result));
        }
    });

    loop {
        let cancelled = cancel.is_cancelled()
            || parent_cancel
                .as_ref()
                .is_some_and(|token| token.is_cancelled());
        if cancelled {
            // Let the worker observe cancellation and clean its `.part` file.
            let mut deadline = Instant::now() + Duration::from_millis(500);
            let mut aborted = false;
            loop {
                match rx.try_recv() {
                    Ok(StreamEvent::Done(result)) => return result,
                    Ok(StreamEvent::Progress(_)) => continue,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        return Err(download_cancelled());
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                }
                if Instant::now() >= deadline {
                    if aborted {
                        return Err(download_cancelled());
                    }
                    handle.abort();
                    aborted = true;
                    deadline = Instant::now() + Duration::from_millis(500);
                }
                match rx.recv_timeout(CANCEL_POLL_INTERVAL) {
                    Ok(StreamEvent::Done(result)) => return result,
                    Ok(StreamEvent::Progress(_)) => {}
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        return Err(download_cancelled());
                    }
                }
            }
        }
        match rx.recv_timeout(CANCEL_POLL_INTERVAL) {
            Ok(StreamEvent::Progress(pct)) => {
                jobs.progress(job_id, pct, &format!("Downloading {label}"));
            }
            Ok(StreamEvent::Done(result)) => return result,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(CoreError::Internal(
                    "Download task exited unexpectedly".into(),
                ));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn stream_to_disk(
    url: &str,
    headers: HeaderMap,
    mime_hint: Option<String>,
    target_dir: &Path,
    file_stem: &str,
    allow_localhost: bool,
    artwork_url: Option<String>,
    allowed_domains: Vec<String>,
    internet: InternetLease,
    cancel: DownloadCancel<'_>,
    tx: &mpsc::Sender<StreamEvent>,
) -> CoreResult<(PathBuf, u64, Option<DownloadedArtwork>)> {
    if cancel.is_cancelled() {
        return Err(download_cancelled());
    }
    let client = download_http_client()?;
    let origin = reqwest::Url::parse(url)
        .map_err(|err| CoreError::InvalidArgument(format!("Invalid stream URL: {err}")))?;
    let mut current = origin.clone();
    // Ask for one bounded chunk first; origins that ignore Range answer 200 and
    // stay on the plain sequential streaming path.
    let first_resp = internet
        .run(send_download_request(
            client,
            &mut current,
            &origin,
            &headers,
            Some((0, RANGE_CHUNK_BYTES - 1)),
            allow_localhost,
            cancel,
        ))
        .await??;
    let status = first_resp.status();
    let mut expected_total: Option<u64> = None;
    let total_len = if status == reqwest::StatusCode::PARTIAL_CONTENT {
        let (start, _end, total) = first_resp
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_range)
            .ok_or_else(|| {
                CoreError::Internal("Download returned an invalid Content-Range header".into())
            })?;
        if start != 0 {
            return Err(CoreError::Internal(
                "Download Content-Range did not start at byte 0".into(),
            ));
        }
        let total = total.ok_or_else(|| {
            CoreError::Internal("Download Content-Range has no total length".into())
        })?;
        if total > MAX_DOWNLOAD_BYTES {
            return Err(CoreError::InvalidArgument(
                "Download exceeds the 2 GiB limit".into(),
            ));
        }
        expected_total = Some(total);
        Some(total)
    } else if status.is_success() {
        let len = first_resp.content_length();
        if len.is_some_and(|len| len > MAX_DOWNLOAD_BYTES) {
            return Err(CoreError::InvalidArgument(
                "Download exceeds the 2 GiB limit".into(),
            ));
        }
        len
    } else {
        return Err(CoreError::Internal(format!(
            "Download returned HTTP {}",
            status.as_u16()
        )));
    };
    let content_type = first_resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned);
    let ext = infer_extension_hint(
        current.as_str(),
        &HttpStreamOptions {
            headers: Vec::new(),
            mime_hint,
            extension_hint: None,
            internet: None,
            normalization_gain: 1.0,
        },
        content_type.as_deref(),
    )
    .unwrap_or_else(|| "audio".to_string());

    if cancel.is_cancelled() {
        return Err(download_cancelled());
    }
    fs::create_dir_all(target_dir)?;
    let (dest, _reservation) = reserve_dest_path(target_dir, file_stem, &ext)?;
    // Unique per attempt: two concurrent downloads of the same track must not
    // interleave writes into one `.part` file.
    let part = dest.with_extension(format!(
        "{ext}.{}.{}.part",
        std::process::id(),
        PART_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let mut cleanup = PartCleanup {
        path: part.clone(),
        keep: false,
    };
    let outcome = internet
        .run(write_download(
            client,
            current,
            origin,
            &headers,
            allow_localhost,
            first_resp,
            total_len,
            expected_total,
            &part,
            cancel,
            tx,
        ))
        .await
        .and_then(|result| result);
    let written = match outcome {
        Ok(written) => written,
        Err(err) => return Err(err),
    };
    if cancel.is_cancelled() {
        return Err(download_cancelled());
    }

    fs::rename(&part, &dest)?;
    cleanup.keep = true;
    if cancel.is_cancelled() {
        let _ = fs::remove_file(&dest);
        return Err(download_cancelled());
    }
    let artwork = match artwork_url.as_deref() {
        Some(url) => {
            fetch_plugin_artwork(
                client,
                &internet,
                url,
                &allowed_domains,
                allow_localhost,
                cancel,
            )
            .await
        }
        None => None,
    };
    if cancel.is_cancelled() {
        let _ = fs::remove_file(&dest);
        return Err(download_cancelled());
    }
    Ok((dest, written, artwork))
}

fn is_allowed_download_artwork(
    raw_url: &str,
    allowed_domains: &[String],
    allow_localhost: bool,
) -> bool {
    let Ok(url) = reqwest::Url::parse(raw_url) else {
        return false;
    };
    let loopback_http = allow_localhost
        && url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || loopback_http)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.query_pairs().any(|(key, _)| {
            !matches!(
                key.as_ref(),
                "w" | "h"
                    | "width"
                    | "height"
                    | "size"
                    | "quality"
                    | "fit"
                    | "format"
                    | "crop"
                    | "v"
            )
        })
    {
        return false;
    }
    is_url_allowed(raw_url, allowed_domains, allow_localhost)
}

fn normalize_artwork_image(bytes: Vec<u8>, mime: &str) -> Option<DownloadedArtwork> {
    let base = mime.split(';').next()?.trim().to_ascii_lowercase();
    match base.as_str() {
        "image/jpeg" | "image/jpg" => Some(DownloadedArtwork {
            bytes,
            mime: "image/jpeg".into(),
        }),
        "image/png" => Some(DownloadedArtwork {
            bytes,
            mime: "image/png".into(),
        }),
        _ if base.starts_with("image/") => {
            let image = image::load_from_memory(&bytes).ok()?;
            let mut encoded = std::io::Cursor::new(Vec::new());
            image
                .write_to(&mut encoded, image::ImageFormat::Jpeg)
                .ok()?;
            Some(DownloadedArtwork {
                bytes: encoded.into_inner(),
                mime: "image/jpeg".into(),
            })
        }
        _ => None,
    }
}

async fn fetch_plugin_artwork(
    client: &reqwest::Client,
    internet: &InternetLease,
    url: &str,
    allowed_domains: &[String],
    allow_localhost: bool,
    cancel: DownloadCancel<'_>,
) -> Option<DownloadedArtwork> {
    if cancel.is_cancelled() || !is_allowed_download_artwork(url, allowed_domains, allow_localhost)
    {
        return None;
    }
    let request = async {
        let response = client
            .get(url)
            .header(
                reqwest::header::ACCEPT,
                "image/jpeg,image/png;q=0.95,image/webp;q=0.8,image/*;q=0.5",
            )
            .send()
            .await
            .ok()?;
        if !response.status().is_success()
            || response
                .content_length()
                .is_some_and(|len| len as usize > MAX_ARTWORK_BYTES)
        {
            return None;
        }
        let mime = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())?
            .to_ascii_lowercase();
        if !mime.starts_with("image/") {
            return None;
        }
        let mut bytes = Vec::new();
        let mut response = response;
        while let Some(chunk) = response.chunk().await.ok()? {
            if bytes.len().saturating_add(chunk.len()) > MAX_ARTWORK_BYTES {
                return None;
            }
            bytes.extend_from_slice(&chunk);
        }
        if bytes.is_empty() {
            return None;
        }
        Some((bytes, mime))
    };
    let joined = tokio::select! {
        biased;
        _ = cancel.wait() => None,
        result = tokio::time::timeout(ARTWORK_FETCH_TIMEOUT, internet.run(request)) => Some(result),
    };
    let (bytes, mime) = joined?.ok()?.ok()??;
    if cancel.is_cancelled() {
        return None;
    }
    normalize_artwork_image(bytes, &mime)
}

async fn send_download_request(
    client: &reqwest::Client,
    current: &mut reqwest::Url,
    origin: &reqwest::Url,
    headers: &HeaderMap,
    range: Option<(u64, u64)>,
    allow_localhost: bool,
    cancel: DownloadCancel<'_>,
) -> CoreResult<reqwest::Response> {
    send_download_request_with_timeout(
        client,
        current,
        origin,
        headers,
        range,
        allow_localhost,
        cancel,
        HEADER_READ_TIMEOUT,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn send_download_request_with_timeout(
    client: &reqwest::Client,
    current: &mut reqwest::Url,
    origin: &reqwest::Url,
    headers: &HeaderMap,
    range: Option<(u64, u64)>,
    allow_localhost: bool,
    cancel: DownloadCancel<'_>,
    header_timeout: Duration,
) -> CoreResult<reqwest::Response> {
    for hop in 0..=MAX_REDIRECTS {
        if cancel.is_cancelled() {
            return Err(download_cancelled());
        }
        let mut req = client.get(current.clone());
        if same_origin(current, origin) {
            req = req.headers(headers.clone());
        }
        if let Some((start, end)) = range {
            req = req.header(RANGE, format!("bytes={start}-{end}"));
        }
        let candidate = tokio::select! {
            biased;
            _ = cancel.wait() => return Err(download_cancelled()),
            result = tokio::time::timeout(header_timeout, req.send()) => match result {
                Ok(Ok(response)) => response,
                Ok(Err(err)) => {
                    return Err(CoreError::Internal(format!("Download request failed: {err}")));
                }
                Err(_) => {
                    return Err(CoreError::Internal(
                        "Timed out waiting for download response headers".into(),
                    ));
                }
            },
        };
        if !candidate.status().is_redirection() {
            return Ok(candidate);
        }
        if cancel.is_cancelled() {
            return Err(download_cancelled());
        }
        let location = candidate
            .headers()
            .get(LOCATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| {
                CoreError::Internal("Download redirect without a Location header".into())
            })?;
        let next = current.join(location).map_err(|err| {
            CoreError::Internal(format!("Invalid download redirect target: {err}"))
        })?;
        validate_redirect_target(current, &next, allow_localhost)?;
        if hop == MAX_REDIRECTS {
            return Err(CoreError::Internal("Too many download redirects".into()));
        }
        *current = next;
    }
    Err(CoreError::Internal("Download redirect loop".into()))
}

fn validate_redirect_target(
    current: &reqwest::Url,
    next: &reqwest::Url,
    allow_localhost: bool,
) -> CoreResult<()> {
    if !is_safe_stream_url(next.as_str(), allow_localhost) {
        return Err(CoreError::InvalidArgument(
            "Download redirect target is not allowed".into(),
        ));
    }
    if current.scheme().eq_ignore_ascii_case("https") && next.scheme().eq_ignore_ascii_case("http")
    {
        return Err(CoreError::InvalidArgument(
            "Download redirect cannot downgrade HTTPS to HTTP".into(),
        ));
    }
    Ok(())
}

fn same_origin(a: &reqwest::Url, b: &reqwest::Url) -> bool {
    a.scheme().eq_ignore_ascii_case(b.scheme())
        && a.host_str().map(str::to_ascii_lowercase) == b.host_str().map(str::to_ascii_lowercase)
        && a.port_or_known_default() == b.port_or_known_default()
}

fn parse_content_range(raw: &str) -> Option<(u64, u64, Option<u64>)> {
    let (span, total) = raw.trim().strip_prefix("bytes ")?.split_once('/')?;
    let (start, end) = span.split_once('-')?;
    let start: u64 = start.trim().parse().ok()?;
    let end: u64 = end.trim().parse().ok()?;
    if end < start {
        return None;
    }
    let total = match total.trim() {
        "*" => None,
        value => Some(value.parse().ok()?),
    };
    Some((start, end, total))
}

#[allow(clippy::too_many_arguments)]
async fn write_download(
    client: &reqwest::Client,
    mut current: reqwest::Url,
    origin: reqwest::Url,
    headers: &HeaderMap,
    allow_localhost: bool,
    first_resp: reqwest::Response,
    total_len: Option<u64>,
    expected_total: Option<u64>,
    part: &Path,
    cancel: DownloadCancel<'_>,
    tx: &mpsc::Sender<StreamEvent>,
) -> CoreResult<u64> {
    let mut file = File::create(part)?;
    let mut written: u64 = 0;
    write_response_body(
        first_resp,
        &mut file,
        &mut written,
        total_len,
        expected_total,
        cancel,
        tx,
    )
    .await?;

    if let Some(total) = expected_total {
        while written < total {
            if cancel.is_cancelled() {
                return Err(download_cancelled());
            }
            let start = written;
            let end = start.saturating_add(RANGE_CHUNK_BYTES - 1).min(total - 1);
            let resp = send_download_request(
                client,
                &mut current,
                &origin,
                headers,
                Some((start, end)),
                allow_localhost,
                cancel,
            )
            .await?;
            if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
                return Err(CoreError::Internal(format!(
                    "Download range request returned HTTP {}",
                    resp.status().as_u16()
                )));
            }
            let (range_start, _range_end, range_total) = resp
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_range)
                .ok_or_else(|| {
                    CoreError::Internal("Download returned an invalid Content-Range header".into())
                })?;
            if range_start != start || range_total != Some(total) {
                return Err(CoreError::Internal(
                    "Download Content-Range did not match the requested chunk".into(),
                ));
            }
            write_response_body(
                resp,
                &mut file,
                &mut written,
                Some(total),
                Some(total),
                cancel,
                tx,
            )
            .await?;
        }
        if written != total {
            return Err(CoreError::Internal(
                "Download size did not match Content-Range total".into(),
            ));
        }
    }
    file.flush()?;
    Ok(written)
}

#[allow(clippy::too_many_arguments)]
async fn write_response_body(
    mut resp: reqwest::Response,
    file: &mut File,
    written: &mut u64,
    total_hint: Option<u64>,
    hard_limit: Option<u64>,
    cancel: DownloadCancel<'_>,
    tx: &mpsc::Sender<StreamEvent>,
) -> CoreResult<()> {
    loop {
        if cancel.is_cancelled() {
            return Err(download_cancelled());
        }
        let next = tokio::select! {
            biased;
            _ = cancel.wait() => return Err(download_cancelled()),
            result = tokio::time::timeout(CHUNK_READ_TIMEOUT, resp.chunk()) => match result {
                Ok(Ok(chunk)) => chunk,
                Ok(Err(err)) => {
                    return Err(CoreError::Internal(format!(
                        "Download stream read error: {err}"
                    )));
                }
                Err(_) => {
                    return Err(CoreError::Internal(
                        "Timed out reading download stream".into(),
                    ));
                }
            },
        };
        let Some(chunk) = next else {
            break;
        };
        if cancel.is_cancelled() {
            return Err(download_cancelled());
        }
        file.write_all(&chunk)?;
        *written = written.saturating_add(chunk.len() as u64);
        if *written > MAX_DOWNLOAD_BYTES {
            return Err(CoreError::InvalidArgument(
                "Download exceeds the 2 GiB limit".into(),
            ));
        }
        if hard_limit.is_some_and(|limit| *written > limit) {
            return Err(CoreError::Internal(
                "Download response exceeded its declared length".into(),
            ));
        }
        if let Some(total) = total_hint.filter(|&t| t > 0) {
            let pct = (*written as f32 / total as f32).clamp(0.0, 0.99);
            let _ = tx.send(StreamEvent::Progress(pct));
        }
    }
    Ok(())
}

fn write_basic_tags(path: &Path, track: &PluginTrack, artwork: Option<&DownloadedArtwork>) -> bool {
    let tagged_res = Probe::open(path).and_then(|probe| probe.read());
    let mut tagged = match tagged_res {
        Ok(file) => file,
        Err(err) => {
            log::debug!(
                "[Plugins] Tagging '{}' unsupported ({err}); using metadata sidecar",
                path.display()
            );
            return false;
        }
    };
    let primary_type = tagged.primary_tag_type();
    if tagged.primary_tag_mut().is_none() {
        tagged.insert_tag(Tag::new(primary_type));
    }
    if let Some(tag) = tagged.primary_tag_mut() {
        if !track.title.trim().is_empty() {
            tag.set_title(track.title.trim().to_string());
        }
        if !track.artists.is_empty() {
            tag.set_artist(track.artists.join("; "));
        }
        if !track.album.trim().is_empty() {
            tag.set_album(track.album.trim().to_string());
        }
        if let Some(artwork) =
            artwork.filter(|art| !art.bytes.is_empty() && art.bytes.len() <= MAX_ARTWORK_BYTES)
        {
            tag.remove_picture_type(PictureType::CoverFront);
            tag.push_picture(Picture::new_unchecked(
                PictureType::CoverFront,
                Some(MimeType::from_str(&artwork.mime)),
                None,
                artwork.bytes.clone(),
            ));
        }
    }
    if let Err(err) = tagged.save_to_path(path, WriteOptions::default()) {
        log::debug!(
            "[Plugins] Could not save tags to '{}' ({err}); using metadata sidecar",
            path.display()
        );
        return false;
    }
    true
}

fn write_metadata_sidecar(path: &Path, track: &PluginTrack) {
    let sidecar = crate::db::indexer::AudioMetadataSidecar {
        title: track.title.trim().to_string(),
        artists: track
            .artists
            .iter()
            .map(|artist| artist.trim().to_string())
            .filter(|artist| !artist.is_empty())
            .collect(),
        album: track.album.trim().to_string(),
        duration_ms: track.duration_ms,
    };
    let Ok(bytes) = serde_json::to_vec(&sidecar) else {
        return;
    };
    let target = crate::db::indexer::metadata_sidecar_path(path);
    if let Err(err) = fs::write(&target, bytes) {
        log::warn!(
            "[Plugins] Could not write metadata sidecar '{}': {err}",
            target.display()
        );
    }
}

fn write_folder_cover(audio_path: &Path, artwork: &DownloadedArtwork) {
    let Some(dir) = audio_path.parent() else {
        return;
    };
    let extension = if artwork.mime.eq_ignore_ascii_case("image/png") {
        "png"
    } else {
        "jpg"
    };
    let target = dir.join(format!("cover.{extension}"));
    if !target.exists() {
        if let Err(err) = fs::write(&target, &artwork.bytes) {
            log::warn!(
                "[Plugins] Could not write folder cover '{}': {err}",
                target.display()
            );
        }
    }
}

fn sanitize_segment(raw: &str) -> String {
    let mut clean: String = raw
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    while clean.ends_with('.') || clean.ends_with(' ') {
        clean.pop();
    }
    let clean = clean.trim();
    if clean.is_empty() || clean == "." || clean == ".." {
        "track".to_string()
    } else {
        clean.chars().take(100).collect()
    }
}

fn reserve_dest_path(dir: &Path, stem: &str, ext: &str) -> CoreResult<(PathBuf, DestReservation)> {
    let reserved = RESERVED_DESTINATIONS.get_or_init(|| Mutex::new(HashSet::new()));
    let mut active = reserved.lock().unwrap_or_else(|p| p.into_inner());
    let mut n = 1usize;
    loop {
        let name = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({n}).{ext}")
        };
        let candidate = dir.join(name);
        if !active.contains(&candidate) && !candidate.exists() && active.insert(candidate.clone()) {
            return Ok((candidate.clone(), DestReservation { path: candidate }));
        }
        n += 1;
        if n > 100_000 {
            return Err(CoreError::Internal(
                "No se pudo reservar un archivo de descarga".into(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    #[test]
    fn parse_content_range_parses_bounded_and_open_totals() {
        assert_eq!(
            parse_content_range("bytes 0-9/100"),
            Some((0, 9, Some(100)))
        );
        assert_eq!(parse_content_range("bytes 5-9/*"), Some((5, 9, None)));
        assert_eq!(parse_content_range("bytes 9-5/100"), None);
        assert_eq!(parse_content_range("items 0-9/100"), None);
    }

    #[test]
    fn untaggable_container_writes_metadata_sidecar_and_folder_cover() {
        let dir = std::env::temp_dir().join(format!(
            "ciacco-download-sidecar-{}-{}",
            std::process::id(),
            PART_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("Tema de prueba.webm");
        fs::write(&audio, b"container-bytes").unwrap();
        let track = PluginTrack {
            remote_id: "remote-1".into(),
            title: "Tema de prueba".into(),
            artists: vec!["Artista".into()],
            album: "Álbum".into(),
            duration_ms: 123_000,
            ..Default::default()
        };
        let artwork = DownloadedArtwork {
            bytes: vec![1, 2, 3, 4],
            mime: "image/png".into(),
        };

        assert!(!write_basic_tags(&audio, &track, Some(&artwork)));
        write_folder_cover(&audio, &artwork);
        write_metadata_sidecar(&audio, &track);

        assert_eq!(fs::read(dir.join("cover.png")).unwrap(), artwork.bytes);
        let raw = fs::read(crate::db::indexer::metadata_sidecar_path(&audio)).unwrap();
        let sidecar: crate::db::indexer::AudioMetadataSidecar =
            serde_json::from_slice(&raw).unwrap();
        assert_eq!(sidecar.title, "Tema de prueba");
        assert_eq!(sidecar.artists, vec!["Artista".to_string()]);
        assert_eq!(sidecar.album, "Álbum");
        assert_eq!(sidecar.duration_ms, 123_000);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn artwork_urls_require_allowed_origin_and_safe_parameters() {
        let allowed = vec!["cdn.example.com".to_string()];
        assert!(is_allowed_download_artwork(
            "https://cdn.example.com/cover.webp?w=512&h=512",
            &allowed,
            false
        ));
        assert!(is_allowed_download_artwork(
            "https://cdn.example.com/cover.jpg",
            &allowed,
            false
        ));
        for rejected in [
            "http://cdn.example.com/cover.jpg",
            "https://evil.example.com/cover.jpg",
            "https://cdn.example.com/cover.jpg?token=secret",
            "https://user:fixture-pass@cdn.example.com/cover.jpg",
            "https://cdn.example.com/cover.jpg#fragment",
            "https://cdn.example.com/cover.jpg?w=512&redirect=https://evil.example",
            "file:///tmp/cover.jpg",
        ] {
            assert!(
                !is_allowed_download_artwork(rejected, &allowed, false),
                "{rejected}"
            );
        }
        assert!(is_allowed_download_artwork(
            "http://127.0.0.1:47910/v1/artwork/a0123456789abcdef",
            &[],
            true
        ));
        assert!(is_allowed_download_artwork(
            "http://127.0.0.1:47910/v1/artwork/a0123456789abcdef?v=2",
            &[],
            true
        ));
        assert!(!is_allowed_download_artwork(
            "http://127.0.0.1:47910/v1/artwork/a0123456789abcdef",
            &[],
            false
        ));
    }

    #[test]
    fn stream_to_disk_downloads_in_bounded_range_chunks() {
        let data: Arc<Vec<u8>> = Arc::new(
            (0..(2 * RANGE_CHUNK_BYTES as usize + 1234))
                .map(|i| (i.wrapping_mul(31) & 0xff) as u8)
                .collect(),
        );
        let expected_requests = 3usize;
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind range server");
        listener
            .set_nonblocking(true)
            .expect("nonblocking listener");
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let ranges = Arc::new(Mutex::new(Vec::<(u64, u64)>::new()));
        let ranges_srv = Arc::clone(&ranges);
        let data_srv = Arc::clone(&data);
        let server = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            let mut served = 0usize;
            while served < expected_requests && std::time::Instant::now() < deadline {
                let mut stream = match listener.accept() {
                    Ok((stream, _)) => stream,
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    Err(_) => break,
                };
                stream.set_nonblocking(false).expect("blocking stream");
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .expect("read timeout");
                let mut head = Vec::new();
                let mut buf = [0u8; 1024];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    let read = stream.read(&mut buf).expect("read request");
                    if read == 0 {
                        break;
                    }
                    head.extend_from_slice(&buf[..read]);
                }
                let head = String::from_utf8_lossy(&head);
                let range = head.lines().find_map(|line| {
                    let (k, v) = line.split_once(':')?;
                    k.eq_ignore_ascii_case("range")
                        .then(|| v.trim().to_string())
                });
                let Some((start, end)) = range
                    .as_deref()
                    .and_then(|r| r.strip_prefix("bytes="))
                    .and_then(|r| r.split_once('-'))
                    .and_then(|(s, e)| Some((s.parse::<u64>().ok()?, e.parse::<u64>().ok()?)))
                else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    break;
                };
                let end = end.min(data_srv.len() as u64 - 1);
                ranges_srv.lock().unwrap().push((start, end));
                let slice = &data_srv[start as usize..=end as usize];
                let response_head = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/mpeg\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    data_srv.len(),
                    slice.len()
                );
                stream.write_all(response_head.as_bytes()).unwrap();
                stream.write_all(slice).unwrap();
                served += 1;
            }
        });

        let dir = std::env::temp_dir().join(format!(
            "ciacco-dl-range-{}-{}",
            std::process::id(),
            PART_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let jobs = crate::jobs::JobManager::new();
        let (_job_id, cancel) = jobs.create("test", None, None);
        let (tx, _rx) = mpsc::channel::<StreamEvent>();
        let rt = crate::plugins::plugin_runtime().expect("plugin runtime");
        let result = rt.block_on(stream_to_disk(
            &format!("{base_url}/track.mp3"),
            HeaderMap::new(),
            Some("audio/mpeg".to_string()),
            &dir,
            "Chunked",
            true,
            None,
            Vec::new(),
            crate::network::InternetAccess::new(true).lease().unwrap(),
            DownloadCancel::new(&cancel),
            &tx,
        ));
        server.join().expect("range server finished");
        let (path, written, artwork) = result.expect("chunked download");
        assert_eq!(written, data.len() as u64);
        assert_eq!(fs::read(&path).expect("read downloaded file"), *data);
        assert!(artwork.is_none());
        let chunk = RANGE_CHUNK_BYTES;
        assert_eq!(
            *ranges.lock().unwrap(),
            vec![
                (0, chunk - 1),
                (chunk, 2 * chunk - 1),
                (2 * chunk, data.len() as u64 - 1),
            ]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn redirect_validation_rejects_downgrade_and_compares_origin() {
        let https = reqwest::Url::parse("https://cdn.example.com/a").unwrap();
        let same = reqwest::Url::parse("https://cdn.example.com:443/b").unwrap();
        let other_port = reqwest::Url::parse("https://cdn.example.com:444/b").unwrap();
        let http = reqwest::Url::parse("http://cdn.example.com/a").unwrap();
        assert!(same_origin(&https, &same));
        assert!(!same_origin(&https, &other_port));
        assert!(!same_origin(&https, &http));
        assert!(validate_redirect_target(&https, &http, false).is_err());
        assert!(validate_redirect_target(&https, &same, false).is_ok());

        let https_local = reqwest::Url::parse("https://127.0.0.1:9/a").unwrap();
        let http_local = reqwest::Url::parse("http://127.0.0.1:9/a").unwrap();
        assert!(validate_redirect_target(&https_local, &http_local, true).is_err());
        assert!(validate_redirect_target(&http, &http_local, false).is_err());
        assert!(validate_redirect_target(&http, &http_local, true).is_ok());
    }

    #[test]
    fn header_wait_enforces_timeout_and_cancel_before_headers() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind header server");
        listener
            .set_nonblocking(true)
            .expect("nonblocking listener");
        let base = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_srv = Arc::clone(&stop);
        let server = std::thread::spawn(move || {
            let mut streams = Vec::new();
            while !stop_srv.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => streams.push(stream),
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
            drop(streams);
        });

        let rt = plugin_runtime().expect("plugin runtime");
        let client = download_http_client().expect("download client");
        let jobs = Arc::new(crate::jobs::JobManager::new());
        let (job_id, token) = jobs.create("test", None, None);
        let cancel = DownloadCancel::new(&token);
        let (timed_out, cancel_err) = rt.block_on(async {
            let headers = HeaderMap::new();
            let mut current = reqwest::Url::parse(&format!("{base}/hang.wav")).unwrap();
            let origin = current.clone();
            let started = Instant::now();
            let timeout_err = send_download_request_with_timeout(
                client,
                &mut current,
                &origin,
                &headers,
                None,
                true,
                cancel,
                Duration::from_millis(120),
            )
            .await
            .expect_err("headers must time out")
            .to_string();
            assert!(started.elapsed() < Duration::from_secs(2));

            let mut current = reqwest::Url::parse(&format!("{base}/hang.wav")).unwrap();
            let origin = current.clone();
            let jobs_cancel = Arc::clone(&jobs);
            let cancel_id = job_id.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(60)).await;
                jobs_cancel.cancel(&cancel_id);
            });
            let started = Instant::now();
            let cancel_err = send_download_request_with_timeout(
                client,
                &mut current,
                &origin,
                &headers,
                None,
                true,
                cancel,
                Duration::from_secs(5),
            )
            .await
            .expect_err("cancel must interrupt header wait")
            .to_string();
            assert!(started.elapsed() < Duration::from_secs(2));
            (timeout_err, cancel_err)
        });
        stop.store(true, Ordering::SeqCst);
        server.join().expect("header server thread");
        assert!(timed_out.contains("Timed out"), "{timed_out}");
        assert!(cancel_err.contains("cancelled"), "{cancel_err}");
    }
}
