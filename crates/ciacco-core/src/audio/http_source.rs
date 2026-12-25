//! HTTP/HTTPS `MediaSource` for streaming audio through `SymphoniaDecoder`
//! without altering the downstream DSP/playback pipeline.

use std::future::Future;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use reqwest::StatusCode;
use symphonia::core::io::MediaSource;

use super::{AudioError, AudioResult};
use crate::network::InternetLease;

const DEFAULT_CHUNK_SIZE: usize = 256 * 1024;
// Decode the first packet without waiting for a steady-state read-ahead block.
const INITIAL_CHUNK_SIZE: usize = 64 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_secs(15);
const SEQ_QUEUE_DEPTH: usize = 4;

static MEDIA_RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();
static HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

/// Options for opening an HTTP/HTTPS audio stream.
#[derive(Debug, Clone)]
pub struct HttpStreamOptions {
    /// Custom HTTP request headers (e.g. `Authorization`, `Cookie`, API keys).
    pub headers: Vec<(String, String)>,
    /// Optional MIME type hint from the plugin/provider (e.g. `"audio/flac"`).
    pub mime_hint: Option<String>,
    /// Optional file extension hint (e.g. `"mp3"`, `"flac"`, `"m4a"`).
    pub extension_hint: Option<String>,
    /// Permission for the lifetime of a provider stream, not just its first request.
    pub internet: Option<InternetLease>,
    /// Linear playback gain applied by the decoder for provider loudness
    /// normalization. Downloads ignore this value and keep original bytes.
    pub normalization_gain: f32,
}

impl Default for HttpStreamOptions {
    fn default() -> Self {
        Self {
            headers: Vec::new(),
            mime_hint: None,
            extension_hint: None,
            internet: None,
            normalization_gain: 1.0,
        }
    }
}

/// Seekable (HTTP 206 Range) or sequential (HTTP 200) media source for `symphonia`.
pub struct HttpRangeSource {
    url: String,
    sanitized_url: String,
    headers: Arc<HeaderMap>,
    content_type: Option<String>,
    internet: Option<InternetLease>,
    mode: SourceMode,
    complete: Arc<AtomicBool>,
}

enum SourceMode {
    Range(RangeReader),
    Sequential(SequentialReader),
}

struct RangeReader {
    total_len: u64,
    chunk_size: usize,
    pos: u64,
    chunk_start: u64,
    chunk: Vec<u8>,
    chunk_verified: bool,
    verified_prefix: u64,
    prefetch: Option<PrefetchChunk>,
}

// Parsed Content-Range remains evidence only; playback keeps its existing
// fallback for servers with non-standard headers.
type RangeChunkResult = AudioResult<(u64, Vec<u8>, Option<(u64, u64, u64)>)>;

/// Next Range chunk fetched on the shared media runtime while the current one is
/// being consumed, so the audio worker rarely waits on the network mid-playback.
struct PrefetchChunk {
    start: u64,
    rx: Mutex<mpsc::Receiver<RangeChunkResult>>,
    task: tokio::task::JoinHandle<()>,
}

impl PrefetchChunk {
    fn wait(self) -> RangeChunkResult {
        let rx = self.rx.lock().map_err(|_| {
            AudioError::Message("HTTP Range prefetch receiver poisoned unexpectedly".into())
        })?;
        rx.recv().unwrap_or_else(|_| {
            Err(AudioError::Message(
                "HTTP Range prefetch worker cancelled unexpectedly".into(),
            ))
        })
    }
}

impl Drop for PrefetchChunk {
    fn drop(&mut self) {
        // Seeking or abandoning the stream cancels in-flight prefetch work.
        self.task.abort();
    }
}

impl RangeReader {
    fn next_chunk_span(&self) -> Option<(u64, u64)> {
        if self.chunk.is_empty() {
            return None;
        }
        let start = self.chunk_start.saturating_add(self.chunk.len() as u64);
        if start >= self.total_len {
            return None;
        }
        let end = start
            .saturating_add(self.chunk_size as u64)
            .saturating_sub(1)
            .min(self.total_len.saturating_sub(1));
        Some((start, end))
    }

