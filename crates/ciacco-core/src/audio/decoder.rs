//! Audio decoder built on Symphonia (FLAC, MP3, Vorbis, WAV, AAC, ALAC) plus bundled Opus.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use symphonia::core::audio::{Channels, SampleBuffer};
use symphonia::core::codecs::{
    CodecRegistry, Decoder, DecoderOptions, CODEC_TYPE_AAC, CODEC_TYPE_ALAC, CODEC_TYPE_FLAC,
    CODEC_TYPE_NULL, CODEC_TYPE_OPUS, CODEC_TYPE_PCM_F32LE, CODEC_TYPE_PCM_S16LE,
    CODEC_TYPE_PCM_S24LE, CODEC_TYPE_PCM_S32LE, CODEC_TYPE_PCM_U8,
};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

use super::http_source::{infer_extension_hint, HttpRangeSource, HttpStreamOptions};
use super::radio_evidence::SourceEnd;
use super::{AudioError, AudioResult};

fn exact_source_frames(
    ticks: Option<u64>,
    time_base: Option<TimeBase>,
    rate: Option<u32>,
) -> Option<SourceEnd> {
    let rate = rate.filter(|rate| *rate > 0)?;
    let ticks = ticks.filter(|ticks| *ticks > 0)?;
    let frames = if let Some(tb) = time_base {
        let count = u128::from(ticks) * u128::from(tb.numer) * u128::from(rate);
        let denominator = u128::from(tb.denom);
        if denominator == 0 || count % denominator != 0 {
            return None;
        }
        u64::try_from(count / denominator).ok()?
    } else {
        ticks
    };
    (frames > 0).then_some(SourceEnd { frames, rate })
}

struct ProbeSeekGate {
    inner: Box<dyn MediaSource>,
    probe_finished: Arc<AtomicBool>,
    underlying_seekable: bool,
}

struct ProbeSeekPermit(Arc<AtomicBool>);

impl ProbeSeekPermit {
    fn finish(self) {
        self.0.store(true, Ordering::Release);
    }
}

impl ProbeSeekGate {
    fn new(inner: Box<dyn MediaSource>) -> (Self, ProbeSeekPermit) {
        let probe_finished = Arc::new(AtomicBool::new(false));
        let underlying_seekable = inner.is_seekable();
        (
            Self {
                inner,
                probe_finished: Arc::clone(&probe_finished),
                underlying_seekable,
            },
            ProbeSeekPermit(probe_finished),
        )
    }
}

impl Read for ProbeSeekGate {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl Seek for ProbeSeekGate {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.inner.seek(pos)
    }
}

impl MediaSource for ProbeSeekGate {
    fn is_seekable(&self) -> bool {
        self.underlying_seekable && self.probe_finished.load(Ordering::Acquire)
    }

    fn byte_len(&self) -> Option<u64> {
        if self.is_seekable() {
            self.inner.byte_len()
        } else {
            None
        }
    }
}

fn opus_codecs() -> &'static CodecRegistry {
    static OPUS: OnceLock<CodecRegistry> = OnceLock::new();
    OPUS.get_or_init(|| {
        let mut registry = CodecRegistry::new();
        registry.register_all::<symphonia_adapter_libopus::OpusDecoder>();
        registry
    })
}

/// Streaming audio file decoder producing interleaved `f32` PCM samples.
pub struct SymphoniaDecoder {
    path: String,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    sample_rate: u32,
    channels: usize,
    channel_layout: Channels,
    duration_ms: u64,
    time_base: Option<TimeBase>,
    sample_buf: Option<SampleBuffer<f32>>,
    prefetched_samples: Vec<f32>,
    normalization_gain: f32,
    radio_source: Option<SourceEnd>,
    radio_decoded: u64,
    radio_tainted: bool,
    radio_http_complete: Option<Arc<AtomicBool>>,
    eof: bool,
    #[cfg(test)]
    test_panic_on_seek: bool,
}

