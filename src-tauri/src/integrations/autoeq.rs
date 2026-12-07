//! AutoEQ / Wavelet profile parser and on-demand model index cache.
//!
//! The huge `jaakkopasanen/AutoEq` results tree is never bundled: the recommended
//! index is cached for a week, and a profile is downloaded only when selected.
//! GraphicEQ curves are downsampled to at most `MAX_AUTOEQ_FILTERS` peaking bands;
//! ParametricEQ profiles keep their PK/LSC/HSC filters as published.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::audio::eq::MAX_AUTOEQ_FILTERS;
use crate::integrations::{IntegrationsError, IntegrationsResult};
use crate::models::{AutoEqModel, AutoEqProfile, FilterKind, ParametricFilter};

const INDEX_URL: &str =
    "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/README.md";
const PROFILE_BASE_URL: &str =
    "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results";
const INDEX_TTL_SECS: u64 = 7 * 24 * 60 * 60;
const INDEX_RETRY_SECS: u64 = 60;
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_INDEX_BYTES: usize = 2 * 1024 * 1024;
const MAX_PROFILE_BYTES: usize = 64 * 1024;
const MAX_CACHED_PROFILES: usize = 64;
const USER_AGENT: &str = concat!(
    "Dafhi/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/dbqp01)"
);
static INDEX_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

// --- Parser ---

/// Parses an AutoEQ/Wavelet `.txt` profile (`Preamp` + `PK`/`LSC`/`HSC`,
/// or a `GraphicEQ:` point list).
pub fn parse_autoeq_profile(text: &str, name: &str) -> IntegrationsResult<AutoEqProfile> {
    let mut preamp_db = None;
    let mut filters = Vec::new();
    let mut graphic_points = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = strip_prefix_ignore_case(line, "Preamp:") {
            preamp_db = rest.split_whitespace().find_map(parse_number);
        } else if let Some(rest) = strip_prefix_ignore_case(line, "GraphicEQ:") {
            parse_graphic_points(rest, &mut graphic_points);
        } else if let Some(rest) = strip_prefix_ignore_case(line, "Filter") {
            if let Some(filter) = parse_parametric_filter(rest) {
                filters.push(filter);
            }
        }
    }

    if !graphic_points.is_empty() {
        filters.extend(graphic_to_filters(&graphic_points));
    }
    filters.truncate(MAX_AUTOEQ_FILTERS);
    if filters.is_empty() {
        return Err(IntegrationsError::Message(
            "No AutoEQ filters found in the profile".to_string(),
        ));
    }

    let preamp_db = preamp_db
        .filter(|value| value.is_finite())
        .unwrap_or_else(|| auto_preamp(&filters))
        .clamp(-24.0, 12.0);

    Ok(AutoEqProfile {
        name: if name.trim().is_empty() {
            "AutoEQ".to_string()
        } else {
            name.trim().to_string()
        },
        preamp_db,
        filters,
    })
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.get(..prefix.len())
        .filter(|head| head.eq_ignore_ascii_case(prefix))
        .map(|_| &text[prefix.len()..])
}

/// Reads a leading decimal number, tolerating a unit glued to it (`105Hz`).
fn parse_number(token: &str) -> Option<f32> {
    let end = token
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(token.len());
    token[..end].parse().ok()
}

fn parse_parametric_filter(rest: &str) -> Option<ParametricFilter> {
    // "1: ON PK Fc 105 Hz Gain 6.4 dB Q 0.70"
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let mut enabled = true;
    let mut kind = None;
    let mut frequency = None;
    let mut gain = None;
    let mut q = None;

    for (i, raw) in tokens.iter().enumerate() {
        let token = raw.trim_end_matches(':');
        if token.eq_ignore_ascii_case("OFF") {
            enabled = false;
        } else if token.eq_ignore_ascii_case("PK") {
            kind = Some(FilterKind::Peak);
        } else if token.eq_ignore_ascii_case("LSC") {
            kind = Some(FilterKind::LowShelf);
        } else if token.eq_ignore_ascii_case("HSC") {
            kind = Some(FilterKind::HighShelf);
        } else if token.eq_ignore_ascii_case("Fc") {
            frequency = tokens.get(i + 1).and_then(|t| parse_number(t));
        } else if token.eq_ignore_ascii_case("Gain") {
            gain = tokens.get(i + 1).and_then(|t| parse_number(t));
        } else if token.eq_ignore_ascii_case("Q") {
            q = tokens.get(i + 1).and_then(|t| parse_number(t));
        }
    }

    if !enabled {
        return None;
    }
    Some(ParametricFilter {
        kind: kind?,
        frequency: frequency?,
        gain_db: gain?,
        q: q?,
    })
}