    fn arm_prefetch(
        &mut self,
        url: &str,
        headers: &Arc<HeaderMap>,
        sanitized_url: &str,
        internet: Option<InternetLease>,
    ) {
        if self.prefetch.is_some() {
            return;
        }
        let Some((start, end)) = self.next_chunk_span() else {
            return;
        };
        let Ok(rt) = media_runtime() else {
            return;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let task_url = url.to_string();
        let task_headers = Arc::clone(headers);
        let task_sanitized = sanitized_url.to_string();
        let task = rt.handle().spawn(async move {
            let result = permitted(
                internet,
                fetch_range_chunk(task_url, task_headers, start, end, task_sanitized),
            )
            .await;
            let _ = tx.send(result);
        });
        self.prefetch = Some(PrefetchChunk {
            start,
            rx: Mutex::new(rx),
            task,
        });
    }
}

struct SequentialReader {
    byte_len: Option<u64>,
    body_finished: Arc<AtomicBool>,
    pos: u64,
    rx: Mutex<mpsc::Receiver<Result<Vec<u8>, String>>>,
    buf: Vec<u8>,
    buf_offset: usize,
    eof: bool,
}

impl HttpRangeSource {
    /// Opens an HTTP/HTTPS audio stream using `Range: bytes=...` probing.
    ///
    /// Falls back automatically to sequential streaming when the origin ignores
    /// `Range` requests and replies with `200 OK`.
    pub fn open(url: &str, options: &HttpStreamOptions) -> AudioResult<Self> {
        validate_http_url(url)?;
        let sanitized_url = sanitize_url_for_error(url);
        let headers = Arc::new(build_header_map(&options.headers)?);
        let chunk_size = DEFAULT_CHUNK_SIZE;

        let internet = options.internet.clone();
        let initial = run_blocking_async(permitted(
            internet.clone(),
            fetch_initial(
                url.to_string(),
                Arc::clone(&headers),
                INITIAL_CHUNK_SIZE,
                sanitized_url.clone(),
                internet.clone(),
            ),
        ))?;

        let (content_type, mode) = match initial {
            InitialFetch::Range {
                content_type,
                total_len,
                chunk_start,
                chunk,
            } => (
                content_type,
                SourceMode::Range({
                    let mut reader = RangeReader {
                        total_len,
                        chunk_size,
                        pos: 0,
                        chunk_start,
                        chunk,
                        chunk_verified: true,
                        verified_prefix: 0,
                        prefetch: None,
                    };
                    reader.arm_prefetch(url, &headers, &sanitized_url, internet.clone());
                    reader
                }),
            ),
            InitialFetch::Sequential {
                content_type,
                byte_len,
                body_finished,
                rx,
            } => (
                content_type,
                SourceMode::Sequential(SequentialReader {
                    byte_len,
                    body_finished,
                    pos: 0,
                    rx: Mutex::new(rx),
                    buf: Vec::new(),
                    buf_offset: 0,
                    eof: false,
                }),
            ),
        };

        Ok(Self {
            url: url.to_string(),
            sanitized_url,
            headers,
            content_type,
            internet,
            mode,
            complete: Arc::new(AtomicBool::new(false)),
        })
    }

    pub(super) fn completion_probe(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.complete)
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn sanitized_url(&self) -> &str {
        &self.sanitized_url
    }

    pub fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }

    /// True when the initial Range chunk contains an MP4 `moov` atom before the
    /// first media payload, so probing can treat the source as unseekable and
    /// return as soon as the first fragment starts.
    pub(crate) fn mp4_moov_precedes_media(&self) -> bool {
        match &self.mode {
            SourceMode::Range(range) if range.chunk_start == 0 => {
                top_level_moov_precedes_media(&range.chunk)
            }
            _ => false,
        }
    }
}

fn top_level_moov_precedes_media(chunk: &[u8]) -> bool {
    let mut pos = 0usize;
    while pos + 8 <= chunk.len() {
        let size32 =
            u32::from_be_bytes([chunk[pos], chunk[pos + 1], chunk[pos + 2], chunk[pos + 3]]) as u64;
        let atom_type = &chunk[pos + 4..pos + 8];
        let (header_len, atom_len) = if size32 == 1 {
            if pos + 16 > chunk.len() {
                return false;
            }
            let mut raw = [0u8; 8];
            raw.copy_from_slice(&chunk[pos + 8..pos + 16]);
            (16u64, u64::from_be_bytes(raw))
        } else {
            (8u64, size32)
        };
        if atom_len != 0 && atom_len < header_len {
            return false;
        }
        if atom_type == b"moov" {
            return true;
        }
        if atom_type == b"mdat" || atom_type == b"moof" || atom_len == 0 {
            return false;
        }
        let Some(next) = (pos as u64)
            .checked_add(atom_len)
            .and_then(|value| usize::try_from(value).ok())
        else {
            return false;
        };
        if next <= pos || next + 8 > chunk.len() {
            return false;
        }
        pos = next;
    }
    false
}

/// Warms the provider and its local cache with the same initial 64 KiB range
/// requested by `HttpRangeSource::open`, without retaining a decoder or URL.
pub fn warm_first_chunk(url: &str, options: &HttpStreamOptions) -> AudioResult<()> {
    validate_http_url(url)?;
    let url = url.to_string();
    let headers = Arc::new(build_header_map(&options.headers)?);
    let internet = options.internet.clone();
    run_blocking_async(permitted(internet, async move {
        let client = http_client()?;
        let range = format!("bytes=0-{}", INITIAL_CHUNK_SIZE.saturating_sub(1));
        let mut resp = tokio::time::timeout(
            IO_TIMEOUT,
            client
                .get(&url)
                .headers((*headers).clone())
                .header(RANGE, range)
                .send(),
        )
        .await
        .map_err(|_| AudioError::Message("HTTP prefetch request timed out".into()))?
        .map_err(|_| AudioError::Message("HTTP prefetch request failed".into()))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(AudioError::Message(format!(
                "HTTP {} while prefetching stream",
                status.as_u16()
            )));
        }
        if status == StatusCode::PARTIAL_CONTENT {
            let _ = tokio::time::timeout(
                IO_TIMEOUT,
                crate::http_util::body_limited(resp, INITIAL_CHUNK_SIZE),
            )
            .await
            .map_err(|_| AudioError::Message("HTTP prefetch timed out".into()))?;
        } else {
            let _ = tokio::time::timeout(IO_TIMEOUT, resp.chunk())
                .await
                .map_err(|_| AudioError::Message("HTTP prefetch timed out".into()))?;
        }
        Ok(())
    }))
}

