use std::collections::HashSet;

use crate::audio::eq::normalize_eq_settings;
use crate::contracts::{CoreError, CoreResult, SettingsPatch};
use crate::models::{AppSettings, EqSettings, SyncProfile};

use super::{MAX_CONTROLS, MAX_CONTROL_ID_LEN, MAX_CROSSFADE_SECONDS, MAX_PLUGIN_REGISTRIES};

const MIN_SYNC_PORT: u32 = 1024;
const MAX_SYNC_PORT: u32 = 65_535;

/// Runtime capabilities that constrain otherwise well-formed settings.
///
/// `output_devices: None` means the caller cannot enumerate output devices
/// (for example an offline API or a headless process), so named-device
/// availability is not checked here. `Some` restricts a named selection to
/// the listed devices; selecting the system default remains valid.
#[derive(Debug, Clone, Default)]
pub struct SettingsCapabilities {
    pub output_devices: Option<Vec<String>>,
}

impl SettingsCapabilities {
    pub fn from_output_devices<I, S>(devices: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            output_devices: Some(devices.into_iter().map(Into::into).collect()),
        }
    }
}

/// Result of a validated partial settings update.
#[derive(Debug, Clone)]
pub struct SettingsApplyResult {
    /// State confirmed after persistence; shells render this snapshot.
    pub settings: AppSettings,
    /// True when `Player::sync_settings` must re-apply audio/queue preferences.
    pub player_changed: bool,
}

pub(super) fn validate_patch(
    patch: &mut SettingsPatch,
    capabilities: &SettingsCapabilities,
) -> CoreResult<()> {
    if let Some(volume) = patch.volume {
        validate_unit_interval(volume, "El volumen")?;
    }
    if let Some(volume) = patch.ambient_volume {
        validate_unit_interval(volume, "El volumen ambiente")?;
    }
    if let Some(crossfade_ms) = patch.crossfade_ms {
        if crossfade_ms > MAX_CROSSFADE_SECONDS * 1000 {
            return Err(invalid(format!(
                "El crossfade debe estar entre 0 y {} ms",
                MAX_CROSSFADE_SECONDS * 1000
            )));
        }
    }
    validate_sync_settings(patch)?;
    if let Some(theme) = patch.theme.as_mut() {
        let normalized = theme.trim().to_ascii_lowercase();
        if !matches!(normalized.as_str(), "dark" | "light" | "system") {
            return Err(invalid("Tema no válido; usa dark, light o system"));
        }
        *theme = normalized;
    }
    if let Some(color) = patch.accent_color.as_mut() {
        *color = normalize_hex_color(color, "El color de acento")?;
    }
    if let Some(color) = patch.fallback_accent_color.as_mut() {
        *color = normalize_hex_color(color, "El color de respaldo")?;
    }
    if let Some(style) = patch.bloom_style.as_mut() {
        let normalized = style.trim().to_ascii_lowercase();
        if !matches!(normalized.as_str(), "bokeh" | "lava" | "rorschach") {
            return Err(invalid(
                "Estilo de luz no válido; usa bokeh, lava o rorschach",
            ));
        }
        *style = normalized;
    }
    if let Some(model) = patch.whisper_model_id.as_mut() {
        let normalized = model.trim().to_owned();
        #[cfg(target_os = "windows")]
        {
            let known = crate::integrations::local_align::known_model_ids();
            if !normalized.is_empty() && !known.contains(&normalized.as_str()) {
                return Err(invalid(
                    "Modelo de voz no válido para la transcripción local",
                ));
            }
        }
        // Non-Windows keeps the setting for profile round-trips; no local
        // runtime can consume it on that platform.
        *model = normalized;
    }
    if let Some(layout) = patch.controls_layout.take() {
        patch.controls_layout = Some(validate_controls_layout(layout)?);
    }
    if let Some(registries) = patch.plugin_registries.take() {
        patch.plugin_registries = Some(validate_plugin_registries(registries)?);
    }
    validate_output_device(patch, capabilities)?;
    validate_equalizer_patch(patch)?;
    Ok(())
}

pub(super) fn validate_sync_settings(patch: &SettingsPatch) -> CoreResult<()> {
    // Valida todo puerto explícito, incluso si coincide con el guardado: el
    // contrato del parche no depende del estado y replica el botón Aplicar de Qt.
    if let Some(port) = patch.sync_port {
        let port = u32::from(port);
        if !(MIN_SYNC_PORT..=MAX_SYNC_PORT).contains(&port) {
            return Err(invalid(format!(
                "El puerto de sincronización debe estar entre {MIN_SYNC_PORT} y {MAX_SYNC_PORT}"
            )));
        }
    }
    if let Some(profile) = patch.sync_profile {
        validate_sync_profile(profile)?;
    }
    Ok(())
}

fn validate_sync_profile(profile: SyncProfile) -> CoreResult<()> {
    match profile {
        SyncProfile::Original | SyncProfile::Compact192 | SyncProfile::Compact256 => Ok(()),
    }
}

pub(super) fn playback_changed(before: &AppSettings, after: &AppSettings) -> bool {
    before.volume != after.volume
        || before.ambient_volume != after.ambient_volume
        || before.ambient_mode != after.ambient_mode
        || before.crossfade_seconds != after.crossfade_seconds
        || before.gapless_playback != after.gapless_playback
        || before.infinite_queue != after.infinite_queue
        || before.output_device != after.output_device
        || before.replay_gain_mode != after.replay_gain_mode
        || before.equalizer != after.equalizer
        || before.eq_profiles_by_device != after.eq_profiles_by_device
}