fn parse_graphic_points(text: &str, out: &mut Vec<(f32, f32)>) {
    for part in text.split(';') {
        let mut fields = part.split_whitespace();
        let Some(frequency) = fields.next().and_then(parse_number) else {
            continue;
        };
        let Some(gain) = fields.next().and_then(parse_number) else {
            continue;
        };
        if frequency.is_finite() && frequency > 0.0 && gain.is_finite() {
            out.push((frequency, gain));
        }
    }
}

/// Downsamples a fine-grained GraphicEQ curve to a log-spaced peaking cascade.
fn graphic_to_filters(points: &[(f32, f32)]) -> Vec<ParametricFilter> {
    let mut points: Vec<(f32, f32)> = points
        .iter()
        .copied()
        .filter(|(freq, gain)| freq.is_finite() && *freq > 0.0 && gain.is_finite())
        .collect();
    if points.is_empty() {
        return Vec::new();
    }
    points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let f_min = points.first().map(|p| p.0).unwrap_or(20.0).max(20.0);
    let f_max = points.last().map(|p| p.0).unwrap_or(20_000.0).min(20_000.0);
    if f_max <= f_min {
        return Vec::new();
    }

    let count = points.len().min(MAX_AUTOEQ_FILTERS);
    let step_octaves = if count > 1 {
        (f_max / f_min).log2() / (count - 1) as f32
    } else {
        0.0
    };
    let q = if step_octaves > 1e-3 {
        let ratio = 2.0_f32.powf(step_octaves);
        (ratio.sqrt() / (ratio - 1.0)).clamp(0.5, 8.0)
    } else {
        1.0
    };

    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let t = if count > 1 {
            i as f32 / (count - 1) as f32
        } else {
            0.5
        };
        let frequency = f_min * (f_max / f_min).powf(t);
        let gain_db = curve_gain_at(&points, frequency);
        if gain_db.abs() >= 0.1 {
            out.push(ParametricFilter {
                kind: FilterKind::Peak,
                frequency,
                gain_db,
                q,
            });
        }
    }
    out
}

/// Linear interpolation of the GraphicEQ curve in log-frequency.
fn curve_gain_at(points: &[(f32, f32)], frequency: f32) -> f32 {
    if frequency <= points[0].0 {
        return points[0].1;
    }
    let last = points.len() - 1;
    if frequency >= points[last].0 {
        return points[last].1;
    }
    let idx = points.partition_point(|(freq, _)| *freq < frequency);
    let (f0, g0) = points[idx - 1];
    let (f1, g1) = points[idx];
    if f1 <= f0 {
        return g1;
    }
    let t = (frequency / f0).ln() / (f1 / f0).ln();
    g0 + (g1 - g0) * t
}

/// Curves without an explicit `Preamp` get just enough attenuation for their
/// loudest boost; the DSP chain still limits the final output.
fn auto_preamp(filters: &[ParametricFilter]) -> f32 {
    let max_boost = filters
        .iter()
        .map(|filter| filter.gain_db)
        .fold(0.0_f32, f32::max);
    -(max_boost.max(0.0) + 0.5).min(24.0)
}

/// Parses text read by the renderer (works on Android, where SAF pickers do not
/// expose a filesystem path).
pub fn import_profile_text(text: &str, file_name: &str) -> IntegrationsResult<AutoEqProfile> {
    if text.len() > MAX_PROFILE_BYTES {
        return Err(IntegrationsError::Message(
            "AutoEQ profile is too large".to_string(),
        ));
    }
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("AutoEQ")
        .trim();
    let mut name = stem;
    for suffix in [" ParametricEQ", " GraphicEQ", " FixedBandEQ"] {
        if let Some(stripped) = stem.strip_suffix(suffix) {
            if !stripped.trim().is_empty() {
                name = stripped.trim();
            }
        }
    }
    parse_autoeq_profile(text, name)
}

// --- Online index & profile cache ---

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedIndex {
    fetched_at_secs: u64,
    models: Vec<AutoEqModel>,
}

/// `<appData>/Cache/AutoEq/`: `index.json` plus one small `.txt` per downloaded profile.
pub struct AutoEqStore {
    dir: PathBuf,
    index: Mutex<Option<CachedIndex>>,
    /// Avoids re-hitting the network on every keystroke while offline.
    retry_after_secs: Mutex<u64>,
}

impl AutoEqStore {
    pub fn in_app_data_dir(app_data_dir: &Path) -> Self {
        Self {
            dir: app_data_dir.join("Cache").join("AutoEq"),
            index: Mutex::new(None),
            retry_after_secs: Mutex::new(0),
        }
    }