impl Read for HttpRangeSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if let Some(internet) = &self.internet {
            internet
                .check()
                .map_err(|err| io::Error::new(io::ErrorKind::PermissionDenied, err))?;
        }
        match &mut self.mode {
            SourceMode::Range(range) => {
                if range.pos >= range.total_len {
                    return Ok(0);
                }

                let cached_end = range.chunk_start.saturating_add(range.chunk.len() as u64);
                if range.pos < range.chunk_start || range.pos >= cached_end {
                    let prefetched = range
                        .prefetch
                        .as_ref()
                        .is_some_and(|prefetch| prefetch.start == range.pos);
                    let fetched = if prefetched {
                        range.prefetch.take().expect("checked above").wait()
                    } else {
                        range.prefetch = None;
                        let fetch_end = range
                            .pos
                            .saturating_add(range.chunk_size as u64)
                            .saturating_sub(1)
                            .min(range.total_len.saturating_sub(1));
                        run_blocking_async(permitted(
                            self.internet.clone(),
                            fetch_range_chunk(
                                self.url.clone(),
                                Arc::clone(&self.headers),
                                range.pos,
                                fetch_end,
                                self.sanitized_url.clone(),
                            ),
                        ))
                    };
                    let (start, bytes, declared) =
                        fetched.map_err(|err| io::Error::other(err.to_string()))?;

                    if bytes.is_empty() {
                        return Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            format!(
                                "Empty HTTP Range chunk at offset {} for '{}'",
                                range.pos, self.sanitized_url
                            ),
                        ));
                    }
                    let new_end = start.saturating_add(bytes.len() as u64);
                    if range.pos < start || range.pos >= new_end {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!(
                                "HTTP Range response ({start}..{new_end}) did not cover requested offset {}",
                                range.pos
                            ),
                        ));
                    }
                    range.chunk_verified = declared.is_some_and(|(begin, end, total)| {
                        begin == start
                            && end.checked_add(1) == Some(new_end)
                            && total == range.total_len
                            && new_end <= total
                    });
                    range.chunk_start = start;
                    range.chunk = bytes;
                    range.arm_prefetch(
                        &self.url,
                        &self.headers,
                        &self.sanitized_url,
                        self.internet.clone(),
                    );
                }

                let offset = (range.pos - range.chunk_start) as usize;
                let available = &range.chunk[offset..];
                let to_copy = available.len().min(buf.len());
                buf[..to_copy].copy_from_slice(&available[..to_copy]);
                let start = range.pos;
                range.pos = range.pos.saturating_add(to_copy as u64);
                if range.chunk_verified && start <= range.verified_prefix {
                    range.verified_prefix = range.verified_prefix.max(range.pos);
                    if range.verified_prefix == range.total_len {
                        self.complete.store(true, Ordering::Release);
                    }
                }
                Ok(to_copy)
            }
            SourceMode::Sequential(seq) => {
                while seq.buf_offset >= seq.buf.len() {
                    if seq.eof {
                        return Ok(0);
                    }
                    let next = seq
                        .rx
                        .get_mut()
                        .map_err(|_| io::Error::other("HTTP stream receiver poisoned"))?
                        .recv();
                    match next {
                        Ok(Ok(chunk)) => {
                            if chunk.is_empty() {
                                continue;
                            }
                            seq.buf = chunk;
                            seq.buf_offset = 0;
                        }
                        Ok(Err(err)) => {
                            return Err(io::Error::other(err));
                        }
                        Err(_) => {
                            seq.eof = true;
                            if seq.byte_len == Some(seq.pos)
                                && seq.body_finished.load(Ordering::Acquire)
                            {
                                self.complete.store(true, Ordering::Release);
                            }
                            return Ok(0);
                        }
                    }
                }

                let available = &seq.buf[seq.buf_offset..];
                let to_copy = available.len().min(buf.len());
                buf[..to_copy].copy_from_slice(&available[..to_copy]);
                seq.buf_offset += to_copy;
                seq.pos = seq.pos.saturating_add(to_copy as u64);
                if seq.byte_len == Some(seq.pos) && seq.body_finished.load(Ordering::Acquire) {
                    self.complete.store(true, Ordering::Release);
                }
                Ok(to_copy)
            }
        }
    }
}

impl Seek for HttpRangeSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match &mut self.mode {
            SourceMode::Range(range) => {
                let target: i128 = match pos {
                    SeekFrom::Start(offset) => offset as i128,
                    SeekFrom::Current(delta) => range.pos as i128 + delta as i128,
                    SeekFrom::End(delta) => range.total_len as i128 + delta as i128,
                };
                if target < 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "Cannot seek before start of HTTP stream",
                    ));
                }
                let next_pos = (target as u64).min(range.total_len);
                let cached_end = range.chunk_start.saturating_add(range.chunk.len() as u64);
                if next_pos < range.chunk_start || next_pos >= cached_end {
                    // Drops (and aborts) any prefetch for the old read position.
                    range.prefetch = None;
                }
                range.pos = next_pos;
                Ok(next_pos)
            }
            SourceMode::Sequential(seq) => match pos {
                SeekFrom::Current(0) => Ok(seq.pos),
                _ => Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "HTTP stream is not seekable",
                )),
            },
        }
    }
}

impl MediaSource for HttpRangeSource {
    fn is_seekable(&self) -> bool {
        matches!(self.mode, SourceMode::Range(_))
    }

    fn byte_len(&self) -> Option<u64> {
        match &self.mode {
            SourceMode::Range(range) => Some(range.total_len),
            SourceMode::Sequential(seq) => seq.byte_len,
        }
    }
}

/// Infers a file extension hint for `symphonia`'s container probe.
///
/// Priority: explicit `extension_hint` -> `mime_hint` -> HTTP `Content-Type` -> URL path suffix.
pub fn infer_extension_hint(
    url: &str,
    options: &HttpStreamOptions,
    content_type: Option<&str>,
) -> Option<String> {
    if let Some(ext) = options
        .extension_hint
        .as_deref()
        .and_then(normalize_extension)
    {
        return Some(ext);
    }
    if let Some(ext) = options.mime_hint.as_deref().and_then(mime_to_extension) {
        return Some(ext.to_string());
    }
    if let Some(ext) = content_type.and_then(mime_to_extension) {
        return Some(ext.to_string());
    }
    url_path_extension(url)
}