fn validate_unit_interval(value: f32, label: &str) -> CoreResult<()> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(invalid(format!(
            "{label} debe ser un número finito entre 0 y 1"
        )));
    }
    Ok(())
}

fn normalize_hex_color(raw: &str, label: &str) -> CoreResult<String> {
    let trimmed = raw.trim();
    let Some(hex) = trimmed.strip_prefix('#') else {
        return Err(invalid(format!("{label} no válido; usa #RRGGBB")));
    };
    if !hex.is_ascii() || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(invalid(format!("{label} no válido; usa #RRGGBB")));
    }
    let lower = hex.to_ascii_lowercase();
    match lower.len() {
        3 => {
            let mut expanded = String::with_capacity(7);
            expanded.push('#');
            for byte in lower.bytes() {
                expanded.push(byte as char);
                expanded.push(byte as char);
            }
            Ok(expanded)
        }
        6 => Ok(format!("#{lower}")),
        _ => Err(invalid(format!("{label} no válido; usa #RRGGBB"))),
    }
}

fn validate_controls_layout(layout: Vec<String>) -> CoreResult<Vec<String>> {
    if layout.len() > MAX_CONTROLS {
        return Err(invalid(format!(
            "La barra de controles admite como máximo {MAX_CONTROLS} elementos"
        )));
    }
    let mut out = Vec::with_capacity(layout.len());
    for raw in layout {
        let id = raw.trim();
        if id.is_empty() || id.len() > MAX_CONTROL_ID_LEN || id.chars().any(char::is_control) {
            return Err(invalid("ID de control no válido en la barra"));
        }
        if out.iter().any(|existing: &String| existing == id) {
            return Err(invalid(format!("Control duplicado en la barra: {id}")));
        }
        out.push(id.to_string());
    }
    Ok(out)
}

fn validate_plugin_registries(registries: Vec<String>) -> CoreResult<Vec<String>> {
    if registries.len() > MAX_PLUGIN_REGISTRIES {
        return Err(invalid(format!(
            "Se admiten como máximo {MAX_PLUGIN_REGISTRIES} repositorios de plugins"
        )));
    }
    let mut out = Vec::with_capacity(registries.len());
    for raw in registries {
        let canonical = crate::plugins::normalize_registry_address(&raw)?;
        if out.iter().any(|existing: &String| existing == &canonical) {
            return Err(invalid("Repositorio de plugins duplicado"));
        }
        out.push(canonical);
    }
    Ok(out)
}

fn validate_output_device(
    patch: &mut SettingsPatch,
    capabilities: &SettingsCapabilities,
) -> CoreResult<()> {
    let Some(Some(device)) = patch.output_device.as_mut() else {
        return Ok(());
    };
    let name = device.trim();
    if name.is_empty() || name.len() > 512 || name.chars().any(char::is_control) {
        return Err(invalid("Nombre de salida de audio no válido"));
    }
    if let Some(devices) = capabilities.output_devices.as_ref() {
        let available: HashSet<&str> = devices
            .iter()
            .map(|candidate| candidate.trim())
            .filter(|candidate| !candidate.is_empty())
            .collect();
        if !available.contains(name) {
            return Err(invalid(format!(
                "La salida de audio '{name}' no está disponible"
            )));
        }
    }
    *device = name.to_string();
    Ok(())
}

fn validate_equalizer_patch(patch: &mut SettingsPatch) -> CoreResult<()> {
    if let Some(eq) = patch.equalizer.as_mut() {
        validate_eq(eq, "El ecualizador predeterminado")?;
    }
    let mut device_targets_default = false;
    if let Some(profile) = patch.device_eq.as_mut() {
        let target = profile.device.as_deref().map(str::trim).unwrap_or("");
        if target.is_empty() {
            device_targets_default = true;
            profile.device = None;
        } else {
            if target.len() > 512 || target.chars().any(char::is_control) {
                return Err(invalid("Nombre de dispositivo de ecualización no válido"));
            }
            profile.device = Some(target.to_string());
        }
        validate_eq(&mut profile.equalizer, "El ecualizador del dispositivo")?;
    }
    if patch.equalizer.is_some() && device_targets_default {
        return Err(invalid(
            "El parche no puede reemplazar dos veces el ecualizador predeterminado",
        ));
    }
    Ok(())
}

fn validate_eq(eq: &mut EqSettings, label: &str) -> CoreResult<()> {
    let preset = eq.preset.trim().to_string();
    if preset.is_empty() || preset.len() > 120 || preset.chars().any(char::is_control) {
        return Err(invalid(format!(
            "{label} tiene un nombre de preset no válido"
        )));
    }
    let auto_name = if let Some(profile) = eq.auto_eq.as_ref() {
        let name = profile.name.trim().to_string();
        if name.len() > 240 || name.chars().any(char::is_control) {
            return Err(invalid(format!("{label} tiene un perfil AutoEQ no válido")));
        }
        Some(name)
    } else {
        None
    };

    let mut normalized = eq.clone();
    normalize_eq_settings(&mut normalized);
    if normalized != *eq {
        return Err(invalid(format!(
            "{label} contiene valores fuera de rango, no finitos o demasiados filtros"
        )));
    }
    eq.preset = preset;
    if let (Some(profile), Some(name)) = (eq.auto_eq.as_mut(), auto_name) {
        profile.name = name;
    }
    Ok(())
}

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::InvalidArgument(message.into())
}