    pub async fn search(
        &self,
        http: &reqwest::Client,
        query: &str,
    ) -> IntegrationsResult<Vec<AutoEqModel>> {
        self.ensure_index(http).await?;
        let guard = self
            .index
            .lock()
            .map_err(|_| IntegrationsError::Message("AutoEQ index lock poisoned".to_string()))?;
        let models = guard
            .as_ref()
            .map(|cached| cached.models.as_slice())
            .unwrap_or(&[]);

        let terms: Vec<String> = query
            .split_whitespace()
            .map(|term| term.to_lowercase())
            .collect();
        let mut matches: Vec<(&AutoEqModel, String)> = models
            .iter()
            .filter_map(|model| {
                let name = model.name.to_lowercase();
                if terms.iter().all(|term| name.contains(term)) {
                    Some((model, name))
                } else {
                    None
                }
            })
            .collect();
        let query_lower = query.trim().to_lowercase();
        matches.sort_by(|(_, a), (_, b)| {
            b.starts_with(&query_lower)
                .cmp(&a.starts_with(&query_lower))
                .then_with(|| a.cmp(b))
        });
        Ok(matches
            .into_iter()
            .take(60)
            .map(|(model, _)| model.clone())
            .collect())
    }

    pub async fn profile(
        &self,
        http: &reqwest::Client,
        model_path: &str,
    ) -> IntegrationsResult<AutoEqProfile> {
        self.ensure_index(http).await?;
        let model = {
            let guard = self.index.lock().map_err(|_| {
                IntegrationsError::Message("AutoEQ index lock poisoned".to_string())
            })?;
            guard.as_ref().and_then(|cached| {
                cached
                    .models
                    .iter()
                    .find(|model| model.path == model_path)
                    .cloned()
            })
        };
        let Some(model) = model else {
            return Err(IntegrationsError::Message(
                "Model is not in the AutoEQ index".to_string(),
            ));
        };

        let cache_path = self.profile_cache_path(&model);
        if let Ok(text) = std::fs::read_to_string(&cache_path) {
            if let Ok(profile) = parse_autoeq_profile(&text, &model.name) {
                return Ok(profile);
            }
        }

        let response = http
            .get(profile_url(&model))
            .header("User-Agent", USER_AGENT)
            .timeout(HTTP_TIMEOUT)
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(IntegrationsError::Message(format!(
                "AutoEQ profile download failed: HTTP {}",
                response.status()
            )));
        }
        if response
            .content_length()
            .is_some_and(|len| len > MAX_PROFILE_BYTES as u64)
        {
            return Err(IntegrationsError::Message(
                "AutoEQ profile is too large".to_string(),
            ));
        }
        let text = response.text().await?;
        if text.len() > MAX_PROFILE_BYTES {
            return Err(IntegrationsError::Message(
                "AutoEQ profile is too large".to_string(),
            ));
        }
        let profile = parse_autoeq_profile(&text, &model.name)?;
        self.write_profile_cache(&cache_path, &text);
        Ok(profile)
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.json")
    }

    fn read_cached_index(&self) -> Option<CachedIndex> {
        let raw = std::fs::read_to_string(self.index_path()).ok()?;
        serde_json::from_str(&raw).ok()
    }

    fn write_cached_index(&self, cached: &CachedIndex) {
        if std::fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let Ok(json) = serde_json::to_string(cached) else {
            return;
        };
        // Unique temp name per writer: overlapping refreshes must not share a
        // temp file, and rename replaces the old index atomically on both
        // Windows and Unix.
        let tmp = self.dir.join(format!(
            "index.json.{}.{}.tmp",
            std::process::id(),
            INDEX_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        if std::fs::write(&tmp, json).is_err() {
            return;
        }
        if std::fs::rename(&tmp, self.index_path()).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    async fn ensure_index(&self, http: &reqwest::Client) -> IntegrationsResult<()> {
        let now = current_unix_secs();
        let is_fresh =
            |cached: &CachedIndex| now.saturating_sub(cached.fetched_at_secs) < INDEX_TTL_SECS;

        if let Ok(guard) = self.index.lock() {
            if guard.as_ref().is_some_and(is_fresh) {
                return Ok(());
            }
        }

        let disk = self.read_cached_index();
        if let Some(cached) = &disk {
            if is_fresh(cached) {
                if let Ok(mut guard) = self.index.lock() {
                    *guard = Some(cached.clone());
                }
                return Ok(());
            }
        }

        let retry_after = self
            .retry_after_secs
            .lock()
            .map(|value| *value)
            .unwrap_or(0);
        if now < retry_after {
            let stale = disk
                .clone()
                .or_else(|| self.index.lock().ok().and_then(|guard| guard.clone()));
            if let Some(stale) = stale {
                if let Ok(mut guard) = self.index.lock() {
                    *guard = Some(stale);
                }
                return Ok(());
            }
            // Fail fast instead of hammering GitHub on every debounced keystroke.
            return Err(IntegrationsError::Message(
                "AutoEQ index unavailable; retrying shortly".to_string(),
            ));
        }

        match fetch_index(http).await {
            Ok(models) => {
                let cached = CachedIndex {
                    fetched_at_secs: now,
                    models,
                };
                self.write_cached_index(&cached);
                if let Ok(mut guard) = self.index.lock() {
                    *guard = Some(cached);
                }
                if let Ok(mut retry) = self.retry_after_secs.lock() {
                    *retry = 0;
                }
                Ok(())
            }
            Err(error) => {
                if let Ok(mut retry) = self.retry_after_secs.lock() {
                    *retry = now.saturating_add(INDEX_RETRY_SECS);
                }
                // Stale data beats no search at all while offline.
                if let Some(stale) = disk {
                    if let Ok(mut guard) = self.index.lock() {
                        *guard = Some(stale);
                    }
                    Ok(())
                } else {
                    Err(error)
                }
            }
        }
    }

    fn profile_cache_path(&self, model: &AutoEqModel) -> PathBuf {
        let mut safe: String = model
            .path
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        safe.truncate(120);
        self.dir
            .join(format!("{safe}_{:08x}.txt", fnv1a(model.path.as_bytes())))
    }

    fn write_profile_cache(&self, path: &Path, text: &str) {
        if std::fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        if std::fs::write(path, text).is_err() {
            return;
        }
        self.prune_profile_cache();
    }

    fn prune_profile_cache(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(SystemTime, PathBuf)> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("txt") {
                    return None;
                }
                Some((entry.metadata().ok()?.modified().ok()?, path))
            })
            .collect();
        if files.len() <= MAX_CACHED_PROFILES {
            return;
        }
        files.sort_by_key(|(modified, _)| *modified);
        for (_, path) in files.iter().take(files.len() - MAX_CACHED_PROFILES) {
            let _ = std::fs::remove_file(path);
        }
    }
}

