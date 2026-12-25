use crate::gfx::{Align, FontFace, Renderer, Weight};
use crate::layout::Rect;
use crate::theme::{
    accent_wash, foreground_on, parse_hex_color, readable_ink, vivid_accent, Color, Theme,
    RADIUS_LG, RADIUS_MD,
};
use ciacco_core::plugins::{PluginInfo, PluginServiceState};
use std::collections::VecDeque;

use super::common::{
    border, ellipsis, icon, icon_flipped, text, text_centered, text_face, text_face_centered,
    text_face_centered_tracked,
};
use super::{ControlId, ViewModel};

pub const CATEGORIES: [&str; 6] = [
    "Apariencia",
    "Reproducción",
    "Audio",
    "Ecualizador",
    "Red y privacidad",
    "Acerca de",
];

pub const GROUPS: [&str; 4] = [
    "Apariencia",
    "Audio",
    "Biblioteca y Letras",
    "Conexiones y Sistema",
];

const GROUP_ICONS: [&str; 4] = ["palette", "sliders-horizontal", "library", "wifi"];
const GROUP_DEFAULT_SECTION: [usize; 4] = [0, 2, 1, 4];
const GROUP_SECTIONS: [&[usize]; 4] = [&[0], &[2, 3], &[1], &[4, 5]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingAction {
    ToggleTheme,
    ToggleReducedMotion,
    ToggleGapless,
    ToggleInfiniteQueue,
    ToggleEqualizer,
    ToggleInternet,
    ToggleAutoAnalyze,
    ToggleAmbient,
    ToggleMultiband,
    ToggleOnlineLyrics,
    ToggleSaveLyrics,
    ToggleLocalLyricsRepair,
    ToggleKaraokeHeuristic,
    CycleWhisperModel,
    ToggleLocalAlignRuntime,
    CycleSyncPlan,
    ToggleSync,
    SyncPairingToggle,
    SyncAdvancedToggle,
    FocusSyncPort,
    ApplySyncPort,
    SetSyncProfile(&'static str),
    SyncCopyUrl,
    SyncCopyToken,
    SyncCopyWanUrl,
    ToggleAutoCheckUpdates,
    CheckUpdatesNow,
    OpenUpdateRelease,
    CycleCrossfade,
    CycleVolume,
    CycleOutputDevice,
    CycleReplayGain,
    CycleBassBand,
    AddLibraryFolder,
    ToggleLibraryScan,
    SetTheme(&'static str),
    SetAccent(&'static str),
    SetFallback(&'static str),
    ToggleAlbumColor,
    ToggleLiteMode,
    SetBloomStyle(&'static str),
    SetBloomIntensity(&'static str),
    JumpMotion,
    JumpTheme,
    ToggleCustomColors,
    FocusAccentHex,
    ApplyAccentHex,
    FocusFallbackHex,
    ApplyFallbackHex,
}

struct PaletteOption {
    label: &'static str,
    chip: &'static str,
    value: &'static str,
}

const PALETTES: [PaletteOption; 8] = [
    PaletteOption {
        label: "Ciacco",
        chip: "#f2f2f2",
        value: "#ededed",
    },
    PaletteOption {
        label: "Zune",
        chip: "#f78f1e",
        value: "#f0266f",
    },
    PaletteOption {
        label: "Naughty",
        chip: "#f5004a",
        value: "#f5004a",
    },
    PaletteOption {
        label: "Nord",
        chip: "#5e81ac",
        value: "#88c0d0",
    },
    PaletteOption {
        label: "Palenight",
        chip: "#c792ea",
        value: "#a682ff",
    },
    PaletteOption {
        label: "Sunset",
        chip: "#ff7b54",
        value: "#f26a4b",
    },
    PaletteOption {
        label: "Emerald",
        chip: "#10b981",
        value: "#10b981",
    },
    PaletteOption {
        label: "Rosé Pine",
        chip: "#ebbcba",
        value: "#e0869a",
    },
];

const FALLBACK_COLORS: [&str; 8] = [
    "#ededed", "#6260e3", "#f0266f", "#f5004a", "#f78f1e", "#10b981", "#3fdcdd", "#88c0d0",
];

const THEME_MODES: [(&str, &str); 3] = [
    ("Oscuro", "dark"),
    ("Claro", "light"),
    ("Sistema", "system"),
];

pub fn action_for(index: usize) -> Option<SettingAction> {
    match index {
        0 => Some(SettingAction::ToggleTheme),
        1 => Some(SettingAction::ToggleReducedMotion),
        2 => Some(SettingAction::ToggleGapless),
        3 => Some(SettingAction::ToggleInfiniteQueue),
        4 => Some(SettingAction::ToggleEqualizer),
        5 => Some(SettingAction::ToggleInternet),
        102 => Some(SettingAction::CycleCrossfade),
        103 => Some(SettingAction::ToggleAutoAnalyze),
        104 => Some(SettingAction::CycleVolume),
        105 => Some(SettingAction::CycleOutputDevice),
        106 => Some(SettingAction::ToggleAmbient),
        107 => Some(SettingAction::CycleReplayGain),
        109 => Some(SettingAction::CycleBassBand),
        110 => Some(SettingAction::ToggleMultiband),
        111 => Some(SettingAction::ToggleOnlineLyrics),
        112 => Some(SettingAction::ToggleSync),
        130 => Some(SettingAction::SyncPairingToggle),
        131 => Some(SettingAction::SyncAdvancedToggle),
        132 => Some(SettingAction::FocusSyncPort),
        133 => Some(SettingAction::ApplySyncPort),
        134 => Some(SettingAction::SetSyncProfile("original")),
        135 => Some(SettingAction::SetSyncProfile("compact192")),
        136 => Some(SettingAction::SetSyncProfile("compact256")),
        137 => Some(SettingAction::SyncCopyUrl),
        138 => Some(SettingAction::SyncCopyToken),
        139 => Some(SettingAction::SyncCopyWanUrl),
        113 => Some(SettingAction::ToggleAutoCheckUpdates),
        126 => Some(SettingAction::CheckUpdatesNow),
        127 => Some(SettingAction::OpenUpdateRelease),
        118 => Some(SettingAction::ToggleSaveLyrics),
        119 => Some(SettingAction::ToggleLocalLyricsRepair),
        120 => Some(SettingAction::ToggleKaraokeHeuristic),
        121 => Some(SettingAction::AddLibraryFolder),
        122 => Some(SettingAction::ToggleLibraryScan),
        123 => Some(SettingAction::CycleWhisperModel),
        124 => Some(SettingAction::ToggleLocalAlignRuntime),
        125 => Some(SettingAction::CycleSyncPlan),
        200 => Some(SettingAction::SetTheme(THEME_MODES[0].1)),
        201 => Some(SettingAction::SetTheme(THEME_MODES[1].1)),
        202 => Some(SettingAction::SetTheme(THEME_MODES[2].1)),
        210..=217 => Some(SettingAction::SetAccent(PALETTES[index - 210].value)),
        220 => Some(SettingAction::ToggleAlbumColor),
        230..=237 => Some(SettingAction::SetFallback(FALLBACK_COLORS[index - 230])),
        240..=242 => Some(SettingAction::SetBloomStyle(MOTION_STYLES[index - 240].1)),
        250..=252 => Some(SettingAction::SetBloomIntensity(
            MOTION_INTENSITIES[index - 250].1,
        )),
        260 => Some(SettingAction::JumpMotion),
        261 => Some(SettingAction::JumpTheme),
        100 => Some(SettingAction::ToggleLiteMode),
        270 => Some(SettingAction::ToggleCustomColors),
        271 => Some(SettingAction::FocusAccentHex),
        272 => Some(SettingAction::ApplyAccentHex),
        273 => Some(SettingAction::FocusFallbackHex),
        274 => Some(SettingAction::ApplyFallbackHex),
        _ => None,
    }
}

/// `SettingsColors.qml` validates `#RRGGBB` before committing a hex field.
pub fn valid_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

struct SettingRow {
    id: usize,
    title: &'static str,
    description: &'static str,
    value: String,
    toggle: Option<bool>,
}

fn rows(model: &ViewModel<'_>) -> Vec<SettingRow> {
    let settings = model.settings;
    match model.ui.settings_section {
        0 => vec![
            SettingRow {
                id: 0,
                title: "Tema oscuro",
                description: "Usa la paleta oscura de Ciacco; desactívalo para el tema claro.",
                value: if settings.theme == "light" {
                    "Claro"
                } else {
                    "Oscuro"
                }
                .to_owned(),
                toggle: Some(settings.theme != "light"),
            },
            SettingRow {
                id: 1,
                title: "Movimiento reducido",
                description: "Atenúa animaciones y fundidos sin cambiar la reproducción.",
                value: if settings.reduced_motion {
                    "Activado"
                } else {
                    "Desactivado"
                }
                .to_owned(),
                toggle: Some(settings.reduced_motion),
            },
            SettingRow {
                id: 100,
                title: "Intensidad de Sinestesia",
                description: "Controla la luz ambiental y los efectos de fondo.",
                value: match settings.bloom_intensity {
                    ciacco_core::models::BloomIntensity::Off => "Apagada",
                    ciacco_core::models::BloomIntensity::Subtle => "Sutil",
                    ciacco_core::models::BloomIntensity::Intense => "Intensa",
                }
                .to_owned(),
                toggle: None,
            },
            SettingRow {
                id: 101,
                title: "Modo visual",
                description: "Estilo activo para la superficie inmersiva.",
                value: match settings.bloom_style.to_ascii_lowercase().as_str() {
                    "lava" | "aurora" => "Lava",
                    "rorschach" => "Rorschach",
                    _ => "Sinestesia",
                }
                .to_owned(),
                toggle: None,
            },
        ],
        1 => vec![
            SettingRow {
                id: 2,
                title: "Reproducción sin cortes",
                description: "Mantiene la cola preparada para reducir silencios entre pistas.",
                value: if settings.gapless_playback {
                    "Activado"
                } else {
                    "Desactivado"
                }
                .to_owned(),
                toggle: Some(settings.gapless_playback),
            },
            SettingRow {
                id: 3,
                title: "Cola infinita",
                description: "Continúa con recomendaciones cuando termina la cola actual.",
                value: if settings.infinite_queue {
                    "Activada"
                } else {
                    "Desactivada"
                }
                .to_owned(),
                toggle: Some(settings.infinite_queue),
            },
            SettingRow {
                id: 102,
                title: "Fundido entre pistas",
                description: "Duración configurada para el crossfade.",
                value: format!("{} s", settings.crossfade_seconds),
                toggle: None,
            },
            SettingRow {
                id: 103,
                title: "Análisis automático",
                description: "Calcula Mood y similitud después de indexar.",
                value: if settings.auto_analyze_library {
                    "Activado"
                } else {
                    "Desactivado"
                }
                .to_owned(),
                toggle: Some(settings.auto_analyze_library),
            },
        ],
        2 => vec![
            SettingRow {
                id: 104,
                title: "Volumen",
                description: "Ganancia de salida del reproductor.",
                value: format!("{:.0} %", model.player.volume * 100.0),
                toggle: None,
            },
            SettingRow {
                id: 105,
                title: "Salida",
                description: "Dispositivo de audio seleccionado.",
                value: settings
                    .output_device
                    .clone()
                    .unwrap_or_else(|| "Sistema predeterminado".to_owned()),
                toggle: None,
            },
            SettingRow {
                id: 106,
                title: "Modo ambiente",
                description: "Controla el volumen ambiental desde Ajustes.",
                value: if settings.ambient_mode {
                    "Activado"
                } else {
                    "Desactivado"
                }
                .to_owned(),
                toggle: Some(settings.ambient_mode),
            },
            SettingRow {
                id: 107,
                title: "Compensación de sonoridad",
                description: "Aplica ReplayGain y nivelación perceptual.",
                value: format!("{:?}", settings.replay_gain_mode),
                toggle: None,
            },
        ],
        3 => vec![
            SettingRow {
                id: 4,
                title: "Ecualizador",
                description: "Activa o desactiva el perfil de diez bandas.",
                value: if settings.equalizer.enabled {
                    "Activado"
                } else {
                    "Desactivado"
                }
                .to_owned(),
                toggle: Some(settings.equalizer.enabled),
            },
            SettingRow {
                id: 108,
                title: "Perfil",
                description: "Preset activo del ecualizador.",
                value: settings.equalizer.preset.clone(),
                toggle: None,
            },
            SettingRow {
                id: 109,
                title: "Banda de graves",
                description: "Refuerzo de la primera banda del perfil.",
                value: format!("{:+.1} dB", settings.equalizer.bands[0]),
                toggle: None,
            },
            SettingRow {
                id: 110,
                title: "Compresor multibanda",
                description: "Control de dinámica independiente por graves, medios y agudos.",
                value: if settings.equalizer.multiband.enabled {
                    "Activo".to_owned()
                } else {
                    "Inactivo".to_owned()
                },
                toggle: Some(settings.equalizer.multiband.enabled),
            },
        ],
        4 => vec![
            SettingRow {
                id: 5,
                title: "Acceso a Internet",
                description: "Permiso general para catálogos, letras y carátulas remotas.",
                value: if settings.internet_enabled {
                    "Permitido"
                } else {
                    "Bloqueado"
                }
                .to_owned(),
                toggle: Some(settings.internet_enabled),
            },
            SettingRow {
                id: 111,
                title: "Letras en línea",
                description: "Busca letras sincronizadas en proveedores configurados.",
                value: if settings.download_lyrics_online {
                    "Activado"
                } else {
                    "Desactivado"
                }
                .to_owned(),
                toggle: Some(settings.download_lyrics_online),
            },
            SettingRow {
                id: 112,
                title: "Sincronización LAN",
                description: "Comparte biblioteca y control en la red local.",
                value: if model.ui.sync_server_busy == Some(true) {
                    "Iniciando…".to_owned()
                } else if model.ui.sync_server_busy == Some(false) {
                    "Deteniendo…".to_owned()
                } else if let Some(error) = model.ui.sync_server_error.as_deref() {
                    format!("Error: {error}")
                } else if let Some(status) = model.ui.sync_server_status.as_deref() {
                    status.to_owned()
                } else if settings.sync_enabled {
                    "Activada".to_owned()
                } else {
                    "Desactivada".to_owned()
                },
                toggle: Some(settings.sync_enabled),
            },
            SettingRow {
                id: 113,
                title: "Comprobación de actualizaciones",
                description: "Consulta releases oficiales al iniciar.",
                value: if model.ui.update_check_busy {
                    "Comprobando…".to_owned()
                } else if let Some(error) = model.ui.update_check_error.as_deref() {
                    format!("Error: {error}")
                } else if let Some(status) = model.ui.update_check_status.as_deref() {
                    status.to_owned()
                } else if settings.auto_check_updates {
                    "Activada".to_owned()
                } else {
                    "Desactivada".to_owned()
                },
                toggle: Some(settings.auto_check_updates),
            },
            SettingRow {
                id: 118,
                title: "Guardar letra junto al audio",
                description: "Crea un archivo .lrc al obtener una letra remota.",
                value: if settings.save_lyrics_to_lrc {
                    "Activado"
                } else {
                    "Desactivado"
                }
                .to_owned(),
                toggle: Some(settings.save_lyrics_to_lrc),
            },
            SettingRow {
                id: 119,
                title: "Reparación local de tiempos",
                description: "Permite corregir la sincronía con el motor local.",
                value: if settings.local_lyrics_repair {
                    "Activada"
                } else {
                    "Desactivada"
                }
                .to_owned(),
                toggle: Some(settings.local_lyrics_repair),
            },
            SettingRow {
                id: 120,
                title: "Heurística karaoke",
                description: "Estima tiempos por palabra cuando faltan en la letra.",
                value: if settings.karaoke_heuristic {
                    "Activada"
                } else {
                    "Desactivada"
                }
                .to_owned(),
                toggle: Some(settings.karaoke_heuristic),
            },
            SettingRow {
                id: 121,
                title: "Añadir carpeta de música",
                description: "Abre el selector nativo y escanea la carpeta elegida.",
                value: format!("{} carpetas", model.ui.library_folder_count),
                toggle: None,
            },
            SettingRow {
                id: 122,
                title: "Escanear biblioteca",
                description: if model.ui.library_scan_active {
                    "Escaneo en curso; pulsa para cancelarlo."
                } else {
                    "Indexa las carpetas configuradas sin salir de la aplicación."
                },
                value: if model.ui.library_scan_active {
                    if model.ui.library_scan_status.is_empty() {
                        "Escaneando…".to_owned()
                    } else {
                        model.ui.library_scan_status.clone()
                    }
                } else {
                    "Iniciar".to_owned()
                },
                toggle: None,
            },
            SettingRow {
                id: 123,
                title: "Modelo de voz",
                description: "Whisper para transcribir o alinear letras desde el audio.",
                value: model
                    .local_align_status
                    .and_then(|status| status.whisper_models.iter().find(|row| row.selected))
                    .map(|row| {
                        if row.label.to_ascii_lowercase().starts_with("whisper") {
                            row.label.clone()
                        } else {
                            format!("Whisper {}", row.label)
                        }
                    })
                    .unwrap_or_else(|| {
                        if settings.whisper_model_id.is_empty() {
                            "Whisper automático".to_owned()
                        } else {
                            settings.whisper_model_id.clone()
                        }
                    }),
                toggle: None,
            },
            SettingRow {
                id: 124,
                title: "Motor de letras local",
                description: "Genera y sincroniza letras con Whisper después de preparar el motor.",
                value: match model.local_align_status {
                    None => "Comprobando…".to_owned(),
                    Some(status) if !status.supported => "No disponible".to_owned(),
                    Some(status) if status.ready => "Listo".to_owned(),
                    Some(status)
                        if matches!(
                            status.state.to_ascii_lowercase().as_str(),
                            "downloading" | "extracting"
                        ) =>
                    {
                        if let Some(percent) = (status.downloaded_bytes.min(status.total_bytes)
                            * 100)
                            .checked_div(status.total_bytes)
                        {
                            let percent = percent as u32;
                            format!("Descargando {percent} %")
                        } else if status.state.eq_ignore_ascii_case("extracting") {
                            "Instalando archivos…".to_owned()
                        } else {
                            "Descargando…".to_owned()
                        }
                    }
                    Some(status) => status
                        .error
                        .clone()
                        .unwrap_or_else(|| "Sin descargar".to_owned()),
                },
                toggle: None,
            },
            SettingRow {
                id: 125,
                title: "Plan de transcripción",
                description: "Elige entre el modelo compacto, Whisper o la GPU disponible.",
                value: match settings.local_sync_plan {
                    ciacco_core::models::LocalSyncPlan::Lite => "Lite · compacto",
                    ciacco_core::models::LocalSyncPlan::Basic => "Básico · Whisper",
                    ciacco_core::models::LocalSyncPlan::Auto => "Automático",
                    ciacco_core::models::LocalSyncPlan::Medium => "Medio · GPU",
                }
                .to_owned(),
                toggle: None,
            },
            SettingRow {
                id: 126,
                title: "Buscar actualizaciones ahora",
                description: "Comprueba releases oficiales sin cambiar la preferencia automática.",
                value: if model.ui.update_check_busy {
                    "Comprobando…".to_owned()
                } else if let Some(error) = model.ui.update_check_error.as_deref() {
                    format!("Error: {error}")
                } else if let Some(status) = model.ui.update_check_status.as_deref() {
                    status.to_owned()
                } else if !settings.internet_enabled {
                    "Internet desactivado".to_owned()
                } else {
                    "Pulsa para comprobar".to_owned()
                },
                toggle: None,
            },
            SettingRow {
                id: 127,
                title: "Abrir página de la versión",
                description: "Abre la release publicada de la actualización disponible.",
                value: match (
                    model.ui.update_available_version.as_deref(),
                    model
                        .ui
                        .update_release_url
                        .as_deref()
                        .map(str::trim)
                        .filter(|url| !url.is_empty()),
                ) {
                    (Some(version), Some(url)) => format!("{version} · {url}"),
                    (Some(version), None) => format!("{version} · sin enlace"),
                    (None, _) => "Sin actualización disponible".to_owned(),
                },
                toggle: None,
            },
            SettingRow {
                id: 128,
                title: "Novedades de la versión",
                description: "Resumen publicado de la última actualización disponible.",
                value: release_notes_text(model.ui.update_release_notes.as_deref()),
                toggle: None,
            },
        ],
        _ => vec![
            SettingRow {
                id: 114,
                title: "Ciacco Desktop",
                description: "Interfaz nativa Rust con núcleo Ciacco v5.",
                value: format!("v{} · preview", env!("CARGO_PKG_VERSION")),
                toggle: None,
            },
            SettingRow {
                id: 115,
                title: "Núcleo",
                description: "Audio, biblioteca, cola y DSP compartidos con el escritorio.",
                value: format!("ciacco-core {}", ciacco_core::core_version()),
                toggle: None,
            },
            SettingRow {
                id: 116,
                title: "Perfil",
                description: "Los datos permanecen en el perfil local de Ciacco.",
                value: format!("{} pistas cargadas", model.library.track_count()),
                toggle: None,
            },
            SettingRow {
                id: 117,
                title: "Licencia",
                description: "Software libre publicado bajo licencia MIT.",
                value: "MIT".to_owned(),
                toggle: None,
            },
        ],
    }
}

#[derive(Clone, Copy)]
struct GroupSpec {
    heading: &'static str,
    rows: &'static [usize],
}

const PLAYBACK_GROUPS: [GroupSpec; 2] = [
    GroupSpec {
        heading: "Transiciones",
        rows: &[0, 1],
    },
    GroupSpec {
        heading: "Cola y análisis",
        rows: &[2, 3],
    },
];
const AUDIO_GROUPS: [GroupSpec; 2] = [
    GroupSpec {
        heading: "Salida y volumen",
        rows: &[0, 1],
    },
    GroupSpec {
        heading: "Modo ambiente y ReplayGain",
        rows: &[2, 3],
    },
];
const EQUALIZER_GROUPS: [GroupSpec; 2] = [
    GroupSpec {
        heading: "Ecualizador",
        rows: &[0, 1],
    },
    GroupSpec {
        heading: "Respuesta y dinámica",
        rows: &[2, 3],
    },
];
const NETWORK_GROUPS: [GroupSpec; 2] = [
    GroupSpec {
        heading: "Conexión",
        rows: &[0, 7, 8],
    },
    GroupSpec {
        heading: "Letras y actualizaciones",
        rows: &[1, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14],
    },
];
const ABOUT_GROUPS: [GroupSpec; 2] = [
    GroupSpec {
        heading: "Aplicación",
        rows: &[0, 2],
    },
    GroupSpec {
        heading: "Núcleo y licencia",
        rows: &[1, 3],
    },
];

fn group_specs(section: usize) -> &'static [GroupSpec; 2] {
    match section {
        1 => &PLAYBACK_GROUPS,
        2 => &AUDIO_GROUPS,
        3 => &EQUALIZER_GROUPS,
        4 => &NETWORK_GROUPS,
        _ => &ABOUT_GROUPS,
    }
}

fn group_for_section(section: usize) -> usize {
    match section {
        0 => 0,
        2 | 3 => 1,
        1 => 2,
        _ => 3,
    }
}

const SECTION_HINTS: [&str; 6] = [
    "Tema, color, luz y movimiento",
    "Transiciones, cola y fundido entre pistas",
    "Salida de audio, volumen y ReplayGain",
    "Perfil, graves y compresor multibanda",
    "Internet, letras, sincronización y actualizaciones",
    "Versión, núcleo, perfil y licencia",
];

const SECTION_TERMS: [&str; 6] = [
    "apariencia tema oscuro claro sistema color paleta album portada respaldo luz movimiento sinestesia lava rorschach lite",
    "reproduccion transiciones cola fundido crossfade gapless cortes infinita analisis mood similitud controles flotante",
    "audio volumen salida dispositivo altavoces auriculares replaygain sonoridad ambiente compensacion",
    "ecualizador eq perfil graves bandas compresor multibanda",
    "red privacidad internet permiso letras whisper lrc ttml karaoke transcripcion modelos sincronizacion lan qr android actualizaciones releases github",
    "acerca version nucleo perfil licencia mit informacion diagnostico lgpl",
];

fn normalize_search(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .map(|character| match character {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            _ => character,
        })
        .collect()
}

fn settings_matches(query: &str) -> Vec<usize> {
    let tokens: Vec<String> = normalize_search(query)
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let full = tokens.join(" ");
    let mut matches: Vec<(u8, usize)> = (0..CATEGORIES.len())
        .filter_map(|section| {
            let title = normalize_search(CATEGORIES[section]);
            let group = normalize_search(GROUPS[group_for_section(section)]);
            let haystack = normalize_search(&format!(
                "{} {} {} {}",
                CATEGORIES[section],
                GROUPS[group_for_section(section)],
                SECTION_HINTS[section],
                SECTION_TERMS[section]
            ));
            if !tokens.iter().all(|token| haystack.contains(token)) {
                return None;
            }
            let rank = if title == full {
                0
            } else if tokens.iter().all(|token| title.contains(token)) {
                1
            } else if tokens.iter().all(|token| group.contains(token)) {
                2
            } else {
                3
            };
            Some((rank, section))
        })
        .collect();
    matches.sort_unstable();
    matches.into_iter().map(|(_, section)| section).collect()
}

const PAGE_MAX_WIDTH: f32 = 1240.0;
const HEADER_TOP: f32 = 17.0;
const HEADER_HEIGHT: f32 = 38.0;
const TAB_TOP: f32 = 62.0;
const TAB_HEIGHT: f32 = 40.0;
const TAB_GAP: f32 = 8.0;
const CONTENT_GAP: f32 = 16.0;
const SUB_TAB_HEIGHT: f32 = 34.0;
const SECTION_HEADING_HEIGHT: f32 = 30.0;
const SECTION_HEADING_GAP: f32 = 12.0;
const APPEARANCE_THEME_ROW_HEIGHT: f32 = 52.0;
const APPEARANCE_PALETTE_ROW_HEIGHT: f32 = 63.0;
const APPEARANCE_ALBUM_ROW_HEIGHT: f32 = 63.0;
const APPEARANCE_FALLBACK_ROW_HEIGHT: f32 = 63.0;
const APPEARANCE_ROW_GAP: f32 = 6.0;
const APPEARANCE_CUSTOM_ROW_HEIGHT: f32 = 48.0;
const APPEARANCE_HEX_ROW_HEIGHT: f32 = 52.0;
const APPEARANCE_HEX_EDITOR_HEIGHT: f32 = APPEARANCE_HEX_ROW_HEIGHT * 2.0;
const HEX_FIELD_WIDTH: f32 = 112.0;
const HEX_FIELD_HEIGHT: f32 = 32.0;
const APPEARANCE_PREVIEW_HEIGHT: f32 = 40.0;
const APPEARANCE_MOTION_GAP: f32 = 24.0;
const MOTION_HEADING_HEIGHT: f32 = 32.0;
const MOTION_PREVIEW_HEIGHT: f32 = 108.0;
const MOTION_PREVIEW_HEIGHT_WIDE: f32 = 132.0;
const MOTION_STYLE_ROW_HEIGHT: f32 = 38.0;
const MOTION_STYLE_GAP: f32 = 5.0;
const MOTION_CHILD_GAP: f32 = 10.0;
const MOTION_INTENSITY_ROW_HEIGHT: f32 = 50.0;
const MOTION_TOGGLE_ROW_HEIGHT: f32 = 60.0;
const SMALL_ACTION_HEIGHT: f32 = 28.0;
const MOTION_STYLES: [(&str, &str); 3] = [
    ("Sinestesia", "bokeh"),
    ("Lava", "lava"),
    ("Rorschach", "rorschach"),
];
const MOTION_INTENSITIES: [(&str, &str); 3] = [
    ("Apagado", "off"),
    ("Sutil", "subtle"),
    ("Intenso", "intense"),
];
const PREFERENCE_ROW_HEIGHT: f32 = 64.0;
const RELEASE_NOTES_FONT_SIZE: f32 = 12.0;
const RELEASE_NOTES_LINE_HEIGHT: f32 = 16.0;
const RELEASE_NOTES_TOP: f32 = 54.0;
const RELEASE_NOTES_BOTTOM_PADDING: f32 = 10.0;
const RELEASE_NOTES_NOTICE_FONT_SIZE: f32 = 11.0;
const RELEASE_NOTES_NOTICE_HEIGHT: f32 = 18.0;
const RELEASE_NOTES_MAX_LINES: usize = 6;
const RELEASE_NOTES_MANUAL_NOTICE: &str =
    "Instalación manual: descarga el instalador desde la página de la versión.";
const SETTINGS_ERROR_MAX_WIDTH: f32 = 720.0;
const SETTINGS_ERROR_MARGIN: f32 = 12.0;
const SETTINGS_ERROR_PADDING_X: f32 = 14.0;
const SETTINGS_ERROR_PADDING_Y: f32 = 10.0;
const SETTINGS_ERROR_FONT_SIZE: f32 = 12.0;
const SETTINGS_ERROR_LINE_HEIGHT: f32 = 16.0;
const SETTINGS_ERROR_TEXT_GAP: f32 = 8.0;
const SETTINGS_ERROR_BUTTON_HEIGHT: f32 = 28.0;
const SETTINGS_ERROR_BUTTON_GAP: f32 = 8.0;
const SETTINGS_ERROR_DISMISS_WIDTH: f32 = 76.0;
const SETTINGS_ERROR_RETRY_WIDTH: f32 = 102.0;
const SETTINGS_ERROR_MAX_LINES: usize = 6;
const CARD_PADDING: f32 = 16.0;
const CARD_SIDE_PADDING: f32 = 18.0;
const CARD_HEADING_HEIGHT: f32 = 24.0;
const CARD_HEADING_GAP: f32 = 10.0;
const CARD_BOTTOM_PADDING: f32 = 10.0;
const CARD_GAP: f32 = 20.0;
const CONTENT_BOTTOM_PADDING: f32 = 36.0;
const TOGGLE_WIDTH: f32 = 44.0;
const TOGGLE_HEIGHT: f32 = 26.0;
const SWATCH_TARGET: f32 = 30.0;
const SWATCH_SIZE: f32 = 22.0;
const SWATCH_GAP: f32 = 2.0;
const THEME_CONTROL_HEIGHT: f32 = 38.0;

struct TabGeometry {
    index: usize,
    rect: Rect,
}

struct ChoiceGeometry {
    id: usize,
    rect: Rect,
}

struct AppearanceGeometry {
    theme_heading: Rect,
    jump_motion: Option<Rect>,
    theme_row: Rect,
    theme_choices: Vec<ChoiceGeometry>,
    palette_row: Rect,
    palette_choices: Vec<ChoiceGeometry>,
    album_row: Rect,
    album_toggle: ChoiceGeometry,
    fallback_row: Rect,
    fallback_choices: Vec<ChoiceGeometry>,
    custom_row: Rect,
    custom_hex: Option<CustomHexGeometry>,
    preview: Rect,
    motion_heading: Rect,
    motion_preview: Rect,
    jump_theme: Option<Rect>,
    style_choices: Vec<ChoiceGeometry>,
    intensity_row: Rect,
    intensity_choices: Vec<ChoiceGeometry>,
    lite_row: Rect,
    lite_toggle: ChoiceGeometry,
    reduced_row: Rect,
    reduced_toggle: ChoiceGeometry,
}

struct CustomHexGeometry {
    accent_row: Rect,
    accent_field: Rect,
    accent_apply: Rect,
    fallback_row: Rect,
    fallback_field: Rect,
    fallback_apply: Rect,
}

struct SyncAdvancedGeometry {
    rect: Rect,
    port_field: Rect,
    port_apply: Rect,
    profile_choices: Vec<ChoiceGeometry>,
}

struct SyncPairingGeometry {
    rect: Rect,
    qr: Rect,
    details: Rect,
    wan_qr: Option<Rect>,
    copy_url: Option<Rect>,
    copy_token: Option<Rect>,
    copy_wan: Option<Rect>,
}

struct SyncGeometry {
    card: Rect,
    header: Rect,
    description: Rect,
    toggle: Rect,
    reveal: Option<Rect>,
    advanced_toggle: Rect,
    advanced: Option<SyncAdvancedGeometry>,
    pairing: Option<SyncPairingGeometry>,
}

struct RowGeometry {
    row_index: usize,
    id: usize,
    rect: Rect,
}

struct GroupGeometry {
    bounds: Rect,
    heading: Rect,
    rows: Vec<RowGeometry>,
}

struct SettingsGeometry {
    left: f32,
    width: f32,
    back: Rect,
    title: Rect,
    search: Rect,
    group_tabs: Vec<TabGeometry>,
    sub_tabs: Vec<TabGeometry>,
    navigation_bottom: f32,
    content_clip: Rect,
    appearance: Option<AppearanceGeometry>,
    sync: Option<SyncGeometry>,
    groups: Vec<GroupGeometry>,
    search_heading: Option<Rect>,
    search_hint: Option<Rect>,
    search_results: Vec<(usize, Rect)>,
    content_height: f32,
}

fn page_metrics(stage: Rect) -> (f32, f32) {
    let padding = if stage.w < 720.0 {
        16.0
    } else {
        (stage.w * 0.035).round().clamp(16.0, 60.0)
    };
    let inset = padding.max((stage.w - PAGE_MAX_WIDTH) * 0.5);
    let width = (stage.w - inset * 2.0).max(0.0);
    (stage.x + inset, width)
}

fn group_height(row_heights: &[f32]) -> f32 {
    CARD_PADDING
        + CARD_HEADING_HEIGHT
        + CARD_HEADING_GAP
        + row_heights.iter().sum::<f32>()
        + CARD_BOTTOM_PADDING
}

fn approx_char_width(character: char) -> f32 {
    if character.is_uppercase() {
        0.68
    } else {
        match character {
            'i' | 'l' | 'í' | 'ì' | '!' | '|' | '\'' => 0.27,
            'm' | 'w' => 0.86,
            'r' => 0.42,
            't' | 'f' => 0.40,
            ' ' | '.' | ',' | ':' | ';' | '·' | '—' | '-' => 0.30,
            '0'..='9' => 0.58,
            _ => 0.52,
        }
    }
}

fn approx_text_width(value: &str, size: f32) -> f32 {
    value.chars().map(approx_char_width).sum::<f32>() * size
}

fn settings_row_enabled(
    id: usize,
    internet_enabled: bool,
    update_check_busy: bool,
    update_available_version: Option<&str>,
    update_release_url: Option<&str>,
) -> bool {
    match id {
        126 => internet_enabled && !update_check_busy,
        127 => {
            update_available_version.is_some()
                && update_release_url.is_some_and(|url| !url.trim().is_empty())
        }
        _ => true,
    }
}

fn row_enabled(model: &ViewModel<'_>, id: usize) -> bool {
    settings_row_enabled(
        id,
        model.settings.internet_enabled,
        model.ui.update_check_busy,
        model.ui.update_available_version.as_deref(),
        model.ui.update_release_url.as_deref(),
    )
}

fn row_action_enabled(model: &ViewModel<'_>, id: usize) -> bool {
    action_for(id).is_some() && row_enabled(model, id)
}

fn release_notes_text(notes: Option<&str>) -> String {
    let flat = notes
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if flat.is_empty() {
        "Sin notas publicadas".to_owned()
    } else {
        flat
    }
}

fn update_manual_install_notice(
    available_version: Option<&str>,
    release_url: Option<&str>,
    release_notes: Option<&str>,
) -> Option<&'static str> {
    let has_text = |value: Option<&str>| value.is_some_and(|text| !text.trim().is_empty());
    (has_text(available_version) || has_text(release_url) || has_text(release_notes))
        .then_some(RELEASE_NOTES_MANUAL_NOTICE)
}

fn manual_install_notice_for(model: &ViewModel<'_>) -> Option<&'static str> {
    update_manual_install_notice(
        model.ui.update_available_version.as_deref(),
        model.ui.update_release_url.as_deref(),
        model.ui.update_release_notes.as_deref(),
    )
}

fn ellipsize_to_width(text: &str, width: f32, size: f32) -> String {
    if approx_text_width(text, size) <= width {
        return text.to_owned();
    }
    let budget = (width - approx_text_width("…", size)).max(0.0);
    let mut result = String::new();
    let mut used = 0.0;
    for character in text.chars() {
        let advance = approx_char_width(character) * size;
        if used + advance > budget {
            break;
        }
        result.push(character);
        used += advance;
    }
    let mut trimmed = result.trim_end().to_owned();
    trimmed.push('…');
    trimmed
}

fn split_long_word(word: &str, width: f32, size: f32) -> (String, String) {
    let mut head = String::new();
    let mut used = 0.0;
    for (offset, character) in word.char_indices() {
        let advance = approx_char_width(character) * size;
        if !head.is_empty() && used + advance > width {
            return (head, word[offset..].to_owned());
        }
        head.push(character);
        used += advance;
    }
    (head, String::new())
}

fn wrap_text_lines(text: &str, width: f32, size: f32, max_lines: usize) -> Vec<String> {
    let width = width.max(1.0);
    let max_lines = max_lines.max(1);
    let mut pending: VecDeque<String> = text.split_whitespace().map(str::to_owned).collect();
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    while let Some(word) = pending.pop_front() {
        let candidate = if current.is_empty() {
            word.clone()
        } else {
            format!("{current} {word}")
        };
        if approx_text_width(&candidate, size) <= width {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(current);
            current = String::new();
            pending.push_front(word);
            if lines.len() == max_lines {
                let last = lines.pop().unwrap_or_default();
                let mut remainder = vec![last];
                remainder.extend(pending);
                lines.push(ellipsize_to_width(&remainder.join(" "), width, size));
                return lines;
            }
            continue;
        }
        let (head, tail) = split_long_word(&word, width, size);
        if tail.is_empty() {
            current = head;
        } else {
            lines.push(head);
            pending.push_front(tail);
            if lines.len() == max_lines {
                let last = lines.pop().unwrap_or_default();
                let mut remainder = vec![last];
                remainder.extend(pending);
                lines.push(ellipsize_to_width(&remainder.join(" "), width, size));
                return lines;
            }
        }
    }
    if !current.is_empty() {
        if lines.len() < max_lines {
            lines.push(current);
        } else {
            let last = lines.pop().unwrap_or_default();
            lines.push(ellipsize_to_width(
                &format!("{last} {current}"),
                width,
                size,
            ));
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn release_notes_lines(value: &str, width: f32) -> Vec<String> {
    let text = value.trim();
    let text = if text.is_empty() {
        "Sin notas publicadas"
    } else {
        text
    };
    wrap_text_lines(
        text,
        (width - 8.0).max(1.0),
        RELEASE_NOTES_FONT_SIZE,
        RELEASE_NOTES_MAX_LINES,
    )
}

fn release_notes_row_height(value: &str, width: f32, has_update: bool) -> f32 {
    let line_count = release_notes_lines(value, width).len() as f32;
    RELEASE_NOTES_TOP
        + line_count * RELEASE_NOTES_LINE_HEIGHT
        + if has_update {
            RELEASE_NOTES_NOTICE_HEIGHT
        } else {
            0.0
        }
        + RELEASE_NOTES_BOTTOM_PADDING
}

#[derive(Debug, PartialEq)]
struct SettingsErrorBannerGeometry {
    rect: Rect,
    message: Rect,
    retry: Option<Rect>,
    dismiss: Rect,
    lines: Vec<String>,
}

fn settings_error_banner_geometry(
    stage: Rect,
    error: &str,
    has_retry: bool,
) -> Option<SettingsErrorBannerGeometry> {
    let message = error.trim();
    if message.is_empty() || !stage.is_valid() {
        return None;
    }
    let available_width = stage.w - SETTINGS_ERROR_MARGIN * 2.0;
    let available_height = stage.h - SETTINGS_ERROR_MARGIN * 2.0;
    let width = available_width.min(SETTINGS_ERROR_MAX_WIDTH);
    let inner_width = width - SETTINGS_ERROR_PADDING_X * 2.0;
    let buttons_width = SETTINGS_ERROR_DISMISS_WIDTH
        + if has_retry {
            SETTINGS_ERROR_BUTTON_GAP + SETTINGS_ERROR_RETRY_WIDTH
        } else {
            0.0
        };
    if inner_width < buttons_width {
        return None;
    }
    let chrome_height =
        SETTINGS_ERROR_PADDING_Y * 2.0 + SETTINGS_ERROR_TEXT_GAP + SETTINGS_ERROR_BUTTON_HEIGHT;
    if available_height < chrome_height + SETTINGS_ERROR_LINE_HEIGHT {
        return None;
    }
    let max_lines = (((available_height - chrome_height) / SETTINGS_ERROR_LINE_HEIGHT).floor()
        as usize)
        .clamp(1, SETTINGS_ERROR_MAX_LINES);
    let lines = wrap_text_lines(message, inner_width, SETTINGS_ERROR_FONT_SIZE, max_lines);
    let message_height = lines.len() as f32 * SETTINGS_ERROR_LINE_HEIGHT;
    let height = chrome_height + message_height;
    let rect = Rect {
        x: stage.x + (stage.w - width) * 0.5,
        y: stage.bottom() - SETTINGS_ERROR_MARGIN - height,
        w: width,
        h: height,
    };
    if !rect.is_within(stage) {
        return None;
    }
    let message_rect = Rect {
        x: rect.x + SETTINGS_ERROR_PADDING_X,
        y: rect.y + SETTINGS_ERROR_PADDING_Y,
        w: inner_width,
        h: message_height,
    };
    let buttons_y = message_rect.bottom() + SETTINGS_ERROR_TEXT_GAP;
    let dismiss = Rect {
        x: rect.right() - SETTINGS_ERROR_PADDING_X - SETTINGS_ERROR_DISMISS_WIDTH,
        y: buttons_y,
        w: SETTINGS_ERROR_DISMISS_WIDTH,
        h: SETTINGS_ERROR_BUTTON_HEIGHT,
    };
    let retry = has_retry.then(|| Rect {
        x: dismiss.x - SETTINGS_ERROR_BUTTON_GAP - SETTINGS_ERROR_RETRY_WIDTH,
        y: buttons_y,
        w: SETTINGS_ERROR_RETRY_WIDTH,
        h: SETTINGS_ERROR_BUTTON_HEIGHT,
    });
    Some(SettingsErrorBannerGeometry {
        rect,
        message: message_rect,
        retry,
        dismiss,
        lines,
    })
}

fn setting_row_height(row: &SettingRow, width: f32, has_update: bool) -> f32 {
    if row.id == 128 {
        release_notes_row_height(&row.value, width, has_update)
    } else {
        PREFERENCE_ROW_HEIGHT
    }
}

fn small_action_width(label: &str) -> f32 {
    // `ActionButton.qml` small: caption width plus 8 dp padding each side.
    approx_text_width(label, 12.0) + 16.0
}

fn appearance_geometry(
    model: &ViewModel<'_>,
    left: f32,
    width: f32,
    content_top: f32,
) -> (AppearanceGeometry, f32) {
    let stage = model.layout.stage;
    let scroll = model.scroll.stage;
    let paired = width >= 1020.0;
    // `SettingsView.qml` lays panels inside `Grid { width: content.width - 8 }`.
    // The 8 dp gutter is visible against the header, which keeps full width.
    let width = (width - 8.0).max(0.0);
    let gutter = if paired {
        (stage.w * 0.022).round().min(34.0)
    } else {
        0.0
    };
    let column_w = if paired {
        ((width - gutter) * 0.5).max(0.0)
    } else {
        width
    };
    let left_top = content_top - scroll;
    let theme_heading = Rect {
        x: left,
        y: left_top,
        w: column_w,
        h: SECTION_HEADING_HEIGHT,
    };
    let theme_row = Rect {
        x: left,
        y: theme_heading.bottom() + SECTION_HEADING_GAP,
        w: column_w,
        h: APPEARANCE_THEME_ROW_HEIGHT,
    };
    let palette_row = Rect {
        x: left,
        y: theme_row.bottom(),
        w: column_w,
        h: APPEARANCE_PALETTE_ROW_HEIGHT,
    };
    let album_row = Rect {
        x: left,
        y: palette_row.bottom(),
        w: column_w,
        h: APPEARANCE_ALBUM_ROW_HEIGHT,
    };
    let fallback_row = Rect {
        x: left,
        y: album_row.bottom(),
        w: column_w,
        h: APPEARANCE_FALLBACK_ROW_HEIGHT,
    };
    let custom_row = Rect {
        x: left,
        y: fallback_row.bottom() + APPEARANCE_ROW_GAP,
        w: column_w,
        h: APPEARANCE_CUSTOM_ROW_HEIGHT,
    };
    let custom_open = model.ui.settings_colors_open;
    let editor_top = custom_row.bottom() + APPEARANCE_ROW_GAP;
    let hex_controls = |row: Rect, label: &str| {
        let apply_w = small_action_width(label);
        let apply = Rect {
            x: row.right() - apply_w,
            y: row.y + (APPEARANCE_HEX_ROW_HEIGHT - HEX_FIELD_HEIGHT) * 0.5,
            w: apply_w,
            h: SMALL_ACTION_HEIGHT,
        };
        let field = Rect {
            x: apply.x - 8.0 - HEX_FIELD_WIDTH,
            y: row.y + (APPEARANCE_HEX_ROW_HEIGHT - HEX_FIELD_HEIGHT) * 0.5,
            w: HEX_FIELD_WIDTH,
            h: HEX_FIELD_HEIGHT,
        };
        (field, apply)
    };
    let custom_hex = custom_open.then(|| {
        let accent_row = Rect {
            x: left,
            y: editor_top,
            w: column_w,
            h: APPEARANCE_HEX_ROW_HEIGHT,
        };
        let fallback_row = Rect {
            y: accent_row.bottom(),
            ..accent_row
        };
        let (accent_field, accent_apply) = hex_controls(accent_row, "Aplicar acento");
        let (fallback_field, fallback_apply) = hex_controls(fallback_row, "Aplicar respaldo");
        CustomHexGeometry {
            accent_row,
            accent_field,
            accent_apply,
            fallback_row,
            fallback_field,
            fallback_apply,
        }
    });
    let preview_y = if custom_open {
        editor_top + APPEARANCE_HEX_EDITOR_HEIGHT + APPEARANCE_ROW_GAP
    } else {
        custom_row.bottom() + APPEARANCE_ROW_GAP
    };
    let preview = Rect {
        x: left,
        y: preview_y,
        w: column_w,
        h: APPEARANCE_PREVIEW_HEIGHT,
    };
    let left_height = (preview.bottom() - left_top).max(0.0);

    let right_x = if paired {
        left + column_w + gutter
    } else {
        left
    };
    let right_top = if paired {
        left_top
    } else {
        left_top + left_height + APPEARANCE_MOTION_GAP
    };
    let motion_heading = Rect {
        x: right_x,
        y: right_top,
        w: column_w,
        h: MOTION_HEADING_HEIGHT,
    };
    let motion_preview_height = if paired {
        MOTION_PREVIEW_HEIGHT_WIDE
    } else {
        MOTION_PREVIEW_HEIGHT
    };
    let (motion_preview, style_top) = if paired {
        let preview = Rect {
            x: right_x,
            y: motion_heading.bottom() + MOTION_CHILD_GAP,
            w: column_w,
            h: motion_preview_height,
        };
        (preview, preview.bottom() + MOTION_CHILD_GAP)
    } else {
        (
            Rect {
                x: right_x,
                y: 0.0,
                w: column_w,
                h: motion_preview_height,
            },
            motion_heading.bottom() + MOTION_CHILD_GAP,
        )
    };
    let jump_motion = if paired {
        None
    } else {
        let w = small_action_width("Ir a Luz y movimiento");
        Some(Rect {
            x: theme_heading.right() - w,
            y: theme_heading.y + (theme_heading.h - SMALL_ACTION_HEIGHT) * 0.5,
            w,
            h: SMALL_ACTION_HEIGHT,
        })
    };
    let jump_theme = if paired {
        None
    } else {
        let w = small_action_width("Volver a Tema y color");
        Some(Rect {
            x: motion_heading.right() - w,
            y: motion_heading.y + (motion_heading.h - SMALL_ACTION_HEIGHT) * 0.5,
            w,
            h: SMALL_ACTION_HEIGHT,
        })
    };
    let style_row = Rect {
        x: right_x,
        y: style_top,
        w: column_w,
        h: MOTION_STYLE_ROW_HEIGHT,
    };
    let style_width = ((style_row.w - 2.0 * MOTION_STYLE_GAP) / 3.0).max(0.0);
    let style_choices = (0..3)
        .map(|index| ChoiceGeometry {
            id: 240 + index,
            rect: Rect {
                x: style_row.x + index as f32 * (style_width + MOTION_STYLE_GAP),
                y: style_row.y,
                w: style_width,
                h: style_row.h,
            },
        })
        .collect();
    let intensity_row = Rect {
        x: right_x,
        y: style_row.bottom() + MOTION_CHILD_GAP,
        w: column_w,
        h: MOTION_INTENSITY_ROW_HEIGHT,
    };
    let intensity_widths: Vec<f32> = MOTION_INTENSITIES
        .iter()
        .map(|(label, _)| small_action_width(label))
        .collect();
    let intensity_gap = 4.0;
    let intensity_total: f32 = intensity_widths.iter().sum::<f32>()
        + intensity_gap * (intensity_widths.len().saturating_sub(1)) as f32;
    let mut intensity_x = intensity_row.right() - intensity_total;
    let intensity_y = intensity_row.y + (intensity_row.h - SMALL_ACTION_HEIGHT) * 0.5;
    let mut intensity_choices = Vec::with_capacity(3);
    for (index, width) in intensity_widths.into_iter().enumerate() {
        intensity_choices.push(ChoiceGeometry {
            id: 250 + index,
            rect: Rect {
                x: intensity_x,
                y: intensity_y,
                w: width,
                h: SMALL_ACTION_HEIGHT,
            },
        });
        intensity_x += width + intensity_gap;
    }
    let motion_preview = if paired {
        motion_preview
    } else {
        Rect {
            y: intensity_row.bottom() + MOTION_CHILD_GAP,
            ..motion_preview
        }
    };
    let lite_top = if paired {
        intensity_row.bottom()
    } else {
        motion_preview.bottom()
    };
    let lite_row = Rect {
        x: right_x,
        y: lite_top + MOTION_CHILD_GAP,
        w: column_w,
        h: MOTION_TOGGLE_ROW_HEIGHT,
    };
    let lite_toggle = ChoiceGeometry {
        id: 100,
        rect: Rect {
            x: lite_row.right() - TOGGLE_WIDTH,
            y: lite_row.y + (lite_row.h - TOGGLE_HEIGHT) * 0.5,
            w: TOGGLE_WIDTH,
            h: TOGGLE_HEIGHT,
        },
    };
    let reduced_row = Rect {
        x: right_x,
        y: lite_row.bottom() + MOTION_CHILD_GAP,
        w: column_w,
        h: MOTION_TOGGLE_ROW_HEIGHT,
    };
    let right_height = (reduced_row.bottom() - right_top).max(0.0);

    let theme_control_w = theme_row.w.min(348.0);
    let theme_choice_w = ((theme_control_w - 2.0 * 8.0) / 3.0).max(0.0);
    let theme_y = theme_row.y + (theme_row.h - THEME_CONTROL_HEIGHT) * 0.5;
    let theme_choices = (0..3)
        .map(|index| ChoiceGeometry {
            id: 200 + index,
            rect: Rect {
                x: theme_row.right() - theme_control_w + index as f32 * (theme_choice_w + 8.0),
                y: theme_y,
                w: theme_choice_w,
                h: THEME_CONTROL_HEIGHT,
            },
        })
        .collect();

    let swatches_w = 8.0 * SWATCH_TARGET + 7.0 * SWATCH_GAP;
    let palette_y = palette_row.y + (palette_row.h - SWATCH_TARGET) * 0.5;
    let palette_choices = (0..8)
        .map(|index| ChoiceGeometry {
            id: 210 + index,
            rect: Rect {
                x: palette_row.right() - swatches_w + index as f32 * (SWATCH_TARGET + SWATCH_GAP),
                y: palette_y,
                w: SWATCH_TARGET,
                h: SWATCH_TARGET,
            },
        })
        .collect();
    let album_toggle = ChoiceGeometry {
        id: 220,
        rect: Rect {
            x: album_row.right() - TOGGLE_WIDTH,
            y: album_row.y + (album_row.h - TOGGLE_HEIGHT) * 0.5,
            w: TOGGLE_WIDTH,
            h: TOGGLE_HEIGHT,
        },
    };
    let fallback_y = fallback_row.y + (fallback_row.h - SWATCH_TARGET) * 0.5;
    let fallback_choices = (0..8)
        .map(|index| ChoiceGeometry {
            id: 230 + index,
            rect: Rect {
                x: fallback_row.right() - swatches_w + index as f32 * (SWATCH_TARGET + SWATCH_GAP),
                y: fallback_y,
                w: SWATCH_TARGET,
                h: SWATCH_TARGET,
            },
        })
        .collect();
    let reduced_toggle = ChoiceGeometry {
        id: 1,
        rect: Rect {
            x: reduced_row.right() - TOGGLE_WIDTH,
            y: reduced_row.y + (reduced_row.h - TOGGLE_HEIGHT) * 0.5,
            w: TOGGLE_WIDTH,
            h: TOGGLE_HEIGHT,
        },
    };
    let body_height = if paired {
        left_height.max(right_height)
    } else {
        left_height + APPEARANCE_MOTION_GAP + right_height
    };
    (
        AppearanceGeometry {
            theme_heading,
            jump_motion,
            theme_row,
            theme_choices,
            palette_row,
            palette_choices,
            album_row,
            album_toggle,
            fallback_row,
            fallback_choices,
            custom_row,
            custom_hex,
            preview,
            motion_heading,
            motion_preview,
            jump_theme,
            style_choices,
            intensity_row,
            intensity_choices,
            lite_row,
            lite_toggle,
            reduced_row,
            reduced_toggle,
        },
        body_height,
    )
}

fn sync_geometry(model: &ViewModel<'_>, left: f32, width: f32, top: f32) -> SyncGeometry {
    let pad = 18.0;
    let inner_w = (width - pad * 2.0).max(1.0);
    let running = model.ui.sync_server_running
        || model
            .ui
            .sync_server_info
            .as_ref()
            .is_some_and(|info| info.running);
    let info = model
        .ui
        .sync_server_info
        .as_ref()
        .filter(|info| info.running);
    let has_url = info
        .and_then(|info| info.url.as_deref())
        .is_some_and(|url| !url.trim().is_empty());
    let token = info
        .and_then(|info| info.token.as_deref())
        .or_else(|| Some(model.settings.sync_token.as_str()))
        .filter(|token| !token.trim().is_empty())
        .is_some();
    let has_qr = info
        .and_then(|info| info.qr_svg.as_deref())
        .is_some_and(|qr| !qr.trim().is_empty());
    let has_wan = info
        .and_then(|info| info.wan_url.as_deref())
        .is_some_and(|url| !url.trim().is_empty());
    let has_wan_qr = info
        .and_then(|info| info.wan_qr_svg.as_deref())
        .is_some_and(|qr| !qr.trim().is_empty());
    let can_pair = running
        || has_url
        || token
        || has_qr
        || model.settings.sync_enabled
        || model.ui.sync_server_busy.is_some();

    let toggle = Rect {
        x: left + width - pad - 118.0,
        y: top + pad,
        w: 118.0,
        h: 32.0,
    };
    let header = Rect {
        x: left + pad,
        y: top + pad,
        w: (toggle.x - 12.0 - (left + pad)).max(1.0),
        h: 28.0,
    };
    let description = Rect {
        x: left + pad,
        y: header.bottom(),
        w: inner_w,
        h: 20.0,
    };
    let actions_y = description.bottom() + 10.0;
    let reveal = can_pair.then(|| Rect {
        x: left + pad,
        y: actions_y,
        w: 146.0,
        h: 32.0,
    });
    let advanced_toggle = Rect {
        x: reveal.map(|rect| rect.right() + 8.0).unwrap_or(left + pad),
        y: actions_y,
        w: 122.0,
        h: 32.0,
    };
    let mut cursor = actions_y + 32.0;

    let advanced = model.ui.sync_advanced_open.then(|| {
        let rect = Rect {
            x: left + pad,
            y: cursor + 10.0,
            w: inner_w,
            h: 110.0,
        };
        cursor = rect.bottom();
        let port_field = Rect {
            x: rect.x + 14.0,
            y: rect.y + 32.0,
            w: 108.0,
            h: 32.0,
        };
        let port_apply = Rect {
            x: port_field.right() + 8.0,
            y: port_field.y,
            w: 112.0,
            h: 32.0,
        };
        let choice_y = rect.y + 74.0;
        let choice_w = 92.0;
        let profile_x =
            (rect.x + 126.0).min((rect.right() - 14.0 - (choice_w * 3.0 + 8.0)).max(rect.x + 14.0));
        let profile_choices = (0..3)
            .map(|index| ChoiceGeometry {
                id: 134 + index,
                rect: Rect {
                    x: profile_x + index as f32 * (choice_w + 4.0),
                    y: choice_y,
                    w: choice_w,
                    h: 28.0,
                },
            })
            .collect();
        SyncAdvancedGeometry {
            rect,
            port_field,
            port_apply,
            profile_choices,
        }
    });

    let pairing = (model.ui.sync_pairing_visible && can_pair).then(|| {
        let rect = Rect {
            x: left + pad,
            y: cursor + 10.0,
            w: inner_w,
            h: 176.0,
        };
        cursor = rect.bottom();
        let qr = Rect {
            x: rect.x + 10.0,
            y: rect.y + 10.0,
            w: 156.0,
            h: 156.0,
        };
        let wan_available = has_wan || has_wan_qr;
        let wan_qr = wan_available.then_some(Rect {
            x: rect.right() - 12.0 - 84.0,
            y: rect.y + 10.0,
            w: 84.0,
            h: 84.0,
        });
        let details_right = wan_qr
            .map(|wan| wan.x - 12.0)
            .unwrap_or(rect.right() - 16.0);
        let details = Rect {
            x: qr.right() + 18.0,
            y: rect.y + 12.0,
            w: (details_right - (qr.right() + 18.0)).max(1.0),
            h: 152.0,
        };
        let button_x = details.right() - 108.0;
        SyncPairingGeometry {
            rect,
            qr,
            details,
            wan_qr,
            copy_url: has_url.then_some(Rect {
                x: button_x,
                y: details.y + 8.0,
                w: 108.0,
                h: 28.0,
            }),
            copy_token: token.then_some(Rect {
                x: button_x,
                y: details.y + 50.0,
                w: 108.0,
                h: 28.0,
            }),
            copy_wan: has_wan.then_some(Rect {
                x: wan_qr.map(|wan| wan.x).unwrap_or(button_x),
                y: rect.y + 104.0,
                w: if wan_qr.is_some() { 84.0 } else { 108.0 },
                h: 28.0,
            }),
        }
    });

    SyncGeometry {
        card: Rect {
            x: left,
            y: top,
            w: width,
            h: (cursor + pad - top).max(108.0),
        },
        header,
        description,
        toggle,
        reveal,
        advanced_toggle,
        advanced,
        pairing,
    }
}

fn geometry(model: &ViewModel<'_>) -> SettingsGeometry {
    let stage = model.layout.stage;
    let (left, width) = page_metrics(stage);
    let search_w = (width * 0.43)
        .clamp(170.0, 330.0)
        .min((width - 150.0).max(1.0));
    let search = Rect {
        x: left + width - search_w,
        y: stage.y + HEADER_TOP,
        w: search_w,
        h: HEADER_HEIGHT,
    };
    let back = Rect {
        x: left - 2.0,
        y: stage.y + HEADER_TOP,
        w: 36.0,
        h: HEADER_HEIGHT,
    };
    let title = Rect {
        x: left + 34.0,
        y: stage.y + HEADER_TOP,
        w: (search.x - 10.0 - (left + 34.0)).max(1.0),
        h: HEADER_HEIGHT,
    };
    let finding = !model.ui.settings_query.trim().is_empty();
    let group_tab_w = ((width - TAB_GAP * 3.0) / 4.0).floor().max(1.0);
    let group_tabs_top = stage.y + TAB_TOP;
    let group_tabs = (0..4)
        .map(|index| TabGeometry {
            index,
            rect: Rect {
                x: left + index as f32 * (group_tab_w + TAB_GAP),
                y: group_tabs_top,
                w: group_tab_w,
                h: TAB_HEIGHT,
            },
        })
        .collect::<Vec<_>>();
    let tabs_bottom = group_tabs_top + TAB_HEIGHT;
    let section = model.ui.settings_section.min(CATEGORIES.len() - 1);
    let active_group = group_for_section(section);
    let members = GROUP_SECTIONS[active_group];
    let sub_tabs = if members.len() > 1 && !finding {
        let gap = 8.0;
        let sub_w =
            ((width - gap * (members.len() - 1) as f32) / members.len() as f32).clamp(1.0, 180.0);
        members
            .iter()
            .enumerate()
            .map(|(position, &member)| TabGeometry {
                index: member,
                rect: Rect {
                    x: left + position as f32 * (sub_w + gap),
                    y: tabs_bottom + 10.0,
                    w: sub_w,
                    h: SUB_TAB_HEIGHT,
                },
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let navigation_bottom = sub_tabs.last().map_or(tabs_bottom, |tab| tab.rect.bottom());
    let content_top = navigation_bottom + CONTENT_GAP;
    let content_clip = Rect {
        x: stage.x,
        y: content_top,
        w: stage.w,
        h: (stage.bottom() - content_top).max(0.0),
    };

    if finding {
        let result_w = (width - 12.0).clamp(1.0, 740.0);
        let search_heading = Rect {
            x: left,
            y: content_top,
            w: result_w,
            h: SECTION_HEADING_HEIGHT,
        };
        let matches = settings_matches(&model.ui.settings_query);
        if matches.is_empty() {
            let search_hint = Rect {
                x: left,
                y: search_heading.bottom() + 6.0,
                w: result_w,
                h: 24.0,
            };
            return SettingsGeometry {
                left,
                width,
                back,
                title,
                search,
                group_tabs,
                sub_tabs,
                navigation_bottom,
                content_clip,
                appearance: None,
                sync: None,
                groups: Vec::new(),
                search_heading: Some(search_heading),
                search_hint: Some(search_hint),
                search_results: Vec::new(),
                content_height: (search_hint.bottom() + 24.0 - stage.y).max(0.0),
            };
        }
        let mut search_results = Vec::with_capacity(matches.len());
        let mut y = search_heading.bottom() + 8.0;
        for section in matches {
            search_results.push((
                section,
                Rect {
                    x: left,
                    y,
                    w: result_w,
                    h: 58.0,
                },
            ));
            y += 58.0 + 7.0;
        }
        let last_bottom = y - 7.0;
        return SettingsGeometry {
            left,
            width,
            back,
            title,
            search,
            group_tabs,
            sub_tabs,
            navigation_bottom,
            content_clip,
            appearance: None,
            sync: None,
            groups: Vec::new(),
            search_heading: Some(search_heading),
            search_hint: None,
            search_results,
            content_height: (last_bottom + 20.0 - stage.y).max(0.0),
        };
    }

    if section == 0 {
        let (appearance, body_height) = appearance_geometry(model, left, width, content_top);
        return SettingsGeometry {
            left,
            width,
            back,
            title,
            search,
            group_tabs,
            sub_tabs,
            navigation_bottom,
            content_clip,
            appearance: Some(appearance),
            sync: None,
            groups: Vec::new(),
            search_heading: None,
            search_hint: None,
            search_results: Vec::new(),
            content_height: (content_top - stage.y) + body_height + CONTENT_BOTTOM_PADDING,
        };
    }

    let specs = rows(model);
    let section_specs = group_specs(section);
    let row_w = (width - CARD_SIDE_PADDING * 2.0).max(0.0);
    let has_update = manual_install_notice_for(model).is_some();
    let row_heights = specs
        .iter()
        .map(|row| setting_row_height(row, row_w, has_update))
        .collect::<Vec<_>>();
    let heights = [0usize, 1].map(|side| {
        let side_heights = section_specs[side]
            .rows
            .iter()
            .filter_map(|row_index| row_heights.get(*row_index).copied())
            .collect::<Vec<_>>();
        group_height(&side_heights)
    });
    let scroll = model.scroll.stage;
    let sync = (section == 4).then(|| sync_geometry(model, left, width, content_top - scroll));
    let sync_gap = sync.as_ref().map_or(0.0, |sync| sync.card.h + CARD_GAP);
    let mut group_top = content_top - scroll + sync_gap;
    let mut groups = Vec::with_capacity(2);
    for side in 0..2 {
        let bounds = Rect {
            x: left,
            y: group_top,
            w: width,
            h: heights[side],
        };
        let heading = Rect {
            x: bounds.x + CARD_SIDE_PADDING,
            y: bounds.y + CARD_PADDING,
            w: (bounds.w - CARD_SIDE_PADDING * 2.0).max(0.0),
            h: CARD_HEADING_HEIGHT,
        };
        let first_row_y = bounds.y + CARD_PADDING + CARD_HEADING_HEIGHT + CARD_HEADING_GAP;
        let row_x = bounds.x + CARD_SIDE_PADDING;
        let mut row_rects = Vec::with_capacity(section_specs[side].rows.len());
        let mut row_y = first_row_y;
        for row_index in section_specs[side].rows.iter().copied() {
            let Some(row) = specs.get(row_index) else {
                continue;
            };
            let row_height = row_heights
                .get(row_index)
                .copied()
                .unwrap_or(PREFERENCE_ROW_HEIGHT);
            let rect = Rect {
                x: row_x,
                y: row_y,
                w: row_w,
                h: row_height,
            };
            row_y += row_height;
            row_rects.push(RowGeometry {
                row_index,
                id: row.id,
                rect,
            });
        }
        groups.push(GroupGeometry {
            bounds,
            heading,
            rows: row_rects,
        });
        group_top += heights[side] + CARD_GAP;
    }
    let body_height = sync_gap + heights[0] + CARD_GAP + heights[1];
    SettingsGeometry {
        left,
        width,
        back,
        title,
        search,
        group_tabs,
        sub_tabs,
        navigation_bottom,
        content_clip,
        appearance: None,
        sync,
        groups,
        search_heading: None,
        search_hint: None,
        search_results: Vec::new(),
        content_height: (content_top - stage.y) + body_height + CONTENT_BOTTOM_PADDING,
    }
}

pub fn content_height(model: &ViewModel<'_>) -> f32 {
    geometry(model).content_height
}

/// Rect of the live Sinestesia preview when the appearance section is on
/// screen. Used by the renderer to drive only the visible preview.
pub fn motion_preview_rect(model: &ViewModel<'_>) -> Option<Rect> {
    if model.ui.route != crate::state::Route::Settings
        || model.ui.search_open
        || model.ui.now_playing_open
        || model.ui.settings_section != 0
    {
        return None;
    }
    let geometry = geometry(model);
    let appearance = geometry.appearance.as_ref()?;
    let rect = appearance.motion_preview;
    let visible = (rect.bottom().min(geometry.content_clip.bottom())
        - rect.y.max(geometry.content_clip.y))
    .max(0.0);
    (visible >= rect.h * 0.35).then_some(rect)
}

/// Scroll target for the two appearance jump links. Aligns the requested
/// heading with the top of the content viewport, like `showAppearanceBlock`.
pub fn appearance_jump_scroll(model: &ViewModel<'_>, to_motion: bool) -> f32 {
    let geometry = geometry(model);
    let Some(appearance) = geometry.appearance.as_ref() else {
        return model.scroll.stage;
    };
    let target = if to_motion {
        appearance.motion_heading.y
    } else {
        appearance.theme_heading.y
    };
    let unscrolled = target + model.scroll.stage;
    (unscrolled - geometry.content_clip.y).max(0.0)
}

fn appearance_hit_test(appearance: &AppearanceGeometry, x: f32, y: f32) -> Option<ControlId> {
    for choice in appearance
        .theme_choices
        .iter()
        .chain(&appearance.palette_choices)
        .chain(&appearance.fallback_choices)
        .chain(&appearance.style_choices)
        .chain(&appearance.intensity_choices)
    {
        if choice.rect.contains(x, y) && action_for(choice.id).is_some() {
            return Some(ControlId::SettingsToggle(choice.id));
        }
    }
    if appearance
        .jump_motion
        .is_some_and(|rect| rect.contains(x, y))
    {
        return Some(ControlId::SettingsToggle(260));
    }
    if appearance
        .jump_theme
        .is_some_and(|rect| rect.contains(x, y))
    {
        return Some(ControlId::SettingsToggle(261));
    }
    if appearance.album_toggle.rect.contains(x, y)
        && action_for(appearance.album_toggle.id).is_some()
    {
        return Some(ControlId::SettingsToggle(appearance.album_toggle.id));
    }
    if appearance.lite_toggle.rect.contains(x, y) && action_for(appearance.lite_toggle.id).is_some()
    {
        return Some(ControlId::SettingsToggle(appearance.lite_toggle.id));
    }
    if appearance.reduced_toggle.rect.contains(x, y)
        && action_for(appearance.reduced_toggle.id).is_some()
    {
        return Some(ControlId::SettingsToggle(appearance.reduced_toggle.id));
    }
    if appearance.custom_row.contains(x, y) && action_for(270).is_some() {
        return Some(ControlId::SettingsToggle(270));
    }
    if let Some(hex) = &appearance.custom_hex {
        for (rect, id) in [
            (hex.accent_field, 271),
            (hex.accent_apply, 272),
            (hex.fallback_field, 273),
            (hex.fallback_apply, 274),
        ] {
            if rect.contains(x, y) && action_for(id).is_some() {
                return Some(ControlId::SettingsToggle(id));
            }
        }
    }
    None
}

fn sync_hit_test(model: &ViewModel<'_>, sync: &SyncGeometry, x: f32, y: f32) -> Option<ControlId> {
    if !sync.card.contains(x, y) {
        return None;
    }
    let editable = model.ui.sync_server_busy.is_none();
    if editable && sync.toggle.contains(x, y) {
        return Some(ControlId::SettingsToggle(112));
    }
    if sync.reveal.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::SettingsToggle(130));
    }
    if sync.advanced_toggle.contains(x, y) {
        return Some(ControlId::SettingsToggle(131));
    }
    if let Some(advanced) = &sync.advanced {
        if editable && advanced.port_field.contains(x, y) {
            return Some(ControlId::SettingsToggle(132));
        }
        if editable && advanced.port_apply.contains(x, y) {
            return Some(ControlId::SettingsToggle(133));
        }
        if editable {
            for choice in &advanced.profile_choices {
                if choice.rect.contains(x, y) && action_for(choice.id).is_some() {
                    return Some(ControlId::SettingsToggle(choice.id));
                }
            }
        }
    }
    if let Some(pairing) = &sync.pairing {
        if pairing.copy_url.is_some_and(|rect| rect.contains(x, y)) {
            return Some(ControlId::SettingsToggle(137));
        }
        if pairing.copy_token.is_some_and(|rect| rect.contains(x, y)) {
            return Some(ControlId::SettingsToggle(138));
        }
        if pairing.copy_wan.is_some_and(|rect| rect.contains(x, y)) {
            return Some(ControlId::SettingsToggle(139));
        }
    }
    None
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    if let Some(banner) = model.ui.settings_error.as_deref().and_then(|error| {
        settings_error_banner_geometry(
            model.layout.stage,
            error,
            model.ui.settings_error_retry.is_some(),
        )
    }) {
        if banner.retry.is_some_and(|rect| rect.contains(x, y)) {
            return Some(ControlId::SettingsErrorRetry);
        }
        if banner.dismiss.contains(x, y) {
            return Some(ControlId::SettingsErrorDismiss);
        }
        if banner.rect.contains(x, y) {
            return None;
        }
    }
    let geometry = geometry(model);
    if geometry.back.contains(x, y) {
        return Some(ControlId::WindowBack);
    }
    if geometry.search.contains(x, y) {
        return Some(ControlId::SettingsSearch);
    }
    for tab in &geometry.group_tabs {
        if tab.rect.contains(x, y) {
            return Some(ControlId::SettingsCategory(
                GROUP_DEFAULT_SECTION[tab.index],
            ));
        }
    }
    for tab in &geometry.sub_tabs {
        if tab.rect.contains(x, y) {
            return Some(ControlId::SettingsCategory(tab.index));
        }
    }
    if !geometry.content_clip.contains(x, y) {
        return None;
    }
    if geometry.search_heading.is_some() {
        return geometry.search_results.iter().find_map(|(section, rect)| {
            rect.contains(x, y)
                .then_some(ControlId::SettingsCategory(*section))
        });
    }
    if let Some(sync) = &geometry.sync {
        if sync.card.contains(x, y) {
            return sync_hit_test(model, sync, x, y);
        }
    }
    if let Some(appearance) = &geometry.appearance {
        return appearance_hit_test(appearance, x, y);
    }
    for group in &geometry.groups {
        for row in &group.rows {
            if row.rect.contains(x, y) && row_action_enabled(model, row.id) {
                return Some(ControlId::SettingsToggle(row.id));
            }
        }
    }
    None
}

fn pigment(theme: &Theme) -> Color {
    foreground_on(theme.accent, theme.bg, theme.elevated, 4.7, theme.text)
}

fn fit_chars(width: f32, size: f32) -> usize {
    let average = (size * 0.5).max(1.0);
    (width.max(0.0) / average).floor().max(6.0) as usize
}

fn draw_switch(renderer: &mut Renderer, rect: Rect, enabled: bool, hovered: bool, theme: &Theme) {
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        rect.h * 0.5,
        if hovered {
            theme.glass_border_strong
        } else {
            theme.border
        },
    );
    renderer.draw_rect(
        rect.x + 1.0,
        rect.y + 1.0,
        rect.w - 2.0,
        rect.h - 2.0,
        (rect.h - 2.0) * 0.5,
        if enabled { theme.accent } else { theme.active },
    );
    let knob = rect.h - 6.0;
    renderer.draw_rect(
        if enabled {
            rect.right() - knob - 3.0
        } else {
            rect.x + 3.0
        },
        rect.y + 3.0,
        knob,
        knob,
        knob * 0.5,
        if enabled {
            readable_ink(theme.accent)
        } else {
            theme.text_secondary
        },
    );
}

fn draw_group_tab(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    tab: &TabGeometry,
    pigment: Color,
) {
    let theme = model.theme;
    let section = model.ui.settings_section.min(CATEGORIES.len() - 1);
    let selected = group_for_section(section) == tab.index;
    let finding = !model.ui.settings_query.trim().is_empty();
    let hovered = !finding
        && model.hover
            == Some(ControlId::SettingsCategory(
                GROUP_DEFAULT_SECTION[tab.index],
            ));
    let rect = tab.rect;
    if selected {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 10.0, theme.accent_soft);
    } else if hovered {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 10.0, theme.hover);
    }
    if selected && rect.w > 32.0 {
        renderer.draw_rect(
            rect.x + 16.0,
            rect.bottom() - 2.0,
            rect.w - 32.0,
            2.0,
            1.0,
            pigment,
        );
    }
    let icon_rect = Rect {
        x: rect.x + 14.0,
        y: rect.y + (rect.h - 16.0) * 0.5,
        w: 16.0,
        h: 16.0,
    };
    icon(
        renderer,
        GROUP_ICONS[tab.index],
        icon_rect,
        if selected {
            pigment
        } else {
            theme.text_secondary
        },
    );
    let label_x = icon_rect.right() + 8.0;
    text_centered(
        renderer,
        GROUPS[tab.index],
        Rect {
            x: label_x,
            y: rect.y,
            w: (rect.right() - 10.0 - label_x).max(0.0),
            h: rect.h,
        },
        13.5,
        if selected {
            Weight::SemiBold
        } else {
            Weight::Normal
        },
        Align::Left,
        if selected || hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
}

fn draw_sub_tab(renderer: &mut Renderer, model: &ViewModel<'_>, tab: &TabGeometry, pigment: Color) {
    let theme = model.theme;
    let selected = tab.index == model.ui.settings_section;
    let hovered = model.hover == Some(ControlId::SettingsCategory(tab.index));
    let rect = tab.rect;
    if selected {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 9.0, theme.accent_soft);
    } else if hovered {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 9.0, theme.hover);
    }
    text_centered(
        renderer,
        CATEGORIES[tab.index],
        Rect {
            x: rect.x + 10.0,
            y: rect.y,
            w: (rect.w - 20.0).max(0.0),
            h: rect.h,
        },
        12.5,
        if selected {
            Weight::SemiBold
        } else {
            Weight::Normal
        },
        Align::Center,
        if selected {
            pigment
        } else if hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
}

fn draw_theme_choice(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    choice: &ChoiceGeometry,
    pigment: Color,
) {
    let theme = model.theme;
    let index = choice.id - 200;
    let (label, mode) = THEME_MODES[index];
    let selected = model.settings.theme.as_str() == mode
        || (mode == "dark" && model.settings.theme.is_empty());
    let hovered = model.hover == Some(ControlId::SettingsToggle(choice.id));
    let rect = choice.rect;
    if selected {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 10.0, theme.accent_soft);
    } else if hovered {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 10.0, theme.hover);
    }
    let swatch_bg = if mode == "light" {
        Color::rgb(0xf6, 0xf4, 0xff)
    } else {
        Color::rgb(0x21, 0x1e, 0x2d)
    };
    let swatch = Rect {
        x: rect.x + 10.0,
        y: rect.y + (rect.h - 14.0) * 0.5,
        w: 14.0,
        h: 14.0,
    };
    renderer.draw_rect(swatch.x, swatch.y, swatch.w, swatch.h, 4.0, swatch_bg);
    if mode == "system" {
        renderer.draw_rect(
            swatch.x + swatch.w * 0.5,
            swatch.y,
            swatch.w * 0.5,
            swatch.h,
            3.0,
            Color::rgb(0xf6, 0xf4, 0xff),
        );
    }
    border(renderer, swatch, 4.0, theme.text_secondary);
    let check_w = if selected && rect.w >= 90.0 {
        12.0
    } else {
        0.0
    };
    text_centered(
        renderer,
        label,
        Rect {
            x: swatch.right() + 6.0,
            y: rect.y,
            w: (rect.right() - 8.0 - check_w - 4.0 - swatch.right() - 6.0).max(0.0),
            h: rect.h,
        },
        13.0,
        if selected {
            Weight::SemiBold
        } else {
            Weight::Normal
        },
        Align::Left,
        if selected || hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    if check_w > 0.0 {
        icon(
            renderer,
            "check",
            Rect {
                x: rect.right() - 8.0 - check_w,
                y: rect.y + (rect.h - check_w) * 0.5,
                w: check_w,
                h: check_w,
            },
            pigment,
        );
    }
}

fn draw_swatch_choice(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    choice: &ChoiceGeometry,
    hex: &str,
    selected: bool,
) {
    let theme = model.theme;
    let hovered = model.hover == Some(ControlId::SettingsToggle(choice.id));
    if hovered {
        renderer.draw_rect(
            choice.rect.x,
            choice.rect.y,
            choice.rect.w,
            choice.rect.h,
            choice.rect.h * 0.5,
            theme.hover,
        );
    }
    let circle = Rect {
        x: choice.rect.x + (choice.rect.w - SWATCH_SIZE) * 0.5,
        y: choice.rect.y + (choice.rect.h - SWATCH_SIZE) * 0.5,
        w: SWATCH_SIZE,
        h: SWATCH_SIZE,
    };
    let fill = parse_hex_color(hex).unwrap_or(theme.text_secondary);
    renderer.draw_rect(circle.x, circle.y, circle.w, circle.h, circle.h * 0.5, fill);
    border(renderer, circle, circle.h * 0.5, theme.border_strong);
    if selected {
        let check = 14.0;
        icon(
            renderer,
            "check",
            Rect {
                x: circle.x + (circle.w - check) * 0.5,
                y: circle.y + (circle.h - check) * 0.5,
                w: check,
                h: check,
            },
            readable_ink(fill),
        );
    }
}

fn draw_appearance_heading(renderer: &mut Renderer, rect: Rect, heading: &str, theme: &Theme) {
    let (size, weight, tracking) = if heading == "Tema y color" {
        (
            if rect.w < 376.0 { 20.0 } else { 23.0 },
            Weight::Numeric(620),
            -0.32,
        )
    } else {
        (24.0, Weight::Numeric(680), -0.4)
    };
    text_face_centered_tracked(
        renderer,
        heading,
        rect,
        size,
        weight,
        FontFace::Display,
        Align::Left,
        theme.text,
        tracking,
    );
}

fn draw_appearance(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &AppearanceGeometry) {
    let theme = model.theme;
    let settings = model.settings;
    let pigment = pigment(theme);
    let selected_palette = PALETTES
        .iter()
        .find(|option| option.value.eq_ignore_ascii_case(&settings.accent_color));
    draw_appearance_heading(renderer, geometry.theme_heading, "Tema y color", theme);
    text_centered(
        renderer,
        "Tema",
        Rect {
            x: geometry.theme_row.x,
            y: geometry.theme_row.y,
            w: (geometry.theme_row.w - 360.0).max(80.0),
            h: geometry.theme_row.h,
        },
        15.0,
        Weight::Normal,
        Align::Left,
        theme.text,
    );
    for choice in &geometry.theme_choices {
        draw_theme_choice(renderer, model, choice, pigment);
    }
    renderer.draw_rect(
        geometry.theme_row.x,
        geometry.theme_row.bottom() - 1.0,
        geometry.theme_row.w,
        1.0,
        0.0,
        theme.glass_border,
    );

    let palette_copy_w = (geometry.palette_row.w - 270.0).max(90.0);
    text_centered(
        renderer,
        "Paleta",
        Rect {
            x: geometry.palette_row.x,
            y: geometry.palette_row.y + 12.0,
            w: palette_copy_w,
            h: 22.0,
        },
        15.0,
        Weight::Normal,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        selected_palette.map_or("Personalizada", |option| option.label),
        Rect {
            x: geometry.palette_row.x,
            y: geometry.palette_row.y + 35.0,
            w: palette_copy_w,
            h: 18.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    for (index, choice) in geometry.palette_choices.iter().enumerate() {
        let selected = PALETTES[index]
            .value
            .eq_ignore_ascii_case(&settings.accent_color);
        draw_swatch_choice(renderer, model, choice, PALETTES[index].chip, selected);
    }
    renderer.draw_rect(
        geometry.palette_row.x,
        geometry.palette_row.bottom() - 1.0,
        geometry.palette_row.w,
        1.0,
        0.0,
        theme.glass_border,
    );

    let album_copy_w = (geometry.album_row.w - TOGGLE_WIDTH - 18.0).max(90.0);
    text_centered(
        renderer,
        "Color del álbum",
        Rect {
            x: geometry.album_row.x,
            y: geometry.album_row.y + 12.0,
            w: album_copy_w,
            h: 22.0,
        },
        15.0,
        Weight::Normal,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        if settings.follow_album_cover_color {
            "Sin portada, se usa el respaldo"
        } else {
            "Usar el color de la portada"
        },
        Rect {
            x: geometry.album_row.x,
            y: geometry.album_row.y + 35.0,
            w: album_copy_w,
            h: 18.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    draw_switch(
        renderer,
        geometry.album_toggle.rect,
        settings.follow_album_cover_color,
        model.hover == Some(ControlId::SettingsToggle(geometry.album_toggle.id)),
        theme,
    );
    renderer.draw_rect(
        geometry.album_row.x,
        geometry.album_row.bottom() - 1.0,
        geometry.album_row.w,
        1.0,
        0.0,
        theme.glass_border,
    );

    let fallback_copy_w = (geometry.fallback_row.w - 270.0).max(90.0);
    text_centered(
        renderer,
        "Color de respaldo",
        Rect {
            x: geometry.fallback_row.x,
            y: geometry.fallback_row.y + 12.0,
            w: fallback_copy_w,
            h: 22.0,
        },
        15.0,
        Weight::Normal,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        "Para portadas sin un color útil",
        Rect {
            x: geometry.fallback_row.x,
            y: geometry.fallback_row.y + 35.0,
            w: fallback_copy_w,
            h: 18.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    for (index, choice) in geometry.fallback_choices.iter().enumerate() {
        let selected = FALLBACK_COLORS[index].eq_ignore_ascii_case(&settings.fallback_accent_color);
        draw_swatch_choice(renderer, model, choice, FALLBACK_COLORS[index], selected);
    }
    renderer.draw_rect(
        geometry.fallback_row.x,
        geometry.fallback_row.bottom() - 1.0,
        geometry.fallback_row.w,
        1.0,
        0.0,
        theme.glass_border,
    );
    let custom_hovered = model.hover == Some(ControlId::SettingsToggle(270));
    if custom_hovered {
        renderer.draw_rect(
            geometry.custom_row.x,
            geometry.custom_row.y,
            geometry.custom_row.w,
            geometry.custom_row.h,
            8.0,
            theme.hover,
        );
    }
    text_centered(
        renderer,
        "Colores personalizados",
        Rect {
            x: geometry.custom_row.x,
            y: geometry.custom_row.y,
            w: (geometry.custom_row.w - 26.0).max(0.0),
            h: geometry.custom_row.h,
        },
        15.0,
        Weight::Normal,
        Align::Left,
        theme.text,
    );
    let chevron = Rect {
        x: geometry.custom_row.right() - 16.0,
        y: geometry.custom_row.y + (geometry.custom_row.h - 16.0) * 0.5,
        w: 16.0,
        h: 16.0,
    };
    if model.ui.settings_colors_open {
        icon_flipped(renderer, "chevron-down", chevron, theme.text_secondary);
    } else {
        icon(renderer, "chevron-down", chevron, theme.text_secondary);
    }
    if let Some(hex) = &geometry.custom_hex {
        draw_custom_hex_editor(renderer, model, hex);
    }

    let cover = Color::rgb(0x48, 0x23, 0x6b);
    let effective = if settings.follow_album_cover_color {
        cover
    } else {
        parse_hex_color(&settings.accent_color).unwrap_or(theme.accent)
    };
    let preview_bg = accent_wash(theme.elevated, effective, 0.46, 1.0);
    let preview_rect = geometry.preview;
    renderer.draw_rect(
        preview_rect.x,
        preview_rect.y,
        preview_rect.w,
        preview_rect.h,
        8.0,
        preview_bg,
    );
    let preview_ink = foreground_on(theme.text, preview_bg, preview_bg, 4.7, theme.text);
    let cover_tile = Rect {
        x: preview_rect.x + 8.0,
        y: preview_rect.y + 8.0,
        w: 28.0,
        h: 24.0,
    };
    renderer.draw_rect(
        cover_tile.x,
        cover_tile.y,
        cover_tile.w,
        cover_tile.h,
        4.0,
        cover,
    );
    icon(
        renderer,
        "album",
        Rect {
            x: cover_tile.x + 8.0,
            y: cover_tile.y + 6.0,
            w: 12.0,
            h: 12.0,
        },
        Color::rgb(0xe8, 0xbe, 0xff),
    );
    text_centered(
        renderer,
        if settings.follow_album_cover_color {
            "Ejemplo · color de portada"
        } else {
            "Ejemplo · paleta elegida"
        },
        Rect {
            x: cover_tile.right() + 8.0,
            y: preview_rect.y,
            w: (preview_rect.right() - cover_tile.right() - 16.0).max(0.0),
            h: preview_rect.h,
        },
        11.0,
        Weight::Normal,
        Align::Left,
        preview_ink,
    );

    draw_appearance_heading(renderer, geometry.motion_heading, "Luz y movimiento", theme);
    if let Some(rect) = geometry.jump_motion {
        draw_small_action(
            renderer,
            model,
            rect,
            "Ir a Luz y movimiento",
            ControlId::SettingsToggle(260),
            false,
        );
    }
    if let Some(rect) = geometry.jump_theme {
        draw_small_action(
            renderer,
            model,
            rect,
            "Volver a Tema y color",
            ControlId::SettingsToggle(261),
            false,
        );
    }
    draw_motion_preview(renderer, model, geometry.motion_preview);
    draw_style_choices(renderer, model, geometry);

    // Intensidad: title left, three compact segmented buttons right.
    text_centered(
        renderer,
        "Intensidad",
        Rect {
            x: geometry.intensity_row.x,
            y: geometry.intensity_row.y,
            w: (geometry.intensity_row.w - 300.0).max(80.0),
            h: geometry.intensity_row.h,
        },
        14.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    for (index, choice) in geometry.intensity_choices.iter().enumerate() {
        let option = MOTION_INTENSITIES[index];
        let selected = matches!(
            (option.1, settings.bloom_intensity),
            ("off", ciacco_core::models::BloomIntensity::Off)
                | ("subtle", ciacco_core::models::BloomIntensity::Subtle)
                | ("intense", ciacco_core::models::BloomIntensity::Intense)
        );
        draw_small_action(
            renderer,
            model,
            choice.rect,
            option.0,
            ControlId::SettingsToggle(choice.id),
            selected,
        );
    }
    draw_preference_divider(renderer, geometry.intensity_row, theme);

    draw_motion_toggle_row(
        renderer,
        model,
        &geometry.lite_row,
        "Modo Lite",
        "Reduce la carga gráfica y desactiva los efectos.",
        settings.lite_mode,
        &geometry.lite_toggle,
    );
    draw_motion_toggle_row(
        renderer,
        model,
        &geometry.reduced_row,
        "Movimiento reducido",
        "Conserva el color sin las animaciones.",
        settings.reduced_motion,
        &geometry.reduced_toggle,
    );
}

fn draw_custom_hex_editor(renderer: &mut Renderer, model: &ViewModel<'_>, hex: &CustomHexGeometry) {
    let theme = model.theme;
    let rows = [
        (
            0usize,
            hex.accent_row,
            hex.accent_field,
            hex.accent_apply,
            "Acento",
            "Aplicar acento",
            model.ui.settings_hex_accent.as_str(),
            272,
        ),
        (
            1,
            hex.fallback_row,
            hex.fallback_field,
            hex.fallback_apply,
            "Respaldo",
            "Aplicar respaldo",
            model.ui.settings_hex_fallback.as_str(),
            274,
        ),
    ];
    for (index, row, field, apply, label, apply_label, value, apply_id) in rows {
        let caption_w = (field.x - row.x - 16.0).max(0.0);
        text_centered(
            renderer,
            label,
            Rect {
                x: row.x,
                y: row.y + (APPEARANCE_HEX_ROW_HEIGHT - 22.0) * 0.5,
                w: caption_w,
                h: 22.0,
            },
            15.0,
            Weight::Normal,
            Align::Left,
            theme.text,
        );
        renderer.draw_rect(field.x, field.y, field.w, field.h, 4.0, theme.glass_input);
        let border_color = if model.ui.settings_hex_focus == Some(index) {
            theme.focus_ring
        } else if model.ui.settings_hex_error == Some(index) {
            theme.danger
        } else {
            theme.border_strong
        };
        border(renderer, field, 4.0, border_color);
        text_face_centered(
            renderer,
            value,
            Rect {
                x: field.x + 7.0,
                y: field.y,
                w: (field.w - 14.0).max(0.0),
                h: field.h,
            },
            12.0,
            Weight::Normal,
            FontFace::Mono,
            Align::Left,
            theme.text,
        );
        draw_small_action(
            renderer,
            model,
            apply,
            apply_label,
            ControlId::SettingsToggle(apply_id),
            false,
        );
    }
}

fn draw_preference_divider(renderer: &mut Renderer, row: Rect, theme: &Theme) {
    renderer.draw_rect(
        row.x,
        row.bottom() - 1.0,
        row.w,
        1.0,
        0.0,
        theme.glass_border,
    );
}

fn draw_small_action(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
    control: ControlId,
    primary: bool,
) {
    let theme = model.theme;
    let hovered = model.hover == Some(control);
    let fill = if primary {
        theme.accent
    } else if hovered {
        theme.glass_card_hover
    } else {
        theme.glass_card
    };
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 8.0, fill);
    border(
        renderer,
        rect,
        8.0,
        if primary {
            theme.glass_highlight_soft
        } else {
            theme.glass_border_strong
        },
    );
    text_centered(
        renderer,
        label,
        rect,
        12.0,
        Weight::SemiBold,
        Align::Center,
        if primary {
            readable_ink(fill)
        } else {
            theme.text
        },
    );
}

fn draw_style_choices(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &AppearanceGeometry,
) {
    let theme = model.theme;
    let settings = model.settings;
    let selected_style = if settings.bloom_style.eq_ignore_ascii_case("lava") {
        "lava"
    } else if settings.bloom_style.eq_ignore_ascii_case("rorschach") {
        "rorschach"
    } else {
        "bokeh"
    };
    for (index, choice) in geometry.style_choices.iter().enumerate() {
        let (label, value) = MOTION_STYLES[index];
        let selected = selected_style == value;
        let hovered = model.hover == Some(ControlId::SettingsToggle(choice.id));
        if selected || hovered {
            renderer.draw_rect(
                choice.rect.x,
                choice.rect.y,
                choice.rect.w,
                choice.rect.h,
                9.0,
                if selected {
                    theme.accent_soft
                } else {
                    theme.hover
                },
            );
        }
        let caption_w = renderer.measure_text_width(
            label,
            13.0,
            if selected {
                Weight::Numeric(650)
            } else {
                Weight::Medium
            },
            FontFace::Ui,
        );
        let check = selected && choice.rect.w >= 98.0;
        let check_size = if check { 13.0 } else { 0.0 };
        let row_w = caption_w + check_size + if check { 5.0 } else { 0.0 };
        let row_x = choice.rect.x + (choice.rect.w - row_w) * 0.5;
        if check {
            icon(
                renderer,
                "check",
                Rect {
                    x: row_x,
                    y: choice.rect.y + (choice.rect.h - check_size) * 0.5,
                    w: check_size,
                    h: check_size,
                },
                vivid_accent(theme.accent, theme.dark),
            );
        }
        text_centered(
            renderer,
            label,
            Rect {
                x: row_x + check_size + if check { 5.0 } else { 0.0 },
                y: choice.rect.y,
                w: caption_w.max(1.0),
                h: choice.rect.h,
            },
            13.0,
            if selected {
                Weight::Numeric(650)
            } else {
                Weight::Medium
            },
            Align::Left,
            if selected || hovered {
                theme.text
            } else {
                theme.text_secondary
            },
        );
    }
}

fn motion_style_copy(style: &str) -> (&'static str, &'static str) {
    if style.eq_ignore_ascii_case("lava") {
        ("Lava", "El bajo mueve la luz")
    } else if style.eq_ignore_ascii_case("rorschach") {
        ("Rorschach", "La imagen se abre con el estéreo")
    } else {
        ("Sinestesia", "El pulso enciende el color")
    }
}

fn draw_motion_preview(renderer: &mut Renderer, model: &ViewModel<'_>, rect: Rect) {
    let theme = model.theme;
    let settings = model.settings;
    let (title, meaning) = motion_style_copy(&settings.bloom_style);
    renderer.draw_gradient_v(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        12.0,
        theme.glass_card,
        theme.card_bottom,
    );
    if let Some(effect) = model.effect {
        renderer.draw_rounded_effect(
            effect.kind,
            rect.x + 1.0,
            rect.y + 1.0,
            rect.w - 2.0,
            rect.h - 2.0,
            11.0,
            1.0,
        );
    } else {
        // Idle signature when Lite, reduced motion or "Apagado" suppress the
        // renderer: each style keeps a recognizable, static light shape.
        let style = settings.bloom_style.to_ascii_lowercase();
        let (first, second, third) = if style == "lava" {
            (0.72, 0.36, 0.46)
        } else if style == "rorschach" {
            (0.66, 0.86, 0.58)
        } else {
            (0.74, 0.52, 0.68)
        };
        let glow_r = (rect.h * 0.95).max(30.0);
        let glow_x = rect.x + rect.w * first;
        let glow_y = rect.y + rect.h * second;
        renderer.draw_radial_glow(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            glow_x,
            glow_y,
            glow_r,
            glow_r * 0.85,
            theme.bloom_mid.with_alpha(0.72),
            theme.bloom_mid.with_alpha(0.0),
        );
        if style == "rorschach" {
            let mirror_x = rect.x + rect.w * (1.0 - third);
            renderer.draw_radial_glow(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                mirror_x,
                glow_y,
                glow_r * 0.72,
                glow_r * 0.62,
                theme.bloom_high.with_alpha(0.62),
                theme.bloom_high.with_alpha(0.0),
            );
        } else if style == "lava" {
            renderer.draw_radial_glow(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                rect.x + rect.w * 0.88,
                rect.y + rect.h * 0.28,
                glow_r * 0.7,
                glow_r * 0.55,
                theme.bloom_low.with_alpha(0.68),
                theme.bloom_low.with_alpha(0.0),
            );
        } else {
            renderer.draw_ellipse(
                rect.x + rect.w * 0.84 - 15.0,
                rect.y + rect.h * 0.26,
                30.0,
                30.0,
                theme.bloom_high.with_alpha(0.38),
            );
        }
    }
    let scrim_alpha = if theme.dark { 0.84 } else { 0.9 };
    renderer.draw_gradient_h(
        rect.x,
        rect.y,
        rect.w * 0.7,
        rect.h,
        12.0,
        theme.bg.with_alpha(scrim_alpha),
        theme.bg.with_alpha(0.0),
    );
    border(renderer, rect, 12.0, theme.glass_border);
    let copy_w = (rect.w * 0.62).max(140.0);
    text_face(
        renderer,
        title,
        Rect {
            x: rect.x + 18.0,
            y: rect.y + 16.0,
            w: copy_w,
            h: 34.0,
        },
        25.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    text(
        renderer,
        meaning,
        Rect {
            x: rect.x + 18.0,
            y: rect.y + 52.0,
            w: copy_w,
            h: 20.0,
        },
        12.5,
        Weight::Medium,
        Align::Left,
        theme.text_secondary,
    );
    let status = if matches!(
        settings.bloom_intensity,
        ciacco_core::models::BloomIntensity::Off
    ) {
        "Efectos apagados · firma estática"
    } else if settings.lite_mode {
        "En pausa en modo Lite"
    } else if settings.reduced_motion {
        "Movimiento reducido · muestra quieta"
    } else {
        "Muestra sin sonido"
    };
    text(
        renderer,
        status,
        Rect {
            x: rect.x + 18.0,
            y: rect.bottom() - 28.0,
            w: (rect.w - 36.0).max(80.0),
            h: 18.0,
        },
        11.0,
        Weight::Normal,
        Align::Left,
        theme.muted,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_motion_toggle_row(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    row: &Rect,
    title: &str,
    subtitle: &str,
    checked: bool,
    toggle: &ChoiceGeometry,
) {
    let theme = model.theme;
    let hovered = model.hover == Some(ControlId::SettingsToggle(toggle.id));
    let copy_w = (row.w - TOGGLE_WIDTH - 18.0).max(80.0);
    text_centered(
        renderer,
        title,
        Rect {
            x: row.x,
            y: row.y + 10.0,
            w: copy_w,
            h: 22.0,
        },
        14.0,
        Weight::Medium,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        subtitle,
        Rect {
            x: row.x,
            y: row.y + 32.0,
            w: copy_w,
            h: 19.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    draw_switch(renderer, toggle.rect, checked, hovered, theme);
    draw_preference_divider(renderer, *row, theme);
}

fn draw_generic_row(renderer: &mut Renderer, model: &ViewModel<'_>, row: &SettingRow, rect: Rect) {
    if row.id == 128 {
        draw_release_notes_row(renderer, model, row, rect);
        return;
    }
    let theme = model.theme;
    let actionable = action_for(row.id).is_some();
    let enabled = actionable && row_enabled(model, row.id);
    let hovered = enabled && model.hover == Some(ControlId::SettingsToggle(row.id));
    if hovered {
        renderer.draw_rect(rect.x, rect.y + 2.0, rect.w, rect.h - 4.0, 9.0, theme.hover);
    }
    let (title_color, description_color, value_color) = if actionable && !enabled {
        (theme.muted, theme.muted, theme.muted)
    } else {
        (theme.text, theme.text_secondary, theme.text_secondary)
    };
    let value_w = (rect.w * 0.34)
        .clamp(100.0, 230.0)
        .min((rect.w - 120.0).max(60.0));
    let inline_status = row.toggle.is_some() && matches!(row.id, 112 | 113);
    let status_w = if inline_status {
        (rect.w * 0.24)
            .clamp(84.0, 190.0)
            .min((rect.w - TOGGLE_WIDTH - 160.0).max(44.0))
    } else {
        0.0
    };
    let control_w = if row.toggle.is_some() {
        TOGGLE_WIDTH + if inline_status { status_w + 10.0 } else { 0.0 }
    } else {
        value_w
    };
    let copy_w = (rect.w - control_w - 18.0).max(80.0);
    let title = ellipsis(row.title, fit_chars(copy_w, 14.0));
    let description = ellipsis(row.description, fit_chars(copy_w, 12.0));
    text_centered(
        renderer,
        &title,
        Rect {
            x: rect.x,
            y: rect.y + 10.0,
            w: copy_w,
            h: 22.0,
        },
        14.0,
        Weight::SemiBold,
        Align::Left,
        title_color,
    );
    text_centered(
        renderer,
        &description,
        Rect {
            x: rect.x,
            y: rect.y + 32.0,
            w: copy_w,
            h: 19.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        description_color,
    );
    if row.toggle.is_some() {
        if inline_status {
            let value = ellipsis(&row.value, fit_chars((status_w - 4.0).max(32.0), 11.5));
            text_centered(
                renderer,
                &value,
                Rect {
                    x: rect.right() - TOGGLE_WIDTH - 10.0 - status_w,
                    y: rect.y + 10.0,
                    w: status_w,
                    h: 22.0,
                },
                11.5,
                Weight::SemiBold,
                Align::Right,
                value_color,
            );
        }
        draw_switch(
            renderer,
            Rect {
                x: rect.right() - TOGGLE_WIDTH,
                y: rect.y + (rect.h - TOGGLE_HEIGHT) * 0.5,
                w: TOGGLE_WIDTH,
                h: TOGGLE_HEIGHT,
            },
            row.toggle.unwrap_or(false),
            hovered,
            theme,
        );
    } else {
        let value = ellipsis(&row.value, fit_chars(value_w - 4.0, 12.5));
        text_centered(
            renderer,
            &value,
            Rect {
                x: rect.right() - value_w,
                y: rect.y + 10.0,
                w: value_w,
                h: 22.0,
            },
            12.5,
            Weight::SemiBold,
            Align::Right,
            value_color,
        );
    }
    renderer.draw_rect(
        rect.x,
        rect.bottom() - 1.0,
        rect.w,
        1.0,
        0.0,
        theme.glass_border,
    );
}

fn draw_release_notes_row(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    row: &SettingRow,
    rect: Rect,
) {
    let theme = model.theme;
    let title = ellipsis(row.title, fit_chars(rect.w, 14.0));
    text_centered(
        renderer,
        &title,
        Rect {
            x: rect.x,
            y: rect.y + 10.0,
            w: rect.w,
            h: 22.0,
        },
        14.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    let description = ellipsis(row.description, fit_chars(rect.w, 12.0));
    text_centered(
        renderer,
        &description,
        Rect {
            x: rect.x,
            y: rect.y + 32.0,
            w: rect.w,
            h: 19.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    let lines = release_notes_lines(&row.value, rect.w);
    let notes_color = if row.value == "Sin notas publicadas" {
        theme.muted
    } else {
        theme.text_secondary
    };
    for (line_index, line) in lines.iter().enumerate() {
        text_centered(
            renderer,
            line,
            Rect {
                x: rect.x,
                y: rect.y + RELEASE_NOTES_TOP + line_index as f32 * RELEASE_NOTES_LINE_HEIGHT,
                w: rect.w,
                h: RELEASE_NOTES_LINE_HEIGHT,
            },
            RELEASE_NOTES_FONT_SIZE,
            Weight::Normal,
            Align::Left,
            notes_color,
        );
    }
    if let Some(notice) = manual_install_notice_for(model) {
        let notice = ellipsis(notice, fit_chars(rect.w, RELEASE_NOTES_NOTICE_FONT_SIZE));
        text_centered(
            renderer,
            &notice,
            Rect {
                x: rect.x,
                y: rect.y + RELEASE_NOTES_TOP + lines.len() as f32 * RELEASE_NOTES_LINE_HEIGHT,
                w: rect.w,
                h: RELEASE_NOTES_NOTICE_HEIGHT,
            },
            RELEASE_NOTES_NOTICE_FONT_SIZE,
            Weight::Medium,
            Align::Left,
            theme.text_secondary,
        );
    }
    renderer.draw_rect(
        rect.x,
        rect.bottom() - 1.0,
        rect.w,
        1.0,
        0.0,
        theme.glass_border,
    );
}

fn draw_scrollbar(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &SettingsGeometry) {
    let theme = model.theme;
    let stage = model.layout.stage;
    let max_scroll = (geometry.content_height - stage.h).max(0.0);
    if max_scroll <= 0.5 || geometry.content_clip.h <= 24.0 {
        return;
    }
    let track_x = stage.right() - 9.0;
    let track_y = geometry.content_clip.y + 6.0;
    let track_h = (geometry.content_clip.h - 12.0).max(1.0);
    renderer.draw_rect(track_x, track_y, 4.0, track_h, 2.0, theme.glass_border);
    let ratio = (geometry.content_clip.h / geometry.content_height).clamp(0.05, 1.0);
    let thumb_h = (track_h * ratio).max(32.0).min(track_h);
    let progress = (model.scroll.stage / max_scroll).clamp(0.0, 1.0);
    let thumb_y = track_y + (track_h - thumb_h) * progress;
    renderer.draw_rect(track_x, thumb_y, 4.0, thumb_h, 2.0, theme.text_secondary);
}

fn draw_header_controls(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &SettingsGeometry,
) {
    let theme = model.theme;
    let back_hovered = model.hover == Some(ControlId::WindowBack);
    if back_hovered {
        renderer.draw_rect(
            geometry.back.x + 3.0,
            geometry.back.y + 2.0,
            geometry.back.w - 6.0,
            geometry.back.h - 4.0,
            8.0,
            theme.hover,
        );
    }
    icon(
        renderer,
        "arrow-left",
        Rect {
            x: geometry.back.x + 9.0,
            y: geometry.back.y + (geometry.back.h - 18.0) * 0.5,
            w: 18.0,
            h: 18.0,
        },
        if back_hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    text_face_centered_tracked(
        renderer,
        "Ajustes",
        geometry.title,
        30.0,
        Weight::Numeric(650),
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.55,
    );

    let query = model.ui.settings_query.trim();
    let search_hovered = model.hover == Some(ControlId::SettingsSearch);
    renderer.draw_rect(
        geometry.search.x,
        geometry.search.y,
        geometry.search.w,
        geometry.search.h,
        10.0,
        theme.glass_card,
    );
    border(
        renderer,
        geometry.search,
        10.0,
        if search_hovered || !query.is_empty() {
            theme.glass_border_strong
        } else {
            theme.glass_border
        },
    );
    icon(
        renderer,
        "search",
        Rect {
            x: geometry.search.x + 12.0,
            y: geometry.search.y + (geometry.search.h - 15.0) * 0.5,
            w: 15.0,
            h: 15.0,
        },
        if search_hovered || !query.is_empty() {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    let text_x = geometry.search.x + 35.0;
    let text_w = (geometry.search.right() - 12.0 - text_x).max(0.0);
    let label = if query.is_empty() {
        "Buscar en ajustes".to_owned()
    } else {
        ellipsis(query, fit_chars(text_w, 13.0))
    };
    text_centered(
        renderer,
        &label,
        Rect {
            x: text_x,
            y: geometry.search.y,
            w: text_w,
            h: geometry.search.h,
        },
        13.0,
        Weight::Normal,
        Align::Left,
        if query.is_empty() {
            theme.text_secondary
        } else {
            theme.text
        },
    );
}

fn draw_search_results(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &SettingsGeometry,
    pigment: Color,
) {
    let theme = model.theme;
    let Some(heading) = geometry.search_heading else {
        return;
    };
    text_face_centered(
        renderer,
        if geometry.search_results.is_empty() {
            "No hay resultados"
        } else {
            "Ir a una sección"
        },
        heading,
        if heading.w < 376.0 { 21.0 } else { 24.0 },
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    if let Some(hint) = geometry.search_hint {
        text_centered(
            renderer,
            "Prueba con carpeta, ecualizador, permiso o actualización.",
            hint,
            13.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
    for (section, rect) in &geometry.search_results {
        let hovered = model.hover == Some(ControlId::SettingsCategory(*section));
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            RADIUS_MD,
            if hovered {
                theme.glass_card_hover
            } else {
                theme.glass_card
            },
        );
        border(renderer, *rect, RADIUS_MD, theme.glass_border);
        let group = GROUPS[group_for_section(*section)];
        let title = if CATEGORIES[*section] == group {
            CATEGORIES[*section].to_owned()
        } else {
            format!("{}  ·  {}", CATEGORIES[*section], group)
        };
        let title = ellipsis(&title, fit_chars(rect.w - 44.0, 14.0));
        let hint = ellipsis(SECTION_HINTS[*section], fit_chars(rect.w - 44.0, 12.0));
        text_centered(
            renderer,
            &title,
            Rect {
                x: rect.x + 12.0,
                y: rect.y + 9.0,
                w: (rect.w - 44.0).max(0.0),
                h: 22.0,
            },
            14.0,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        text_centered(
            renderer,
            &hint,
            Rect {
                x: rect.x + 12.0,
                y: rect.y + 31.0,
                w: (rect.w - 44.0).max(0.0),
                h: 18.0,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
        icon(
            renderer,
            "chevron-right",
            Rect {
                x: rect.right() - 24.0,
                y: rect.y + (rect.h - 15.0) * 0.5,
                w: 15.0,
                h: 15.0,
            },
            pigment,
        );
    }
}

fn draw_sync_button(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
    id: usize,
    primary: bool,
    enabled: bool,
) {
    let theme = model.theme;
    let hovered = enabled && model.hover == Some(ControlId::SettingsToggle(id));
    let fill = if !enabled {
        theme.active.with_alpha(0.55)
    } else if primary {
        if hovered {
            vivid_accent(theme.accent, theme.dark)
        } else {
            theme.accent
        }
    } else if hovered {
        theme.hover
    } else {
        theme.elevated
    };
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 8.0, fill);
    border(
        renderer,
        rect,
        8.0,
        if hovered { theme.accent } else { theme.border },
    );
    let ink = if !enabled {
        theme.muted
    } else if primary {
        readable_ink(fill)
    } else {
        theme.text
    };
    text_centered(
        renderer,
        &ellipsis(label, fit_chars(rect.w - 14.0, 12.0)),
        Rect {
            x: rect.x + 7.0,
            y: rect.y,
            w: rect.w - 14.0,
            h: rect.h,
        },
        12.0,
        Weight::SemiBold,
        Align::Center,
        ink,
    );
}

fn sync_profile_label(profile: ciacco_core::models::SyncProfile) -> &'static str {
    match profile {
        ciacco_core::models::SyncProfile::Original => "Original",
        ciacco_core::models::SyncProfile::Compact192 => "192 kbps",
        ciacco_core::models::SyncProfile::Compact256 => "256 kbps",
    }
}

fn draw_sync_card(renderer: &mut Renderer, model: &ViewModel<'_>, sync: &SyncGeometry) {
    let theme = model.theme;
    let settings = model.settings;
    renderer.draw_gradient_v(
        sync.card.x,
        sync.card.y,
        sync.card.w,
        sync.card.h,
        RADIUS_LG,
        theme.glass_card,
        theme.card_bottom,
    );
    border(renderer, sync.card, RADIUS_LG, theme.glass_border);
    text_face_centered(
        renderer,
        "Sincronización LAN",
        sync.header,
        16.0,
        Weight::SemiBold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let info = model
        .ui
        .sync_server_info
        .as_ref()
        .filter(|info| info.running);
    let running = model.ui.sync_server_running || info.is_some();
    let busy = model.ui.sync_server_busy;
    let editable = busy.is_none();
    let effective_profile = info.map_or(settings.sync_profile, |info| info.profile);
    let status = if busy == Some(true) {
        "Iniciando el servidor de emparejamiento…".to_owned()
    } else if busy == Some(false) {
        "Deteniendo el servidor de emparejamiento…".to_owned()
    } else if let Some(error) = model
        .ui
        .sync_server_error
        .as_deref()
        .filter(|error| !error.trim().is_empty())
    {
        format!("No se pudo completar la operación: {error}")
    } else if running {
        let port = info.map_or(settings.sync_port, |info| info.port);
        let tracks = info.map_or(0, |info| info.track_count);
        format!(
            "Servidor activo · puerto {port} · {tracks} pistas · perfil {}",
            sync_profile_label(effective_profile)
        )
    } else if settings.sync_enabled {
        "Activada; esperando confirmación del servidor…".to_owned()
    } else {
        "Comparte biblioteca y control en la red local; los datos se muestran solo al revelarlos."
            .to_owned()
    };
    text_centered(
        renderer,
        &ellipsis(&status, fit_chars(sync.description.w, 12.0)),
        sync.description,
        12.0,
        Weight::Normal,
        Align::Left,
        if model.ui.sync_server_error.is_some() {
            theme.warning
        } else {
            theme.text_secondary
        },
    );
    let toggle_label = if busy == Some(true) {
        "Iniciando…"
    } else if busy == Some(false) {
        "Deteniendo…"
    } else if running {
        "Desactivar"
    } else {
        "Activar"
    };
    draw_sync_button(
        renderer,
        model,
        sync.toggle,
        toggle_label,
        112,
        true,
        busy.is_none(),
    );
    if let Some(reveal) = sync.reveal {
        draw_sync_button(
            renderer,
            model,
            reveal,
            if model.ui.sync_pairing_visible {
                "Ocultar QR y código"
            } else {
                "Mostrar QR y código"
            },
            130,
            false,
            true,
        );
    }
    draw_sync_button(
        renderer,
        model,
        sync.advanced_toggle,
        if model.ui.sync_advanced_open {
            "Ocultar ajustes"
        } else {
            "Ajustes de red"
        },
        131,
        false,
        true,
    );

    if let Some(advanced) = &sync.advanced {
        renderer.draw_rect(
            advanced.rect.x,
            advanced.rect.y,
            advanced.rect.w,
            advanced.rect.h,
            10.0,
            theme.bg.with_alpha(if theme.dark { 0.34 } else { 0.24 }),
        );
        border(renderer, advanced.rect, 10.0, theme.glass_border);
        text_centered(
            renderer,
            "Puerto de escucha (1024–65535)",
            Rect {
                x: advanced.rect.x + 14.0,
                y: advanced.rect.y + 9.0,
                w: (advanced.rect.w - 28.0).max(1.0),
                h: 18.0,
            },
            11.5,
            Weight::Medium,
            Align::Left,
            theme.text_secondary,
        );
        let field = advanced.port_field;
        let fallback = settings.sync_port.to_string();
        let draft = if model.ui.sync_port_focused {
            model.ui.sync_port_draft.as_str()
        } else {
            fallback.as_str()
        };
        renderer.draw_rect(
            field.x,
            field.y,
            field.w,
            field.h,
            8.0,
            theme.bg.with_alpha(if editable {
                if theme.dark {
                    0.72
                } else {
                    0.62
                }
            } else {
                0.42
            }),
        );
        border(
            renderer,
            field,
            8.0,
            if model.ui.sync_port_focused && editable {
                theme.accent
            } else {
                theme.border
            },
        );
        renderer.push_clip(field.x + 9.0, field.y, field.w - 18.0, field.h);
        text_centered(
            renderer,
            draft,
            Rect {
                x: field.x + 10.0,
                y: field.y,
                w: field.w - 20.0,
                h: field.h,
            },
            13.0,
            Weight::Medium,
            Align::Left,
            if editable { theme.text } else { theme.muted },
        );
        if model.ui.sync_port_focused && editable {
            let caret = field.x
                + 10.0
                + renderer.measure_text_width(draft, 13.0, Weight::Medium, FontFace::Ui);
            renderer.draw_rect(
                caret.min(field.right() - 10.0),
                field.y + 7.0,
                2.0,
                field.h - 14.0,
                1.0,
                theme.text,
            );
        }
        renderer.pop_clip();
        draw_sync_button(
            renderer,
            model,
            advanced.port_apply,
            "Aplicar puerto",
            133,
            false,
            busy.is_none(),
        );
        let hint_x = advanced.port_apply.right() + 12.0;
        let port_hint = if editable {
            "Requisito: número entero; si está activo, se reinicia."
        } else {
            "Espera a que termine la operación LAN en curso."
        };
        text_centered(
            renderer,
            &ellipsis(
                port_hint,
                fit_chars((advanced.rect.right() - 14.0 - hint_x).max(20.0), 11.0),
            ),
            Rect {
                x: hint_x,
                y: field.y,
                w: (advanced.rect.right() - 14.0 - hint_x).max(1.0),
                h: field.h,
            },
            11.0,
            Weight::Normal,
            Align::Left,
            theme.muted,
        );
        text_centered(
            renderer,
            "Perfil",
            Rect {
                x: advanced.rect.x + 14.0,
                y: advanced.rect.y + 74.0,
                w: 100.0,
                h: 28.0,
            },
            11.5,
            Weight::Medium,
            Align::Left,
            theme.text_secondary,
        );
        for (index, choice) in advanced.profile_choices.iter().enumerate() {
            let profile = match index {
                1 => ciacco_core::models::SyncProfile::Compact192,
                2 => ciacco_core::models::SyncProfile::Compact256,
                _ => ciacco_core::models::SyncProfile::Original,
            };
            let selected = effective_profile == profile;
            let hovered = editable && model.hover == Some(ControlId::SettingsToggle(choice.id));
            renderer.draw_rect(
                choice.rect.x,
                choice.rect.y,
                choice.rect.w,
                choice.rect.h,
                7.0,
                if selected {
                    if editable {
                        theme.accent_soft
                    } else {
                        theme.accent_soft.with_alpha(0.55)
                    }
                } else if !editable {
                    theme.elevated.with_alpha(0.55)
                } else if hovered {
                    theme.hover
                } else {
                    theme.elevated
                },
            );
            border(
                renderer,
                choice.rect,
                7.0,
                if (selected || hovered) && editable {
                    theme.accent
                } else {
                    theme.border
                },
            );
            text_centered(
                renderer,
                sync_profile_label(profile),
                choice.rect,
                11.5,
                Weight::SemiBold,
                Align::Center,
                if !editable {
                    theme.muted
                } else if selected {
                    theme.text
                } else {
                    theme.text_secondary
                },
            );
        }
    }

    if let Some(pairing) = &sync.pairing {
        renderer.draw_rect(
            pairing.rect.x,
            pairing.rect.y,
            pairing.rect.w,
            pairing.rect.h,
            10.0,
            theme.bg.with_alpha(if theme.dark { 0.46 } else { 0.34 }),
        );
        border(renderer, pairing.rect, 10.0, theme.glass_border);
        renderer.draw_rect(
            pairing.qr.x,
            pairing.qr.y,
            pairing.qr.w,
            pairing.qr.h,
            6.0,
            Color::WHITE,
        );
        let qr_svg = info
            .and_then(|info| info.qr_svg.as_deref())
            .filter(|svg| !svg.trim().is_empty());
        let drew_qr = qr_svg.is_some_and(|svg| {
            renderer.draw_svg(
                svg,
                pairing.qr.x + 4.0,
                pairing.qr.y + 4.0,
                pairing.qr.w - 8.0,
                pairing.qr.h - 8.0,
            )
        });
        if !drew_qr {
            text_centered(
                renderer,
                if running {
                    "QR no disponible"
                } else {
                    "QR al iniciar"
                },
                Rect {
                    x: pairing.qr.x + 8.0,
                    y: pairing.qr.y + pairing.qr.h * 0.5 - 12.0,
                    w: pairing.qr.w - 16.0,
                    h: 24.0,
                },
                11.5,
                Weight::Medium,
                Align::Center,
                Color::rgb(90, 90, 96),
            );
        }
        let details = pairing.details;
        let has_copy = pairing.copy_url.is_some() || pairing.copy_token.is_some();
        let text_w = (details.w - if has_copy { 116.0 } else { 0.0 }).max(60.0);
        let url = info.and_then(|info| info.url.as_deref());
        let token = info
            .and_then(|info| info.token.as_deref())
            .or_else(|| Some(settings.sync_token.as_str()))
            .filter(|token| !token.trim().is_empty());
        if running && url.is_some() {
            text_centered(
                renderer,
                "Enlace de emparejamiento",
                Rect {
                    x: details.x,
                    y: details.y,
                    w: text_w,
                    h: 16.0,
                },
                11.0,
                Weight::Medium,
                Align::Left,
                theme.muted,
            );
            text_centered(
                renderer,
                &ellipsis(url.unwrap_or(""), fit_chars(text_w, 12.5)),
                Rect {
                    x: details.x,
                    y: details.y + 15.0,
                    w: text_w,
                    h: 20.0,
                },
                12.5,
                Weight::Medium,
                Align::Left,
                theme.text,
            );
        } else {
            text_centered(
                renderer,
                &ellipsis(
                    "Inicia el servidor para generar aquí el enlace y el QR de esta sesión.",
                    fit_chars(text_w, 12.0),
                ),
                Rect {
                    x: details.x,
                    y: details.y + 6.0,
                    w: text_w,
                    h: 24.0,
                },
                12.0,
                Weight::Normal,
                Align::Left,
                theme.text_secondary,
            );
        }
        if let Some(copy) = pairing.copy_url {
            draw_sync_button(renderer, model, copy, "Copiar enlace", 137, false, true);
        }
        if let Some(token) = token {
            text_centered(
                renderer,
                "Token de emparejamiento",
                Rect {
                    x: details.x,
                    y: details.y + 43.0,
                    w: text_w,
                    h: 16.0,
                },
                11.0,
                Weight::Medium,
                Align::Left,
                theme.muted,
            );
            text_centered(
                renderer,
                &ellipsis(token, fit_chars(text_w, 12.5)),
                Rect {
                    x: details.x,
                    y: details.y + 58.0,
                    w: text_w,
                    h: 20.0,
                },
                12.5,
                Weight::Medium,
                Align::Left,
                theme.text,
            );
        }
        if let Some(copy) = pairing.copy_token {
            draw_sync_button(renderer, model, copy, "Copiar token", 138, false, true);
        }
        let wan_url = info.and_then(|info| info.wan_url.as_deref());
        if let Some(wan_rect) = pairing.wan_qr {
            renderer.draw_rect(
                wan_rect.x,
                wan_rect.y,
                wan_rect.w,
                wan_rect.h,
                5.0,
                Color::WHITE,
            );
            let wan_svg = info
                .and_then(|info| info.wan_qr_svg.as_deref())
                .filter(|svg| !svg.trim().is_empty());
            let drew_wan = wan_svg.is_some_and(|svg| {
                renderer.draw_svg(
                    svg,
                    wan_rect.x + 3.0,
                    wan_rect.y + 3.0,
                    wan_rect.w - 6.0,
                    wan_rect.h - 6.0,
                )
            });
            if !drew_wan {
                text_centered(
                    renderer,
                    "WAN",
                    Rect {
                        x: wan_rect.x + 4.0,
                        y: wan_rect.y,
                        w: wan_rect.w - 8.0,
                        h: wan_rect.h,
                    },
                    11.0,
                    Weight::SemiBold,
                    Align::Center,
                    Color::rgb(70, 70, 76),
                );
            }
            if let Some(copy) = pairing.copy_wan {
                draw_sync_button(renderer, model, copy, "Copiar WAN", 139, false, true);
            }
            text_centered(
                renderer,
                &ellipsis(
                    wan_url.unwrap_or("Acceso remoto sin URL"),
                    fit_chars(wan_rect.w - 6.0, 10.0),
                ),
                Rect {
                    x: wan_rect.x,
                    y: wan_rect.bottom() + 38.0,
                    w: wan_rect.w,
                    h: 18.0,
                },
                10.0,
                Weight::Normal,
                Align::Center,
                theme.muted,
            );
        }
        let gateway_rows: Vec<(String, Color)> = match info {
            None => vec![(
                "Acceso remoto no disponible mientras el servidor está detenido.".to_owned(),
                theme.muted,
            )],
            Some(info) => {
                let gateway = &info.gateway;
                let mut rows = Vec::new();
                let wan_url = gateway
                    .url
                    .as_deref()
                    .or(info.wan_url.as_deref())
                    .filter(|url| !url.trim().is_empty());
                if let Some(url) = wan_url {
                    rows.push((format!("WAN: {url}"), theme.text_secondary));
                }
                let ports = match (gateway.external_port, gateway.local_port) {
                    (0, local) if local > 0 => format!("local {local}"),
                    (external, 0) if external > 0 => format!("puerto externo {external}"),
                    (external, local) if external > 0 && local > 0 => {
                        format!("puerto externo {external} → local {local}")
                    }
                    _ => String::new(),
                };
                if let Some(ip) = gateway
                    .external_ip
                    .as_deref()
                    .filter(|ip| !ip.trim().is_empty())
                {
                    let detail = if ports.is_empty() {
                        format!("IP externa: {ip}")
                    } else {
                        format!("IP externa: {ip} · {ports}")
                    };
                    rows.push((detail, theme.muted));
                } else if gateway.available {
                    rows.push((
                        if ports.is_empty() {
                            "Acceso remoto disponible.".to_owned()
                        } else {
                            format!("Acceso remoto disponible · {ports}")
                        },
                        theme.muted,
                    ));
                }
                if let Some(error) = gateway
                    .error
                    .as_deref()
                    .filter(|error| !error.trim().is_empty())
                {
                    rows.push((format!("Acceso remoto: {error}"), theme.warning));
                } else if rows.is_empty() {
                    rows.push(("Acceso remoto no disponible.".to_owned(), theme.muted));
                }
                rows
            }
        };
        for (index, (line, color)) in gateway_rows.iter().take(3).enumerate() {
            let y = details.y + 84.0 + index as f32 * 18.0;
            if y + 17.0 > details.bottom() {
                break;
            }
            text_centered(
                renderer,
                &ellipsis(line, fit_chars(details.w, 10.3)),
                Rect {
                    x: details.x,
                    y,
                    w: details.w,
                    h: 17.0,
                },
                10.3,
                Weight::Normal,
                Align::Left,
                *color,
            );
        }
    }
}

fn draw_settings_error_button(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
    control: ControlId,
    primary: bool,
) {
    let theme = model.theme;
    let hovered = model.hover == Some(control);
    let fill = if primary {
        if hovered {
            vivid_accent(theme.accent, theme.dark)
        } else {
            theme.accent
        }
    } else if hovered {
        theme.hover
    } else {
        theme.elevated
    };
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 8.0, fill);
    border(
        renderer,
        rect,
        8.0,
        if hovered { theme.accent } else { theme.border },
    );
    text_centered(
        renderer,
        label,
        rect,
        12.0,
        Weight::SemiBold,
        Align::Center,
        if primary {
            readable_ink(fill)
        } else {
            theme.text
        },
    );
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let theme = model.theme;
    let stage = model.layout.stage;
    let geometry = geometry(model);
    let specs = rows(model);
    let pigment = pigment(theme);
    renderer.push_clip(stage.x, stage.y, stage.w, stage.h);

    draw_header_controls(renderer, model, &geometry);
    for tab in &geometry.group_tabs {
        draw_group_tab(renderer, model, tab, pigment);
    }
    for tab in &geometry.sub_tabs {
        draw_sub_tab(renderer, model, tab, pigment);
    }
    if geometry.width > 0.0 {
        renderer.draw_rect(
            geometry.left,
            geometry.navigation_bottom + 1.0,
            geometry.width,
            1.0,
            0.0,
            theme.glass_border,
        );
    }

    renderer.push_clip(
        geometry.content_clip.x,
        geometry.content_clip.y,
        geometry.content_clip.w,
        geometry.content_clip.h,
    );
    if geometry.search_heading.is_some() {
        draw_search_results(renderer, model, &geometry, pigment);
    } else if let Some(appearance) = &geometry.appearance {
        draw_appearance(renderer, model, appearance);
    } else {
        if let Some(sync) = &geometry.sync {
            draw_sync_card(renderer, model, sync);
        }
        let section = model.ui.settings_section.min(CATEGORIES.len() - 1);
        let section_specs = group_specs(section);
        for (side, group) in geometry.groups.iter().enumerate() {
            if group.bounds.bottom() <= geometry.content_clip.y
                || group.bounds.y >= geometry.content_clip.bottom()
            {
                continue;
            }
            renderer.draw_gradient_v(
                group.bounds.x,
                group.bounds.y,
                group.bounds.w,
                group.bounds.h,
                RADIUS_LG,
                theme.glass_card,
                theme.card_bottom,
            );
            border(renderer, group.bounds, RADIUS_LG, theme.glass_border);
            text_face_centered(
                renderer,
                section_specs[side].heading,
                group.heading,
                16.0,
                Weight::SemiBold,
                FontFace::Display,
                Align::Left,
                theme.text,
            );
            for row_geometry in &group.rows {
                if row_geometry.rect.bottom() <= geometry.content_clip.y
                    || row_geometry.rect.y >= geometry.content_clip.bottom()
                {
                    continue;
                }
                let Some(row) = specs.get(row_geometry.row_index) else {
                    continue;
                };
                draw_generic_row(renderer, model, row, row_geometry.rect);
            }
        }
    }
    renderer.pop_clip();

    if let Some(banner) = model.ui.settings_error.as_deref().and_then(|error| {
        settings_error_banner_geometry(stage, error, model.ui.settings_error_retry.is_some())
    }) {
        renderer.draw_rect(
            banner.rect.x,
            banner.rect.y,
            banner.rect.w,
            banner.rect.h,
            9.0,
            theme
                .warning
                .with_alpha(if theme.dark { 0.18 } else { 0.12 }),
        );
        border(renderer, banner.rect, 9.0, theme.warning);
        for (index, line) in banner.lines.iter().enumerate() {
            text_centered(
                renderer,
                line,
                Rect {
                    x: banner.message.x,
                    y: banner.message.y + index as f32 * SETTINGS_ERROR_LINE_HEIGHT,
                    w: banner.message.w,
                    h: SETTINGS_ERROR_LINE_HEIGHT,
                },
                SETTINGS_ERROR_FONT_SIZE,
                Weight::Medium,
                Align::Left,
                theme.text,
            );
        }
        if let Some(retry) = banner.retry {
            draw_settings_error_button(
                renderer,
                model,
                retry,
                "Reintentar",
                ControlId::SettingsErrorRetry,
                true,
            );
        }
        draw_settings_error_button(
            renderer,
            model,
            banner.dismiss,
            "Cerrar",
            ControlId::SettingsErrorDismiss,
            false,
        );
    }

    draw_scrollbar(renderer, model, &geometry);
    renderer.pop_clip();
}

const PLUGIN_CARD_HEIGHT: f32 = 224.0;
const PLUGIN_CARD_GAP: f32 = 16.0;

struct PluginsGeometry {
    eyebrow: Rect,
    title: Rect,
    subtitle: Rect,
    refresh_button: Rect,
    install_buttons: [Rect; 3],
    operation_error: Option<Rect>,
    cards: Vec<Rect>,
    offers_heading: Option<Rect>,
    report_rows: Vec<(Rect, Rect)>,
    offer_cards: Vec<(Rect, Rect)>,
    total_height: f32,
}

struct PluginOffer {
    title: String,
    description: String,
    version: String,
    source: &'static str,
    action: &'static str,
    control: ControlId,
}

fn plugin_offers(model: &ViewModel<'_>) -> Vec<PluginOffer> {
    let mut offers = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (index, manifest) in model.bundled_plugins.iter().enumerate() {
        if model
            .plugins
            .iter()
            .any(|plugin| plugin.manifest.id == manifest.id)
        {
            continue;
        }
        seen.insert(manifest.id.clone());
        offers.push(PluginOffer {
            title: manifest.name.clone(),
            description: if manifest.description.trim().is_empty() {
                "Plugin incluido con la aplicación.".to_owned()
            } else {
                manifest.description.clone()
            },
            version: manifest.version.clone(),
            source: "Incluido",
            action: "Instalar",
            control: ControlId::PluginInstallBundled(index),
        });
    }
    for (index, entry) in model.plugin_catalogue.iter().enumerate() {
        let installed = model
            .plugins
            .iter()
            .find(|plugin| plugin.manifest.id == entry.id);
        if installed.is_none() && seen.contains(&entry.id) {
            continue;
        }
        let Some(action) = plugin_offer_action(
            installed.map(|plugin| plugin.manifest.version.as_str()),
            &entry.version,
        ) else {
            continue;
        };
        offers.push(PluginOffer {
            title: entry.name.clone(),
            description: if entry.description.trim().is_empty() {
                format!("Repositorio · {}", entry.id)
            } else {
                entry.description.clone()
            },
            version: entry.version.clone(),
            source: "Repositorio",
            action,
            control: ControlId::PluginInstallRegistry(index),
        });
    }
    offers
}

fn plugin_offer_action(installed: Option<&str>, candidate: &str) -> Option<&'static str> {
    match installed {
        None => Some("Instalar"),
        Some(current) => match ciacco_core::update_check::is_newer_version(current, candidate) {
            Ok(true) => Some("Actualizar"),
            _ => None,
        },
    }
}

fn plugins_geometry(model: &ViewModel<'_>) -> PluginsGeometry {
    let stage = model.layout.stage;
    let (left, width) = page_metrics(stage);
    let top = stage.y + 26.0;
    let eyebrow = Rect {
        x: left,
        y: top,
        w: width,
        h: 16.0,
    };
    let title = Rect {
        x: left,
        y: top + 14.0,
        w: width,
        h: 44.0,
    };
    let subtitle = Rect {
        x: left,
        y: top + 60.0,
        w: width,
        h: 24.0,
    };
    let refresh_button = Rect {
        x: left + width - 148.0,
        y: subtitle.y - 2.0,
        w: 148.0,
        h: 30.0,
    };
    let install_buttons = [
        Rect {
            x: refresh_button.x - 8.0 - 98.0,
            y: refresh_button.y,
            w: 98.0,
            h: 30.0,
        },
        Rect {
            x: refresh_button.x - 16.0 - 196.0,
            y: refresh_button.y,
            w: 98.0,
            h: 30.0,
        },
        Rect {
            x: refresh_button.x - 24.0 - 294.0,
            y: refresh_button.y,
            w: 98.0,
            h: 30.0,
        },
    ];
    let operation_error = model.ui.plugin_operation_error.as_ref().map(|_| Rect {
        x: left,
        y: subtitle.bottom() + 10.0,
        w: width,
        h: 32.0,
    });
    let cards_top = subtitle.bottom() + 20.0 + if operation_error.is_some() { 40.0 } else { 0.0 };
    let columns = if width >= 680.0 { 2 } else { 1 };
    let count = 1 + model.plugins.len();
    let scroll = model.scroll.stage.max(0.0);
    let card_w = if columns == 2 {
        ((width - PLUGIN_CARD_GAP) * 0.5).max(0.0)
    } else {
        width
    };
    let cards = (0..count)
        .map(|index| {
            let column = index % columns;
            let row = index / columns;
            Rect {
                x: left + column as f32 * (card_w + PLUGIN_CARD_GAP),
                y: cards_top + row as f32 * (PLUGIN_CARD_HEIGHT + PLUGIN_CARD_GAP) - scroll,
                w: card_w,
                h: PLUGIN_CARD_HEIGHT,
            }
        })
        .collect();
    let rows = count.div_ceil(columns);
    let installed_bottom =
        cards_top + rows as f32 * (PLUGIN_CARD_HEIGHT + PLUGIN_CARD_GAP) - PLUGIN_CARD_GAP;
    let offers = plugin_offers(model);
    let mut offers_heading = None;
    let mut report_rows = Vec::new();
    let mut offer_cards = Vec::new();
    let mut offers_bottom = installed_bottom;
    if !offers.is_empty()
        || model.ui.plugin_catalogue_loading
        || model.ui.plugin_catalogue_error.is_some()
        || !model.ui.plugin_catalogue_reports.is_empty()
    {
        let heading = Rect {
            x: left,
            y: installed_bottom + 26.0,
            w: width,
            h: 28.0,
        };
        offers_heading = Some(heading);
        let grid_top = heading.bottom() + 8.0;
        let report_row_h = 44.0;
        let report_gap = 6.0;
        let mut cursor_y = grid_top;
        for _ in 0..model.ui.plugin_catalogue_reports.len() {
            let row = Rect {
                x: left,
                y: cursor_y - scroll,
                w: width,
                h: report_row_h,
            };
            let retry = Rect {
                x: row.right() - 12.0 - 98.0,
                y: row.y + 7.0,
                w: 98.0,
                h: 30.0,
            };
            report_rows.push((row, retry));
            cursor_y += report_row_h + report_gap;
        }
        if !report_rows.is_empty() {
            cursor_y += 6.0;
        }
        let offers_grid_top = cursor_y;
        let card_h = 150.0;
        let card_gap = 14.0;
        for (index, offer) in offers.iter().enumerate() {
            let column = index % columns;
            let row = index / columns;
            let card = Rect {
                x: left + column as f32 * (card_w + PLUGIN_CARD_GAP),
                y: offers_grid_top + row as f32 * (card_h + card_gap) - scroll,
                w: card_w,
                h: card_h,
            };
            let button = Rect {
                x: card.right() - 20.0 - 112.0,
                y: card.bottom() - 16.0 - 30.0,
                w: 112.0,
                h: 30.0,
            };
            let _ = offer;
            offer_cards.push((card, button));
        }
        offers_bottom = if offers.is_empty() {
            if report_rows.is_empty() {
                grid_top
            } else {
                offers_grid_top - 12.0
            }
        } else {
            offers_grid_top + offers.len().div_ceil(columns) as f32 * (card_h + card_gap) - card_gap
        };
    }
    let total_height = (offers_bottom + 24.0 - stage.y).max(stage.h);
    PluginsGeometry {
        eyebrow,
        title,
        subtitle,
        refresh_button,
        install_buttons,
        operation_error,
        cards,
        offers_heading,
        report_rows,
        offer_cards,
        total_height,
    }
}

pub fn plugins_content_height(model: &ViewModel<'_>) -> f32 {
    plugins_geometry(model).total_height
}

fn plugin_toggle_rect(card: Rect) -> Rect {
    Rect {
        x: card.right() - 20.0 - 104.0,
        y: card.bottom() - 18.0 - 32.0,
        w: 104.0,
        h: 32.0,
    }
}

fn plugin_uninstall_rect(card: Rect) -> Rect {
    let toggle = plugin_toggle_rect(card);
    Rect {
        x: toggle.x - 8.0 - 108.0,
        y: toggle.y,
        w: 108.0,
        h: toggle.h,
    }
}

fn plugin_explore_rect(card: Rect) -> Rect {
    Rect {
        x: card.x + 20.0,
        y: card.bottom() - 18.0 - 32.0,
        w: 108.0,
        h: 32.0,
    }
}

pub fn plugins_hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    if let Some(control) = plugin_overlay_hit_test(model, x, y) {
        return Some(control);
    }
    if model.ui.plugin_consent.is_some()
        || model.ui.plugin_install_url_open
        || model.ui.plugin_browser.is_some()
    {
        return None;
    }
    let geometry = plugins_geometry(model);
    if geometry.refresh_button.contains(x, y) {
        return Some(ControlId::PluginCatalogueRefresh);
    }
    for (index, (rect, control)) in geometry
        .install_buttons
        .iter()
        .zip([
            ControlId::PluginInstallPath,
            ControlId::PluginInstallZip,
            ControlId::PluginInstallUrl,
        ])
        .enumerate()
    {
        if rect.contains(x, y) {
            let _ = index;
            return Some(control);
        }
    }
    for (index, (_, retry_rect)) in geometry.report_rows.iter().enumerate() {
        if retry_rect.contains(x, y) && !model.ui.plugin_catalogue_loading {
            return Some(ControlId::PluginCatalogueRetry(index));
        }
    }
    for (index, (_, button)) in geometry.offer_cards.iter().enumerate() {
        if button.contains(x, y) {
            let offers = plugin_offers(model);
            if let Some(offer) = offers.get(index) {
                return Some(offer.control);
            }
        }
    }
    geometry
        .cards
        .iter()
        .enumerate()
        .skip(1)
        .find_map(|(card_index, card)| {
            if plugin_toggle_rect(*card).contains(x, y) {
                Some(ControlId::PluginToggle(card_index - 1))
            } else if plugin_uninstall_rect(*card).contains(x, y) {
                Some(ControlId::PluginUninstall(card_index - 1))
            } else if model
                .plugins
                .get(card_index - 1)
                .is_some_and(plugin_connected)
                && plugin_explore_rect(*card).contains(x, y)
            {
                Some(ControlId::PluginExplore(card_index - 1))
            } else {
                None
            }
        })
}

struct PluginCardData {
    title: String,
    description: String,
    icon: &'static str,
    badge: String,
    warning: bool,
    metrics: Vec<(String, &'static str)>,
}

pub fn plugin_connected(plugin: &PluginInfo) -> bool {
    if !plugin.enabled {
        return false;
    }
    match plugin.manifest.service.as_ref() {
        None => true,
        Some(_) => plugin.service.as_ref().is_some_and(|service| {
            service.installed && service.state == PluginServiceState::Running
        }),
    }
}

fn plugin_service_label(plugin: &PluginInfo) -> Option<&'static str> {
    plugin.manifest.service.as_ref()?;
    let Some(service) = plugin.service.as_ref() else {
        return Some("Sin instalar");
    };
    Some(match service.state {
        PluginServiceState::NotInstalled => "Sin instalar",
        PluginServiceState::Failed => "Error",
        PluginServiceState::Starting => "Iniciando…",
        PluginServiceState::Running if plugin.enabled => "Conectada",
        PluginServiceState::Stopped if plugin.enabled => "Desconectada",
        PluginServiceState::Running | PluginServiceState::Stopped => "Desactivada",
    })
}

fn plugin_badge(plugin: &PluginInfo) -> &'static str {
    if plugin.manifest.session_only {
        return "Solo sesión";
    }
    if plugin.manifest.service.is_some() {
        return plugin_service_label(plugin).unwrap_or("Sin instalar");
    }
    if plugin.enabled {
        "Activa"
    } else {
        "Desactivada"
    }
}

fn plugin_toggle_label(plugin: &PluginInfo) -> &'static str {
    if plugin.manifest.service.is_none() {
        return if plugin.enabled {
            "Desactivar"
        } else {
            "Activar"
        };
    }
    if plugin_connected(plugin) {
        "Desconectar"
    } else if plugin
        .service
        .as_ref()
        .is_some_and(|service| service.state == PluginServiceState::Failed)
    {
        "Reintentar"
    } else {
        "Conectar"
    }
}

fn plugin_cards(model: &ViewModel<'_>) -> Vec<PluginCardData> {
    let settings = model.settings;
    let internet = settings.internet_enabled;
    let online_catalogue = internet && settings.plugin_catalogue_online;
    let registries = settings.plugin_registries.len();
    let (description, badge, warning) = if !internet {
        (
            "El acceso a Internet está bloqueado en Ajustes.",
            "Bloqueado",
            true,
        )
    } else if !settings.plugin_catalogue_online {
        (
            "La consulta de catálogos públicos está desactivada.",
            "Solo local",
            false,
        )
    } else if registries == 0 {
        (
            "Sin repositorios externos configurados; el catálogo público sigue disponible.",
            "En línea",
            false,
        )
    } else {
        (
            "Repositorios configurados para consultar el catálogo de plugins.",
            "En línea",
            false,
        )
    };
    let active_plugins = model
        .plugins
        .iter()
        .filter(|plugin| plugin_connected(plugin))
        .count();
    let mut cards = vec![PluginCardData {
        title: "Estado de fuentes".to_owned(),
        description: description.to_owned(),
        icon: "plugin",
        badge: badge.to_owned(),
        warning,
        metrics: vec![
            (model.library.track_count().to_string(), "Canciones"),
            (
                format!("{active_plugins}/{}", model.plugins.len()),
                "Plugins activos",
            ),
            (
                if internet && online_catalogue {
                    "En línea".to_owned()
                } else if internet {
                    "Local".to_owned()
                } else {
                    "Bloqueado".to_owned()
                },
                "Catálogo",
            ),
        ],
    }];
    for plugin in model.plugins {
        let manifest = &plugin.manifest;
        let badge = plugin_badge(plugin);
        let mut description = if manifest.description.trim().is_empty() {
            format!("{} · versión {}", manifest.id, manifest.version)
        } else {
            format!("{} · {}", manifest.description.trim(), manifest.version)
        };
        if let Some(label) = plugin_service_label(plugin) {
            description.push_str(&format!(" · Servicio: {label}"));
        }
        cards.push(PluginCardData {
            title: manifest.name.clone(),
            description,
            icon: "plugin",
            badge: badge.to_owned(),
            warning: !plugin_connected(plugin) && !manifest.session_only,
            metrics: vec![
                (manifest.version.clone(), "Versión"),
                (manifest.capabilities.len().to_string(), "Capacidades"),
                (manifest.allowed_domains.len().to_string(), "Dominios"),
            ],
        });
    }
    cards
}

fn draw_plugin_card(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    card: &PluginCardData,
    rect: Rect,
    pigment: Color,
) {
    let theme = model.theme;
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    renderer.draw_gradient_v(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        RADIUS_LG,
        theme.glass_card,
        theme.card_bottom,
    );
    border(renderer, rect, RADIUS_LG, theme.glass_border);

    let badge_w = (card.badge.chars().count() as f32 * 6.8 + 24.0).clamp(64.0, 112.0);
    let badge = Rect {
        x: rect.right() - 20.0 - badge_w,
        y: rect.y + 20.0,
        w: badge_w,
        h: 24.0,
    };
    renderer.draw_rect(
        badge.x,
        badge.y,
        badge.w,
        badge.h,
        badge.h * 0.5,
        if card.warning {
            theme.warning.with_alpha(0.16)
        } else {
            theme.accent_soft
        },
    );
    text_centered(
        renderer,
        &card.badge,
        badge,
        11.0,
        Weight::SemiBold,
        Align::Center,
        if card.warning { theme.warning } else { pigment },
    );

    let mark = Rect {
        x: rect.x + 20.0,
        y: rect.y + 20.0,
        w: 44.0,
        h: 44.0,
    };
    renderer.draw_rect(
        mark.x,
        mark.y,
        mark.w,
        mark.h,
        RADIUS_MD,
        if card.warning {
            theme.hover
        } else {
            theme.accent_soft
        },
    );
    icon(
        renderer,
        card.icon,
        mark.inset(11.0),
        if card.warning {
            theme.text_secondary
        } else {
            pigment
        },
    );

    let text_x = mark.right() + 14.0;
    let title_w = (badge.x - text_x - 10.0).max(80.0);
    let title = ellipsis(&card.title, fit_chars(title_w, 16.0));
    text_face_centered(
        renderer,
        &title,
        Rect {
            x: text_x,
            y: rect.y + 18.0,
            w: title_w,
            h: 24.0,
        },
        16.0,
        Weight::SemiBold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let description_w = (rect.right() - 20.0 - text_x).max(80.0);
    let description = ellipsis(&card.description, fit_chars(description_w, 12.0));
    text_centered(
        renderer,
        &description,
        Rect {
            x: text_x,
            y: rect.y + 44.0,
            w: description_w,
            h: 20.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );

    let metrics = Rect {
        x: rect.x + 20.0,
        y: rect.y + 88.0,
        w: (rect.w - 40.0).max(1.0),
        h: 84.0,
    };
    let gap = 8.0;
    let metric_w = ((metrics.w - gap * 2.0) / 3.0).max(1.0);
    let value_width = (metric_w - 20.0).max(1.0);
    let value_size = if value_width < 82.0 {
        16.0
    } else if value_width < 104.0 {
        19.0
    } else {
        24.0
    };
    for (index, (value, caption)) in card.metrics.iter().enumerate() {
        let metric = Rect {
            x: metrics.x + index as f32 * (metric_w + gap),
            y: metrics.y,
            w: metric_w,
            h: metrics.h,
        };
        renderer.draw_rect(
            metric.x,
            metric.y,
            metric.w,
            metric.h,
            RADIUS_MD,
            theme.glass_inset,
        );
        border(renderer, metric, RADIUS_MD, theme.glass_inset_border);
        let value = ellipsis(value, fit_chars(value_width, value_size));
        text_face(
            renderer,
            &value,
            Rect {
                x: metric.x + 10.0,
                y: metric.y + 12.0,
                w: value_width,
                h: 30.0,
            },
            value_size,
            Weight::Bold,
            FontFace::Display,
            Align::Left,
            pigment,
        );
        let caption = ellipsis(caption, fit_chars(value_width, 11.0));
        text_centered(
            renderer,
            &caption,
            Rect {
                x: metric.x + 10.0,
                y: metric.y + 48.0,
                w: value_width,
                h: 18.0,
            },
            11.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
}

fn draw_plugin_action_button(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
    control: ControlId,
    primary: bool,
) {
    let theme = model.theme;
    let hovered = model.hover == Some(control);
    let fill = if primary {
        if hovered {
            vivid_accent(theme.accent, theme.dark)
        } else {
            theme.accent
        }
    } else if hovered {
        theme.hover
    } else {
        theme.elevated
    };
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 9.0, fill);
    border(
        renderer,
        rect,
        9.0,
        if hovered { theme.accent } else { theme.border },
    );
    text_centered(
        renderer,
        label,
        rect,
        12.0,
        Weight::SemiBold,
        Align::Center,
        if primary {
            readable_ink(fill)
        } else {
            theme.text
        },
    );
}

pub fn draw_plugins(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let theme = model.theme;
    let stage = model.layout.stage;
    let geometry = plugins_geometry(model);
    let cards = plugin_cards(model);
    let pigment = pigment(theme);
    renderer.push_clip(stage.x, stage.y, stage.w, stage.h);
    text(
        renderer,
        "SERVICIOS",
        geometry.eyebrow,
        10.5,
        Weight::SemiBold,
        Align::Left,
        pigment,
    );
    text_face(
        renderer,
        "Plugins",
        geometry.title,
        34.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let subtitle_width = (geometry.install_buttons[2].x - geometry.subtitle.x - 16.0).max(90.0);
    text(
        renderer,
        &ellipsis(
            "Instala, activa y administra los plugins de la biblioteca.",
            fit_chars(subtitle_width, 13.5),
        ),
        Rect {
            w: subtitle_width,
            ..geometry.subtitle
        },
        13.5,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    for ((rect, label), control) in geometry
        .install_buttons
        .iter()
        .zip(["Carpeta…", "ZIP…", "URL…"])
        .zip([
            ControlId::PluginInstallPath,
            ControlId::PluginInstallZip,
            ControlId::PluginInstallUrl,
        ])
    {
        draw_plugin_action_button(renderer, model, *rect, label, control, false);
    }
    draw_plugin_action_button(
        renderer,
        model,
        geometry.refresh_button,
        if model.ui.plugin_catalogue_loading {
            "Actualizando…"
        } else {
            "Actualizar catálogo"
        },
        ControlId::PluginCatalogueRefresh,
        false,
    );
    if let Some(error_rect) = geometry.operation_error {
        let error = model
            .ui
            .plugin_operation_error
            .as_deref()
            .unwrap_or_default();
        renderer.draw_rect(
            error_rect.x,
            error_rect.y,
            error_rect.w,
            error_rect.h,
            9.0,
            theme
                .warning
                .with_alpha(if theme.dark { 0.16 } else { 0.11 }),
        );
        border(renderer, error_rect, 9.0, theme.warning);
        text_centered(
            renderer,
            &ellipsis(error, fit_chars((error_rect.w - 24.0).max(80.0), 12.0)),
            Rect {
                x: error_rect.x + 12.0,
                y: error_rect.y,
                w: error_rect.w - 24.0,
                h: error_rect.h,
            },
            12.0,
            Weight::Medium,
            Align::Left,
            theme.text,
        );
    }
    for (index, (card, rect)) in cards.iter().zip(&geometry.cards).enumerate() {
        if rect.bottom() < stage.y || rect.y > stage.bottom() {
            continue;
        }
        draw_plugin_card(renderer, model, card, *rect, pigment);
        if index > 0 {
            let Some(plugin) = model.plugins.get(index - 1) else {
                continue;
            };
            let control = ControlId::PluginToggle(index - 1);
            let hovered = model.hover == Some(control);
            let button = plugin_toggle_rect(*rect);
            let primary = !plugin_connected(plugin);
            draw_plugin_action_button(
                renderer,
                model,
                button,
                plugin_toggle_label(plugin),
                control,
                primary,
            );
            let _ = hovered;
            let uninstall = plugin_uninstall_rect(*rect);
            let confirming =
                model.ui.plugin_uninstall_confirm.as_deref() == Some(plugin.manifest.id.as_str());
            draw_plugin_action_button(
                renderer,
                model,
                uninstall,
                if confirming { "¿Confirmar?" } else { "Quitar" },
                ControlId::PluginUninstall(index - 1),
                false,
            );
            if plugin_connected(plugin) {
                draw_plugin_action_button(
                    renderer,
                    model,
                    plugin_explore_rect(*rect),
                    "Explorar",
                    ControlId::PluginExplore(index - 1),
                    false,
                );
            }
        }
    }
    if let Some(heading) = geometry.offers_heading {
        text_face(
            renderer,
            "Disponibles para instalar",
            heading,
            20.0,
            Weight::SemiBold,
            FontFace::Display,
            Align::Left,
            theme.text,
        );
        let offers = plugin_offers(model);
        let note = if model.ui.plugin_catalogue_loading {
            "Consultando repositorios…".to_owned()
        } else if let Some(error) = model.ui.plugin_catalogue_error.as_deref() {
            ellipsis(error, 72)
        } else if !model.settings.internet_enabled {
            "Sin conexión: se muestran los plugins incluidos y la caché del catálogo.".to_owned()
        } else if offers.is_empty() {
            "Todo lo disponible ya está instalado.".to_owned()
        } else {
            format!("{} disponibles", offers.len())
        };
        let note_width = (heading.w * 0.55).max(120.0);
        if !note.is_empty() {
            let short = ellipsis(&note, fit_chars(note_width, 11.0));
            text_centered(
                renderer,
                &short,
                Rect {
                    x: heading.right() - note_width,
                    y: heading.y + 4.0,
                    w: note_width,
                    h: 20.0,
                },
                11.0,
                Weight::Normal,
                Align::Right,
                theme.text_secondary,
            );
        }
        for (index, ((row, retry), report)) in geometry
            .report_rows
            .iter()
            .zip(model.ui.plugin_catalogue_reports.iter())
            .enumerate()
        {
            if row.bottom() < stage.y || row.y > stage.bottom() {
                continue;
            }
            renderer.draw_rect(row.x, row.y, row.w, row.h, RADIUS_MD, theme.glass_inset);
            border(renderer, *row, RADIUS_MD, theme.glass_inset_border);
            let content_w = (retry.x - row.x - 24.0).max(80.0);
            let headline = format!(
                "{} · {} · {} ({} plugins)",
                if report.title.trim().is_empty() {
                    report.address.as_str()
                } else {
                    report.title.as_str()
                },
                report.address,
                report.state,
                report.count
            );
            text(
                renderer,
                &ellipsis(&headline, fit_chars(content_w, 12.0)),
                Rect {
                    x: row.x + 12.0,
                    y: row.y + 4.0,
                    w: content_w,
                    h: 18.0,
                },
                12.0,
                Weight::SemiBold,
                Align::Left,
                theme.text,
            );
            let detail = report
                .issue
                .as_deref()
                .map(|issue| format!("Incidencia: {issue}"))
                .unwrap_or_else(|| format!("Catálogo de {}", report.address));
            text(
                renderer,
                &ellipsis(&detail, fit_chars(content_w, 10.5)),
                Rect {
                    x: row.x + 12.0,
                    y: row.y + 22.0,
                    w: content_w,
                    h: 16.0,
                },
                10.5,
                Weight::Normal,
                Align::Left,
                if report.issue.is_some() {
                    theme.warning
                } else {
                    theme.text_secondary
                },
            );
            draw_plugin_action_button(
                renderer,
                model,
                *retry,
                if model.ui.plugin_catalogue_loading {
                    "Espera…"
                } else {
                    "Reintentar"
                },
                ControlId::PluginCatalogueRetry(index),
                false,
            );
        }
        for (index, ((card, button), offer)) in
            geometry.offer_cards.iter().zip(offers.iter()).enumerate()
        {
            if card.bottom() < stage.y || card.y > stage.bottom() {
                continue;
            }
            renderer.draw_gradient_v(
                card.x,
                card.y,
                card.w,
                card.h,
                RADIUS_LG,
                theme.glass_card,
                theme.card_bottom,
            );
            border(renderer, *card, RADIUS_LG, theme.glass_border);
            let badge = format!("{} · {}", offer.source, offer.version);
            let badge_w =
                (badge.chars().count() as f32 * 6.4 + 22.0).clamp(72.0, (card.w - 40.0).max(72.0));
            let badge_rect = Rect {
                x: card.x + 18.0,
                y: card.y + 16.0,
                w: badge_w,
                h: 22.0,
            };
            renderer.draw_rect(
                badge_rect.x,
                badge_rect.y,
                badge_rect.w,
                badge_rect.h,
                badge_rect.h * 0.5,
                theme.accent_soft,
            );
            text_centered(
                renderer,
                &ellipsis(&badge, 28),
                badge_rect,
                10.5,
                Weight::SemiBold,
                Align::Center,
                pigment,
            );
            text_face(
                renderer,
                &ellipsis(&offer.title, fit_chars((card.w - 36.0).max(80.0), 18.0)),
                Rect {
                    x: card.x + 18.0,
                    y: card.y + 46.0,
                    w: (card.w - 36.0).max(80.0),
                    h: 26.0,
                },
                18.0,
                Weight::SemiBold,
                FontFace::Display,
                Align::Left,
                theme.text,
            );
            text_centered(
                renderer,
                &ellipsis(
                    &offer.description,
                    fit_chars((card.w - 36.0).max(80.0), 12.0),
                ),
                Rect {
                    x: card.x + 18.0,
                    y: card.y + 76.0,
                    w: (card.w - 36.0).max(80.0),
                    h: 34.0,
                },
                12.0,
                Weight::Normal,
                Align::Left,
                theme.text_secondary,
            );
            draw_plugin_action_button(renderer, model, *button, offer.action, offer.control, true);
            let _ = index;
        }
    }
    if model.plugins.is_empty()
        && geometry.offers_heading.is_none()
        && model.plugin_catalogue.is_empty()
    {
        if let Some(summary) = geometry.cards.first() {
            let empty = Rect {
                x: summary.x,
                y: summary.bottom() + 14.0,
                w: summary.w,
                h: 70.0,
            };
            if empty.y <= stage.bottom() && empty.bottom() >= stage.y {
                renderer.draw_rect(
                    empty.x,
                    empty.y,
                    empty.w,
                    empty.h,
                    RADIUS_LG,
                    theme.glass_inset,
                );
                border(renderer, empty, RADIUS_LG, theme.glass_inset_border);
                text_centered(
                    renderer,
                    "No hay plugins instalados en este perfil",
                    Rect {
                        x: empty.x + 16.0,
                        y: empty.y + 12.0,
                        w: empty.w - 32.0,
                        h: 24.0,
                    },
                    14.0,
                    Weight::SemiBold,
                    Align::Left,
                    theme.text,
                );
                text_centered(
                    renderer,
                    "Instala un plugin incluido o explora el catálogo de repositorios.",
                    Rect {
                        x: empty.x + 16.0,
                        y: empty.y + 38.0,
                        w: empty.w - 32.0,
                        h: 20.0,
                    },
                    12.0,
                    Weight::Normal,
                    Align::Left,
                    theme.text_secondary,
                );
            }
        }
    }
    draw_plugin_overlays(renderer, model);
    renderer.pop_clip();
}

fn centered_plugin_modal(stage: Rect, max_w: f32, max_h: f32) -> Rect {
    let w = max_w.min((stage.w - 32.0).max(260.0));
    let h = max_h.min((stage.h - 24.0).max(220.0));
    Rect {
        x: stage.x + (stage.w - w) * 0.5,
        y: stage.y + (stage.h - h) * 0.5,
        w,
        h,
    }
}

struct PluginUrlGeometry {
    panel: Rect,
    fields: [Rect; 2],
    submit: Rect,
    cancel: Rect,
}

fn plugin_url_geometry(model: &ViewModel<'_>) -> PluginUrlGeometry {
    let panel = centered_plugin_modal(model.layout.stage, 620.0, 286.0);
    let field_w = (panel.w - 48.0).max(120.0);
    let fields = [
        Rect {
            x: panel.x + 24.0,
            y: panel.y + 88.0,
            w: field_w,
            h: 34.0,
        },
        Rect {
            x: panel.x + 24.0,
            y: panel.y + 148.0,
            w: field_w,
            h: 34.0,
        },
    ];
    let button_y = panel.bottom() - 22.0 - 34.0;
    PluginUrlGeometry {
        panel,
        fields,
        submit: Rect {
            x: panel.right() - 24.0 - 128.0,
            y: button_y,
            w: 128.0,
            h: 34.0,
        },
        cancel: Rect {
            x: panel.right() - 24.0 - 128.0 - 10.0 - 96.0,
            y: button_y,
            w: 96.0,
            h: 34.0,
        },
    }
}

struct PluginConsentGeometry {
    panel: Rect,
    accept: Rect,
    cancel: Rect,
}

fn plugin_consent_geometry(model: &ViewModel<'_>) -> PluginConsentGeometry {
    let panel = centered_plugin_modal(model.layout.stage, 680.0, 430.0);
    let button_y = panel.bottom() - 22.0 - 36.0;
    PluginConsentGeometry {
        panel,
        accept: Rect {
            x: panel.right() - 24.0 - 154.0,
            y: button_y,
            w: 154.0,
            h: 36.0,
        },
        cancel: Rect {
            x: panel.right() - 24.0 - 154.0 - 10.0 - 104.0,
            y: button_y,
            w: 104.0,
            h: 36.0,
        },
    }
}

const PLUGIN_BROWSER_ROW_H: f32 = 58.0;
const PLUGIN_BROWSER_ROW_GAP: f32 = 6.0;
const PLUGIN_BROWSER_PAGER_BAND_H: f32 = 42.0;
const PLUGIN_BROWSER_DOWNLOAD_H: f32 = 48.0;
const PLUGIN_BROWSER_DOWNLOAD_GAP: f32 = 8.0;
const PLUGIN_BROWSER_NOTICE_H: f32 = 22.0;

#[derive(Clone, Copy, Debug, Default)]
struct PluginBrowserCapabilities {
    stream: bool,
    download: bool,
    search: bool,
    import_playlists: bool,
    import_likes: bool,
    import_subscriptions: bool,
}

fn plugin_browser_capabilities(
    model: &ViewModel<'_>,
    browser: &crate::state::PluginBrowserState,
) -> PluginBrowserCapabilities {
    let Some(plugin) = model
        .plugins
        .iter()
        .find(|plugin| plugin.manifest.id == browser.plugin_id && plugin_connected(plugin))
    else {
        return PluginBrowserCapabilities::default();
    };
    let has = |capability: ciacco_core::plugins::PluginCapability| {
        plugin.manifest.capabilities.contains(&capability)
    };
    PluginBrowserCapabilities {
        stream: has(ciacco_core::plugins::PluginCapability::Stream),
        download: has(ciacco_core::plugins::PluginCapability::Download)
            && !plugin.manifest.session_only,
        search: has(ciacco_core::plugins::PluginCapability::Search),
        import_playlists: has(ciacco_core::plugins::PluginCapability::ImportPlaylists),
        import_likes: has(ciacco_core::plugins::PluginCapability::ImportLikes),
        import_subscriptions: has(ciacco_core::plugins::PluginCapability::ImportSubscriptions),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PluginTrackAction {
    Play,
    Radio,
    Related,
    Download,
}

fn plugin_track_action_label(action: PluginTrackAction, compact: bool) -> &'static str {
    match action {
        PluginTrackAction::Play if compact => "Reprod.",
        PluginTrackAction::Play => "Reproducir",
        PluginTrackAction::Radio => "Radio",
        PluginTrackAction::Related if compact => "Rel.",
        PluginTrackAction::Related => "Relacionados",
        PluginTrackAction::Download if compact => "Bajar",
        PluginTrackAction::Download => "Descargar",
    }
}

fn plugin_track_action_width(action: PluginTrackAction, compact: bool) -> f32 {
    match action {
        PluginTrackAction::Play if compact => 68.0,
        PluginTrackAction::Play => 88.0,
        PluginTrackAction::Radio if compact => 54.0,
        PluginTrackAction::Radio => 56.0,
        PluginTrackAction::Related if compact => 56.0,
        PluginTrackAction::Related => 102.0,
        PluginTrackAction::Download if compact => 58.0,
        PluginTrackAction::Download => 84.0,
    }
}

#[derive(Clone, Copy, Debug)]
struct PluginTrackActionLayout {
    play: Option<Rect>,
    radio: Option<Rect>,
    related: Option<Rect>,
    download: Option<Rect>,
    text_width: f32,
    compact: bool,
}

fn plugin_track_action_layout(
    rect: Rect,
    capabilities: PluginBrowserCapabilities,
) -> PluginTrackActionLayout {
    let mut actions = Vec::new();
    if capabilities.stream {
        actions.push(PluginTrackAction::Play);
    }
    if capabilities.search {
        actions.push(PluginTrackAction::Radio);
        actions.push(PluginTrackAction::Related);
    }
    if capabilities.download {
        actions.push(PluginTrackAction::Download);
    }
    let gap = 6.0;
    let total_width = |compact: bool| {
        actions
            .iter()
            .map(|action| plugin_track_action_width(*action, compact))
            .sum::<f32>()
            + gap * actions.len().saturating_sub(1) as f32
    };
    let full_total = total_width(false);
    let compact = !actions.is_empty() && rect.w - 12.0 - full_total - 10.0 - 14.0 < 110.0;
    let total = total_width(compact);
    let actions_x = rect.right() - 12.0 - total;
    let mut x = actions_x;
    let y = rect.y + (rect.h - 30.0) * 0.5;
    let mut layout = PluginTrackActionLayout {
        play: None,
        radio: None,
        related: None,
        download: None,
        text_width: (rect.w - 28.0).max(0.0),
        compact,
    };
    for action in actions {
        let width = plugin_track_action_width(action, compact);
        let button = Rect {
            x,
            y,
            w: width,
            h: 30.0,
        };
        match action {
            PluginTrackAction::Play => layout.play = Some(button),
            PluginTrackAction::Radio => layout.radio = Some(button),
            PluginTrackAction::Related => layout.related = Some(button),
            PluginTrackAction::Download => layout.download = Some(button),
        }
        x += width + gap;
    }
    if layout.play.is_some()
        || layout.radio.is_some()
        || layout.related.is_some()
        || layout.download.is_some()
    {
        layout.text_width = (actions_x - 10.0 - (rect.x + 14.0)).max(0.0);
    }
    layout
}

#[derive(Clone, Copy, Debug)]
struct PluginBrowserRowGeometry {
    rect: Rect,
    index: usize,
    is_track: bool,
    play: Option<Rect>,
    radio: Option<Rect>,
    related: Option<Rect>,
    download: Option<Rect>,
    text_width: f32,
    compact_actions: bool,
}

fn plugin_browser_row_capacity(height: f32) -> usize {
    if !height.is_finite() || height <= 0.0 {
        return 0;
    }
    ((height + PLUGIN_BROWSER_ROW_GAP) / (PLUGIN_BROWSER_ROW_H + PLUGIN_BROWSER_ROW_GAP)).floor()
        as usize
}

fn plugin_browser_rows(
    area: Rect,
    items: &[ciacco_core::plugins::PluginSearchItem],
    capabilities: PluginBrowserCapabilities,
    scroll: usize,
) -> Vec<PluginBrowserRowGeometry> {
    let capacity = plugin_browser_row_capacity(area.h);
    let start = scroll.min(items.len().saturating_sub(capacity));
    let visible = items.len().saturating_sub(start).min(capacity);
    let mut rows = Vec::with_capacity(visible);
    for (row_index, (index, item)) in items
        .iter()
        .enumerate()
        .skip(start)
        .take(capacity)
        .enumerate()
    {
        let rect = Rect {
            x: area.x,
            y: area.y + row_index as f32 * (PLUGIN_BROWSER_ROW_H + PLUGIN_BROWSER_ROW_GAP),
            w: area.w,
            h: PLUGIN_BROWSER_ROW_H,
        };
        let is_track = matches!(item, ciacco_core::plugins::PluginSearchItem::Track(_));
        let actions = plugin_track_action_layout(rect, capabilities);
        rows.push(PluginBrowserRowGeometry {
            rect,
            index,
            is_track,
            play: actions.play.filter(|_| is_track),
            radio: actions.radio.filter(|_| is_track),
            related: actions.related.filter(|_| is_track),
            download: actions.download.filter(|_| is_track),
            text_width: if is_track {
                actions.text_width
            } else {
                (rect.w - 14.0 - 66.0).max(0.0)
            },
            compact_actions: is_track && actions.compact,
        });
    }
    rows
}

#[derive(Clone, Copy, Debug)]
struct PluginBrowserPagerGeometry {
    band: Rect,
    button: Rect,
    enabled: bool,
}

fn plugin_browser_pager(
    band: Rect,
    button_width: f32,
    enabled: bool,
) -> PluginBrowserPagerGeometry {
    let width = button_width.min(band.w.max(0.0));
    PluginBrowserPagerGeometry {
        band,
        button: Rect {
            x: band.x + (band.w - width) * 0.5,
            y: band.y + (band.h - 30.0) * 0.5,
            w: width,
            h: 30.0,
        },
        enabled,
    }
}

#[derive(Clone, Copy, Debug)]
struct PluginBrowserDownloadGeometry {
    card: Rect,
    bar: Rect,
    action: Rect,
    action_control: ControlId,
    action_label: &'static str,
}

struct PluginBrowserDetailGeometry {
    back: Rect,
    title: Rect,
    subtitle: Rect,
    actions: Vec<(Rect, ControlId, &'static str)>,
    results: Rect,
    rows: Vec<PluginBrowserRowGeometry>,
    pager: Option<PluginBrowserPagerGeometry>,
    retry_band: Option<Rect>,
    retry_button: Option<Rect>,
}

struct PluginBrowserGeometry {
    panel: Rect,
    back: Rect,
    tabs: [Rect; 3],
    home_action: Rect,
    retry_button: Option<Rect>,
    search_field: Rect,
    search_submit: Rect,
    search_kinds: [Rect; 4],
    results: Rect,
    rows: Vec<PluginBrowserRowGeometry>,
    pager: Option<PluginBrowserPagerGeometry>,
    overflow_notice: Option<Rect>,
    detail: Option<PluginBrowserDetailGeometry>,
    account_buttons: Vec<(Rect, ControlId, &'static str)>,
    account_details_limit: f32,
    download: Option<PluginBrowserDownloadGeometry>,
}

fn plugin_detail_actions(
    detail: &crate::state::PluginDetailState,
    capabilities: PluginBrowserCapabilities,
    panel: Rect,
    y: f32,
) -> Vec<(Rect, ControlId, &'static str)> {
    use crate::state::PluginDetailKind;
    let has_tracks = detail
        .items
        .iter()
        .any(|item| matches!(item, ciacco_core::plugins::PluginSearchItem::Track(_)));
    let mut specs: Vec<(&'static str, ControlId, f32)> = Vec::new();
    if has_tracks && capabilities.stream {
        specs.push(("Reproducir todo", ControlId::PluginBrowserPlayAll, 124.0));
    }
    if detail.kind == PluginDetailKind::Album && capabilities.download && !detail.partial {
        specs.push((
            "Guardar álbum",
            ControlId::PluginBrowserAlbumDownload,
            112.0,
        ));
    }
    if !matches!(
        detail.kind,
        PluginDetailKind::Related | PluginDetailKind::Radio
    ) && capabilities.search
    {
        specs.push(("Relacionados", ControlId::PluginBrowserRelated, 112.0));
    }
    if detail.kind != PluginDetailKind::Radio
        && capabilities.search
        && (!matches!(
            detail.kind,
            PluginDetailKind::Album | PluginDetailKind::Related
        ) || has_tracks)
    {
        specs.push(("Radio", ControlId::PluginBrowserRadio, 76.0));
    }
    let mut x = panel.x + 18.0;
    let mut actions = Vec::with_capacity(specs.len());
    for (label, control, width) in specs {
        actions.push((
            Rect {
                x,
                y,
                w: width,
                h: 30.0,
            },
            control,
            label,
        ));
        x += width + 8.0;
    }
    actions
}

fn wrap_plugin_account_buttons(
    panel: Rect,
    content_bottom: f32,
    specs: &[(&'static str, ControlId, f32)],
) -> Vec<(Rect, ControlId, &'static str)> {
    let start_x = panel.x + 18.0;
    let right = panel.right() - 18.0;
    let available_w = (right - start_x).max(0.0);
    let mut buttons = Vec::with_capacity(specs.len());
    let mut row_y = content_bottom - 32.0;
    let mut x = start_x;
    for &(label, control, width) in specs {
        let width = width.min(available_w);
        if x > start_x && x + width > right {
            x = start_x;
            row_y -= 40.0;
        }
        buttons.push((
            Rect {
                x,
                y: row_y,
                w: width,
                h: 32.0,
            },
            control,
            label,
        ));
        x += width + 8.0;
    }
    buttons
}

fn plugin_browser_geometry(
    model: &ViewModel<'_>,
    browser: &crate::state::PluginBrowserState,
) -> PluginBrowserGeometry {
    use crate::state::PluginBrowserTab;
    let stage = model.layout.stage;
    let panel = Rect {
        x: stage.x + 10.0,
        y: stage.y + 8.0,
        w: (stage.w - 20.0).max(280.0),
        h: (stage.h - 16.0).max(260.0),
    };
    let back = Rect {
        x: panel.x + 16.0,
        y: panel.y + 14.0,
        w: 86.0,
        h: 30.0,
    };
    let tab_w = 86.0;
    let tab_gap = 6.0;
    let tabs = [
        Rect {
            x: back.right() + 10.0,
            y: back.y,
            w: tab_w,
            h: back.h,
        },
        Rect {
            x: back.right() + 10.0 + tab_w + tab_gap,
            y: back.y,
            w: tab_w,
            h: back.h,
        },
        Rect {
            x: back.right() + 10.0 + (tab_w + tab_gap) * 2.0,
            y: back.y,
            w: tab_w,
            h: back.h,
        },
    ];
    let home_action = Rect {
        x: panel.right() - 16.0 - 112.0,
        y: back.y,
        w: 112.0,
        h: 30.0,
    };
    let content_top = panel.y + 104.0;
    let download = browser.download.as_ref().map(|download| {
        let card = Rect {
            x: panel.x + 18.0,
            y: panel.bottom() - 16.0 - PLUGIN_BROWSER_DOWNLOAD_H,
            w: (panel.w - 36.0).max(0.0),
            h: PLUGIN_BROWSER_DOWNLOAD_H,
        };
        let action = Rect {
            x: card.right() - 12.0 - 88.0,
            y: card.y + 9.0,
            w: 88.0,
            h: 30.0,
        };
        let text_width = (action.x - 8.0 - (card.x + 12.0)).max(40.0);
        PluginBrowserDownloadGeometry {
            card,
            bar: Rect {
                x: card.x + 12.0,
                y: card.y + 27.0,
                w: text_width,
                h: 5.0,
            },
            action,
            action_control: if download.is_active() {
                ControlId::PluginBrowserDownloadCancel
            } else {
                ControlId::PluginBrowserDownloadDismiss
            },
            action_label: if download.is_active() {
                "Cancelar"
            } else {
                "Cerrar"
            },
        }
    });
    let content_bottom = panel.bottom()
        - 16.0
        - if download.is_some() {
            PLUGIN_BROWSER_DOWNLOAD_H + PLUGIN_BROWSER_DOWNLOAD_GAP
        } else {
            0.0
        };
    let retry_matches_tab = matches!(
        (browser.tab, browser.retry.as_ref()),
        (
            PluginBrowserTab::Home,
            Some(crate::state::PluginBrowserRetry::Home)
        ) | (
            PluginBrowserTab::Search,
            Some(crate::state::PluginBrowserRetry::Search { .. })
        )
    );
    let retry_button = (browser.detail.is_none() && browser.error.is_some() && retry_matches_tab)
        .then_some(Rect {
            x: panel.right() - 16.0 - 96.0,
            y: panel.y + 76.0,
            w: 96.0,
            h: 24.0,
        });
    let search_field = Rect {
        x: panel.x + 18.0,
        y: content_top,
        w: (panel.w - 36.0 - 104.0 - 8.0).max(120.0),
        h: 34.0,
    };
    let search_submit = Rect {
        x: search_field.right() + 8.0,
        y: search_field.y,
        w: 104.0,
        h: 34.0,
    };
    let kind_widths = [96.0, 84.0, 84.0, 72.0];
    let mut kind_x = panel.x + 18.0;
    let mut search_kinds = [Rect::EMPTY; 4];
    for (index, width) in kind_widths.into_iter().enumerate() {
        search_kinds[index] = Rect {
            x: kind_x,
            y: search_field.bottom() + 6.0,
            w: width,
            h: 26.0,
        };
        kind_x += width + 8.0;
    }
    let results_y = if browser.tab == PluginBrowserTab::Search {
        search_kinds[0].bottom() + 8.0
    } else {
        panel.y + 132.0
    };
    let results = Rect {
        x: panel.x + 16.0,
        y: results_y,
        w: (panel.w - 32.0).max(120.0),
        h: (content_bottom - results_y).max(0.0),
    };
    let capabilities = plugin_browser_capabilities(model, browser);
    let mut rows = Vec::new();
    let mut pager = None;
    let mut overflow_notice = None;
    if browser.detail.is_none()
        && matches!(
            browser.tab,
            PluginBrowserTab::Home | PluginBrowserTab::Search
        )
    {
        if browser.next_page.is_some() {
            let band = Rect {
                x: results.x,
                y: results.bottom() - PLUGIN_BROWSER_PAGER_BAND_H,
                w: results.w,
                h: PLUGIN_BROWSER_PAGER_BAND_H,
            };
            let rows_area = Rect {
                x: results.x,
                y: results.y,
                w: results.w,
                h: (band.y - 8.0 - results.y).max(0.0),
            };
            rows = plugin_browser_rows(rows_area, &browser.items, capabilities, browser.scroll);
            pager = Some(plugin_browser_pager(band, 190.0, !browser.loading_more));
        } else {
            let max_capacity = plugin_browser_row_capacity(results.h);
            let overflow = browser.items.len() > max_capacity && max_capacity > 0;
            let rows_area = if overflow {
                Rect {
                    x: results.x,
                    y: results.y,
                    w: results.w,
                    h: (results.h - PLUGIN_BROWSER_NOTICE_H - 4.0).max(0.0),
                }
            } else {
                results
            };
            rows = plugin_browser_rows(rows_area, &browser.items, capabilities, browser.scroll);
            if overflow {
                overflow_notice = Some(Rect {
                    x: results.x,
                    y: results.bottom() - PLUGIN_BROWSER_NOTICE_H,
                    w: results.w,
                    h: 18.0,
                });
            }
        }
    }
    let detail = browser.detail.as_ref().map(|detail| {
        let detail_back = Rect {
            x: panel.x + 18.0,
            y: content_top,
            w: 88.0,
            h: 30.0,
        };
        let header_x = detail_back.right() + 12.0;
        let header_w = (panel.right() - 18.0 - header_x).max(120.0);
        let title = Rect {
            x: header_x,
            y: content_top - 1.0,
            w: header_w,
            h: 22.0,
        };
        let subtitle = Rect {
            x: header_x,
            y: content_top + 21.0,
            w: header_w,
            h: 16.0,
        };
        let actions_y = content_top + 44.0;
        let actions = plugin_detail_actions(detail, capabilities, panel, actions_y);
        let detail_results_y = actions_y + 30.0 + 8.0;
        let detail_results = Rect {
            x: panel.x + 16.0,
            y: detail_results_y,
            w: (panel.w - 32.0).max(120.0),
            h: (content_bottom - detail_results_y).max(0.0),
        };
        let retry_active = !detail.loading && detail.error.is_some() && detail.retry_page.is_some();
        let pager_active = !detail.loading && !retry_active && detail.next_page.is_some();
        let footer_band = (retry_active || pager_active).then_some(Rect {
            x: detail_results.x,
            y: detail_results.bottom() - PLUGIN_BROWSER_PAGER_BAND_H,
            w: detail_results.w,
            h: PLUGIN_BROWSER_PAGER_BAND_H,
        });
        let rows_area = if let Some(band) = footer_band {
            Rect {
                x: detail_results.x,
                y: detail_results.y,
                w: detail_results.w,
                h: (band.y - 8.0 - detail_results.y).max(0.0),
            }
        } else {
            detail_results
        };
        let detail_rows = if detail.loading {
            Vec::new()
        } else {
            plugin_browser_rows(rows_area, &detail.items, capabilities, browser.scroll)
        };
        let retry_button = retry_active.then(|| {
            let band = footer_band.unwrap_or(detail_results);
            Rect {
                x: band.right() - 12.0 - 92.0,
                y: band.y + (band.h - 30.0) * 0.5,
                w: 92.0,
                h: 30.0,
            }
        });
        let detail_pager = pager_active.then(|| {
            plugin_browser_pager(
                footer_band.unwrap_or(detail_results),
                160.0,
                !detail.loading_more,
            )
        });
        PluginBrowserDetailGeometry {
            back: detail_back,
            title,
            subtitle,
            actions,
            results: detail_results,
            rows: detail_rows,
            pager: detail_pager,
            retry_band: retry_active.then_some(footer_band.unwrap_or(detail_results)),
            retry_button,
        }
    });
    let mut account_buttons = Vec::new();
    if browser.detail.is_none() && browser.tab == PluginBrowserTab::Account {
        let mut specs: Vec<(&'static str, ControlId, f32)> = Vec::new();
        let auth = browser.auth.as_ref();
        if let Some(auth) = auth {
            if auth.authenticated {
                if auth.library_import_available == Some(true) {
                    if capabilities.import_playlists {
                        specs.push((
                            "Importar listas",
                            ControlId::PluginBrowserImportPlaylists,
                            132.0,
                        ));
                    }
                    if capabilities.import_likes {
                        specs.push((
                            "Importar gustos",
                            ControlId::PluginBrowserImportLikes,
                            132.0,
                        ));
                    }
                    if capabilities.import_subscriptions {
                        specs.push((
                            "Importar suscripciones",
                            ControlId::PluginBrowserImportSubscriptions,
                            160.0,
                        ));
                    }
                }
                specs.push(("Cerrar sesión", ControlId::PluginBrowserAuthLogout, 108.0));
            } else if auth.user_code.is_some() || auth.verification_url.is_some() {
                if auth.user_code.is_some() {
                    specs.push(("Copiar código", ControlId::PluginBrowserCopyCode, 112.0));
                }
                if auth.verification_url.is_some() {
                    specs.push(("Abrir URL", ControlId::PluginBrowserOpenUrl, 92.0));
                }
            }
        }
        if browser.auth.is_none()
            || browser
                .auth
                .as_ref()
                .is_some_and(|auth| !auth.authenticated && auth.user_code.is_none())
        {
            specs.push(("Iniciar sesión", ControlId::PluginBrowserAuthStart, 112.0));
        }
        specs.push(("Comprobar", ControlId::PluginBrowserAuthRefresh, 96.0));
        if browser
            .auth
            .as_ref()
            .is_some_and(|auth| !auth.authenticated && auth.user_code.is_some())
        {
            specs.push(("Cancelar", ControlId::PluginBrowserAuthLogout, 88.0));
        }
        account_buttons = wrap_plugin_account_buttons(panel, content_bottom, &specs);
    }
    let account_details_limit = account_buttons
        .iter()
        .map(|(rect, _, _)| rect.y)
        .fold(content_bottom, f32::min)
        - 10.0;
    PluginBrowserGeometry {
        panel,
        back,
        tabs,
        home_action,
        retry_button,
        search_field,
        search_submit,
        search_kinds,
        results,
        rows,
        pager,
        overflow_notice,
        detail,
        account_buttons,
        account_details_limit,
        download,
    }
}

fn plugin_modal_backdrop(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let stage = model.layout.stage;
    renderer.draw_rect(
        stage.x,
        stage.y,
        stage.w,
        stage.h,
        0.0,
        Color::rgba(0, 0, 0, if model.theme.dark { 143 } else { 82 }),
    );
}

fn draw_modal_surface(renderer: &mut Renderer, model: &ViewModel<'_>, rect: Rect) {
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        RADIUS_LG,
        model
            .theme
            .elevated
            .with_alpha(if model.theme.dark { 0.99 } else { 1.0 }),
    );
    border(renderer, rect, RADIUS_LG, model.theme.glass_border);
}

fn draw_plugin_text_field(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    value: &str,
    placeholder: &str,
    focused: bool,
) {
    let theme = model.theme;
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_MD, theme.glass_input);
    border(
        renderer,
        rect,
        8.0,
        if focused {
            theme.accent
        } else {
            theme.glass_border
        },
    );
    let shown = if value.is_empty() {
        placeholder.to_owned()
    } else if focused {
        format!("{value}|")
    } else {
        value.to_owned()
    };
    let color = if value.is_empty() {
        theme.text_secondary
    } else {
        theme.text
    };
    renderer.push_clip(rect.x + 10.0, rect.y, (rect.w - 20.0).max(1.0), rect.h);
    text_centered(
        renderer,
        &ellipsis(&shown, fit_chars((rect.w - 20.0).max(40.0), 12.5)),
        Rect {
            x: rect.x + 10.0,
            y: rect.y,
            w: (rect.w - 20.0).max(1.0),
            h: rect.h,
        },
        12.5,
        Weight::Normal,
        Align::Left,
        color,
    );
    renderer.pop_clip();
}

fn draw_plugin_url_dialog(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let geometry = plugin_url_geometry(model);
    let theme = model.theme;
    plugin_modal_backdrop(renderer, model);
    draw_modal_surface(renderer, model, geometry.panel);
    text_face(
        renderer,
        "Instalar plugin desde URL",
        Rect {
            x: geometry.panel.x + 24.0,
            y: geometry.panel.y + 18.0,
            w: geometry.panel.w - 48.0,
            h: 28.0,
        },
        22.0,
        Weight::SemiBold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    text(
        renderer,
        "Se descargará el paquete ZIP y se validará su manifiesto y SHA-256 antes de instalar.",
        Rect {
            x: geometry.panel.x + 24.0,
            y: geometry.panel.y + 48.0,
            w: geometry.panel.w - 48.0,
            h: 18.0,
        },
        11.5,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    text(
        renderer,
        "URL HTTPS del paquete ZIP",
        Rect {
            x: geometry.fields[0].x,
            y: geometry.fields[0].y - 20.0,
            w: geometry.fields[0].w,
            h: 16.0,
        },
        11.0,
        Weight::SemiBold,
        Align::Left,
        theme.text_secondary,
    );
    draw_plugin_text_field(
        renderer,
        model,
        geometry.fields[0],
        &model.ui.plugin_install_url,
        "https://…/plugin.zip",
        model.ui.plugin_install_url_focus == Some(0),
    );
    text(
        renderer,
        "SHA-256 esperado (opcional pero recomendado)",
        Rect {
            x: geometry.fields[1].x,
            y: geometry.fields[1].y - 20.0,
            w: geometry.fields[1].w,
            h: 16.0,
        },
        11.0,
        Weight::SemiBold,
        Align::Left,
        theme.text_secondary,
    );
    draw_plugin_text_field(
        renderer,
        model,
        geometry.fields[1],
        &model.ui.plugin_install_sha,
        "64 caracteres hex (opcional)",
        model.ui.plugin_install_url_focus == Some(1),
    );
    if let Some(error) = model.ui.plugin_install_error.as_deref() {
        text(
            renderer,
            &ellipsis(error, fit_chars(geometry.panel.w - 48.0, 11.5)),
            Rect {
                x: geometry.panel.x + 24.0,
                y: geometry.submit.y - 24.0,
                w: geometry.panel.w - 48.0,
                h: 18.0,
            },
            11.5,
            Weight::Medium,
            Align::Left,
            theme.warning,
        );
    }
    draw_plugin_action_button(
        renderer,
        model,
        geometry.cancel,
        "Cancelar",
        ControlId::PluginUrlCancel,
        false,
    );
    draw_plugin_action_button(
        renderer,
        model,
        geometry.submit,
        "Instalar",
        ControlId::PluginUrlSubmit,
        true,
    );
}

fn pending_install_manifest_summary(
    pending: &crate::state::PendingPluginInstall,
) -> (String, Vec<String>) {
    match pending {
        crate::state::PendingPluginInstall::Catalogue { entry } => {
            let caps = entry
                .capabilities
                .iter()
                .map(|capability| capability.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let domains = if entry.allowed_domains.is_empty() {
                "Sin dominios externos declarados".to_owned()
            } else {
                entry.allowed_domains.join(", ")
            };
            (
                format!("{} · {} · v{}", entry.name, entry.id, entry.version),
                vec![
                    format!("Origen: catálogo revisado del repositorio"),
                    format!(
                        "Capacidades: {}",
                        if caps.is_empty() { "ninguna" } else { &caps }
                    ),
                    format!(
                        "Dominios permitidos: {}{}",
                        domains,
                        if entry.allow_localhost {
                            " · loopback permitido"
                        } else {
                            ""
                        }
                    ),
                    format!(
                        "Sesión: {} · Servicio administrado: {}",
                        if entry.session_only {
                            "solo sesión actual"
                        } else {
                            "persistente"
                        },
                        if entry.service.is_some() { "sí" } else { "no" }
                    ),
                    format!(
                        "SHA-256 fijado: {}…",
                        entry.sha256.chars().take(16).collect::<String>()
                    ),
                ],
            )
        }
        crate::state::PendingPluginInstall::Bundled { manifest } => (
            format!(
                "{} · {} · v{}",
                manifest.name, manifest.id, manifest.version
            ),
            manifest_permission_lines(manifest, "Incluido con Ciacco"),
        ),
        crate::state::PendingPluginInstall::Path {
            path,
            sha256,
            manifest,
        } => {
            let mut lines = manifest_permission_lines(manifest, &format!("Paquete local: {path}"));
            lines.push(format!("SHA-256 verificado: {sha256}"));
            (
                format!(
                    "{} · {} · v{}",
                    manifest.name, manifest.id, manifest.version
                ),
                lines,
            )
        }
        crate::state::PendingPluginInstall::Url {
            url,
            sha256,
            manifest,
        } => {
            let mut lines = manifest_permission_lines(manifest, &format!("Paquete remoto: {url}"));
            lines.push(format!("SHA-256 verificado: {sha256}"));
            (
                format!(
                    "{} · {} · v{}",
                    manifest.name, manifest.id, manifest.version
                ),
                lines,
            )
        }
    }
}

fn manifest_permission_lines(
    manifest: &ciacco_core::plugins::PluginManifest,
    source: &str,
) -> Vec<String> {
    let caps = manifest
        .capabilities
        .iter()
        .map(|capability| capability.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let domains = if manifest.allowed_domains.is_empty() {
        "Sin dominios externos declarados".to_owned()
    } else {
        manifest.allowed_domains.join(", ")
    };
    let mut lines = vec![
        format!("Origen: {source}"),
        format!(
            "Capacidades: {}",
            if caps.is_empty() { "ninguna" } else { &caps }
        ),
        format!(
            "Dominios permitidos: {}{}",
            domains,
            if manifest.allow_localhost {
                " · loopback permitido"
            } else {
                ""
            }
        ),
        format!(
            "Sesión: {} · Servicio administrado: {}",
            if manifest.session_only {
                "solo sesión actual"
            } else {
                "persistente"
            },
            if manifest.service.is_some() {
                "sí"
            } else {
                "no"
            }
        ),
    ];
    if !manifest.config_schema.is_empty() {
        let fields = manifest
            .config_schema
            .iter()
            .map(|field| {
                if field.secret {
                    format!("{} (secreto)", field.label)
                } else {
                    field.label.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("Configuración: {fields}"));
    }
    if let Some(requirements) = manifest.account_requirements.as_ref() {
        let mut notes = Vec::new();
        for (label, value) in [
            ("catálogo", requirements.catalog.as_ref()),
            ("audio", requirements.audio.as_ref()),
            ("lossless", requirements.lossless.as_ref()),
            ("importación", requirements.import.as_ref()),
        ] {
            if let Some(value) = value {
                notes.push(format!("{label}: {value}"));
            }
        }
        if !notes.is_empty() {
            lines.push(format!("Requiere cuenta — {}", notes.join(" · ")));
        }
    }
    lines
}

fn draw_plugin_consent(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    pending: &crate::state::PendingPluginInstall,
) {
    let geometry = plugin_consent_geometry(model);
    let theme = model.theme;
    plugin_modal_backdrop(renderer, model);
    draw_modal_surface(renderer, model, geometry.panel);
    text_face(
        renderer,
        "Revisar e instalar plugin",
        Rect {
            x: geometry.panel.x + 24.0,
            y: geometry.panel.y + 18.0,
            w: geometry.panel.w - 48.0,
            h: 28.0,
        },
        22.0,
        Weight::SemiBold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let (title, lines) = pending_install_manifest_summary(pending);
    text(
        renderer,
        &ellipsis(&title, fit_chars(geometry.panel.w - 48.0, 14.0)),
        Rect {
            x: geometry.panel.x + 24.0,
            y: geometry.panel.y + 50.0,
            w: geometry.panel.w - 48.0,
            h: 22.0,
        },
        14.0,
        Weight::SemiBold,
        Align::Left,
        theme.accent,
    );
    let max_lines =
        (((geometry.accept.y - 18.0 - (geometry.panel.y + 80.0)) / 24.0).floor() as usize).max(1);
    for (index, line) in lines.iter().take(max_lines).enumerate() {
        text(
            renderer,
            &ellipsis(line, fit_chars(geometry.panel.w - 48.0, 12.0)),
            Rect {
                x: geometry.panel.x + 24.0,
                y: geometry.panel.y + 80.0 + index as f32 * 24.0,
                w: geometry.panel.w - 48.0,
                h: 20.0,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
    text(
        renderer,
        "Tab cambia de botón; Enter confirma y Esc cancela. Al confirmar, core valida permisos.",
        Rect {
            x: geometry.panel.x + 24.0,
            y: geometry.cancel.y - 24.0,
            w: (geometry.cancel.x - geometry.panel.x - 36.0).max(120.0),
            h: 18.0,
        },
        10.5,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    draw_plugin_action_button(
        renderer,
        model,
        geometry.cancel,
        "Cancelar",
        ControlId::PluginConsentCancel,
        false,
    );
    draw_plugin_action_button(
        renderer,
        model,
        geometry.accept,
        "Aceptar e instalar",
        ControlId::PluginConsentAccept,
        true,
    );
    let focused = if model.ui.plugin_consent_accept_focused {
        geometry.accept
    } else {
        geometry.cancel
    };
    border(
        renderer,
        Rect {
            x: focused.x - 2.0,
            y: focused.y - 2.0,
            w: focused.w + 4.0,
            h: focused.h + 4.0,
        },
        11.0,
        theme.accent,
    );
}

fn plugin_item_label(item: &ciacco_core::plugins::PluginSearchItem) -> (String, String) {
    use ciacco_core::plugins::PluginSearchItem;
    match item {
        PluginSearchItem::Track(track) => {
            let artist = if track.artists.is_empty() {
                "Fuente remota".to_owned()
            } else {
                track.artists.join(", ")
            };
            let mut meta = artist;
            if !track.album.trim().is_empty() {
                meta.push_str(" · ");
                meta.push_str(track.album.trim());
            }
            if track.duration_ms > 0 {
                let seconds = track.duration_ms / 1000;
                meta.push_str(&format!(" · {}:{:02}", seconds / 60, seconds % 60));
            }
            (track.title.clone(), meta)
        }
        PluginSearchItem::Album(album) => (
            album.title.clone(),
            format!("Álbum · {}", album.artists.join(", ")),
        ),
        PluginSearchItem::Artist(artist) => (artist.name.clone(), "Artista remoto".to_owned()),
        PluginSearchItem::Playlist(playlist) => {
            let meta = playlist
                .track_count
                .map(|count| format!("Lista remota · {count} pistas"))
                .unwrap_or_else(|| "Lista remota".to_owned());
            (playlist.title.clone(), meta)
        }
    }
}

fn draw_plugin_browser_disabled_button(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
) {
    let theme = model.theme;
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 9.0, theme.glass_inset);
    border(renderer, rect, 9.0, theme.glass_inset_border);
    text_centered(
        renderer,
        label,
        rect,
        12.0,
        Weight::SemiBold,
        Align::Center,
        theme.text_secondary,
    );
}

fn draw_plugin_browser_rows(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rows: &[PluginBrowserRowGeometry],
    items: &[ciacco_core::plugins::PluginSearchItem],
) {
    let theme = model.theme;
    for row in rows {
        let Some(item) = items.get(row.index) else {
            continue;
        };
        let hovered = !row.is_track && model.hover == Some(ControlId::PluginBrowserRow(row.index));
        renderer.draw_rect(
            row.rect.x,
            row.rect.y,
            row.rect.w,
            row.rect.h,
            RADIUS_MD,
            if hovered {
                theme.hover
            } else {
                theme.glass_card
            },
        );
        border(
            renderer,
            row.rect,
            RADIUS_MD,
            if hovered {
                theme.accent
            } else {
                theme.glass_border
            },
        );
        let (title, subtitle) = plugin_item_label(item);
        let text_w = row.text_width.max(0.0);
        text(
            renderer,
            &ellipsis(&title, fit_chars(text_w, 13.5)),
            Rect {
                x: row.rect.x + 14.0,
                y: row.rect.y + 9.0,
                w: text_w,
                h: 20.0,
            },
            13.5,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        text(
            renderer,
            &ellipsis(&subtitle, fit_chars(text_w, 11.0)),
            Rect {
                x: row.rect.x + 14.0,
                y: row.rect.y + 31.0,
                w: text_w,
                h: 18.0,
            },
            11.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
        if row.is_track {
            if let Some(button) = row.play {
                draw_plugin_action_button(
                    renderer,
                    model,
                    button,
                    plugin_track_action_label(PluginTrackAction::Play, row.compact_actions),
                    ControlId::PluginBrowserPlay(row.index),
                    true,
                );
            }
            if let Some(button) = row.radio {
                draw_plugin_action_button(
                    renderer,
                    model,
                    button,
                    plugin_track_action_label(PluginTrackAction::Radio, row.compact_actions),
                    ControlId::PluginBrowserTrackRadio(row.index),
                    false,
                );
            }
            if let Some(button) = row.related {
                draw_plugin_action_button(
                    renderer,
                    model,
                    button,
                    plugin_track_action_label(PluginTrackAction::Related, row.compact_actions),
                    ControlId::PluginBrowserTrackRelated(row.index),
                    false,
                );
            }
            if let Some(button) = row.download {
                draw_plugin_action_button(
                    renderer,
                    model,
                    button,
                    plugin_track_action_label(PluginTrackAction::Download, row.compact_actions),
                    ControlId::PluginBrowserDownload(row.index),
                    false,
                );
            }
        } else {
            text_centered(
                renderer,
                "Abrir ›",
                Rect {
                    x: row.rect.right() - 66.0,
                    y: row.rect.y + (row.rect.h - 20.0) * 0.5,
                    w: 54.0,
                    h: 20.0,
                },
                11.0,
                Weight::SemiBold,
                Align::Right,
                if hovered {
                    theme.accent
                } else {
                    theme.text_secondary
                },
            );
        }
    }
}

fn draw_plugin_browser_pager(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    pager: &PluginBrowserPagerGeometry,
    label: &str,
    control: ControlId,
) {
    let theme = model.theme;
    renderer.draw_rect(
        pager.band.x,
        pager.band.y,
        pager.band.w,
        pager.band.h,
        RADIUS_MD,
        theme.glass_inset,
    );
    border(renderer, pager.band, RADIUS_MD, theme.glass_inset_border);
    if pager.enabled {
        draw_plugin_action_button(renderer, model, pager.button, label, control, false);
    } else {
        draw_plugin_browser_disabled_button(renderer, model, pager.button, label);
    }
}

fn plugin_download_status_text(download: &crate::state::PluginDownloadState) -> String {
    use crate::state::PluginDownloadStatus;
    let message = download.message.trim();
    let error = download
        .error
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match download.status {
        PluginDownloadStatus::Running => {
            if let Some(error) = error {
                error.to_owned()
            } else if message.is_empty() {
                "Descargando…".to_owned()
            } else {
                message.to_owned()
            }
        }
        PluginDownloadStatus::Done => {
            if let Some(error) = error {
                format!("Descarga completada · {error}")
            } else if message.is_empty() {
                "Descarga completada".to_owned()
            } else {
                format!("Descarga completada · {message}")
            }
        }
        PluginDownloadStatus::Failed => error
            .map(str::to_owned)
            .unwrap_or_else(|| "Descarga fallida".to_owned()),
        PluginDownloadStatus::Cancelled => {
            if let Some(error) = error {
                format!("Descarga cancelada · {error}")
            } else if message.is_empty() {
                "Descarga cancelada".to_owned()
            } else {
                format!("Descarga cancelada · {message}")
            }
        }
    }
}

fn draw_plugin_browser_download(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    download: &crate::state::PluginDownloadState,
    geometry: &PluginBrowserDownloadGeometry,
) {
    use crate::state::PluginDownloadStatus;
    let theme = model.theme;
    let card = geometry.card;
    renderer.draw_rect(card.x, card.y, card.w, card.h, RADIUS_MD, theme.glass_card);
    border(
        renderer,
        card,
        RADIUS_MD,
        if download.is_active() {
            theme.accent
        } else {
            theme.glass_border
        },
    );
    let label = if download.label.trim().is_empty() {
        "Descarga"
    } else {
        download.label.trim()
    };
    let percent = download.progress_permille.min(1000) / 10;
    let headline = format!("{label} · {percent} %");
    text(
        renderer,
        &ellipsis(&headline, fit_chars(geometry.bar.w, 11.5)),
        Rect {
            x: geometry.bar.x,
            y: card.y + 5.0,
            w: geometry.bar.w,
            h: 16.0,
        },
        11.5,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    renderer.draw_rect(
        geometry.bar.x,
        geometry.bar.y,
        geometry.bar.w,
        geometry.bar.h,
        geometry.bar.h * 0.5,
        theme.border,
    );
    let progress = download.progress().clamp(0.0, 1.0);
    let fill_width = (geometry.bar.w * progress)
        .max(if progress > 0.0 { 2.0 } else { 0.0 })
        .min(geometry.bar.w);
    if fill_width > 0.0 {
        renderer.draw_rect(
            geometry.bar.x,
            geometry.bar.y,
            fill_width,
            geometry.bar.h,
            geometry.bar.h * 0.5,
            if download.error.is_some() || download.status == PluginDownloadStatus::Failed {
                theme.warning
            } else {
                theme.accent
            },
        );
    }
    let detail = plugin_download_status_text(download);
    let warning = download.error.is_some() || download.status == PluginDownloadStatus::Failed;
    text(
        renderer,
        &ellipsis(&detail, fit_chars(geometry.bar.w, 10.5)),
        Rect {
            x: geometry.bar.x,
            y: card.y + 34.0,
            w: geometry.bar.w,
            h: 12.0,
        },
        10.5,
        Weight::Normal,
        Align::Left,
        if warning {
            theme.warning
        } else {
            theme.text_secondary
        },
    );
    draw_plugin_action_button(
        renderer,
        model,
        geometry.action,
        geometry.action_label,
        geometry.action_control,
        false,
    );
}

fn draw_plugin_browser_detail(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    detail: &crate::state::PluginDetailState,
    geometry: &PluginBrowserDetailGeometry,
) {
    let theme = model.theme;
    draw_plugin_action_button(
        renderer,
        model,
        geometry.back,
        "‹ Volver",
        ControlId::PluginBrowserDetailBack,
        false,
    );
    let title = if detail.title.trim().is_empty() {
        "Detalle"
    } else {
        detail.title.trim()
    };
    text_face(
        renderer,
        &ellipsis(title, fit_chars(geometry.title.w, 17.5)),
        geometry.title,
        17.5,
        Weight::SemiBold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let mut subtitle = if detail.subtitle.trim().is_empty() {
        detail.kind.label().to_owned()
    } else {
        format!("{} · {}", detail.subtitle.trim(), detail.kind.label())
    };
    if detail.partial {
        subtitle.push_str(" · parcial");
    }
    text(
        renderer,
        &ellipsis(&subtitle, fit_chars(geometry.subtitle.w, 11.5)),
        geometry.subtitle,
        11.5,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    for (rect, control, label) in &geometry.actions {
        draw_plugin_action_button(
            renderer,
            model,
            *rect,
            label,
            *control,
            matches!(
                control,
                ControlId::PluginBrowserPlayAll | ControlId::PluginBrowserRadio
            ),
        );
    }
    if detail.loading {
        text_centered(
            renderer,
            "Cargando…",
            geometry.results,
            13.0,
            Weight::Medium,
            Align::Center,
            theme.text_secondary,
        );
        return;
    }
    draw_plugin_browser_rows(renderer, model, &geometry.rows, &detail.items);
    if let (Some(band), Some(button)) = (geometry.retry_band, geometry.retry_button) {
        renderer.draw_rect(band.x, band.y, band.w, band.h, RADIUS_MD, theme.glass_inset);
        border(renderer, band, RADIUS_MD, theme.glass_inset_border);
        let error = detail
            .error
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("No se pudo cargar la vista.");
        let text_width = (button.x - 8.0 - (band.x + 12.0)).max(60.0);
        text(
            renderer,
            &ellipsis(error, fit_chars(text_width, 11.5)),
            Rect {
                x: band.x + 12.0,
                y: band.y + (band.h - 18.0) * 0.5,
                w: text_width,
                h: 18.0,
            },
            11.5,
            Weight::Medium,
            Align::Left,
            theme.warning,
        );
        draw_plugin_action_button(
            renderer,
            model,
            button,
            "Reintentar",
            ControlId::PluginBrowserDetailRetry,
            false,
        );
    } else if let Some(pager) = &geometry.pager {
        draw_plugin_browser_pager(
            renderer,
            model,
            pager,
            if detail.loading_more {
                "Cargando más…"
            } else {
                "Cargar más"
            },
            ControlId::PluginBrowserDetailMore,
        );
    } else if detail.items.is_empty() {
        if let Some(error) = detail
            .error
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            text_centered(
                renderer,
                error,
                geometry.results,
                12.5,
                Weight::Medium,
                Align::Center,
                theme.warning,
            );
        } else {
            text_centered(
                renderer,
                "Sin resultados en esta vista.",
                geometry.results,
                12.5,
                Weight::Normal,
                Align::Center,
                theme.text_secondary,
            );
        }
    }
}

pub fn plugin_browser_scroll_limit(model: &ViewModel<'_>) -> usize {
    let Some(browser) = model.ui.plugin_browser.as_ref() else {
        return 0;
    };
    let geometry = plugin_browser_geometry(model, browser);
    let (items_len, visible) = if let Some(detail) = browser.detail.as_ref() {
        (
            detail.items.len(),
            geometry
                .detail
                .as_ref()
                .map(|detail| detail.rows.len())
                .unwrap_or(0),
        )
    } else {
        (browser.items.len(), geometry.rows.len())
    };
    items_len.saturating_sub(visible)
}

fn draw_plugin_browser(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    browser: &crate::state::PluginBrowserState,
) {
    use crate::state::{PluginBrowserTab, PluginSearchKind};
    let geometry = plugin_browser_geometry(model, browser);
    let theme = model.theme;
    plugin_modal_backdrop(renderer, model);
    draw_modal_surface(renderer, model, geometry.panel);
    draw_plugin_action_button(
        renderer,
        model,
        geometry.back,
        "Volver",
        ControlId::PluginBrowserBack,
        false,
    );
    for (index, tab) in geometry.tabs.iter().enumerate() {
        let active = match index {
            0 => browser.tab == PluginBrowserTab::Home,
            1 => browser.tab == PluginBrowserTab::Search,
            _ => browser.tab == PluginBrowserTab::Account,
        };
        let hovered = model.hover == Some(ControlId::PluginBrowserTab(index));
        renderer.draw_rect(
            tab.x,
            tab.y,
            tab.w,
            tab.h,
            9.0,
            if active {
                theme.accent_soft
            } else if hovered {
                theme.hover
            } else {
                theme.glass_input
            },
        );
        border(
            renderer,
            *tab,
            9.0,
            if active {
                theme.accent
            } else {
                theme.glass_border
            },
        );
        text_centered(
            renderer,
            ["Inicio", "Buscar", "Cuenta"][index],
            *tab,
            11.5,
            Weight::SemiBold,
            Align::Center,
            if active { theme.accent } else { theme.text },
        );
    }
    draw_plugin_action_button(
        renderer,
        model,
        geometry.home_action,
        if browser.tab == PluginBrowserTab::Account {
            "Estado"
        } else {
            "Cargar inicio"
        },
        if browser.tab == PluginBrowserTab::Account {
            ControlId::PluginBrowserAuthRefresh
        } else {
            ControlId::PluginBrowserHome
        },
        false,
    );
    let plugin_name = model
        .plugins
        .iter()
        .find(|plugin| plugin.manifest.id == browser.plugin_id)
        .map(|plugin| plugin.manifest.name.as_str())
        .unwrap_or(browser.plugin_id.as_str());
    text_face(
        renderer,
        &ellipsis(
            &format!("Fuente remota · {plugin_name}"),
            fit_chars(geometry.panel.w - 48.0, 19.0),
        ),
        Rect {
            x: geometry.panel.x + 18.0,
            y: geometry.panel.y + 50.0,
            w: geometry.panel.w - 36.0,
            h: 24.0,
        },
        19.0,
        Weight::SemiBold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let status = if let Some(busy) = browser.busy.as_deref() {
        format!("Trabajando: {busy}…")
    } else if let Some(error) = browser.error.as_deref() {
        format!("Error: {error}")
    } else if let Some(notice) = browser.notice.as_deref() {
        notice.to_owned()
    } else {
        String::new()
    };
    if !status.is_empty() {
        let status_width = geometry
            .retry_button
            .map(|button| (button.x - 8.0 - (geometry.panel.x + 18.0)).max(60.0))
            .unwrap_or(geometry.panel.w - 36.0);
        text(
            renderer,
            &ellipsis(&status, fit_chars(status_width, 11.5)),
            Rect {
                x: geometry.panel.x + 18.0,
                y: geometry.panel.y + 78.0,
                w: status_width,
                h: 18.0,
            },
            11.5,
            Weight::Medium,
            Align::Left,
            if browser.error.is_some() {
                theme.warning
            } else {
                theme.text_secondary
            },
        );
    }
    if let Some(retry) = geometry.retry_button {
        draw_plugin_action_button(
            renderer,
            model,
            retry,
            "Reintentar",
            ControlId::PluginBrowserRetry,
            false,
        );
    }
    if let (Some(detail), Some(detail_geometry)) =
        (browser.detail.as_ref(), geometry.detail.as_ref())
    {
        draw_plugin_browser_detail(renderer, model, detail, detail_geometry);
        if let (Some(download), Some(download_geometry)) =
            (browser.download.as_ref(), geometry.download.as_ref())
        {
            draw_plugin_browser_download(renderer, model, download, download_geometry);
        }
        return;
    }
    match browser.tab {
        PluginBrowserTab::Home => {
            if browser.loading && browser.items.is_empty() {
                text_centered(
                    renderer,
                    "Consultando la fuente…",
                    geometry.results,
                    13.0,
                    Weight::Medium,
                    Align::Center,
                    theme.text_secondary,
                );
            } else if browser.items.is_empty() {
                text_centered(
                    renderer,
                    "Sin resultados todavía. Pulsa «Cargar inicio» para consultar esta fuente.",
                    geometry.results,
                    12.5,
                    Weight::Normal,
                    Align::Center,
                    theme.text_secondary,
                );
            }
        }
        PluginBrowserTab::Search => {
            draw_plugin_text_field(
                renderer,
                model,
                geometry.search_field,
                &browser.query,
                "Busca en esta fuente…",
                browser.query_focused,
            );
            draw_plugin_action_button(
                renderer,
                model,
                geometry.search_submit,
                if browser.loading {
                    "Buscando…"
                } else {
                    "Buscar"
                },
                ControlId::PluginBrowserSearchSubmit,
                true,
            );
            for (index, rect) in geometry.search_kinds.iter().enumerate() {
                let kind = PluginSearchKind::from_index(index);
                let active = browser.search_kind == kind;
                let hovered = model.hover == Some(ControlId::PluginBrowserSearchKind(index));
                renderer.draw_rect(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    RADIUS_MD,
                    if active {
                        theme.accent_soft
                    } else if hovered {
                        theme.hover
                    } else {
                        theme.glass_input
                    },
                );
                border(
                    renderer,
                    *rect,
                    RADIUS_MD,
                    if active {
                        theme.accent
                    } else {
                        theme.glass_border
                    },
                );
                text_centered(
                    renderer,
                    kind.label(),
                    *rect,
                    11.5,
                    Weight::SemiBold,
                    Align::Center,
                    if active { theme.accent } else { theme.text },
                );
            }
            if !browser.loading && browser.items.is_empty() && browser.error.is_none() {
                text_centered(
                    renderer,
                    "Escribe una búsqueda y pulsa Buscar.",
                    geometry.results,
                    12.5,
                    Weight::Normal,
                    Align::Center,
                    theme.text_secondary,
                );
            }
        }
        PluginBrowserTab::Account => {
            let content_y = geometry.panel.y + 112.0;
            let content_w = geometry.panel.w - 36.0;
            let auth = browser.auth.as_ref();
            let headline = match auth {
                None => "Comprobando estado de la cuenta…",
                Some(auth) if auth.authenticated => "Cuenta conectada.",
                Some(auth) if auth.error.is_some() => "La autorización necesita atención.",
                Some(auth) if auth.user_code.is_some() => "Verificación pendiente.",
                Some(auth) if auth.state == "idle" || auth.state.is_empty() => {
                    "Sin sesión iniciada."
                }
                Some(_) => "Estado de cuenta desconocido.",
            };
            text(
                renderer,
                headline,
                Rect {
                    x: geometry.panel.x + 18.0,
                    y: content_y,
                    w: content_w,
                    h: 22.0,
                },
                15.0,
                Weight::SemiBold,
                Align::Left,
                theme.text,
            );
            let mut details = Vec::new();
            if let Some(auth) = auth {
                details.push(format!(
                    "Estado: {}{}",
                    auth.state,
                    if auth.authenticated {
                        " · autenticada"
                    } else {
                        ""
                    }
                ));
                if let Some(method) = auth.method.as_deref() {
                    details.push(format!("Método: {method}"));
                }
                if let Some(code) = auth.user_code.as_deref() {
                    details.push(format!("Código de dispositivo: {code}"));
                }
                if let Some(url) = auth.verification_url.as_deref() {
                    details.push(format!("URL de verificación: {url}"));
                }
                if let Some(error) = auth.error.as_deref() {
                    details.push(format!("Error de la fuente: {error}"));
                }
                if auth.library_import_available == Some(false) {
                    details.push(
                        "La fuente indica que la importación de biblioteca no está disponible."
                            .to_owned(),
                    );
                }
            } else {
                details.push(
                    "Pulsa «Comprobar» o «Iniciar sesión» para consultar la fuente.".to_owned(),
                );
            }
            let details_top = content_y + 34.0;
            let details_limit = geometry.account_details_limit;
            let max_details = if details_limit >= details_top + 20.0 {
                (1.0 + ((details_limit - details_top - 20.0) / 24.0).floor()) as usize
            } else {
                0
            };
            for (index, detail) in details.iter().take(max_details).enumerate() {
                text(
                    renderer,
                    &ellipsis(detail, fit_chars(content_w, 12.0)),
                    Rect {
                        x: geometry.panel.x + 18.0,
                        y: details_top + index as f32 * 24.0,
                        w: content_w,
                        h: 20.0,
                    },
                    12.0,
                    Weight::Normal,
                    Align::Left,
                    theme.text_secondary,
                );
            }
            for (rect, control, label) in &geometry.account_buttons {
                draw_plugin_action_button(
                    renderer,
                    model,
                    *rect,
                    label,
                    *control,
                    matches!(control, ControlId::PluginBrowserAuthStart),
                );
            }
        }
    }
    if matches!(
        browser.tab,
        PluginBrowserTab::Home | PluginBrowserTab::Search
    ) {
        draw_plugin_browser_rows(renderer, model, &geometry.rows, &browser.items);
        if let Some(notice) = geometry.overflow_notice {
            text(
                renderer,
                &format!(
                    "Mostrando {} de {} resultados; afina la búsqueda para ver más.",
                    geometry.rows.len(),
                    browser.items.len()
                ),
                notice,
                10.5,
                Weight::Normal,
                Align::Right,
                theme.text_secondary,
            );
        }
        if let Some(pager) = &geometry.pager {
            draw_plugin_browser_pager(
                renderer,
                model,
                pager,
                if browser.loading_more {
                    "Cargando más…"
                } else {
                    "Ver más resultados"
                },
                ControlId::PluginBrowserMore,
            );
        }
    }
    if let (Some(download), Some(download_geometry)) =
        (browser.download.as_ref(), geometry.download.as_ref())
    {
        draw_plugin_browser_download(renderer, model, download, download_geometry);
    }
}

fn draw_plugin_overlays(renderer: &mut Renderer, model: &ViewModel<'_>) {
    if let Some(pending) = model.ui.plugin_consent.as_ref() {
        draw_plugin_consent(renderer, model, pending);
    } else if model.ui.plugin_install_url_open {
        draw_plugin_url_dialog(renderer, model);
    } else if let Some(browser) = model.ui.plugin_browser.as_ref() {
        draw_plugin_browser(renderer, model, browser);
    }
}

fn plugin_browser_row_hit_test(
    row: &PluginBrowserRowGeometry,
    x: f32,
    y: f32,
) -> Option<ControlId> {
    if !row.is_track {
        return row
            .rect
            .contains(x, y)
            .then_some(ControlId::PluginBrowserRow(row.index));
    }
    if row.play.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::PluginBrowserPlay(row.index));
    }
    if row.radio.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::PluginBrowserTrackRadio(row.index));
    }
    if row.related.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::PluginBrowserTrackRelated(row.index));
    }
    if row.download.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::PluginBrowserDownload(row.index));
    }
    None
}

fn plugin_browser_download_hit_test(
    geometry: &PluginBrowserGeometry,
    x: f32,
    y: f32,
) -> Option<ControlId> {
    let download = geometry.download?;
    download
        .action
        .contains(x, y)
        .then_some(download.action_control)
}

pub fn plugin_overlay_hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    if model.ui.plugin_consent.is_some() {
        let geometry = plugin_consent_geometry(model);
        if geometry.accept.contains(x, y) {
            return Some(ControlId::PluginConsentAccept);
        }
        if geometry.cancel.contains(x, y) {
            return Some(ControlId::PluginConsentCancel);
        }
        return None;
    }
    if model.ui.plugin_install_url_open {
        let geometry = plugin_url_geometry(model);
        for (index, field) in geometry.fields.iter().enumerate() {
            if field.contains(x, y) {
                return Some(ControlId::PluginUrlField(index));
            }
        }
        if geometry.submit.contains(x, y) {
            return Some(ControlId::PluginUrlSubmit);
        }
        if geometry.cancel.contains(x, y) {
            return Some(ControlId::PluginUrlCancel);
        }
        return None;
    }
    let browser = model.ui.plugin_browser.as_ref()?;
    let geometry = plugin_browser_geometry(model, browser);
    if geometry.back.contains(x, y) {
        return Some(ControlId::PluginBrowserBack);
    }
    for (index, tab) in geometry.tabs.iter().enumerate() {
        if tab.contains(x, y) {
            return Some(ControlId::PluginBrowserTab(index));
        }
    }
    if geometry.home_action.contains(x, y) {
        return Some(if browser.tab == crate::state::PluginBrowserTab::Account {
            ControlId::PluginBrowserAuthRefresh
        } else {
            ControlId::PluginBrowserHome
        });
    }
    if let Some(detail) = geometry.detail.as_ref() {
        if detail.back.contains(x, y) {
            return Some(ControlId::PluginBrowserDetailBack);
        }
        for (rect, control, _) in &detail.actions {
            if rect.contains(x, y) {
                return Some(*control);
            }
        }
        if detail.retry_button.is_some_and(|rect| rect.contains(x, y)) {
            return Some(ControlId::PluginBrowserDetailRetry);
        }
        if detail
            .pager
            .is_some_and(|pager| pager.enabled && pager.button.contains(x, y))
        {
            return Some(ControlId::PluginBrowserDetailMore);
        }
        for row in &detail.rows {
            if let Some(control) = plugin_browser_row_hit_test(row, x, y) {
                return Some(control);
            }
        }
        return plugin_browser_download_hit_test(&geometry, x, y);
    }
    if geometry
        .retry_button
        .is_some_and(|rect| rect.contains(x, y))
    {
        return Some(ControlId::PluginBrowserRetry);
    }
    if browser.tab == crate::state::PluginBrowserTab::Search {
        for (index, rect) in geometry.search_kinds.iter().enumerate() {
            if rect.contains(x, y) {
                return Some(ControlId::PluginBrowserSearchKind(index));
            }
        }
        if geometry.search_field.contains(x, y) {
            return Some(ControlId::PluginBrowserSearchField);
        }
        if geometry.search_submit.contains(x, y) {
            return Some(ControlId::PluginBrowserSearchSubmit);
        }
    }
    if browser.tab == crate::state::PluginBrowserTab::Account {
        for (rect, control, _) in &geometry.account_buttons {
            if rect.contains(x, y) {
                return Some(*control);
            }
        }
        return plugin_browser_download_hit_test(&geometry, x, y);
    }
    if geometry
        .pager
        .is_some_and(|pager| pager.enabled && pager.button.contains(x, y))
    {
        return Some(ControlId::PluginBrowserMore);
    }
    for row in &geometry.rows {
        if let Some(control) = plugin_browser_row_hit_test(row, x, y) {
            return Some(control);
        }
    }
    plugin_browser_download_hit_test(&geometry, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ShellLayout;
    use crate::state::{LibraryData, Route, UiState};
    use crate::views::{ScrollState, ViewModel};
    use ciacco_core::contracts::{PlayerSnapshot, QueueItem};
    use ciacco_core::models::{AppSettings, PlaybackProgress};

    struct Fixtures {
        theme: Theme,
        layout: ShellLayout,
        ui: UiState,
        library: LibraryData,
        plugins: Vec<PluginInfo>,
        player: PlayerSnapshot,
        queue: Vec<QueueItem>,
        progress: PlaybackProgress,
        settings: AppSettings,
        scroll: ScrollState,
    }

    impl Fixtures {
        fn new(width: f32, height: f32, section: usize) -> Self {
            let ui = UiState {
                route: Route::Settings,
                settings_section: section,
                ..UiState::default()
            };
            Self {
                theme: Theme::dark(),
                layout: ShellLayout::compute(width, height, false, false),
                ui,
                library: LibraryData::default(),
                plugins: Vec::new(),
                player: PlayerSnapshot::default(),
                queue: Vec::new(),
                progress: PlaybackProgress {
                    is_playing: false,
                    is_paused: false,
                    track_id: None,
                    position_ms: 0,
                    duration_ms: 0,
                    level: 0.0,
                    level_low: 0.0,
                    level_mid: 0.0,
                    level_high: 0.0,
                    stereo_pan: 0.0,
                    kick_impulse: 0.0,
                    meters: Default::default(),
                },
                settings: AppSettings::default(),
                scroll: ScrollState::default(),
            }
        }

        fn model(&self) -> ViewModel<'_> {
            ViewModel {
                palettes: None,
                theme: &self.theme,
                layout: self.layout,
                ui: &self.ui,
                library: &self.library,
                plugins: &self.plugins,
                player: &self.player,
                queue: &self.queue,
                progress: &self.progress,
                settings: &self.settings,
                loading: false,
                scroll: &self.scroll,
                hover: None,
                now_tab: 0,
                now_quiet: 0.0,
                current_disliked: false,
                lyrics: &[],
                lyrics_resolution: None,
                current_cover_path: None,
                effect: None,
                single_click_play: true,
                dpr: 1.0,
                managed_playlist: None,
                local_align_status: None,
                bundled_plugins: &[],
                plugin_catalogue: &[],
            }
        }
    }

    fn plugin_test_info(
        id: &str,
        capabilities: &[ciacco_core::plugins::PluginCapability],
        session_only: bool,
        enabled: bool,
    ) -> PluginInfo {
        PluginInfo {
            manifest: ciacco_core::plugins::PluginManifest {
                id: id.to_owned(),
                name: format!("Plugin {id}"),
                version: "1.0.0".into(),
                api_version: 1,
                runtime: Default::default(),
                entry: String::new(),
                endpoint: None,
                capabilities: capabilities.to_vec(),
                lossless: false,
                session_only,
                allowed_domains: Vec::new(),
                allow_localhost: false,
                config_schema: Vec::new(),
                description: String::new(),
                author: None,
                license: None,
                homepage: None,
                icon: None,
                accent_color: None,
                account_requirements: None,
                service: None,
                default_enabled: true,
            },
            enabled,
            config: Default::default(),
            installed_at: 0,
            service: None,
        }
    }

    fn test_track(index: usize) -> ciacco_core::plugins::PluginSearchItem {
        use ciacco_core::plugins::{PluginSearchItem, PluginTrack};
        PluginSearchItem::Track(PluginTrack {
            remote_id: format!("track-{index}"),
            title: format!("Pista de prueba {index}"),
            artists: vec!["Artista".into()],
            album: "Álbum".into(),
            ..Default::default()
        })
    }

    fn test_album(index: usize) -> ciacco_core::plugins::PluginSearchItem {
        use ciacco_core::plugins::{PluginAlbum, PluginSearchItem};
        PluginSearchItem::Album(PluginAlbum {
            remote_id: format!("album-{index}"),
            title: format!("Álbum de prueba {index}"),
            artists: vec!["Artista".into()],
            ..Default::default()
        })
    }

    fn test_artist(index: usize) -> ciacco_core::plugins::PluginSearchItem {
        use ciacco_core::plugins::{PluginArtist, PluginSearchItem};
        PluginSearchItem::Artist(PluginArtist {
            remote_id: format!("artist-{index}"),
            name: format!("Artista de prueba {index}"),
            ..Default::default()
        })
    }

    fn test_playlist(index: usize) -> ciacco_core::plugins::PluginSearchItem {
        use ciacco_core::plugins::{PluginPlaylist, PluginSearchItem};
        PluginSearchItem::Playlist(PluginPlaylist {
            remote_id: format!("playlist-{index}"),
            title: format!("Lista de prueba {index}"),
            track_count: Some(12),
            ..Default::default()
        })
    }

    fn center(rect: Rect) -> (f32, f32) {
        (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
    }

    fn assert_no_overlap(first: Rect, second: Rect, context: &str) {
        let overlap = first.intersect(second);
        assert!(
            overlap.w <= 0.01 || overlap.h <= 0.01,
            "{context}: {:?} se solapa con {:?}",
            first,
            second
        );
    }

    fn assert_inside(rect: Rect, outer: Rect, context: &str) {
        assert!(
            rect.is_within(outer),
            "{context}: {:?} queda fuera de {:?}",
            rect,
            outer
        );
    }

    #[test]
    fn main_groups_stay_on_one_row_and_all_six_sections_are_reachable() {
        for width in [960.0, 1280.0, 1536.0] {
            let fixture = Fixtures::new(width, 800.0, 0);
            let geometry = geometry(&fixture.model());
            assert_eq!(geometry.group_tabs.len(), GROUPS.len());
            let row_y = geometry.group_tabs[0].rect.y;
            for tab in &geometry.group_tabs {
                assert_eq!(tab.rect.y, row_y);
                assert!(tab.rect.x >= fixture.layout.stage.x);
                assert!(tab.rect.right() <= fixture.layout.stage.right());
            }
        }
        let mut reachable = Vec::new();
        for group in 0..GROUPS.len() {
            reachable.push(GROUP_DEFAULT_SECTION[group]);
            reachable.extend_from_slice(GROUP_SECTIONS[group]);
        }
        reachable.sort_unstable();
        reachable.dedup();
        assert_eq!(reachable, (0..CATEGORIES.len()).collect::<Vec<_>>());
        assert_eq!(GROUP_DEFAULT_SECTION[1], 2);
        assert_eq!(CATEGORIES[3], "Ecualizador");
    }

    #[test]
    fn appearance_is_flat_single_column_at_960_and_two_columns_when_wide() {
        let compact = Fixtures::new(960.0, 620.0, 0);
        let compact_geometry = geometry(&compact.model());
        let compact_appearance = compact_geometry
            .appearance
            .as_ref()
            .expect("appearance geometry");
        assert_eq!(
            compact_appearance.theme_row.x,
            compact_appearance.palette_row.x
        );
        assert_eq!(
            compact_appearance.motion_heading.x,
            compact_appearance.theme_heading.x
        );
        for choice in &compact_appearance.theme_choices {
            let center = choice.rect.y + choice.rect.h * 0.5;
            assert!((center - 220.0).abs() < 0.01);
        }
        assert!(compact_appearance.motion_heading.y > compact_appearance.preview.bottom());
        assert!(compact_geometry.sub_tabs.is_empty());

        let wide = Fixtures::new(1536.0, 816.0, 0);
        let wide_geometry = geometry(&wide.model());
        let wide_appearance = wide_geometry
            .appearance
            .as_ref()
            .expect("appearance geometry");
        assert_eq!(
            wide_appearance.theme_heading.y,
            wide_appearance.motion_heading.y
        );
        assert!(wide_appearance.motion_heading.x > wide_appearance.theme_heading.x);
    }

    #[test]
    fn appearance_controls_hit_test_their_rendered_targets_and_scroll() {
        let mut fixture = Fixtures::new(960.0, 620.0, 0);
        let geometry_before = geometry(&fixture.model());
        let appearance = geometry_before
            .appearance
            .as_ref()
            .expect("appearance geometry");
        let dark = appearance.theme_choices[0].rect;
        assert_eq!(
            hit_test(&fixture.model(), dark.x + 8.0, dark.y + dark.h * 0.5),
            Some(ControlId::SettingsToggle(200))
        );
        assert_eq!(action_for(200), Some(SettingAction::SetTheme("dark")));
        let palette = appearance.palette_choices[0].rect;
        assert_eq!(
            hit_test(
                &fixture.model(),
                palette.x + palette.w * 0.5,
                palette.y + palette.h * 0.5
            ),
            Some(ControlId::SettingsToggle(210))
        );
        assert_eq!(
            action_for(210),
            Some(SettingAction::SetAccent(PALETTES[0].value))
        );
        let album = appearance.album_toggle.rect;
        assert_eq!(
            hit_test(
                &fixture.model(),
                album.x + album.w * 0.5,
                album.y + album.h * 0.5
            ),
            Some(ControlId::SettingsToggle(220))
        );
        assert_eq!(action_for(220), Some(SettingAction::ToggleAlbumColor));

        fixture.scroll.stage = 180.0;
        let geometry_after = geometry(&fixture.model());
        let scrolled = geometry_after
            .appearance
            .as_ref()
            .expect("appearance geometry");
        assert!((scrolled.theme_row.y - appearance.theme_row.y + 180.0).abs() < 0.01);
        assert_eq!(
            hit_test(&fixture.model(), dark.x + 8.0, dark.y + dark.h * 0.5),
            None
        );
    }

    #[test]
    fn appearance_motion_controls_cover_style_intensity_toggles_and_jumps() {
        let mut fixture = Fixtures::new(1280.0, 800.0, 0);
        let model = fixture.model();
        let initial = geometry(&model);
        let appearance = initial.appearance.as_ref().expect("appearance geometry");
        assert_eq!(appearance.style_choices.len(), 3);
        assert_eq!(appearance.intensity_choices.len(), 3);
        for (index, choice) in appearance.style_choices.iter().enumerate() {
            let center = choice.rect.x + choice.rect.w * 0.5;
            let y = choice.rect.y + choice.rect.h * 0.5;
            assert_eq!(
                hit_test(&model, center, y),
                Some(ControlId::SettingsToggle(240 + index))
            );
            assert_eq!(
                action_for(choice.id),
                Some(SettingAction::SetBloomStyle(MOTION_STYLES[index].1))
            );
        }
        for (index, choice) in appearance.intensity_choices.iter().enumerate() {
            let center = choice.rect.x + choice.rect.w * 0.5;
            let y = choice.rect.y + choice.rect.h * 0.5;
            assert_eq!(
                hit_test(&model, center, y),
                Some(ControlId::SettingsToggle(250 + index))
            );
            assert_eq!(
                action_for(choice.id),
                Some(SettingAction::SetBloomIntensity(
                    MOTION_INTENSITIES[index].1
                ))
            );
            assert!(choice.rect.right() <= appearance.intensity_row.right() + 0.01);
        }
        for index in 0..appearance.intensity_choices.len() - 1 {
            assert!(
                appearance.intensity_choices[index].rect.right()
                    <= appearance.intensity_choices[index + 1].rect.x
            );
        }
        let jump_motion = appearance.jump_motion.expect("compact jump to motion");
        assert!(appearance.jump_theme.is_some());
        assert_eq!(
            hit_test(
                &model,
                jump_motion.x + jump_motion.w * 0.5,
                jump_motion.y + jump_motion.h * 0.5
            ),
            Some(ControlId::SettingsToggle(260))
        );
        assert_eq!(action_for(260), Some(SettingAction::JumpMotion));
        assert_eq!(action_for(261), Some(SettingAction::JumpTheme));
        let motion_scroll = appearance_jump_scroll(&model, true);
        assert!(motion_scroll > 0.0);
        fixture.scroll.stage = motion_scroll;
        let moved = geometry(&fixture.model());
        let moved_appearance = moved.appearance.as_ref().expect("appearance geometry");
        assert!((moved_appearance.motion_heading.y - moved.content_clip.y).abs() < 0.01);
        let scrolled_model = fixture.model();
        let lite = moved_appearance.lite_toggle.rect;
        assert_eq!(
            hit_test(
                &scrolled_model,
                lite.x + lite.w * 0.5,
                lite.y + lite.h * 0.5
            ),
            Some(ControlId::SettingsToggle(100))
        );
        assert_eq!(action_for(100), Some(SettingAction::ToggleLiteMode));
        let reduced = moved_appearance.reduced_toggle.rect;
        assert_eq!(
            hit_test(
                &scrolled_model,
                reduced.x + reduced.w * 0.5,
                reduced.y + reduced.h * 0.5
            ),
            Some(ControlId::SettingsToggle(1))
        );
        let jump_theme = moved_appearance.jump_theme.expect("compact jump to theme");
        assert_eq!(
            hit_test(
                &scrolled_model,
                jump_theme.x + jump_theme.w * 0.5,
                jump_theme.y + jump_theme.h * 0.5
            ),
            Some(ControlId::SettingsToggle(261))
        );
        assert_eq!(action_for(261), Some(SettingAction::JumpTheme));
        let theme_scroll = appearance_jump_scroll(&fixture.model(), false);
        fixture.scroll.stage = theme_scroll;
        let returned = geometry(&fixture.model());
        let returned_appearance = returned.appearance.as_ref().expect("appearance geometry");
        assert!((returned_appearance.theme_heading.y - returned.content_clip.y).abs() < 0.01);

        let wide = Fixtures::new(1536.0, 900.0, 0);
        let wide_model = wide.model();
        let wide_geometry = geometry(&wide_model);
        let wide_appearance = wide_geometry
            .appearance
            .as_ref()
            .expect("appearance geometry");
        assert!(wide_appearance.jump_motion.is_none());
        assert!(wide_appearance.jump_theme.is_none());
        assert_eq!(wide_appearance.style_choices.len(), 3);
    }

    #[test]
    fn motion_preview_lives_between_controls_and_is_live_only_when_visible() {
        let mut fixture = Fixtures::new(960.0, 620.0, 0);
        let initial = fixture.model();
        assert!(motion_preview_rect(&initial).is_none());
        let scroll = appearance_jump_scroll(&initial, true);
        fixture.scroll.stage = scroll;
        let model = fixture.model();
        let scrolled_geometry = geometry(&model);
        let appearance = scrolled_geometry
            .appearance
            .as_ref()
            .expect("appearance geometry");
        let preview = appearance.motion_preview;
        assert!(motion_preview_rect(&model).is_some());
        assert_eq!(preview.intersect(scrolled_geometry.content_clip), preview);
        assert!(preview.y >= appearance.intensity_row.bottom());
        assert!(preview.bottom() <= appearance.lite_row.y);

        let wide = Fixtures::new(1536.0, 900.0, 0);
        let wide_model = wide.model();
        let wide_geometry = geometry(&wide_model);
        let wide_appearance = wide_geometry
            .appearance
            .as_ref()
            .expect("appearance geometry");
        assert!(wide_appearance.motion_preview.bottom() <= wide_appearance.style_choices[0].rect.y);
        assert!(motion_preview_rect(&wide_model).is_some());

        let mut search = Fixtures::new(1536.0, 900.0, 0);
        search.ui.search_open = true;
        assert!(motion_preview_rect(&search.model()).is_none());
    }

    #[test]
    fn compact_action_widths_match_qml_reference_metrics() {
        assert!((small_action_width("Ir a Luz y movimiento") - 139.84).abs() < 0.1);
        assert!((small_action_width("Volver a Tema y color") - 136.0).abs() < 0.1);
        assert!((small_action_width("Apagado") - 61.6).abs() < 0.1);
        assert!((small_action_width("Sutil") - 41.68).abs() < 0.1);
        assert!((small_action_width("Intenso") - 60.16).abs() < 0.1);
    }

    #[test]
    fn section_subtabs_switch_audio_and_connection_children() {
        let audio = Fixtures::new(960.0, 620.0, 2);
        let audio_geometry = geometry(&audio.model());
        assert_eq!(audio_geometry.sub_tabs.len(), 2);
        let eq = audio_geometry.sub_tabs[1].rect;
        assert_eq!(
            hit_test(&audio.model(), eq.x + 12.0, eq.y + eq.h * 0.5),
            Some(ControlId::SettingsCategory(3))
        );
        assert_eq!(group_for_section(3), 1);

        let network = Fixtures::new(960.0, 620.0, 4);
        let network_geometry = geometry(&network.model());
        assert_eq!(network_geometry.sub_tabs.len(), 2);
        let about = network_geometry.sub_tabs[1].rect;
        assert_eq!(
            hit_test(&network.model(), about.x + 12.0, about.y + about.h * 0.5),
            Some(ControlId::SettingsCategory(5))
        );
        assert_eq!(group_for_section(5), 3);
    }

    #[test]
    fn header_back_search_and_results_are_real_controls() {
        let mut fixture = Fixtures::new(960.0, 620.0, 0);
        {
            let model = fixture.model();
            let geometry = geometry(&model);
            let back = geometry.back;
            assert_eq!(
                hit_test(&model, back.x + back.w * 0.5, back.y + back.h * 0.5),
                Some(ControlId::WindowBack)
            );
            let search = geometry.search;
            assert_eq!(
                hit_test(&model, search.x + 20.0, search.y + search.h * 0.5),
                Some(ControlId::SettingsSearch)
            );
        }
        fixture.ui.settings_query = "actualizacion".to_owned();
        {
            let model = fixture.model();
            let geometry = geometry(&model);
            assert!(geometry.sub_tabs.is_empty());
            let (section, rect) = geometry
                .search_results
                .iter()
                .copied()
                .find(|(section, _)| *section == 4)
                .expect("updates result");
            assert_eq!(section, 4);
            assert_eq!(
                hit_test(&model, rect.x + 12.0, rect.y + rect.h * 0.5),
                Some(ControlId::SettingsCategory(section))
            );
        }
        fixture.ui.settings_query = "sin coincidencia xyz".to_owned();
        {
            let model = fixture.model();
            let geometry = geometry(&model);
            assert!(geometry.search_results.is_empty());
            assert!(geometry.search_heading.is_some());
            assert_eq!(
                hit_test(&model, geometry.left + 12.0, geometry.content_clip.y + 42.0),
                None
            );
        }
    }

    #[test]
    fn generic_actions_keep_their_targets_and_scrollable_content() {
        for section in 1..CATEGORIES.len() {
            let fixture = Fixtures::new(1280.0, 1600.0, section);
            let model = fixture.model();
            let geometry = geometry(&model);
            let specs = rows(&model);
            for group in &geometry.groups {
                for row in &group.rows {
                    let point_y = row.rect.y + row.rect.h * 0.5;
                    if row_action_enabled(&model, row.id) {
                        assert_eq!(
                            hit_test(&model, row.rect.x + 20.0, point_y),
                            Some(ControlId::SettingsToggle(row.id))
                        );
                    } else {
                        assert_eq!(hit_test(&model, row.rect.x + 20.0, point_y), None);
                    }
                    assert!(specs[row.row_index].id == row.id);
                }
            }
        }
        let compact = Fixtures::new(960.0, 620.0, 3);
        let compact_model = compact.model();
        assert!(content_height(&compact_model) > compact.layout.stage.h);
    }

    #[test]
    fn remaining_settings_rows_expose_real_partial_actions() {
        for (id, action) in [
            (102, SettingAction::CycleCrossfade),
            (103, SettingAction::ToggleAutoAnalyze),
            (104, SettingAction::CycleVolume),
            (105, SettingAction::CycleOutputDevice),
            (106, SettingAction::ToggleAmbient),
            (107, SettingAction::CycleReplayGain),
            (109, SettingAction::CycleBassBand),
            (110, SettingAction::ToggleMultiband),
            (111, SettingAction::ToggleOnlineLyrics),
            (112, SettingAction::ToggleSync),
            (113, SettingAction::ToggleAutoCheckUpdates),
            (118, SettingAction::ToggleSaveLyrics),
            (119, SettingAction::ToggleLocalLyricsRepair),
            (120, SettingAction::ToggleKaraokeHeuristic),
            (121, SettingAction::AddLibraryFolder),
            (122, SettingAction::ToggleLibraryScan),
            (123, SettingAction::CycleWhisperModel),
            (124, SettingAction::ToggleLocalAlignRuntime),
            (125, SettingAction::CycleSyncPlan),
            (126, SettingAction::CheckUpdatesNow),
            (127, SettingAction::OpenUpdateRelease),
        ] {
            assert_eq!(action_for(id), Some(action), "acción de fila {id}");
        }
        let mut fixture = Fixtures::new(1280.0, 1600.0, 4);
        fixture.ui.update_available_version = Some("5.2.0".to_owned());
        fixture.ui.update_release_url =
            Some("https://github.com/dbqp01/ciacco/releases/tag/v5.2.0".to_owned());
        let model = fixture.model();
        let geometry = geometry(&model);
        let mut all_rows = Vec::new();
        for section in 0..CATEGORIES.len() {
            let fixture = Fixtures::new(1280.0, 1600.0, section);
            all_rows.extend(rows(&fixture.model()));
        }
        for expected in [103, 106, 110, 111, 112, 113, 118, 119, 120] {
            let spec = all_rows
                .iter()
                .find(|row| row.id == expected)
                .expect("fila de ajustes");
            assert!(
                spec.toggle.is_some(),
                "fila {expected} debe mostrar interruptor"
            );
        }
        for group in &geometry.groups {
            for row in &group.rows {
                if row_action_enabled(&model, row.id) {
                    let point_y = row.rect.y + row.rect.h * 0.5;
                    assert_eq!(
                        hit_test(&model, row.rect.x + 20.0, point_y),
                        Some(ControlId::SettingsToggle(row.id))
                    );
                }
            }
        }
    }

    #[test]
    fn plugin_cards_reflect_real_internet_and_registry_state() {
        let mut fixture = Fixtures::new(1280.0, 800.0, 0);
        fixture.settings.internet_enabled = false;
        fixture.settings.plugin_registries =
            vec!["https://plugins.example/registry.json".to_owned()];
        let blocked = fixture.model();
        let blocked_cards = plugin_cards(&blocked);
        assert_eq!(blocked_cards[0].badge, "Bloqueado");
        assert!(blocked_cards[0].warning);
        assert_eq!(blocked_cards[0].metrics[2].0, "Bloqueado");

        fixture.settings.internet_enabled = true;
        fixture.settings.plugin_catalogue_online = false;
        let local = fixture.model();
        let local_cards = plugin_cards(&local);
        assert_eq!(local_cards[0].badge, "Solo local");
        assert!(!local_cards[0].warning);
        assert_eq!(local_cards[0].metrics[2].0, "Local");
    }

    #[test]
    fn plugin_offers_only_install_or_upgrade_in_semver_order() {
        assert_eq!(plugin_offer_action(None, "1.0.0"), Some("Instalar"));
        assert_eq!(
            plugin_offer_action(Some("1.0.0"), "1.1.0"),
            Some("Actualizar")
        );
        assert_eq!(plugin_offer_action(Some("1.1.0"), "1.0.0"), None);
        assert_eq!(plugin_offer_action(Some("1.1.0"), "1.1.0"), None);
        assert_eq!(
            plugin_offer_action(Some("1.0.0-rc.1"), "1.0.0"),
            Some("Actualizar")
        );
        assert_eq!(plugin_offer_action(Some("not-semver"), "1.0.0"), None);
    }

    #[test]
    fn plugin_search_kind_chips_are_visible_and_hit_testable() {
        use crate::state::{PluginBrowserState, PluginBrowserTab, PluginSearchKind};
        let mut fixture = Fixtures::new(1280.0, 800.0, 4);
        fixture.ui.plugin_browser = Some(PluginBrowserState {
            plugin_id: "qa-source".into(),
            tab: PluginBrowserTab::Search,
            query: "prueba".into(),
            ..Default::default()
        });
        let model = fixture.model();
        let browser = fixture.ui.plugin_browser.as_ref().unwrap();
        let geometry = plugin_browser_geometry(&model, browser);
        assert_eq!(geometry.search_kinds.len(), PluginSearchKind::ALL.len());
        for (index, kind) in PluginSearchKind::ALL.iter().enumerate() {
            assert_eq!(kind.index(), index);
            let rect = geometry.search_kinds[index];
            let (x, y) = center(rect);
            assert_eq!(
                plugin_overlay_hit_test(&model, x, y),
                Some(ControlId::PluginBrowserSearchKind(index))
            );
        }
        assert!(geometry.search_kinds[0].y >= geometry.search_field.bottom() + 4.0);
        assert!(geometry.results.y >= geometry.search_kinds[0].bottom() + 4.0);
        assert_eq!(
            plugin_overlay_hit_test(&model, geometry.panel.x + 8.0, geometry.panel.y + 60.0),
            None
        );
    }

    #[test]
    fn plugin_browser_pager_only_with_next_page_and_disabled_while_loading_more() {
        use crate::state::{PluginBrowserState, PluginBrowserTab};
        use ciacco_core::plugins::PluginCapability;
        let mut fixture = Fixtures::new(960.0, 620.0, 4);
        fixture.plugins.push(plugin_test_info(
            "qa-source",
            &[
                PluginCapability::Stream,
                PluginCapability::Download,
                PluginCapability::Search,
            ],
            false,
            true,
        ));
        fixture.ui.plugin_browser = Some(PluginBrowserState {
            plugin_id: "qa-source".into(),
            tab: PluginBrowserTab::Home,
            items: (0..10).map(test_track).collect(),
            ..Default::default()
        });
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            assert!(geometry.pager.is_none());
            let notice = geometry.overflow_notice.expect("aviso de resultados");
            assert!(geometry.rows.len() < 10);
            for row in &geometry.rows {
                assert_no_overlap(row.rect, notice, "fila y aviso");
                assert!(row.rect.bottom() <= notice.y + 0.01);
            }
        }
        fixture.ui.plugin_browser.as_mut().unwrap().next_page = Some(2);
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            assert!(geometry.overflow_notice.is_none());
            let pager = geometry.pager.expect("paginación");
            assert!(pager.enabled);
            let (x, y) = center(pager.button);
            assert_eq!(
                plugin_overlay_hit_test(&model, x, y),
                Some(ControlId::PluginBrowserMore)
            );
            assert!(geometry
                .rows
                .iter()
                .all(|row| row.rect.bottom() <= pager.band.y - 7.99));
            for row in &geometry.rows {
                assert_no_overlap(row.rect, pager.band, "fila y paginación");
            }
            assert!(pager.band.bottom() <= geometry.results.bottom() + 0.01);
        }
        fixture.ui.plugin_browser.as_mut().unwrap().loading_more = true;
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let pager = geometry.pager.expect("paginación deshabilitada");
            assert!(!pager.enabled);
            let (x, y) = center(pager.button);
            assert_eq!(plugin_overlay_hit_test(&model, x, y), None);
        }
    }

    #[test]
    fn plugin_track_actions_require_connected_capabilities_and_non_tracks_open_rows() {
        use crate::state::{PluginBrowserState, PluginBrowserTab};
        use ciacco_core::plugins::PluginCapability;
        let mut fixture = Fixtures::new(960.0, 620.0, 4);
        fixture.plugins.push(plugin_test_info(
            "qa-source",
            &[
                PluginCapability::Stream,
                PluginCapability::Download,
                PluginCapability::Search,
            ],
            false,
            true,
        ));
        fixture.ui.plugin_browser = Some(PluginBrowserState {
            plugin_id: "qa-source".into(),
            tab: PluginBrowserTab::Home,
            items: vec![test_album(0), test_playlist(1), test_artist(2)],
            ..Default::default()
        });
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            assert_eq!(geometry.rows.len(), 3);
            for (index, row) in geometry.rows.iter().enumerate() {
                assert!(!row.is_track);
                assert!(row.play.is_none());
                assert!(row.radio.is_none());
                assert!(row.related.is_none());
                assert!(row.download.is_none());
                let (x, y) = center(row.rect);
                assert_eq!(
                    plugin_overlay_hit_test(&model, x, y),
                    Some(ControlId::PluginBrowserRow(index))
                );
                assert_eq!(
                    plugin_overlay_hit_test(&model, row.rect.right() - 24.0, y),
                    Some(ControlId::PluginBrowserRow(index))
                );
            }
        }

        fixture.ui.plugin_browser.as_mut().unwrap().items = vec![test_track(0)];
        fixture.plugins[0].manifest.capabilities.clear();
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let row = geometry.rows[0];
            assert!(row.is_track);
            assert!(row.play.is_none());
            assert!(row.radio.is_none());
            assert!(row.related.is_none());
            assert!(row.download.is_none());
            let (x, y) = center(row.rect);
            assert_eq!(plugin_overlay_hit_test(&model, x, y), None);
        }
        fixture.plugins[0].manifest.capabilities = vec![
            PluginCapability::Stream,
            PluginCapability::Download,
            PluginCapability::Search,
        ];
        fixture.plugins[0].enabled = false;
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let row = geometry.rows[0];
            assert!(row.play.is_none());
            assert!(row.radio.is_none());
            assert!(row.related.is_none());
            assert!(row.download.is_none());
        }
        fixture.plugins[0].enabled = true;

        fixture.plugins[0].manifest.capabilities = vec![
            PluginCapability::Stream,
            PluginCapability::Download,
            PluginCapability::Search,
        ];
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let row = geometry.rows[0];
            let play = row.play.expect("reproducir");
            let radio = row.radio.expect("radio");
            let related = row.related.expect("relacionados");
            let download = row.download.expect("descargar");
            assert!(row.text_width >= 110.0);
            for (rect, control) in [
                (play, ControlId::PluginBrowserPlay(0)),
                (radio, ControlId::PluginBrowserTrackRadio(0)),
                (related, ControlId::PluginBrowserTrackRelated(0)),
                (download, ControlId::PluginBrowserDownload(0)),
            ] {
                assert_inside(rect, row.rect, "botón de pista");
                let (x, y) = center(rect);
                assert_eq!(plugin_overlay_hit_test(&model, x, y), Some(control));
            }
            for pair in [play, radio, related, download].windows(2) {
                assert_no_overlap(pair[0], pair[1], "botones de pista");
            }
            assert!(play.x >= row.rect.x + 14.0 + row.text_width + 8.0);
        }

        fixture.plugins[0].manifest.session_only = true;
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let row = geometry.rows[0];
            assert!(row.play.is_some());
            assert!(row.download.is_none());
            assert!(row.radio.is_some());
            assert!(row.related.is_some());
        }
        fixture.plugins[0].manifest.session_only = false;
        fixture.plugins[0].manifest.capabilities = vec![PluginCapability::Search];
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let row = geometry.rows[0];
            assert!(row.play.is_none());
            assert!(row.download.is_none());
            let radio = row.radio.expect("radio");
            let related = row.related.expect("relacionados");
            assert_eq!(
                plugin_overlay_hit_test(&model, center(radio).0, center(radio).1),
                Some(ControlId::PluginBrowserTrackRadio(0))
            );
            assert_eq!(
                plugin_overlay_hit_test(&model, center(related).0, center(related).1),
                Some(ControlId::PluginBrowserTrackRelated(0))
            );
        }
    }

    #[test]
    fn plugin_detail_actions_follow_kind_and_capabilities_with_local_row_indices() {
        use crate::state::{
            PluginBrowserState, PluginBrowserTab, PluginDetailKind, PluginDetailState,
        };
        use ciacco_core::plugins::PluginCapability;
        let mut fixture = Fixtures::new(1280.0, 800.0, 4);
        fixture.plugins.push(plugin_test_info(
            "qa-source",
            &[
                PluginCapability::Stream,
                PluginCapability::Download,
                PluginCapability::Search,
            ],
            false,
            true,
        ));
        fixture.ui.plugin_browser = Some(PluginBrowserState {
            plugin_id: "qa-source".into(),
            tab: PluginBrowserTab::Home,
            ..Default::default()
        });
        let actions_for = |fixture: &mut Fixtures,
                           kind: PluginDetailKind,
                           items: Vec<ciacco_core::plugins::PluginSearchItem>|
         -> Vec<ControlId> {
            fixture.ui.plugin_browser.as_mut().unwrap().detail = Some(PluginDetailState {
                kind,
                title: "Detalle".into(),
                subtitle: "Subtítulo".into(),
                items,
                ..Default::default()
            });
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            geometry
                .detail
                .expect("geometría de detalle")
                .actions
                .iter()
                .map(|(_, control, _)| *control)
                .collect()
        };
        assert_eq!(
            actions_for(&mut fixture, PluginDetailKind::Album, vec![test_track(0)]),
            vec![
                ControlId::PluginBrowserPlayAll,
                ControlId::PluginBrowserAlbumDownload,
                ControlId::PluginBrowserRelated,
                ControlId::PluginBrowserRadio,
            ]
        );
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .partial = true;
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let controls: Vec<ControlId> = geometry
                .detail
                .expect("geometría de álbum parcial")
                .actions
                .iter()
                .map(|(_, control, _)| *control)
                .collect();
            assert_eq!(
                controls,
                vec![
                    ControlId::PluginBrowserPlayAll,
                    ControlId::PluginBrowserRelated,
                    ControlId::PluginBrowserRadio,
                ]
            );
        }
        assert_eq!(
            actions_for(&mut fixture, PluginDetailKind::Album, Vec::new()),
            vec![
                ControlId::PluginBrowserAlbumDownload,
                ControlId::PluginBrowserRelated,
            ]
        );
        assert_eq!(
            actions_for(&mut fixture, PluginDetailKind::Artist, Vec::new()),
            vec![
                ControlId::PluginBrowserRelated,
                ControlId::PluginBrowserRadio,
            ]
        );
        assert_eq!(
            actions_for(&mut fixture, PluginDetailKind::Playlist, Vec::new()),
            vec![
                ControlId::PluginBrowserRelated,
                ControlId::PluginBrowserRadio,
            ]
        );
        assert_eq!(
            actions_for(&mut fixture, PluginDetailKind::Related, vec![test_track(0)]),
            vec![
                ControlId::PluginBrowserPlayAll,
                ControlId::PluginBrowserRadio,
            ]
        );
        assert!(actions_for(&mut fixture, PluginDetailKind::Related, Vec::new()).is_empty());
        assert_eq!(
            actions_for(&mut fixture, PluginDetailKind::Radio, vec![test_track(0)]),
            vec![ControlId::PluginBrowserPlayAll]
        );
        assert!(actions_for(&mut fixture, PluginDetailKind::Radio, Vec::new()).is_empty());

        fixture.ui.plugin_browser.as_mut().unwrap().tab = PluginBrowserTab::Search;
        fixture.ui.plugin_browser.as_mut().unwrap().detail = Some(PluginDetailState {
            kind: PluginDetailKind::Album,
            title: "Álbum".into(),
            subtitle: "Artista".into(),
            items: vec![test_album(0), test_track(1)],
            next_page: Some(2),
            ..Default::default()
        });
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let detail = geometry.detail.as_ref().expect("detalle");
            let (x, y) = center(detail.back);
            assert_eq!(
                plugin_overlay_hit_test(&model, x, y),
                Some(ControlId::PluginBrowserDetailBack)
            );
            for (rect, control, _) in &detail.actions {
                assert_eq!(
                    plugin_overlay_hit_test(&model, center(*rect).0, center(*rect).1),
                    Some(*control)
                );
            }
            let (sx, sy) = center(geometry.search_submit);
            assert_eq!(plugin_overlay_hit_test(&model, sx, sy), None);
            assert_eq!(detail.rows.len(), 2);
            let first = detail.rows[0];
            assert!(!first.is_track);
            assert_eq!(
                plugin_overlay_hit_test(&model, center(first.rect).0, center(first.rect).1),
                Some(ControlId::PluginBrowserRow(0))
            );
            let second = detail.rows[1];
            assert!(second.is_track);
            let play = second.play.expect("reproducir fila de detalle");
            assert_eq!(
                plugin_overlay_hit_test(&model, center(play).0, center(play).1),
                Some(ControlId::PluginBrowserPlay(1))
            );
            let pager = detail.pager.expect("paginación de detalle");
            assert!(pager.enabled);
            assert_eq!(
                plugin_overlay_hit_test(&model, center(pager.button).0, center(pager.button).1),
                Some(ControlId::PluginBrowserDetailMore)
            );
        }
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .next_page = None;
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .kind = PluginDetailKind::Radio;
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .items
            .clear();
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let detail = geometry.detail.as_ref().expect("detalle sin acciones");
            assert!(detail.actions.is_empty());
            let (chip_x, chip_y) = center(geometry.search_kinds[0]);
            assert_eq!(plugin_overlay_hit_test(&model, chip_x, chip_y), None);
        }
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .kind = PluginDetailKind::Album;
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .items = vec![test_album(0), test_track(1)];
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .next_page = Some(2);
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .loading_more = true;
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let pager = geometry
                .detail
                .as_ref()
                .and_then(|detail| detail.pager)
                .expect("paginación deshabilitada");
            assert!(!pager.enabled);
            assert_eq!(
                plugin_overlay_hit_test(&model, center(pager.button).0, center(pager.button).1),
                None
            );
        }
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .error = Some("Fallo remoto".into());
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .retry_page = Some(2);
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let detail = geometry.detail.as_ref().expect("detalle con error");
            assert!(detail.pager.is_none());
            let retry = detail.retry_button.expect("reintento de detalle");
            assert_eq!(
                plugin_overlay_hit_test(&model, center(retry).0, center(retry).1),
                Some(ControlId::PluginBrowserDetailRetry)
            );
        }
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .loading = true;
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let detail = geometry.detail.as_ref().expect("detalle cargando");
            assert!(detail.rows.is_empty());
            assert!(detail.pager.is_none());
            assert!(detail.retry_button.is_none());
            assert_eq!(
                plugin_overlay_hit_test(&model, center(detail.results).0, center(detail.results).1),
                None
            );
        }
    }

    #[test]
    fn plugin_browser_scroll_reaches_appended_rows_and_updates_hit_tests() {
        use crate::state::{PluginBrowserState, PluginBrowserTab};
        use ciacco_core::plugins::PluginCapability;
        let mut fixture = Fixtures::new(960.0, 620.0, 4);
        fixture.plugins.push(plugin_test_info(
            "qa-source",
            &[PluginCapability::Search],
            false,
            true,
        ));
        fixture.ui.plugin_browser = Some(PluginBrowserState {
            plugin_id: "qa-source".into(),
            tab: PluginBrowserTab::Search,
            items: (0..12).map(test_album).collect(),
            scroll: usize::MAX,
            ..Default::default()
        });
        let model = fixture.model();
        let browser = fixture.ui.plugin_browser.as_ref().unwrap();
        let geometry = plugin_browser_geometry(&model, browser);
        assert!(geometry.rows.len() < 12);
        assert_eq!(geometry.rows.last().unwrap().index, 11);
        let last = geometry.rows.last().unwrap();
        assert_eq!(
            plugin_overlay_hit_test(&model, center(last.rect).0, center(last.rect).1),
            Some(ControlId::PluginBrowserRow(11))
        );
        let limit = plugin_browser_scroll_limit(&model);
        assert!(limit > 0 && limit < 11);
    }

    #[test]
    fn plugin_account_imports_require_auth_availability_and_capabilities() {
        use crate::state::{PluginBrowserState, PluginBrowserTab};
        use ciacco_core::plugins::{PluginAuthStatus, PluginCapability};
        let mut fixture = Fixtures::new(960.0, 620.0, 4);
        let all_caps = [
            PluginCapability::ImportPlaylists,
            PluginCapability::ImportLikes,
            PluginCapability::ImportSubscriptions,
        ];
        fixture
            .plugins
            .push(plugin_test_info("qa-source", &all_caps, false, true));
        fixture.ui.plugin_browser = Some(PluginBrowserState {
            plugin_id: "qa-source".into(),
            tab: PluginBrowserTab::Account,
            auth: Some(PluginAuthStatus {
                authenticated: true,
                library_import_available: None,
                ..Default::default()
            }),
            ..Default::default()
        });
        for available in [None, Some(false)] {
            fixture
                .ui
                .plugin_browser
                .as_mut()
                .unwrap()
                .auth
                .as_mut()
                .unwrap()
                .library_import_available = available;
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            for control in [
                ControlId::PluginBrowserImportPlaylists,
                ControlId::PluginBrowserImportLikes,
                ControlId::PluginBrowserImportSubscriptions,
            ] {
                assert!(!geometry
                    .account_buttons
                    .iter()
                    .any(|(_, candidate, _)| *candidate == control));
            }
            assert!(geometry
                .account_buttons
                .iter()
                .any(|(_, control, _)| *control == ControlId::PluginBrowserAuthLogout));
        }
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .auth
            .as_mut()
            .unwrap()
            .library_import_available = Some(true);
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let expected = [
                ControlId::PluginBrowserImportPlaylists,
                ControlId::PluginBrowserImportLikes,
                ControlId::PluginBrowserImportSubscriptions,
                ControlId::PluginBrowserAuthLogout,
                ControlId::PluginBrowserAuthRefresh,
            ];
            for control in expected {
                let rect = geometry
                    .account_buttons
                    .iter()
                    .find(|(_, candidate, _)| *candidate == control)
                    .map(|(rect, _, _)| *rect)
                    .unwrap_or_else(|| panic!("falta botón {control:?}"));
                assert_inside(rect, geometry.panel, "botón de cuenta");
                assert_eq!(
                    plugin_overlay_hit_test(&model, center(rect).0, center(rect).1),
                    Some(control)
                );
            }
            for index in 0..geometry.account_buttons.len() {
                for other in index + 1..geometry.account_buttons.len() {
                    assert_no_overlap(
                        geometry.account_buttons[index].0,
                        geometry.account_buttons[other].0,
                        "botones de cuenta",
                    );
                }
            }
        }
        fixture.plugins[0].manifest.capabilities = vec![PluginCapability::ImportSubscriptions];
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            assert!(geometry
                .account_buttons
                .iter()
                .any(|(_, control, _)| *control == ControlId::PluginBrowserImportSubscriptions));
            assert!(!geometry
                .account_buttons
                .iter()
                .any(|(_, control, _)| matches!(
                    control,
                    ControlId::PluginBrowserImportPlaylists | ControlId::PluginBrowserImportLikes
                )));
        }
        fixture.plugins[0].manifest.capabilities = vec![
            PluginCapability::ImportPlaylists,
            PluginCapability::ImportLikes,
        ];
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            assert!(!geometry
                .account_buttons
                .iter()
                .any(|(_, control, _)| *control == ControlId::PluginBrowserImportSubscriptions));
        }
        fixture
            .ui
            .plugin_browser
            .as_mut()
            .unwrap()
            .auth
            .as_mut()
            .unwrap()
            .authenticated = false;
        fixture.plugins[0].manifest.capabilities = all_caps.to_vec();
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            assert!(!geometry
                .account_buttons
                .iter()
                .any(|(_, control, _)| matches!(
                    control,
                    ControlId::PluginBrowserImportPlaylists
                        | ControlId::PluginBrowserImportLikes
                        | ControlId::PluginBrowserImportSubscriptions
                )));
        }

        let panel = Rect {
            x: 20.0,
            y: 20.0,
            w: 360.0,
            h: 300.0,
        };
        let specs = [
            (
                "Importar listas",
                ControlId::PluginBrowserImportPlaylists,
                132.0,
            ),
            (
                "Importar gustos",
                ControlId::PluginBrowserImportLikes,
                132.0,
            ),
            (
                "Importar suscripciones",
                ControlId::PluginBrowserImportSubscriptions,
                160.0,
            ),
            ("Cerrar sesión", ControlId::PluginBrowserAuthLogout, 108.0),
            ("Comprobar", ControlId::PluginBrowserAuthRefresh, 96.0),
        ];
        let wrapped = wrap_plugin_account_buttons(panel, panel.bottom() - 16.0, &specs);
        assert_eq!(wrapped.len(), specs.len());
        assert!(wrapped.iter().any(|(rect, _, _)| rect.y < wrapped[0].0.y));
        for (rect, _, _) in &wrapped {
            assert_inside(*rect, panel, "botón de cuenta envuelto");
        }
        for index in 0..wrapped.len() {
            for other in index + 1..wrapped.len() {
                assert_no_overlap(wrapped[index].0, wrapped[other].0, "cuenta envuelta");
            }
        }
    }

    #[test]
    fn plugin_download_band_switches_cancel_and_dismiss_and_reserves_content_space() {
        use crate::state::{
            PluginBrowserState, PluginBrowserTab, PluginDownloadState, PluginDownloadStatus,
        };
        use ciacco_core::plugins::PluginCapability;
        let mut fixture = Fixtures::new(960.0, 620.0, 4);
        fixture.plugins.push(plugin_test_info(
            "qa-source",
            &[
                PluginCapability::Stream,
                PluginCapability::Download,
                PluginCapability::Search,
                PluginCapability::ImportPlaylists,
            ],
            false,
            true,
        ));
        fixture.ui.plugin_browser = Some(PluginBrowserState {
            plugin_id: "qa-source".into(),
            tab: PluginBrowserTab::Home,
            items: (0..6).map(test_track).collect(),
            next_page: Some(2),
            download: Some(PluginDownloadState {
                label: "Álbum de prueba".into(),
                progress_permille: 420,
                message: "Descargando pista 2".into(),
                status: PluginDownloadStatus::Running,
                ..Default::default()
            }),
            ..Default::default()
        });
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let download = geometry.download.expect("banda de descarga");
            assert_eq!(download.action_label, "Cancelar");
            assert_eq!(
                download.action_control,
                ControlId::PluginBrowserDownloadCancel
            );
            assert_inside(download.card, geometry.panel, "banda de descarga");
            assert_inside(download.action, download.card, "acción de descarga");
            assert_inside(download.bar, download.card, "progreso de descarga");
            assert_eq!(
                plugin_overlay_hit_test(
                    &model,
                    center(download.action).0,
                    center(download.action).1
                ),
                Some(ControlId::PluginBrowserDownloadCancel)
            );
            assert!(geometry.results.bottom() <= download.card.y - 7.99);
            if let Some(pager) = geometry.pager {
                assert!(pager.band.bottom() <= download.card.y - 7.99);
                assert_no_overlap(pager.band, download.card, "paginación y descarga");
            }
            for row in &geometry.rows {
                assert!(row.rect.bottom() <= geometry.results.bottom() + 0.01);
                assert_no_overlap(row.rect, download.card, "fila y descarga");
                if let Some(pager) = geometry.pager {
                    assert_no_overlap(row.rect, pager.band, "fila y paginación");
                }
            }
        }
        for status in [
            PluginDownloadStatus::Done,
            PluginDownloadStatus::Failed,
            PluginDownloadStatus::Cancelled,
        ] {
            fixture
                .ui
                .plugin_browser
                .as_mut()
                .unwrap()
                .download
                .as_mut()
                .unwrap()
                .status = status;
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let download = geometry.download.expect("banda de descarga finalizada");
            assert_eq!(download.action_label, "Cerrar");
            assert_eq!(
                download.action_control,
                ControlId::PluginBrowserDownloadDismiss
            );
            assert_eq!(
                plugin_overlay_hit_test(
                    &model,
                    center(download.action).0,
                    center(download.action).1
                ),
                Some(ControlId::PluginBrowserDownloadDismiss)
            );
        }
        assert!(plugin_download_status_text(&PluginDownloadState {
            label: "Álbum".into(),
            status: PluginDownloadStatus::Done,
            ..Default::default()
        })
        .contains("Descarga completada"));
        assert!(plugin_download_status_text(&PluginDownloadState {
            label: "Álbum".into(),
            status: PluginDownloadStatus::Cancelled,
            ..Default::default()
        })
        .contains("Descarga cancelada"));
        assert_eq!(
            plugin_download_status_text(&PluginDownloadState {
                label: "Álbum".into(),
                status: PluginDownloadStatus::Failed,
                error: Some("Sin espacio".into()),
                ..Default::default()
            }),
            "Sin espacio"
        );
        fixture.ui.plugin_browser.as_mut().unwrap().tab = PluginBrowserTab::Account;
        fixture.ui.plugin_browser.as_mut().unwrap().auth =
            Some(ciacco_core::plugins::PluginAuthStatus {
                authenticated: true,
                library_import_available: Some(true),
                ..Default::default()
            });
        {
            let model = fixture.model();
            let browser = fixture.ui.plugin_browser.as_ref().unwrap();
            let geometry = plugin_browser_geometry(&model, browser);
            let download = geometry.download.expect("banda en cuenta");
            assert!(!geometry.account_buttons.is_empty());
            for (rect, _, _) in &geometry.account_buttons {
                assert!(rect.bottom() <= download.card.y - 7.99);
                assert_no_overlap(*rect, download.card, "botones de cuenta y descarga");
                assert!(geometry.account_details_limit <= rect.y - 10.0 + 0.01);
            }
        }
    }

    #[test]
    fn plugin_browser_layout_keeps_controls_inside_panel_without_overlap_at_both_sizes() {
        use crate::state::{
            PluginBrowserRetry, PluginBrowserState, PluginBrowserTab, PluginDetailKind,
            PluginDetailState, PluginDownloadState, PluginDownloadStatus, PluginSearchKind,
        };
        use ciacco_core::plugins::PluginCapability;
        let all_caps = [
            PluginCapability::Stream,
            PluginCapability::Download,
            PluginCapability::Search,
            PluginCapability::ImportPlaylists,
            PluginCapability::ImportLikes,
            PluginCapability::ImportSubscriptions,
        ];
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            let mut fixture = Fixtures::new(width, height, 4);
            fixture
                .plugins
                .push(plugin_test_info("qa-source", &all_caps, false, true));

            fixture.ui.plugin_browser = Some(PluginBrowserState {
                plugin_id: "qa-source".into(),
                tab: PluginBrowserTab::Search,
                query: "prueba".into(),
                search_kind: PluginSearchKind::Album,
                error: Some("Fallo de red".into()),
                retry: Some(PluginBrowserRetry::Search {
                    query: "prueba".into(),
                    kind: PluginSearchKind::Album,
                    page: 1,
                    append: true,
                }),
                items: (0..12).map(test_track).collect(),
                next_page: Some(2),
                download: Some(PluginDownloadState {
                    label: "Álbum".into(),
                    progress_permille: 650,
                    message: "Descargando".into(),
                    status: PluginDownloadStatus::Running,
                    ..Default::default()
                }),
                ..Default::default()
            });
            {
                let model = fixture.model();
                let browser = fixture.ui.plugin_browser.as_ref().unwrap();
                let geometry = plugin_browser_geometry(&model, browser);
                for (rect, label) in [
                    (geometry.back, "volver"),
                    (geometry.tabs[0], "pestaña inicio"),
                    (geometry.tabs[1], "pestaña buscar"),
                    (geometry.tabs[2], "pestaña cuenta"),
                    (geometry.home_action, "acción superior"),
                    (geometry.retry_button.expect("reintento"), "reintento"),
                    (geometry.search_field, "campo de búsqueda"),
                    (geometry.search_submit, "enviar búsqueda"),
                ] {
                    assert_inside(rect, geometry.panel, label);
                }
                assert_eq!(
                    plugin_overlay_hit_test(
                        &model,
                        center(geometry.retry_button.unwrap()).0,
                        center(geometry.retry_button.unwrap()).1
                    ),
                    Some(ControlId::PluginBrowserRetry)
                );
                assert!(geometry.retry_button.unwrap().bottom() < geometry.search_field.y);
                for rect in geometry.search_kinds {
                    assert_inside(rect, geometry.panel, "chip de búsqueda");
                    assert!(rect.y >= geometry.search_field.bottom());
                    assert!(geometry.results.y >= rect.bottom());
                }
                assert!(geometry.rows.len() >= 2);
                for row in &geometry.rows {
                    assert!(row.is_track);
                    assert_inside(row.rect, geometry.results, "fila");
                    assert!(row.text_width >= 110.0);
                    let buttons: Vec<Rect> = [row.play, row.radio, row.related, row.download]
                        .into_iter()
                        .flatten()
                        .collect();
                    assert_eq!(buttons.len(), 4);
                    for button in &buttons {
                        assert_inside(*button, row.rect, "botón de fila");
                    }
                    for pair in buttons.windows(2) {
                        assert_no_overlap(pair[0], pair[1], "botones de fila");
                    }
                    assert!(buttons[0].x >= row.rect.x + 14.0 + row.text_width + 8.0);
                }
                let pager = geometry.pager.expect("paginación principal");
                assert_inside(pager.band, geometry.results, "banda de paginación");
                assert_inside(pager.button, pager.band, "botón de paginación");
                for row in &geometry.rows {
                    assert_no_overlap(row.rect, pager.band, "fila y paginador");
                    assert!(row.rect.bottom() <= pager.band.y - 7.99);
                }
                let download = geometry.download.expect("banda de descarga");
                assert_inside(download.card, geometry.panel, "banda de descarga");
                assert_no_overlap(pager.band, download.card, "paginador y descarga");
                assert!(pager.band.bottom() <= download.card.y - 7.99);
            }

            fixture.ui.plugin_browser = Some(PluginBrowserState {
                plugin_id: "qa-source".into(),
                tab: PluginBrowserTab::Account,
                auth: Some(ciacco_core::plugins::PluginAuthStatus {
                    authenticated: true,
                    library_import_available: Some(true),
                    ..Default::default()
                }),
                download: Some(PluginDownloadState {
                    label: "Lista".into(),
                    progress_permille: 1000,
                    status: PluginDownloadStatus::Done,
                    ..Default::default()
                }),
                ..Default::default()
            });
            {
                let model = fixture.model();
                let browser = fixture.ui.plugin_browser.as_ref().unwrap();
                let geometry = plugin_browser_geometry(&model, browser);
                let download = geometry.download.expect("descarga terminada");
                assert_eq!(geometry.account_buttons.len(), 5);
                for (index, (rect, _, _)) in geometry.account_buttons.iter().enumerate() {
                    assert_inside(*rect, geometry.panel, "botón de cuenta");
                    assert!(rect.bottom() <= download.card.y - 7.99);
                    assert_no_overlap(*rect, download.card, "cuenta y descarga");
                    for (other, _, _) in geometry.account_buttons.iter().skip(index + 1) {
                        assert_no_overlap(*rect, *other, "botones de cuenta");
                    }
                }
                let buttons_top = geometry
                    .account_buttons
                    .iter()
                    .map(|(rect, _, _)| rect.y)
                    .fold(f32::INFINITY, f32::min);
                assert!(geometry.account_details_limit <= buttons_top - 9.99);
            }

            fixture.ui.plugin_browser = Some(PluginBrowserState {
                plugin_id: "qa-source".into(),
                tab: PluginBrowserTab::Search,
                detail: Some(PluginDetailState {
                    kind: PluginDetailKind::Album,
                    title: "Álbum de detalle".into(),
                    subtitle: "Artista".into(),
                    items: vec![test_album(0), test_track(1), test_track(2)],
                    next_page: Some(2),
                    ..Default::default()
                }),
                download: Some(PluginDownloadState {
                    label: "Álbum de detalle".into(),
                    progress_permille: 250,
                    status: PluginDownloadStatus::Running,
                    ..Default::default()
                }),
                ..Default::default()
            });
            {
                let model = fixture.model();
                let browser = fixture.ui.plugin_browser.as_ref().unwrap();
                let geometry = plugin_browser_geometry(&model, browser);
                let detail = geometry.detail.as_ref().expect("detalle");
                assert_inside(detail.back, geometry.panel, "volver del detalle");
                assert_inside(detail.title, geometry.panel, "título del detalle");
                assert_inside(detail.subtitle, geometry.panel, "subtítulo del detalle");
                assert_no_overlap(detail.back, detail.title, "volver y título");
                assert_no_overlap(detail.title, detail.subtitle, "título y subtítulo");
                for action in &detail.actions {
                    assert_inside(action.0, geometry.panel, "acción del detalle");
                    assert!(action.0.y >= detail.subtitle.bottom());
                    assert!(detail.results.y >= action.0.bottom());
                }
                for pair in detail.actions.windows(2) {
                    assert_no_overlap(pair[0].0, pair[1].0, "acciones del detalle");
                }
                let pager = detail.pager.expect("paginación del detalle");
                assert_inside(pager.band, detail.results, "paginación del detalle");
                for row in &detail.rows {
                    assert_inside(row.rect, detail.results, "fila del detalle");
                    assert!(
                        row.rect.y
                            >= detail
                                .actions
                                .last()
                                .map(|a| a.0.bottom())
                                .unwrap_or(detail.results.y)
                    );
                    assert!(row.rect.bottom() <= pager.band.y - 7.99);
                    assert_no_overlap(row.rect, pager.band, "fila y paginador de detalle");
                }
                let download = geometry.download.expect("descarga del detalle");
                assert_inside(download.card, geometry.panel, "descarga del detalle");
                assert!(pager.band.bottom() <= download.card.y - 7.99);
                assert_no_overlap(pager.band, download.card, "paginador y descarga");
            }
        }
    }

    #[test]
    fn custom_hex_validation_requires_rrggbb() {
        for valid in ["#ededed", "#F0266F", "#000000", "#ffffff"] {
            assert!(valid_hex_color(valid), "{valid}");
        }
        for invalid in ["", "#", "ededed", "#abc", "#gggggg", "#ededed0", " #ededed"] {
            assert!(!valid_hex_color(invalid), "{invalid}");
        }
    }

    #[test]
    fn custom_colors_toggle_grows_in_and_exposes_real_hex_controls() {
        let mut fixture = Fixtures::new(1280.0, 900.0, 0);
        let closed = {
            let model = fixture.model();
            let geometry = geometry(&model);
            let appearance = geometry.appearance.as_ref().expect("appearance geometry");
            assert!(appearance.custom_hex.is_none());
            let custom = appearance.custom_row;
            assert_eq!(
                hit_test(&model, custom.x + 20.0, custom.y + custom.h * 0.5),
                Some(ControlId::SettingsToggle(270))
            );
            assert_eq!(action_for(270), Some(SettingAction::ToggleCustomColors));
            geometry.content_height
        };
        fixture.ui.settings_colors_open = true;
        let (open_height, extra_scroll) = {
            let model = fixture.model();
            let geometry = geometry(&model);
            let appearance = geometry.appearance.as_ref().expect("appearance geometry");
            let hex = appearance.custom_hex.as_ref().expect("open hex editor");
            assert_eq!(
                hex.accent_row.y,
                appearance.custom_row.bottom() + APPEARANCE_ROW_GAP
            );
            assert_eq!(hex.fallback_row.y, hex.accent_row.bottom());
            assert_eq!(
                appearance.preview.y,
                hex.accent_row.y + APPEARANCE_HEX_EDITOR_HEIGHT + APPEARANCE_ROW_GAP
            );
            assert!((hex.accent_field.w - 112.0).abs() < 0.001);
            assert!((hex.accent_field.h - 32.0).abs() < 0.001);
            assert!((hex.accent_apply.h - 28.0).abs() < 0.001);
            assert!(hex.accent_field.right() + 8.0 <= hex.accent_apply.x + 0.001);
            // Scroll the newly grown section inside the viewport so every
            // real control target is reachable.
            let extra_scroll =
                (hex.fallback_apply.bottom() - geometry.content_clip.bottom() + 8.0).max(0.0);
            (geometry.content_height, extra_scroll)
        };
        assert!(open_height > closed);
        fixture.scroll.stage += extra_scroll;
        let model = fixture.model();
        let geometry = geometry(&model);
        let appearance = geometry.appearance.as_ref().expect("appearance geometry");
        let hex = appearance.custom_hex.as_ref().expect("open hex editor");
        for (rect, id, action) in [
            (hex.accent_field, 271, SettingAction::FocusAccentHex),
            (hex.accent_apply, 272, SettingAction::ApplyAccentHex),
            (hex.fallback_field, 273, SettingAction::FocusFallbackHex),
            (hex.fallback_apply, 274, SettingAction::ApplyFallbackHex),
        ] {
            let cx = rect.x + rect.w * 0.5;
            let cy = rect.y + rect.h * 0.5;
            assert!(
                geometry.content_clip.contains(cx, cy),
                "control {id} should be visible after scrolling"
            );
            assert_eq!(
                hit_test(&model, cx, cy),
                Some(ControlId::SettingsToggle(id))
            );
            assert_eq!(action_for(id), Some(action));
        }
    }

    #[test]
    fn network_controls_reflect_busy_and_pairing_state_in_hit_testing() {
        let center = |rect: Rect| (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
        let mut fixture = Fixtures::new(1280.0, 1200.0, 4);
        fixture.settings.sync_enabled = true;
        fixture.ui.sync_server_running = true;
        fixture.ui.sync_server_info = Some(ciacco_core::models::SyncServerInfo {
            running: true,
            url: Some("http://127.0.0.1:48990/pair?token=qa".into()),
            token: Some("qa-token".into()),
            qr_svg: Some("<svg></svg>".into()),
            port: 48990,
            track_count: 3,
            ..ciacco_core::models::SyncServerInfo::default()
        });
        fixture.ui.sync_advanced_open = true;
        fixture.ui.sync_pairing_visible = true;

        let points = {
            let model = fixture.model();
            let geometry = geometry(&model);
            let sync = geometry.sync.as_ref().expect("network card");
            let toggle = center(sync.toggle);
            let reveal = center(sync.reveal.expect("reveal button"));
            let advanced = center(sync.advanced_toggle);
            let advanced_geometry = sync.advanced.as_ref().expect("advanced panel");
            let port_field = center(advanced_geometry.port_field);
            let port_apply = center(advanced_geometry.port_apply);
            let profiles: Vec<(f32, f32, usize)> = advanced_geometry
                .profile_choices
                .iter()
                .map(|choice| {
                    let (x, y) = center(choice.rect);
                    (x, y, choice.id)
                })
                .collect();
            let pairing = sync.pairing.as_ref().expect("pairing panel");
            let copy_url = center(pairing.copy_url.expect("copy URL"));
            let copy_token = center(pairing.copy_token.expect("copy token"));

            assert_eq!(
                hit_test(&model, toggle.0, toggle.1),
                Some(ControlId::SettingsToggle(112))
            );
            assert_eq!(
                hit_test(&model, reveal.0, reveal.1),
                Some(ControlId::SettingsToggle(130))
            );
            assert_eq!(
                hit_test(&model, advanced.0, advanced.1),
                Some(ControlId::SettingsToggle(131))
            );
            assert_eq!(
                hit_test(&model, port_field.0, port_field.1),
                Some(ControlId::SettingsToggle(132))
            );
            assert_eq!(
                hit_test(&model, port_apply.0, port_apply.1),
                Some(ControlId::SettingsToggle(133))
            );
            for (x, y, id) in &profiles {
                assert_eq!(
                    hit_test(&model, *x, *y),
                    Some(ControlId::SettingsToggle(*id))
                );
            }
            assert_eq!(
                hit_test(&model, copy_url.0, copy_url.1),
                Some(ControlId::SettingsToggle(137))
            );
            assert_eq!(
                hit_test(&model, copy_token.0, copy_token.1),
                Some(ControlId::SettingsToggle(138))
            );
            (
                toggle, reveal, advanced, port_field, port_apply, profiles, copy_url,
            )
        };

        fixture.ui.sync_server_busy = Some(true);
        let model = fixture.model();
        for (point, id) in [(points.0, 112), (points.3, 132), (points.4, 133)] {
            assert_ne!(
                hit_test(&model, point.0, point.1),
                Some(ControlId::SettingsToggle(id)),
                "disabled LAN control {id} must not be hittable while busy"
            );
            assert_eq!(hit_test(&model, point.0, point.1), None);
        }
        for (x, y, id) in &points.5 {
            assert_eq!(
                hit_test(&model, *x, *y),
                None,
                "disabled profile {id} must not be hittable while busy"
            );
        }
        assert_eq!(
            hit_test(&model, points.1 .0, points.1 .1),
            Some(ControlId::SettingsToggle(130))
        );
        assert_eq!(
            hit_test(&model, points.2 .0, points.2 .1),
            Some(ControlId::SettingsToggle(131))
        );
        assert_eq!(
            hit_test(&model, points.6 .0, points.6 .1),
            Some(ControlId::SettingsToggle(137))
        );
    }

    #[test]
    fn update_rows_enable_only_when_actionable() {
        assert!(settings_row_enabled(126, true, false, None, None));
        assert!(!settings_row_enabled(126, false, false, None, None));
        assert!(!settings_row_enabled(126, true, true, None, None));
        assert!(!settings_row_enabled(127, true, false, None, None));
        assert!(!settings_row_enabled(127, true, false, Some("5.2.0"), None));
        assert!(!settings_row_enabled(
            127,
            true,
            false,
            Some("5.2.0"),
            Some("   ")
        ));
        assert!(settings_row_enabled(
            127,
            true,
            false,
            Some("5.2.0"),
            Some("https://example.invalid/releases/v5.2.0")
        ));
        assert!(settings_row_enabled(
            127,
            false,
            true,
            Some("5.2.0"),
            Some("https://example.invalid/releases/v5.2.0")
        ));
        assert!(settings_row_enabled(102, false, true, None, None));
        assert_eq!(action_for(126), Some(SettingAction::CheckUpdatesNow));
        assert_eq!(action_for(127), Some(SettingAction::OpenUpdateRelease));

        let row_hit = |fixture: &Fixtures, id: usize| {
            let model = fixture.model();
            let geometry = geometry(&model);
            let row = geometry
                .groups
                .iter()
                .flat_map(|group| group.rows.iter())
                .find(|row| row.id == id)
                .expect("fila de actualizaciones");
            let (x, y) = center(row.rect);
            hit_test(&model, x, y)
        };
        let mut fixture = Fixtures::new(1280.0, 1600.0, 4);
        assert_eq!(row_hit(&fixture, 126), Some(ControlId::SettingsToggle(126)));
        assert_eq!(row_hit(&fixture, 127), None);

        fixture.ui.update_available_version = Some("5.2.0".into());
        assert_eq!(row_hit(&fixture, 127), None);
        fixture.ui.update_release_url = Some("   ".into());
        assert_eq!(row_hit(&fixture, 127), None);
        fixture.ui.update_release_url = Some("https://example.invalid/releases/v5.2.0".into());
        assert_eq!(row_hit(&fixture, 127), Some(ControlId::SettingsToggle(127)));
        assert_eq!(row_hit(&fixture, 126), Some(ControlId::SettingsToggle(126)));

        fixture.settings.internet_enabled = false;
        assert_eq!(row_hit(&fixture, 126), None);
        fixture.settings.internet_enabled = true;
        fixture.ui.update_check_busy = true;
        assert_eq!(row_hit(&fixture, 126), None);
        assert_eq!(row_hit(&fixture, 127), Some(ControlId::SettingsToggle(127)));
    }

    #[test]
    fn release_notes_wrap_preserves_text_beyond_180_chars_and_caps_lines() {
        assert_eq!(release_notes_text(None), "Sin notas publicadas");
        assert_eq!(release_notes_text(Some("  \n ")), "Sin notas publicadas");
        assert_eq!(
            release_notes_lines("Sin notas publicadas", 420.0),
            vec!["Sin notas publicadas".to_owned()]
        );

        let notes = (0..5)
            .map(|index| format!("Mejora {index}: reproducción estable y letras más claras."))
            .collect::<Vec<_>>()
            .join("\n");
        let flat = release_notes_text(Some(&notes));
        assert!(!flat.contains('\n'));
        assert!(
            flat.chars().count() > 180,
            "las notas de prueba deben superar 180 caracteres"
        );
        let lines = release_notes_lines(&flat, 760.0);
        assert!(lines.len() > 1 && lines.len() <= RELEASE_NOTES_MAX_LINES);
        assert!(lines.iter().all(|line| {
            approx_text_width(line, RELEASE_NOTES_FONT_SIZE) <= 760.0 - 8.0 + 0.01
        }));
        assert_eq!(lines.join(" "), flat);
        assert!(lines.join(" ").chars().count() > 180);

        let overflow = "palabra ".repeat(900);
        let capped = wrap_text_lines(
            &overflow,
            240.0,
            RELEASE_NOTES_FONT_SIZE,
            RELEASE_NOTES_MAX_LINES,
        );
        assert_eq!(capped.len(), RELEASE_NOTES_MAX_LINES);
        assert!(capped.last().is_some_and(|line| line.ends_with('…')));
        let long_token = "x".repeat(400);
        let broken = wrap_text_lines(
            &long_token,
            120.0,
            RELEASE_NOTES_FONT_SIZE,
            RELEASE_NOTES_MAX_LINES,
        );
        assert!(broken.len() > 1 && broken.len() <= RELEASE_NOTES_MAX_LINES);
        assert!(broken
            .iter()
            .all(|line| approx_text_width(line, RELEASE_NOTES_FONT_SIZE) <= 120.0 + 0.01));

        assert_eq!(update_manual_install_notice(None, None, None), None);
        assert_eq!(
            update_manual_install_notice(Some("  "), Some(""), Some(" \n ")),
            None
        );
        for (version, url, notes) in [
            (Some("5.2.0"), None, None),
            (None, Some("https://example.invalid/release"), None),
            (None, None, Some("Notas publicadas")),
        ] {
            let notice =
                update_manual_install_notice(version, url, notes).expect("aviso de instalación");
            let lower = notice.to_lowercase();
            assert!(lower.contains("instalación manual"));
            assert!(!lower.contains("autom"));
        }
    }

    #[test]
    fn release_notes_row_grows_without_card_overflow_and_scrolls_into_view() {
        let notes = (0..5)
            .map(|index| format!("Mejora {index}: reproducción estable y letras más claras."))
            .collect::<Vec<_>>()
            .join("\n");
        let long_notes = "palabra ".repeat(900);
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            let plain = Fixtures::new(width, height, 4);
            let plain_height = content_height(&plain.model());
            for notes_text in [notes.clone(), long_notes.clone()] {
                let mut fixture = Fixtures::new(width, height, 4);
                fixture.ui.update_available_version = Some("5.2.0".into());
                fixture.ui.update_release_url =
                    Some("https://example.invalid/releases/v5.2.0".into());
                fixture.ui.update_release_notes = Some(notes_text);
                let model = fixture.model();
                let page_geometry = geometry(&model);
                let specs = rows(&model);
                let group = page_geometry
                    .groups
                    .get(1)
                    .expect("grupo de actualizaciones");
                let notes_row = group
                    .rows
                    .iter()
                    .find(|row| row.id == 128)
                    .expect("fila de novedades");
                let notes_spec = specs.get(notes_row.row_index).expect("spec de novedades");
                assert!(notes_row.rect.h > PREFERENCE_ROW_HEIGHT);
                assert!(
                    (notes_row.rect.h
                        - release_notes_row_height(&notes_spec.value, notes_row.rect.w, true))
                    .abs()
                        < 0.01
                );
                let group_row_heights = group.rows.iter().map(|row| row.rect.h).collect::<Vec<_>>();
                assert!((group.bounds.h - group_height(&group_row_heights)).abs() < 0.01);
                for pair in group.rows.windows(2) {
                    assert!(
                        pair[1].rect.y >= pair[0].rect.bottom() - 0.01,
                        "las filas no deben solaparse: {:?} y {:?}",
                        pair[0].rect,
                        pair[1].rect
                    );
                }
                let release_row = group
                    .rows
                    .iter()
                    .find(|row| row.id == 127)
                    .expect("fila de enlace");
                assert!((release_row.rect.bottom() - notes_row.rect.y).abs() < 0.01);
                assert!(
                    notes_row.rect.bottom() <= group.bounds.bottom() - CARD_BOTTOM_PADDING + 0.01
                );
                let lines = release_notes_lines(&notes_spec.value, notes_row.rect.w);
                assert!(lines.len() <= RELEASE_NOTES_MAX_LINES);
                for line in &lines {
                    assert!(
                        approx_text_width(line, RELEASE_NOTES_FONT_SIZE)
                            <= notes_row.rect.w - 8.0 + 0.01
                    );
                }
                let notice =
                    manual_install_notice_for(&model).expect("aviso de instalación manual");
                assert!(
                    approx_text_width(notice, RELEASE_NOTES_NOTICE_FONT_SIZE) <= notes_row.rect.w
                );
                let notes_bottom = notes_row.rect.y
                    + RELEASE_NOTES_TOP
                    + lines.len() as f32 * RELEASE_NOTES_LINE_HEIGHT
                    + RELEASE_NOTES_NOTICE_HEIGHT
                    + RELEASE_NOTES_BOTTOM_PADDING;
                assert!((notes_bottom - notes_row.rect.bottom()).abs() < 0.01);
                assert!(content_height(&model) > plain_height);
                assert!(
                    content_height(&model) + model.layout.stage.y
                        >= group.bounds.bottom() + CONTENT_BOTTOM_PADDING - 0.01
                );

                let max_scroll = (content_height(&model) - model.layout.stage.h).max(0.0);
                let mut scrolled = Fixtures::new(width, height, 4);
                scrolled.ui = fixture.ui.clone();
                scrolled.scroll.stage = max_scroll;
                let scrolled_model = scrolled.model();
                let scrolled_geometry = geometry(&scrolled_model);
                let scrolled_row = scrolled_geometry.groups[1]
                    .rows
                    .iter()
                    .find(|row| row.id == 128)
                    .expect("fila de novedades desplazada");
                assert!(
                    scrolled_row.rect.bottom() <= scrolled_geometry.content_clip.bottom() + 0.01
                );
                assert!(scrolled_row.rect.y >= scrolled_geometry.content_clip.y - 0.01);
            }
        }
    }

    #[test]
    fn settings_error_banner_preserves_long_message_and_caps_extreme_overflow() {
        let stage = Rect {
            x: 64.0,
            y: 36.0,
            w: 896.0,
            h: 484.0,
        };
        let message = "No se pudieron guardar los ajustes de reproducción y letras porque el archivo de configuración no está disponible; revisa los permisos y vuelve a intentarlo cuando el disco esté accesible. Ningún cambio anterior se perdió.";
        assert!(message.chars().count() > 180);
        let banner = settings_error_banner_geometry(stage, message, true).expect("banner de error");
        assert!(banner.lines.len() > 1);
        assert!(banner.lines.len() <= SETTINGS_ERROR_MAX_LINES);
        assert_eq!(
            banner.lines.join(" "),
            message.split_whitespace().collect::<Vec<_>>().join(" ")
        );
        assert!(!banner.lines.iter().any(|line| line.ends_with('…')));
        for line in &banner.lines {
            assert!(approx_text_width(line, SETTINGS_ERROR_FONT_SIZE) <= banner.message.w + 0.01);
        }
        let expected_height = SETTINGS_ERROR_PADDING_Y * 2.0
            + SETTINGS_ERROR_TEXT_GAP
            + SETTINGS_ERROR_BUTTON_HEIGHT
            + banner.lines.len() as f32 * SETTINGS_ERROR_LINE_HEIGHT;
        assert!((banner.rect.h - expected_height).abs() < 0.01);

        let overflow = "palabra ".repeat(900);
        let capped =
            settings_error_banner_geometry(stage, &overflow, true).expect("banner extremo");
        assert_eq!(capped.lines.len(), SETTINGS_ERROR_MAX_LINES);
        assert!(capped.lines.last().is_some_and(|line| line.ends_with('…')));

        assert!(settings_error_banner_geometry(stage, "  \n\t ", true).is_none());
        let tiny_stage = Rect {
            x: 0.0,
            y: 0.0,
            w: 120.0,
            h: 40.0,
        };
        assert!(settings_error_banner_geometry(tiny_stage, message, true).is_none());
    }

    #[test]
    fn settings_error_banner_fits_stage_with_dynamic_buttons() {
        let message = (0..8)
            .map(|index| format!("Error {index}: no se pudo completar la operación solicitada."))
            .collect::<Vec<_>>()
            .join(" ");
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            let layout = ShellLayout::compute(width, height, false, false);
            let stage = layout.stage;
            for has_retry in [false, true] {
                let banner = settings_error_banner_geometry(stage, &message, has_retry)
                    .expect("banner dentro del stage");
                assert_inside(banner.rect, stage, "banner");
                assert_inside(banner.message, banner.rect, "mensaje");
                assert_inside(banner.dismiss, banner.rect, "cerrar");
                assert_no_overlap(banner.message, banner.dismiss, "mensaje y cerrar");
                assert!(banner.rect.w <= SETTINGS_ERROR_MAX_WIDTH + 0.01);
                assert!(banner.rect.is_valid());
                assert!(banner.message.h > 0.0);
                if has_retry {
                    let retry = banner.retry.expect("reintentar visible");
                    assert_inside(retry, banner.rect, "reintentar");
                    assert_no_overlap(banner.message, retry, "mensaje y reintentar");
                    assert_no_overlap(retry, banner.dismiss, "reintentar y cerrar");
                } else {
                    assert!(banner.retry.is_none());
                }
            }
        }
    }

    #[test]
    fn settings_error_banner_hit_test_prioritizes_actions_and_blocks_body() {
        let message = "No se pudieron guardar los ajustes porque el archivo está bloqueado; vuelve a intentarlo cuando el disco esté disponible.";
        let mut fixture = Fixtures::new(960.0, 620.0, 4);
        fixture.ui.settings_error = Some(message.into());
        fixture.ui.settings_error_retry = Some(126);

        let (dismiss_point, retry_point, covered_row) = {
            let model = fixture.model();
            let banner = settings_error_banner_geometry(
                model.layout.stage,
                model.ui.settings_error.as_deref().unwrap_or_default(),
                true,
            )
            .expect("banner");
            let dismiss_point = center(banner.dismiss);
            let retry_point = center(banner.retry.expect("reintentar"));
            let covered_row = geometry(&model)
                .groups
                .iter()
                .flat_map(|group| group.rows.iter())
                .find_map(|row| {
                    let point = center(row.rect);
                    banner
                        .rect
                        .contains(point.0, point.1)
                        .then_some((point, row.id))
                });
            (dismiss_point, retry_point, covered_row)
        };
        {
            let model = fixture.model();
            assert_eq!(
                hit_test(&model, dismiss_point.0, dismiss_point.1),
                Some(ControlId::SettingsErrorDismiss)
            );
            assert_eq!(
                hit_test(&model, retry_point.0, retry_point.1),
                Some(ControlId::SettingsErrorRetry)
            );
        }

        fixture.ui.settings_error = None;
        let (row_at_dismiss, row_at_retry) = {
            let model = fixture.model();
            let page = geometry(&model);
            let row_at = |point: (f32, f32)| {
                page.groups
                    .iter()
                    .flat_map(|group| group.rows.iter())
                    .find(|row| row.rect.contains(point.0, point.1))
                    .map(|row| row.id)
            };
            (row_at(dismiss_point), row_at(retry_point))
        };
        let ((x, y), row_id) = covered_row.expect("una fila queda bajo el banner");
        {
            let model = fixture.model();
            assert_eq!(
                hit_test(&model, x, y),
                Some(ControlId::SettingsToggle(row_id))
            );
            if let Some(id) = row_at_dismiss {
                assert_eq!(
                    hit_test(&model, dismiss_point.0, dismiss_point.1),
                    Some(ControlId::SettingsToggle(id))
                );
            }
            if let Some(id) = row_at_retry {
                assert_eq!(
                    hit_test(&model, retry_point.0, retry_point.1),
                    Some(ControlId::SettingsToggle(id))
                );
            }
        }
        assert!(row_at_dismiss.is_some());
        assert!(row_at_retry.is_some());

        fixture.ui.settings_error = Some(message.into());
        fixture.ui.settings_error_retry = Some(126);
        {
            let model = fixture.model();
            assert_eq!(hit_test(&model, x, y), None);
            assert_eq!(
                hit_test(&model, dismiss_point.0, dismiss_point.1),
                Some(ControlId::SettingsErrorDismiss)
            );
            assert_eq!(
                hit_test(&model, retry_point.0, retry_point.1),
                Some(ControlId::SettingsErrorRetry)
            );
        }

        fixture.ui.settings_error_retry = None;
        {
            let model = fixture.model();
            let banner = settings_error_banner_geometry(
                model.layout.stage,
                model.ui.settings_error.as_deref().unwrap_or_default(),
                false,
            )
            .expect("banner sin reintento");
            assert!(banner.retry.is_none());
            let dismiss = center(banner.dismiss);
            assert_eq!(
                hit_test(&model, dismiss.0, dismiss.1),
                Some(ControlId::SettingsErrorDismiss)
            );
            assert_ne!(
                hit_test(&model, retry_point.0, retry_point.1),
                Some(ControlId::SettingsErrorRetry)
            );
        }

        fixture.ui.settings_error = None;
        let model = fixture.model();
        assert_ne!(
            hit_test(&model, dismiss_point.0, dismiss_point.1),
            Some(ControlId::SettingsErrorDismiss)
        );
        assert_ne!(
            hit_test(&model, retry_point.0, retry_point.1),
            Some(ControlId::SettingsErrorRetry)
        );
    }
}