enum InitialFetch {
    Range {
        content_type: Option<String>,
        total_len: u64,
        chunk_start: u64,
        chunk: Vec<u8>,
    },
    Sequential {
        content_type: Option<String>,
        byte_len: Option<u64>,
        body_finished: Arc<AtomicBool>,
        rx: mpsc::Receiver<Result<Vec<u8>, String>>,
    },
}

fn validate_http_url(url: &str) -> AudioResult<()> {
    let trimmed = url.trim();
    if trimmed != url || url.is_empty() {
        return Err(AudioError::Message("Invalid HTTP stream URL".into()));
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err(AudioError::Message(format!(
            "Unsupported stream URL without scheme: '{}'",
            sanitize_url_for_error(url)
        )));
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(AudioError::Message(format!(
            "Unsupported stream URL scheme '{scheme}'"
        )));
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return Err(AudioError::Message("HTTP stream URL has no host".into()));
    }
    Ok(())
}

/// Uses only the origin in diagnostics. CDN signatures and track identifiers
/// can be present in either the path or the query string.
pub(crate) fn sanitize_url_for_error(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return "HTTP media".into();
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    format!("{scheme}://{host}")
}

fn build_header_map(headers: &[(String, String)]) -> AudioResult<HeaderMap> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        let header_name = HeaderName::from_bytes(name.trim().as_bytes())
            .map_err(|_| AudioError::Message(format!("Invalid HTTP header name '{name}'")))?;
        let header_value = HeaderValue::from_str(value).map_err(|_| {
            AudioError::Message(format!("Invalid value for HTTP header '{header_name}'"))
        })?;
        map.insert(header_name, header_value);
    }
    Ok(map)
}

pub(super) fn media_runtime() -> AudioResult<&'static tokio::runtime::Runtime> {
    let res = MEDIA_RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("ciacco-http-media")
            .enable_all()
            .build()
            .map_err(|err| format!("Failed starting HTTP media runtime: {err}"))
    });
    res.as_ref().map_err(|msg| AudioError::Message(msg.clone()))
}

fn http_client() -> AudioResult<&'static reqwest::Client> {
    let res = HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|err| format!("Failed creating HTTP media client: {err}"))
    });
    res.as_ref().map_err(|msg| AudioError::Message(msg.clone()))
}

/// Runs an async future on our dedicated runtime so callers already inside a Tokio
/// runtime never panic with "Cannot start a runtime from within a runtime".
fn run_blocking_async<F, T>(fut: F) -> AudioResult<T>
where
    F: Future<Output = AudioResult<T>> + Send + 'static,
    T: Send + 'static,
{
    let rt = media_runtime()?;
    let (tx, rx) = mpsc::sync_channel(1);
    rt.handle().spawn(async move {
        let _ = tx.send(fut.await);
    });
    rx.recv()
        .map_err(|_| AudioError::Message("HTTP media worker cancelled unexpectedly".into()))?
}

async fn fetch_initial(
    url: String,
    headers: Arc<HeaderMap>,
    chunk_size: usize,
    sanitized_url: String,
    internet: Option<InternetLease>,
) -> AudioResult<InitialFetch> {
    let timing = crate::playback_timing::start();
    crate::playback_timing::mark(timing, "http_media_begin");
    let client = http_client()?;
    let range_header = format!("bytes=0-{}", chunk_size.saturating_sub(1));
    let mut resp = tokio::time::timeout(
        IO_TIMEOUT,
        client
            .get(&url)
            .headers((*headers).clone())
            .header(RANGE, &range_header)
            .send(),
    )
    .await
    .map_err(|_| AudioError::Message(format!("HTTP request timed out for '{sanitized_url}'")))?
    .map_err(|_| AudioError::Message(format!("HTTP request failed for '{sanitized_url}'")))?;

    crate::playback_timing::mark(timing, "http_media_headers");
    let status = resp.status();
    let content_type = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    if status == StatusCode::PARTIAL_CONTENT {
        let range_val = resp
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                AudioError::Message(format!(
                    "Missing Content-Range header on 206 response for '{sanitized_url}'"
                ))
            })?;
        let (start, end, total_len) = parse_content_range(range_val).ok_or_else(|| {
            AudioError::Message(format!("Invalid Content-Range for '{sanitized_url}'"))
        })?;
        if start != 0 || total_len == 0 || end >= total_len || end >= chunk_size as u64 {
            return Err(AudioError::Message(format!(
                "Unexpected initial Content-Range for '{sanitized_url}'"
            )));
        }
        let bytes = tokio::time::timeout(
            IO_TIMEOUT,
            crate::http_util::body_limited_observed(resp, end as usize + 1, || {
                crate::playback_timing::mark(timing, "http_media_first_chunk");
            }),
        )
        .await
        .map_err(|_| AudioError::Message(format!("Timed out reading body for '{sanitized_url}'")))?
        .filter(|bytes| bytes.len() == end as usize + 1)
        .ok_or_else(|| AudioError::Message(format!("Invalid Range body for '{sanitized_url}'")))?;
        crate::playback_timing::mark(timing, "http_media_range_buffered");
        return Ok(InitialFetch::Range {
            content_type,
            total_len,
            chunk_start: start,
            chunk: bytes.to_vec(),
        });
    }

    if status == StatusCode::OK {
        let byte_len = resp.content_length();
        let (tx, rx) = mpsc::sync_channel::<Result<Vec<u8>, String>>(SEQ_QUEUE_DEPTH);
        let rt = media_runtime()?;
        let body_finished = Arc::new(AtomicBool::new(false));
        let finished = Arc::clone(&body_finished);
        rt.handle().spawn(async move {
            let stream = async move {
                let mut first = true;
                loop {
                    match tokio::time::timeout(IO_TIMEOUT, resp.chunk()).await {
                        Ok(Ok(Some(chunk))) => {
                            if chunk.is_empty() {
                                continue;
                            }
                            if std::mem::take(&mut first) {
                                crate::playback_timing::mark(timing, "http_media_first_chunk");
                            }
                            if !send_with_backpressure(&tx, Ok(chunk.to_vec())).await {
                                break;
                            }
                        }
                        Ok(Ok(None)) => {
                            finished.store(true, Ordering::Release);
                            break;
                        }
                        Ok(Err(_)) => {
                            let _ = send_with_backpressure(
                                &tx,
                                Err(format!("HTTP stream read error for '{sanitized_url}'")),
                            )
                            .await;
                            break;
                        }
                        Err(_) => {
                            let _ = send_with_backpressure(
                                &tx,
                                Err(format!(
                                    "HTTP stream timed out while reading '{sanitized_url}'"
                                )),
                            )
                            .await;
                            break;
                        }
                    }
                }
            };
            match internet {
                Some(lease) => {
                    let _ = lease.run(stream).await;
                }
                None => stream.await,
            }
        });
        return Ok(InitialFetch::Sequential {
            content_type,
            byte_len,
            body_finished,
            rx,
        });
    }

    Err(AudioError::Message(format!(
        "HTTP {} while opening '{sanitized_url}'",
        status.as_u16()
    )))
}