async fn fetch_index(http: &reqwest::Client) -> IntegrationsResult<Vec<AutoEqModel>> {
    let response = http
        .get(INDEX_URL)
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(IntegrationsError::Message(format!(
            "AutoEQ index download failed: HTTP {}",
            response.status()
        )));
    }
    if response
        .content_length()
        .is_some_and(|len| len > MAX_INDEX_BYTES as u64)
    {
        return Err(IntegrationsError::Message(
            "AutoEQ index is too large".to_string(),
        ));
    }
    let text = response.text().await?;
    if text.len() > MAX_INDEX_BYTES {
        return Err(IntegrationsError::Message(
            "AutoEQ index is too large".to_string(),
        ));
    }
    let models = parse_index(&text);
    if models.is_empty() {
        return Err(IntegrationsError::Message(
            "AutoEQ index was empty or unparseable".to_string(),
        ));
    }
    Ok(models)
}

fn parse_index(text: &str) -> Vec<AutoEqModel> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("- [")?;
            let split = rest.rfind("](")?;
            let name = rest[..split].trim();
            let path = rest[split + 2..].strip_suffix(')')?.trim();
            let path = path.strip_prefix("./").unwrap_or(path);
            if name.is_empty() || path.is_empty() || !path.contains('/') {
                return None;
            }
            Some(AutoEqModel {
                name: name.to_string(),
                path: path.to_string(),
            })
        })
        .collect()
}

fn profile_url(model: &AutoEqModel) -> String {
    format!(
        "{PROFILE_BASE_URL}/{}/{}%20ParametricEQ.txt",
        model.path,
        encode_segment(&model.name)
    )
}

