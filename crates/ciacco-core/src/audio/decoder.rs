//! Audio decoder built on `symphonia` (`all` codecs: FLAC, MP3, OGG/Vorbis, WAV, M4A/AAC/ALAC).

use std::fs::File;
use std::path::Path;

use symphonia::core::audio::{Channels, SampleBuffer};
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

use super::http_source::{infer_extension_hint, HttpRangeSource, HttpStreamOptions};
use super::{AudioError, AudioResult};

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
        let source = HttpRangeSource::open(url, &options)?;
        let mut hint = Hint::new();
        if let Some(ext) = infer_extension_hint(url, &options, source.content_type()) {
            hint.with_extension(&ext);
        }
        let label = source.sanitized_url().to_string();
        Self::open_source(&label, Box::new(source), hint)
    }

    /// Opens any `symphonia::core::io::MediaSource` inside panic containment.
    pub fn open_source(label: &str, source: Box<dyn MediaSource>, hint: Hint) -> AudioResult<Self> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            Self::open_source_inner(label, source, hint)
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

        Self::open_source_inner(path, Box::new(file), hint)
    }

    fn open_source_inner(
        label: &str,
        source: Box<dyn MediaSource>,
        hint: Hint,
    ) -> AudioResult<Self> {
        let mss = MediaSourceStream::new(source, Default::default());

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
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

        let decoder = symphonia::default::get_codecs()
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
            eof: false,
            #[cfg(test)]
            test_panic_on_seek: false,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// The packet's actual plane order, not an inference from the channel count.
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

    pub(crate) fn prefetch_audio_packet(&mut self) -> AudioResult<()> {
        let mut samples = Vec::new();
        if !self.decode_next(&mut samples)? || samples.is_empty() {
            return Err(AudioError::Message(
                "La fuente no contiene audio reproducible".into(),
            ));
        }
        self.prefetched_samples = samples;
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
                        out.extend_from_slice(buf.samples());
                        return Ok(true);
                    }
                }
                Err(SymphoniaError::DecodeError(msg)) => {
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