impl SymphoniaDecoder {
    /// Opens an audio file from disk or an HTTP(S) URL and initializes the appropriate
    /// `symphonia` demuxer and codec.
    /// A malformed header can panic inside symphonia (e.g. a zero sample rate), so contain it.
    pub fn open(path: &str) -> AudioResult<Self> {
        if is_http_url(path) {
            return Self::open_url(path, HttpStreamOptions::default());
        }
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Self::open_file_inner(path)))
            .unwrap_or_else(|_| {
                Err(AudioError::Message(format!(
                    "Decoder panicked while opening '{}'",
                    path
                )))
            })
    }

    /// Opens an HTTP/HTTPS audio stream using [`HttpRangeSource`] and initializes `symphonia`.
    pub fn open_url(url: &str, options: HttpStreamOptions) -> AudioResult<Self> {
        let normalization_gain =
            if options.normalization_gain.is_finite() && options.normalization_gain > 0.0 {
                options.normalization_gain
            } else {
                1.0
            };
        let source = HttpRangeSource::open(url, &options)?;
        let completion = source.completion_probe();
        let extension = infer_extension_hint(url, &options, source.content_type());
        let mut hint = Hint::new();
        if let Some(ext) = extension.as_deref() {
            hint.with_extension(ext);
        }
        let label = source.sanitized_url().to_string();
        let gate_probe = is_mp4_extension(extension.as_deref()) && source.mp4_moov_precedes_media();
        let mut source: Box<dyn MediaSource> = Box::new(source);
        let probe_permit = if gate_probe {
            let (gated, permit) = ProbeSeekGate::new(source);
            source = Box::new(gated);
            Some(permit)
        } else {
            None
        };
        let mut decoder = Self::open_source_guarded(&label, source, hint, probe_permit)?;
        decoder.normalization_gain = normalization_gain;
        decoder.radio_http_complete = Some(completion);
        Ok(decoder)
    }

    /// Opens any `symphonia::core::io::MediaSource` inside panic containment.
    pub fn open_source(label: &str, source: Box<dyn MediaSource>, hint: Hint) -> AudioResult<Self> {
        Self::open_source_guarded(label, source, hint, None)
    }

    fn open_source_guarded(
        label: &str,
        source: Box<dyn MediaSource>,
        hint: Hint,
        probe_permit: Option<ProbeSeekPermit>,
    ) -> AudioResult<Self> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            Self::open_source_inner(label, source, hint, probe_permit)
        }))
        .unwrap_or_else(|_| {
            Err(AudioError::Message(format!(
                "Decoder panicked while opening '{}'",
                label
            )))
        })
    }

    fn open_file_inner(path: &str) -> AudioResult<Self> {
        let file = File::open(path)
            .map_err(|e| AudioError::Message(format!("Failed to open '{}': {}", path, e)))?;

        let mut hint = Hint::new();
        if let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        Self::open_source_inner(path, Box::new(file), hint, None)
    }

    fn open_source_inner(
        label: &str,
        source: Box<dyn MediaSource>,
        hint: Hint,
        probe_permit: Option<ProbeSeekPermit>,
    ) -> AudioResult<Self> {
        let mss = MediaSourceStream::new(source, Default::default());

        let probe_result = symphonia::default::get_probe().format(
            &hint,
            mss,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        );
        if let Some(permit) = probe_permit {
            permit.finish();
        }
        let probed = probe_result
            .map_err(|e| AudioError::Message(format!("Failed to probe '{}': {}", label, e)))?;

        let format = probed.format;

        let track = format
            .default_track()
            .filter(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .or_else(|| {
                format
                    .tracks()
                    .iter()
                    .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            })
            .ok_or_else(|| {
                AudioError::Message(format!("No supported audio track in '{}'", label))
            })?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();
        // Reject absurd rates from malformed headers: a 1 Hz rate would make the
        // resampler allocate gigabytes for a single packet.
        let sample_rate = match codec_params.sample_rate {
            Some(rate) if rate > 0 && !(8_000..=384_000).contains(&rate) => {
                return Err(AudioError::Message(format!(
                    "Unsupported sample rate {rate} Hz in '{}'",
                    label
                )))
            }
            Some(rate) if rate > 0 => rate,
            _ => 44_100,
        };
        let channels = codec_params.channels.map(|c| c.count()).unwrap_or(2).max(1);
        let time_base = codec_params.time_base;

        let duration_ms = match (codec_params.n_frames, codec_params.time_base) {
            (Some(n_frames), Some(tb)) => {
                let time = tb.calc_time(n_frames);
                (time.seconds * 1000) + (time.frac * 1000.0).round() as u64
            }
            (Some(n_frames), None) if sample_rate > 0 => {
                (n_frames as f64 / sample_rate as f64 * 1000.0).round() as u64
            }
            _ => 0,
        };

        let radio_source = if matches!(
            codec_params.codec,
            CODEC_TYPE_FLAC
                | CODEC_TYPE_AAC
                | CODEC_TYPE_ALAC
                | CODEC_TYPE_OPUS
                | CODEC_TYPE_PCM_F32LE
                | CODEC_TYPE_PCM_S16LE
                | CODEC_TYPE_PCM_S24LE
                | CODEC_TYPE_PCM_S32LE
                | CODEC_TYPE_PCM_U8
        ) {
            exact_source_frames(codec_params.n_frames, time_base, codec_params.sample_rate)
        } else {
            // E.g. MP3 may infer n_frames from bitrate and file size.
            None
        };

        let registry = if codec_params.codec == CODEC_TYPE_OPUS {
            opus_codecs()
        } else {
            symphonia::default::get_codecs()
        };
        let decoder = registry
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| {
                AudioError::Message(format!("Failed to create decoder for '{}': {}", label, e))
            })?;

        Ok(Self {
            path: label.to_string(),
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            channel_layout: codec_params.channels.unwrap_or_default(),
            duration_ms,
            time_base,
            sample_buf: None,
            prefetched_samples: Vec::new(),
            normalization_gain: 1.0,
            radio_source,
            radio_decoded: 0,
            radio_tainted: false,
            radio_http_complete: None,
            eof: false,
            #[cfg(test)]
            test_panic_on_seek: false,
        })
    }

    pub(super) fn radio_tainted(&self) -> bool {
        self.radio_tainted
    }

    pub(super) fn radio_source_end(&self) -> Option<SourceEnd> {
        let end = self.radio_source?;
        (self.eof
            && !self.radio_tainted
            && self.radio_decoded == end.frames
            && self
                .radio_http_complete
                .as_ref()
                .is_none_or(|complete| complete.load(Ordering::Acquire)))
        .then_some(end)
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub(super) fn channel_layout(&self) -> Channels {
        self.channel_layout
    }

    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    /// True once the stream has ended or a contained panic left it unusable.
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// Test hook: the next `seek` panics inside the guarded body on purpose.
    #[cfg(test)]
    pub(crate) fn force_seek_panic_once(&mut self) {
        self.test_panic_on_seek = true;
    }

    /// Decodes the next audio packet and appends interleaved `f32` samples to `out`.
    /// Returns `Ok(true)` if samples were produced, or `Ok(false)` on EOF.
    /// A panic in symphonia would unwind the audio worker thread and kill playback for the
    /// session, so contain it and mark the stream ended instead.
    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> AudioResult<bool> {
        if !self.prefetched_samples.is_empty() {
            out.append(&mut self.prefetched_samples);
            return Ok(true);
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.decode_next_inner(out)))
        {
            Ok(result) => result,
            Err(_) => {
                self.eof = true;
                Err(AudioError::Message(format!(
                    "Decoder panicked while reading '{}'",
                    self.path
                )))
            }
        }
    }

    pub(super) fn needs_network_packet(&self) -> bool {
        self.prefetched_samples.is_empty() && is_http_url(&self.path)
    }

    pub(super) fn buffer_packet(&mut self) -> AudioResult<bool> {
        if !self.prefetched_samples.is_empty() {
            return Ok(true);
        }
        let mut samples = std::mem::take(&mut self.prefetched_samples);
        let decoded = self.decode_next(&mut samples)?;
        self.prefetched_samples = samples;
        Ok(decoded)
    }

    pub(crate) fn prefetch_audio_packet(&mut self) -> AudioResult<()> {
        if !self.buffer_packet()? || self.prefetched_samples.is_empty() {
            return Err(AudioError::Message(
                "La fuente no contiene audio reproducible".into(),
            ));
        }
        Ok(())
    }

    fn decode_next_inner(&mut self, out: &mut Vec<f32>) -> AudioResult<bool> {
        if self.eof {
            return Ok(false);
        }

        let mut consecutive_decode_errors = 0u32;

        loop {
            let packet = match self.format.next_packet() {
                Ok(pkt) => pkt,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    self.eof = true;
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.radio_tainted = true;
                    self.decoder.reset();
                    continue;
                }
                Err(err) => {
                    return Err(AudioError::Message(format!(
                        "Packet read error in '{}': {}",
                        self.path, err
                    )));
                }
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let frames = decoded.frames();
                    if frames == 0 {
                        continue;
                    }

                    let spec = *decoded.spec();
                    if !(8_000..=384_000).contains(&spec.rate) {
                        return Err(AudioError::Message(format!(
                            "Unsupported sample rate {} Hz in '{}'",
                            spec.rate, self.path
                        )));
                    }
                    if let Some(source) = self.radio_source {
                        if spec.rate != source.rate {
                            self.radio_tainted = true;
                        }
                        self.radio_decoded = self.radio_decoded.saturating_add(frames as u64);
                    }
                    self.sample_rate = spec.rate;
                    self.channels = spec.channels.count().max(1);
                    self.channel_layout = spec.channels;

                    let capacity = decoded.capacity() as u64;
                    let needs_realloc = match &self.sample_buf {
                        Some(buf) => buf.capacity() < decoded.capacity() * self.channels,
                        None => true,
                    };
                    if needs_realloc {
                        self.sample_buf = Some(SampleBuffer::<f32>::new(capacity, spec));
                    }

                    if let Some(buf) = self.sample_buf.as_mut() {
                        buf.copy_interleaved_ref(decoded);
                        let appended_at = out.len();
                        out.extend_from_slice(buf.samples());
                        if (self.normalization_gain - 1.0).abs() > f32::EPSILON {
                            for sample in &mut out[appended_at..] {
                                *sample *= self.normalization_gain;
                            }
                        }
                        return Ok(true);
                    }
                }
                Err(SymphoniaError::DecodeError(msg)) => {
                    self.radio_tainted = true;
                    consecutive_decode_errors += 1;
                    log::warn!(
                        "[Decoder] Recoverable decode error in '{}': {}",
                        self.path,
                        msg
                    );
                    if consecutive_decode_errors > 16 {
                        return Err(AudioError::Message(format!(
                            "Too many consecutive decode errors in '{}'",
                            self.path
                        )));
                    }
                    continue;
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.radio_tainted = true;
                    self.decoder.reset();
                    continue;
                }
                Err(err) => {
                    return Err(AudioError::Message(format!(
                        "Decode error in '{}': {}",
                        self.path, err
                    )));
                }
            }
        }
    }

    /// Seeks to `position_ms` and resets codec state. Returns the actual seeked position in ms.
    /// A corrupt container can panic inside symphonia's seek; the worker dispatches seeks
    /// without a catch, so contain it here like `decode_next` does.
    pub fn seek(&mut self, position_ms: u64) -> AudioResult<u64> {
        self.radio_tainted = true;
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.seek_inner(position_ms)
        })) {
            Ok(result) => result,
            Err(_) => {
                // Unwinding leaves the reader in an unknown state: end the stream so the
                // worker finalizes this track instead of decoding from a broken reader.
                self.eof = true;
                Err(AudioError::Message(format!(
                    "Decoder panicked while seeking '{}'",
                    self.path
                )))
            }
        }
    }

    fn seek_inner(&mut self, position_ms: u64) -> AudioResult<u64> {
        #[cfg(test)]
        if std::mem::take(&mut self.test_panic_on_seek) {
            panic!("test-injected seek panic");
        }
        let secs = position_ms / 1000;
        let frac = (position_ms % 1000) as f64 / 1000.0;
        let time = Time::new(secs, frac);
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .or_else(|_| {
                self.format.seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time,
                        track_id: Some(self.track_id),
                    },
                )
            })
            .map_err(|e| AudioError::Message(format!("Seek failed in '{}': {}", self.path, e)))?;

        self.decoder.reset();
        self.eof = false;
        self.prefetched_samples.clear();

        let actual_ms = if let Some(tb) = self.time_base {
            let t = tb.calc_time(seeked.actual_ts);
            (t.seconds * 1000) + (t.frac * 1000.0).round() as u64
        } else {
            position_ms
        };

        Ok(actual_ms)
    }
}

fn is_http_url(path: &str) -> bool {
    path.get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
        || path
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
}

fn is_mp4_extension(extension: Option<&str>) -> bool {
    matches!(
        extension,
        Some("mp4" | "m4a" | "m4p" | "m4b" | "m4r" | "m4v" | "mov")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_bundled_opus_without_an_external_player() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tone-opus.ogg");
        let mut decoder = SymphoniaDecoder::open(path).expect("open local Ogg Opus");
        assert_eq!(decoder.sample_rate(), 48_000);
        assert_eq!(decoder.channels(), 1);
        let mut pcm = Vec::new();
        let mut frames = 0;
        let mut peak = 0.0f32;
        loop {
            pcm.clear();
            if !decoder.decode_next(&mut pcm).expect("decode Opus samples") {
                break;
            }
            frames += pcm.len();
            for sample in &pcm {
                assert!(sample.is_finite());
                peak = peak.max(sample.abs());
            }
        }
        assert!((47_000..=49_000).contains(&frames), "{frames} samples");
        assert!(peak > 0.035, "synthetic tone must not decode to silence");
        decoder.seek(350).expect("seek in Ogg Opus");
        assert!(decoder.decode_next(&mut pcm).unwrap());
    }
}