async fn permitted<T>(
    internet: Option<InternetLease>,
    future: impl Future<Output = AudioResult<T>>,
) -> AudioResult<T> {
    match internet {
        Some(lease) => lease
            .run(future)
            .await
            .map_err(|err| AudioError::Message(err.to_string()))?,
        None => future.await,
    }
}

/// Backpressure without blocking the single-worker media runtime: a full queue
/// is retried asynchronously instead of parking the worker thread in `send`.
async fn send_with_backpressure(
    tx: &mpsc::SyncSender<Result<Vec<u8>, String>>,
    mut item: Result<Vec<u8>, String>,
) -> bool {
    loop {
        match tx.try_send(item) {
            Ok(()) => return true,
            Err(mpsc::TrySendError::Full(returned)) => {
                item = returned;
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            Err(mpsc::TrySendError::Disconnected(_)) => return false,
        }
    }
}

async fn fetch_range_chunk(
    url: String,
    headers: Arc<HeaderMap>,
    start: u64,
    end: u64,
    sanitized_url: String,
) -> RangeChunkResult {
    let client = http_client()?;
    let range_header = format!("bytes={start}-{end}");
    let resp = tokio::time::timeout(
        IO_TIMEOUT,
        client
            .get(&url)
            .headers((*headers).clone())
            .header(RANGE, &range_header)
            .send(),
    )
    .await
    .map_err(|_| {
        AudioError::Message(format!(
            "HTTP Range request timed out for '{sanitized_url}'"
        ))
    })?
    .map_err(|_| AudioError::Message(format!("HTTP Range request failed for '{sanitized_url}'")))?;

    let status = resp.status();
    if status == StatusCode::PARTIAL_CONTENT {
        let declared = resp
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_range);
        let bytes = tokio::time::timeout(IO_TIMEOUT, resp.bytes())
            .await
            .map_err(|_| {
                AudioError::Message(format!("HTTP Range body timed out for '{sanitized_url}'"))
            })?
            .map_err(|_| {
                AudioError::Message(format!(
                    "Failed reading HTTP Range body for '{sanitized_url}'"
                ))
            })?;
        return Ok((
            declared.map_or(start, |(s, _, _)| s),
            bytes.to_vec(),
            declared,
        ));
    }

    if status == StatusCode::OK && start == 0 {
        let bytes = tokio::time::timeout(IO_TIMEOUT, resp.bytes())
            .await
            .map_err(|_| AudioError::Message(format!("HTTP body timed out for '{sanitized_url}'")))?
            .map_err(|_| {
                AudioError::Message(format!("Failed reading HTTP body for '{sanitized_url}'"))
            })?;
        return Ok((0, bytes.to_vec(), None));
    }

    Err(AudioError::Message(format!(
        "HTTP {} while fetching Range {range_header} for '{sanitized_url}'",
        status.as_u16()
    )))
}

fn parse_content_range(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    let (unit, spec) = trimmed.split_once(' ')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (span, total_str) = spec.trim().split_once('/')?;
    let total = total_str.trim().parse::<u64>().ok()?;
    let (start_str, end_str) = span.trim().split_once('-')?;
    let start = start_str.trim().parse::<u64>().ok()?;
    let end = end_str.trim().parse::<u64>().ok()?;
    if end < start || total <= end {
        return None;
    }
    Some((start, end, total))
}

fn normalize_extension(ext: &str) -> Option<String> {
    let cleaned = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    if cleaned.is_empty() || !cleaned.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(cleaned)
}

fn mime_to_extension(mime: &str) -> Option<&'static str> {
    let base = mime
        .split(';')
        .next()
        .unwrap_or(mime)
        .trim()
        .to_ascii_lowercase();
    match base.as_str() {
        "audio/mpeg" | "audio/mp3" => Some("mp3"),
        "audio/flac" | "audio/x-flac" => Some("flac"),
        "audio/ogg" | "application/ogg" | "audio/opus" => Some("ogg"),
        "audio/mp4" | "audio/m4a" | "audio/x-m4a" | "audio/aac" | "audio/aacp" => Some("m4a"),
        "audio/wav" | "audio/x-wav" | "audio/wave" => Some("wav"),
        "audio/webm" => Some("webm"),
        _ => None,
    }
}

