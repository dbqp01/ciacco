//! Offline track downloader for plugin streams (`JobManager` + `lofty` + `Indexer`).

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, OnceLock};
use std::time::Duration;

use lofty::config::WriteOptions;
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::Tag;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE, LOCATION};
use serde::{Deserialize, Serialize};

use crate::audio::http_source::{infer_extension_hint, HttpStreamOptions};
use crate::contracts::{CoreError, CoreResult};
use crate::db::schema::canonicalize_clean;
use crate::db::{Database, Indexer, PluginTrackMapRow};
use crate::jobs::{CancelToken, JobManager};

use super::manifest::{is_safe_stream_url, validate_plugin_id};
use super::{format_plugin_uri, plugin_runtime, PluginManager, PluginTrack};

const CHUNK_READ_TIMEOUT: Duration = Duration::from_secs(30);
/// A single track download is capped so a hostile or broken host cannot fill
/// the disk.
const MAX_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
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

enum StreamEvent {
    Progress(f32),
    Done(CoreResult<(PathBuf, u64)>),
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
    validate_plugin_id(plugin_id)?;
    let remote_id = track.remote_id.trim();
    if remote_id.is_empty() {
        return Err(CoreError::InvalidArgument(
            "remoteId cannot be empty".into(),
        ));
    }

    let plugin_uri = format_plugin_uri(plugin_id, remote_id);
    if let Ok(Some(mapped)) = db.get_plugin_track_map(&plugin_uri) {
        if let Some(track_id) = mapped.local_track_id {
            if let Ok(Some(local)) = db.get_track_by_id(track_id) {
                if Path::new(&local.path).is_file() {
                    let bytes_written = fs::metadata(&local.path).map(|m| m.len()).unwrap_or(0);
                    return Ok(DownloadResult {
                        plugin_uri,
                        local_path: local.path,
                        local_track_id: Some(local.id),
                        bytes_written,
                        reused_existing: true,
                        job_id: None,
                    });
                }
            }
        }
    }

    let resolved = plugins.resolve_stream(plugin_id, remote_id, quality)?;
    let mut header_map = HeaderMap::new();
    for (k, v) in &resolved.headers {
        let name = HeaderName::from_bytes(k.trim().as_bytes())
            .map_err(|_| CoreError::InvalidArgument(format!("Invalid stream header '{k}'")))?;
        let val = HeaderValue::from_str(v)
            .map_err(|_| CoreError::InvalidArgument(format!("Invalid value for '{name}'")))?;
        header_map.insert(name, val);
    }

    let (job_id, cancel) = jobs.create("plugin_download", None, None);
    jobs.start(&job_id);
    let label = if track.title.trim().is_empty() {
        remote_id
    } else {
        track.title.trim()
    };
    jobs.progress(&job_id, 0.0, &format!("Downloading {label}"));

    let artist_dir = sanitize_segment(
        track
            .artists
            .first()
            .map(String::as_str)
            .unwrap_or("Unknown Artist"),
    );
    let album_dir = sanitize_segment(if track.album.trim().is_empty() {
        "Singles"
    } else {
        track.album.trim()
    });
    let file_stem = sanitize_segment(label);
    let target_dir = downloads_dir
        .join(plugin_id)
        .join(artist_dir)
        .join(album_dir);

    // Redirect hops are validated against the same local/private-host policy
    // that `resolve_stream` applied to the initial URL.
    let allow_localhost = super::load_manifest(&plugins.plugins_dir().join(plugin_id))
        .map(|manifest| manifest.allow_localhost)
        .unwrap_or(false);

    let download_outcome = run_stream_download(
        resolved.url,
        header_map,
        resolved.mime,
        target_dir,
        file_stem,
        allow_localhost,
        cancel,
        jobs,
        &job_id,
        label,
    );

    let (dest_path, bytes_written) = match download_outcome {
        Ok(res) => res,
        Err(err) => {
            if err.to_string().contains("cancelled") {
                jobs.cancel(&job_id);
            } else {
                jobs.fail(&job_id, &err.to_string());
            }
            return Err(err);
        }
    };

    // Every error past this point must end the job: a Running job is never
    // evicted and keeps the UI stuck on a download that already failed.
    let finalized = (|| -> CoreResult<(String, Option<i64>)> {
        write_basic_tags(&dest_path, track);

        fs::create_dir_all(downloads_dir)?;
        db.add_folder(&downloads_dir.to_string_lossy())
            .map_err(CoreError::from)?;
        indexer.index_all_sync(db).map_err(CoreError::from)?;

        let dest_str = dest_path.to_string_lossy().into_owned();
        let indexed = db
            .get_track_by_path(&dest_str)
            .map_err(CoreError::from)?
            .or_else(|| {
                canonicalize_clean(&dest_path).ok().and_then(|canon| {
                    db.get_track_by_path(&canon.to_string_lossy())
                        .ok()
                        .flatten()
                })
            });

        let local_track_id = indexed.as_ref().map(|t| t.id);
        let final_path = indexed.map(|t| t.path).unwrap_or(dest_str);

        db.upsert_plugin_track_map(&PluginTrackMapRow {
            plugin_uri: plugin_uri.clone(),
            local_track_id,
            title: track.title.clone(),
            artist: track.artists.join(", "),
            album: track.album.clone(),
            duration_ms: track.duration_ms,
            artwork_url: track.artwork_url.clone(),
            updated_at: 0,
        })
        .map_err(CoreError::from)?;
        Ok((final_path, local_track_id))
    })();
    let (final_path, local_track_id) = match finalized {
        Ok(result) => result,
        Err(err) => {
            jobs.fail(&job_id, &err.to_string());
            return Err(err);
        }
    };