fn encode_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn fnv1a(bytes: &[u8]) -> u32 {
    let mut hash = 2_166_136_261_u32;
    for &byte in bytes {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_parametric_profile_with_preamp_and_shelves() {
        let text = "\
Preamp: -6.1 dB
Filter 1: ON LSC Fc 105 Hz Gain 6.4 dB Q 0.70
Filter 2: ON PK Fc 8800 Hz Gain 5.1 dB Q 1.42
Filter 3: ON HSC Fc 10000 Hz Gain -2.1 dB Q 0.70
Filter 4: OFF PK Fc 1000 Hz Gain 9.0 dB Q 1.00
";
        let profile = parse_autoeq_profile(text, "Sennheiser HD 650").expect("profile parses");

        assert_eq!(profile.name, "Sennheiser HD 650");
        assert!((profile.preamp_db - -6.1).abs() < 1e-4);
        assert_eq!(profile.filters.len(), 3);
        assert_eq!(profile.filters[0].kind, FilterKind::LowShelf);
        assert!((profile.filters[0].frequency - 105.0).abs() < 1e-4);
        assert!((profile.filters[1].gain_db - 5.1).abs() < 1e-4);
        assert_eq!(profile.filters[2].kind, FilterKind::HighShelf);
    }

    #[test]
    fn parses_graphic_eq_and_derives_a_safe_preamp() {
        let text = "GraphicEQ: 20 6.0; 100 3.0; 1000 -2.0; 10000 0.0; 20000 -6.0;";
        let profile = parse_autoeq_profile(text, "Graphic test").expect("graphic profile parses");

        assert!(!profile.filters.is_empty());
        assert!(profile.filters.len() <= MAX_AUTOEQ_FILTERS);
        assert!(
            profile.preamp_db < 0.0,
            "a boosted curve needs a negative preamp"
        );
        assert!((profile.filters[0].frequency - 20.0).abs() < 1e-3);
        assert!((profile.filters[0].gain_db - 6.0).abs() < 0.2);
        let last = profile.filters.last().expect("last filter");
        assert!((last.frequency - 20_000.0).abs() < 1.0);
        assert!((last.gain_db - -6.0).abs() < 0.2);
    }

    #[test]
    fn rejects_profiles_without_filters() {
        assert!(parse_autoeq_profile("Preamp: -3 dB\n", "Empty").is_err());
        assert!(parse_autoeq_profile("just some text", "Garbage").is_err());
    }

    #[test]
    fn clamps_more_filters_than_the_dsp_chain_accepts() {
        let mut text = String::new();
        for i in 0..(MAX_AUTOEQ_FILTERS + 8) {
            text.push_str(&format!(
                "Filter {i}: ON PK Fc {} Hz Gain 1 dB Q 1.00\n",
                100 + i * 100
            ));
        }
        let profile = parse_autoeq_profile(&text, "Long").expect("profile parses");
        assert_eq!(profile.filters.len(), MAX_AUTOEQ_FILTERS);
    }

    #[test]
    fn parses_the_recommended_index_markdown() {
        let text = "\
# Recommended Results
- [1Custom SA02](./crinacle/711%20in-ear/1Custom%20SA02)
- [Sennheiser HD 650](./oratory1990/over-ear/Sennheiser%20HD%20650)
- not a model
";
        let models = parse_index(text);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].name, "1Custom SA02");
        assert_eq!(models[1].path, "oratory1990/over-ear/Sennheiser%20HD%20650");
    }

    #[test]
    fn builds_profile_urls_with_encoded_model_names() {
        let model = AutoEqModel {
            name: "Sennheiser HD 650 (2020)".to_string(),
            path: "crinacle/GRAS%2043AG-7%20over-ear/Sennheiser%20HD%20650%20(2020)".to_string(),
        };
        assert_eq!(
            profile_url(&model),
            "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/crinacle/GRAS%2043AG-7%20over-ear/Sennheiser%20HD%20650%20(2020)/Sennheiser%20HD%20650%20%282020%29%20ParametricEQ.txt"
        );
    }

    #[test]
    fn import_text_uses_and_cleans_the_file_name() {
        let text = "Preamp: -3 dB\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1.0\n";
        let profile =
            import_profile_text(text, "Sennheiser HD 650 ParametricEQ.txt").expect("imports");
        assert_eq!(profile.name, "Sennheiser HD 650");

        let profile = import_profile_text(text, "plain.txt").expect("imports");
        assert_eq!(profile.name, "plain");

        assert!(import_profile_text(&"x".repeat(MAX_PROFILE_BYTES + 1), "big.txt").is_err());
    }

    #[test]
    fn downsampled_graphic_curve_keeps_band_centers_log_spaced() {
        let points: Vec<(f32, f32)> = (0..127)
            .map(|i| {
                let freq = 20.0 * (1000.0_f32).powf(i as f32 / 126.0);
                (freq, 6.0)
            })
            .collect();
        let filters = graphic_to_filters(&points);
        assert_eq!(filters.len(), MAX_AUTOEQ_FILTERS);
        for window in filters.windows(2) {
            assert!(window[0].frequency < window[1].frequency);
            assert!((window[0].gain_db - 6.0).abs() < 0.01);
        }
    }
}