fn url_path_extension(url: &str) -> Option<String> {
    let without_frag = url.split('#').next().unwrap_or(url);
    let without_query = without_frag.split('?').next().unwrap_or(without_frag);
    let after_scheme = without_query
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(without_query);
    let path = after_scheme.split_once('/').map(|(_, p)| p)?;
    let file_name = path.rsplit('/').next().unwrap_or(path);
    let ext = file_name.rsplit_once('.').map(|(_, ext)| ext)?;
    normalize_extension(ext)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;
    use crate::audio::decoder::SymphoniaDecoder;

    fn build_pcm_wav(sample_rate: u32, channels: u16, duration_secs: f32, freq: f32) -> Vec<u8> {
        let num_frames = (sample_rate as f32 * duration_secs) as u32;
        let bits_per_sample: u16 = 16;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        let block_align = channels * (bits_per_sample / 8);
        let data_size = num_frames * block_align as u32;
        let riff_size = 36 + data_size;

        let mut out = Vec::with_capacity((44 + data_size) as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&riff_size.to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&byte_rate.to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&bits_per_sample.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_size.to_le_bytes());

        for i in 0..num_frames {
            let s = (2.0 * PI * freq * i as f32 / sample_rate as f32).sin();
            let sample_i16 = (s * 24_000.0) as i16;
            for _ in 0..channels {
                out.extend_from_slice(&sample_i16.to_le_bytes());
            }
        }
        out
    }

    struct MockServer {
        addr: String,
        range_requests: Arc<AtomicUsize>,
        max_range_end: Arc<AtomicUsize>,
        handle: tokio::task::JoinHandle<()>,
    }

    impl Drop for MockServer {
        fn drop(&mut self) {
            self.handle.abort();
        }
    }

    #[derive(Clone, Copy)]
    enum MockBehavior {
        RangeWithAuth,
        /// Same Range handling without auth, with an artificial per-request delay.
        RangeWithDelay,
        /// Range handling for an MP4 container.
        RangeMp4,
        FullBodyNoRange,
        Always404,
    }

    fn spawn_mock_http_server(payload: Vec<u8>, behavior: MockBehavior) -> MockServer {
        let payload = Arc::new(payload);
        let range_requests = Arc::new(AtomicUsize::new(0));
        let range_requests_srv = Arc::clone(&range_requests);
        let max_range_end = Arc::new(AtomicUsize::new(0));
        let max_range_end_srv = Arc::clone(&max_range_end);

        let rt = media_runtime().expect("test runtime");
        let (addr_tx, addr_rx) = mpsc::sync_channel(1);
        let handle = rt.handle().spawn(async move {
            let listener = TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind mock http");
            let addr = format!("http://{}", listener.local_addr().unwrap());
            let _ = addr_tx.send(addr);

            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let data = Arc::clone(&payload);
                let counter = Arc::clone(&range_requests_srv);
                let max_end = Arc::clone(&max_range_end_srv);
                tokio::spawn(async move {
                    let (read_half, mut write_half) = stream.into_split();
                    let mut reader = BufReader::new(read_half);

                    let mut request_line = String::new();
                    if reader.read_line(&mut request_line).await.unwrap_or(0) == 0 {
                        return;
                    }

                    let mut headers = std::collections::HashMap::new();
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                            break;
                        }
                        let trimmed = line.trim_end_matches(['\r', '\n']);
                        if trimmed.is_empty() {
                            break;
                        }
                        if let Some((k, v)) = trimmed.split_once(':') {
                            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                        }
                    }

                    match behavior {
                        MockBehavior::Always404 => {
                            let _ = write_half
                                .write_all(
                                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found",
                                )
                                .await;
                        }
                        MockBehavior::FullBodyNoRange => {
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                data.len()
                            );
                            let _ = write_half.write_all(head.as_bytes()).await;
                            // Stream in 16 KiB slices so chunked channel delivery is exercised.
                            for chunk in data.chunks(16 * 1024) {
                                if write_half.write_all(chunk).await.is_err() {
                                    break;
                                }
                            }
                        }
                        MockBehavior::RangeWithAuth
                        | MockBehavior::RangeWithDelay
                        | MockBehavior::RangeMp4 => {
                            if matches!(behavior, MockBehavior::RangeWithAuth)
                                && headers.get("x-plugin-auth").map(String::as_str)
                                    != Some("test-secret")
                            {
                                let _ = write_half
                                    .write_all(
                                        b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 12\r\nConnection: close\r\n\r\nunauthorized",
                                    )
                                    .await;
                                return;
                            }
                            if matches!(behavior, MockBehavior::RangeWithDelay) {
                                tokio::time::sleep(Duration::from_millis(120)).await;
                            }
                            let content_type = if matches!(behavior, MockBehavior::RangeMp4) {
                                "audio/mp4"
                            } else {
                                "audio/wav"
                            };

                            if let Some(range_val) = headers.get("range") {
                                counter.fetch_add(1, Ordering::Relaxed);
                                if let Some((s, e)) = parse_request_range(range_val, data.len()) {
                                    max_end.fetch_max(e, Ordering::Relaxed);
                                    let slice = &data[s..=e];
                                    let head = format!(
                                        "HTTP/1.1 206 Partial Content\r\nContent-Type: {content_type}\r\nContent-Range: bytes {s}-{e}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                        data.len(),
                                        slice.len()
                                    );
                                    let _ = write_half.write_all(head.as_bytes()).await;
                                    let _ = write_half.write_all(slice).await;
                                    return;
                                }
                                let _ = write_half
                                    .write_all(
                                        b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                    )
                                    .await;
                                return;
                            }

                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                data.len()
                            );
                            let _ = write_half.write_all(head.as_bytes()).await;
                            let _ = write_half.write_all(&data).await;
                        }
                    }
                });
            }
        });

        let addr = addr_rx.recv().expect("mock server addr");
        MockServer {
            addr,
            range_requests,
            max_range_end,
            handle,
        }
    }

    fn parse_request_range(raw: &str, total: usize) -> Option<(usize, usize)> {
        let spec = raw.strip_prefix("bytes=")?;
        let (s, e) = spec.split_once('-')?;
        let start = s.parse::<usize>().ok()?;
        if start >= total {
            return None;
        }
        let end = if e.is_empty() {
            total - 1
        } else {
            e.parse::<usize>().ok()?.min(total - 1)
        };
        if end < start {
            return None;
        }
        Some((start, end))
    }

    #[tokio::test]
    async fn playback_normalization_gain_scales_decoded_stream_samples() {
        let wav = build_pcm_wav(44_100, 2, 0.25, 440.0);
        let server = spawn_mock_http_server(wav, MockBehavior::RangeWithAuth);
        let url = format!("{}/audio/normalized.wav", server.addr);
        let options = |gain| HttpStreamOptions {
            headers: vec![("X-Plugin-Auth".into(), "test-secret".into())],
            normalization_gain: gain,
            ..Default::default()
        };
        let mut original = SymphoniaDecoder::open_url(&url, options(1.0)).unwrap();
        let mut attenuated = SymphoniaDecoder::open_url(&url, options(0.5)).unwrap();
        let mut original_pcm = Vec::new();
        let mut attenuated_pcm = Vec::new();
        assert!(original.decode_next(&mut original_pcm).unwrap());
        assert!(attenuated.decode_next(&mut attenuated_pcm).unwrap());
        assert_eq!(original_pcm.len(), attenuated_pcm.len());
        let peak = |samples: &[f32]| {
            samples
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
        };
        let full_peak = peak(&original_pcm);
        let scaled_peak = peak(&attenuated_pcm);
        assert!(full_peak > 0.25, "fixture should have audible amplitude");
        assert!(
            (scaled_peak - full_peak * 0.5).abs() < 1e-4,
            "expected half amplitude, got {scaled_peak} from {full_peak}"
        );
    }

    #[test]
    fn http_range_play_seek_eof_and_custom_headers() {
        // 2.0s 44.1kHz stereo 16-bit PCM = 352,844 bytes (> 256 KiB default chunk size,
        // forcing at least 2 Range fetches during sequential playback).
        let wav = build_pcm_wav(44_100, 2, 2.0, 440.0);
        let server = spawn_mock_http_server(wav, MockBehavior::RangeWithAuth);
        let url = format!("{}/audio/track.bin?token=super-secret-query", server.addr);

        let missing_auth = SymphoniaDecoder::open_url(&url, HttpStreamOptions::default());
        assert!(
            missing_auth.is_err(),
            "expected 401 without custom auth header"
        );

        let opts = HttpStreamOptions {
            headers: vec![("X-Plugin-Auth".into(), "test-secret".into())],
            ..Default::default()
        };
        let mut dec = SymphoniaDecoder::open_url(&url, opts).expect("open_url with custom header");
        assert_eq!(dec.sample_rate(), 44_100);
        assert_eq!(dec.channels(), 2);
        assert!(
            (1950..=2050).contains(&dec.duration_ms()),
            "unexpected duration_ms={}",
            dec.duration_ms()
        );

        let mut pcm = Vec::new();
        let mut total_samples = 0usize;
        while dec.decode_next(&mut pcm).expect("decode packet") {
            total_samples += pcm.len();
            pcm.clear();
        }
        assert!(dec.is_eof());
        assert!(
            total_samples > 170_000,
            "decoded only {total_samples} samples"
        );
        assert!(
            server.range_requests.load(Ordering::Relaxed) >= 2,
            "expected multi-chunk HTTP Range requests"
        );

        let seeked_ms = dec.seek(1000).expect("seek to 1000ms over HTTP Range");
        assert!(
            (900..=1100).contains(&seeked_ms),
            "unexpected seeked_ms={seeked_ms}"
        );
        assert!(!dec.is_eof());

        let mut post_seek = Vec::new();
        assert!(dec
            .decode_next(&mut post_seek)
            .expect("decode packet after seek"));
        assert!(!post_seek.is_empty());
    }

    #[test]
    fn http_non_range_200_stream_plays_to_eof() {
        let wav = build_pcm_wav(44_100, 2, 0.5, 330.0);
        let server = spawn_mock_http_server(wav, MockBehavior::FullBodyNoRange);
        let url = format!("{}/live/stream.wav", server.addr);

        let mut dec = SymphoniaDecoder::open(&url).expect("open 200 OK via open()");
        assert_eq!(dec.sample_rate(), 44_100);
        assert_eq!(dec.channels(), 2);

        let mut pcm = Vec::new();
        let mut packets = 0usize;
        while dec.decode_next(&mut pcm).expect("decode 200 OK") {
            packets += 1;
            pcm.clear();
        }
        assert!(packets > 0);
        assert!(dec.is_eof());
        assert!(
            dec.seek(250).is_err(),
            "non-range 200 OK stream should reject seek cleanly"
        );
    }

    #[test]
    fn http_range_prefetches_the_next_chunk_before_the_boundary() {
        // 2.0s 44.1kHz stereo 16-bit PCM = 352,844 bytes, so the body spans two Range chunks.
        let wav = build_pcm_wav(44_100, 2, 2.0, 440.0);
        let server = spawn_mock_http_server(wav.clone(), MockBehavior::RangeWithDelay);
        let url = format!("{}/audio/track.wav", server.addr);
        let mut source =
            HttpRangeSource::open(&url, &HttpStreamOptions::default()).expect("open range source");

        // The second Range request must reach the origin while the consumer has not
        // read a single byte yet; waiting for the reader to reach the boundary would
        // expose the audio worker to the full request latency.
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while server.range_requests.load(Ordering::Relaxed) < 2 {
            assert!(
                std::time::Instant::now() < deadline,
                "prefetch request was never issued"
            );
            std::thread::sleep(Duration::from_millis(5));
        }

        // Seeking away cancels the in-flight prefetch and refetches on demand.
        assert_eq!(
            source.seek(SeekFrom::Start(300_000)).expect("seek"),
            300_000
        );
        let mut tail = Vec::new();
        source.read_to_end(&mut tail).expect("read after seek");
        assert_eq!(tail, &wav[300_000..]);

        // Going back re-arms the prefetch and replays the whole body intact.
        assert_eq!(source.seek(SeekFrom::Start(0)).expect("seek back"), 0);
        let mut read_back = vec![0u8; wav.len()];
        source
            .read_exact(&mut read_back)
            .expect("read body across prefetched chunk boundary");
        assert_eq!(read_back, wav);
    }

    #[test]
    fn http_rejects_invalid_scheme_and_404() {
        let ftp =
            SymphoniaDecoder::open_url("ftp://example.com/track.mp3", HttpStreamOptions::default());
        assert!(ftp.is_err());

        let file_scheme =
            SymphoniaDecoder::open_url("file:///tmp/track.mp3", HttpStreamOptions::default());
        assert!(file_scheme.is_err());

        let server = spawn_mock_http_server(Vec::new(), MockBehavior::Always404);
        let url = format!(
            "{}/fixture-private/media.mp3?secret_token=dontleakme",
            server.addr
        );
        let opts = HttpStreamOptions {
            headers: vec![("Authorization".into(), "Bearer super-secret-header".into())],
            ..Default::default()
        };
        let err = match SymphoniaDecoder::open_url(&url, opts) {
            Ok(_) => panic!("expected 404 error"),
            Err(err) => err.to_string(),
        };
        assert!(err.contains("404"), "unexpected 404 error message: {err}");
        assert!(!err.contains("fixture-private"));
        assert!(
            !err.contains("dontleakme"),
            "query string secret leaked into error: {err}"
        );
        assert!(
            !err.contains("super-secret-header"),
            "header secret leaked into error: {err}"
        );
    }

    #[test]
    fn fragmented_mp4_probe_stays_in_the_initial_region_and_remains_seekable() {
        let mut payload = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/tone-fragmented.m4a"
        ))
        .expect("read fragmented MP4 fixture");
        let free_len = 2 * 1024 * 1024usize;
        payload.extend_from_slice(&((free_len + 8) as u32).to_be_bytes());
        payload.extend_from_slice(b"free");
        payload.resize(payload.len() + free_len, 0);

        let server = spawn_mock_http_server(payload, MockBehavior::RangeMp4);
        let url = format!("{}/audio/track.m4a", server.addr);
        let mut decoder = SymphoniaDecoder::open_url(&url, HttpStreamOptions::default())
            .expect("open fragmented MP4 over HTTP Range");

        let mut pcm = Vec::new();
        assert!(decoder
            .decode_next(&mut pcm)
            .expect("decode first packet from fragmented MP4"));
        assert!(!pcm.is_empty());
        assert!(
            server.max_range_end.load(Ordering::Relaxed) < INITIAL_CHUNK_SIZE + DEFAULT_CHUNK_SIZE,
            "the container probe scanned into the trailing atom: max_range_end={}",
            server.max_range_end.load(Ordering::Relaxed)
        );

        let seeked = decoder.seek(10_000).expect("seek near end after probe");
        assert!((9_500..=10_500).contains(&seeked), "seeked to {seeked}ms");
        pcm.clear();
        assert!(decoder.decode_next(&mut pcm).expect("decode near end"));
        assert!(!pcm.is_empty());

        // Jumping backward beyond Symphonia's 32 KiB seekback cache requires
        // the source to become seekable once the probe gate is released.
        let seeked = decoder.seek(1_000).expect("backward seek after probe");
        assert!((800..=1_200).contains(&seeked), "seeked back to {seeked}ms");
        pcm.clear();
        assert!(decoder
            .decode_next(&mut pcm)
            .expect("decode after seek back"));
        assert!(!pcm.is_empty());
    }

    #[test]
    fn mp4_probe_gate_requires_moov_before_media() {
        fn atom(atom_type: &[u8; 4], len: u32) -> Vec<u8> {
            let mut out = len.to_be_bytes().to_vec();
            out.extend_from_slice(atom_type);
            out.resize(len as usize, 0);
            out
        }

        let ftyp = atom(b"ftyp", 16);
        let moov = atom(b"moov", 16);
        let mdat = atom(b"mdat", 16);

        let mut faststart = ftyp.clone();
        faststart.extend_from_slice(&moov);
        assert!(top_level_moov_precedes_media(&faststart));

        let mut tail_moov = ftyp;
        tail_moov.extend_from_slice(&mdat);
        tail_moov.extend_from_slice(&moov);
        assert!(!top_level_moov_precedes_media(&tail_moov));
    }
}