    jobs.progress(&job_id, 1.0, &format!("Downloaded {label}"));
    jobs.complete(&job_id);

    Ok(DownloadResult {
        plugin_uri,
        local_path: final_path,
        local_track_id,
        bytes_written,
        reused_existing: false,
        job_id: Some(job_id),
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
    cancel: CancelToken,
    jobs: &JobManager,
    job_id: &str,
    label: &str,
) -> CoreResult<(PathBuf, u64)> {
    let rt = plugin_runtime()?;
    let (tx, rx) = mpsc::channel::<StreamEvent>();
    rt.handle().spawn(async move {
        let result = stream_to_disk(
            &url,
            headers,
            mime_hint,
            &target_dir,
            &file_stem,
            allow_localhost,
            &cancel,
            &tx,
        )
        .await;
        let _ = tx.send(StreamEvent::Done(result));
    });

    for event in rx {
        match event {
            StreamEvent::Progress(pct) => {
                jobs.progress(job_id, pct, &format!("Downloading {label}"));
            }
            StreamEvent::Done(result) => return result,
        }
    }

    Err(CoreError::Internal(
        "Download task exited unexpectedly".into(),
    ))
}

#[allow(clippy::too_many_arguments)]
async fn stream_to_disk(
    url: &str,
    headers: HeaderMap,
    mime_hint: Option<String>,
    target_dir: &Path,
    file_stem: &str,
    allow_localhost: bool,
    cancel: &CancelToken,
    tx: &mpsc::Sender<StreamEvent>,
) -> CoreResult<(PathBuf, u64)> {
    let client = download_http_client()?;
    let mut current = reqwest::Url::parse(url)
        .map_err(|err| CoreError::InvalidArgument(format!("Invalid stream URL: {err}")))?;
    let mut resp = None;
    for hop in 0..=MAX_REDIRECTS {
        let candidate = client
            .get(current.clone())
            .headers(headers.clone())
            .send()
            .await
            .map_err(|err| CoreError::Internal(format!("Download request failed: {err}")))?;
        if !candidate.status().is_redirection() {
            resp = Some(candidate);
            break;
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
        if !is_safe_stream_url(next.as_str(), allow_localhost) {
            return Err(CoreError::InvalidArgument(
                "Download redirect target is not allowed".into(),
            ));
        }
        if hop == MAX_REDIRECTS {
            return Err(CoreError::Internal("Too many download redirects".into()));
        }
        current = next;
    }
    let mut resp = resp.ok_or_else(|| CoreError::Internal("Download redirect loop".into()))?;
    if !resp.status().is_success() {
        return Err(CoreError::Internal(format!(
            "Download returned HTTP {}",
            resp.status().as_u16()
        )));
    }

    let content_type = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned);
    let total_len = resp.content_length();
    if total_len.is_some_and(|len| len > MAX_DOWNLOAD_BYTES) {
        return Err(CoreError::InvalidArgument(
            "Download exceeds the 2 GiB limit".into(),
        ));
    }
    let ext = infer_extension_hint(
        current.as_str(),
        &HttpStreamOptions {
            headers: Vec::new(),
            mime_hint,
            extension_hint: None,
        },
        content_type.as_deref(),
    )
    .unwrap_or_else(|| "audio".to_string());

    fs::create_dir_all(target_dir)?;
    let dest = unique_dest_path(target_dir, file_stem, &ext);
    // Unique per attempt: two concurrent downloads of the same track must not
    // interleave writes into one `.part` file.
    let part = dest.with_extension(format!(
        "{ext}.{}.{}.part",
        std::process::id(),
        PART_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let mut file = File::create(&part)?;
    let mut written: u64 = 0;

    loop {
        if cancel.is_cancelled() {
            drop(file);
            let _ = fs::remove_file(&part);
            return Err(CoreError::Internal("Download cancelled".into()));
        }
        let next = tokio::time::timeout(CHUNK_READ_TIMEOUT, resp.chunk())
            .await
            .map_err(|_| {
                let _ = fs::remove_file(&part);
                CoreError::Internal("Timed out reading download stream".into())
            })?
            .map_err(|err| {
                let _ = fs::remove_file(&part);
                CoreError::Internal(format!("Download stream read error: {err}"))
            })?;

        let Some(chunk) = next else {
            break;
        };
        if let Err(err) = file.write_all(&chunk) {
            drop(file);
            let _ = fs::remove_file(&part);
            return Err(err.into());
        }
        written = written.saturating_add(chunk.len() as u64);
        if written > MAX_DOWNLOAD_BYTES {
            drop(file);
            let _ = fs::remove_file(&part);
            return Err(CoreError::InvalidArgument(
                "Download exceeds the 2 GiB limit".into(),
            ));
        }
        if let Some(total) = total_len.filter(|&t| t > 0) {
            let pct = (written as f32 / total as f32).clamp(0.0, 0.99);
            let _ = tx.send(StreamEvent::Progress(pct));
        }
    }

    file.flush()?;
    drop(file);
    fs::rename(&part, &dest)?;
    Ok((dest, written))
}

fn write_basic_tags(path: &Path, track: &PluginTrack) {
    let tagged_res = Probe::open(path).and_then(|probe| probe.read());
    let mut tagged = match tagged_res {
        Ok(file) => file,
        Err(err) => {
            log::warn!(
                "[Plugins] Could not open '{}' for tagging: {err}",
                path.display()
            );
            return;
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
    }
    if let Err(err) = tagged.save_to_path(path, WriteOptions::default()) {
        log::warn!(
            "[Plugins] Could not save tags to '{}': {err}",
            path.display()
        );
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

fn unique_dest_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{stem}.{ext}"));
    let mut n = 2usize;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    candidate
}
