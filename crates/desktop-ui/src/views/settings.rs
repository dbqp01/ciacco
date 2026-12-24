use crate::gfx::{Align, FontFace, Renderer, Weight};
use crate::layout::Rect;
use crate::theme::{
    accent_wash, foreground_on, parse_hex_color, readable_ink, vivid_accent, Color, Theme,
    RADIUS_LG, RADIUS_MD,
};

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
                value: settings.bloom_style.clone(),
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
                toggle: None,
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
                toggle: None,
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
                toggle: None,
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
                toggle: None,
            },
            SettingRow {
                id: 112,
                title: "Sincronización LAN",
                description: "Comparte biblioteca y control en la red local.",
                value: if settings.sync_enabled {
                    "Activada"
                } else {
                    "Desactivada"
                }
                .to_owned(),
                toggle: None,
            },
            SettingRow {
                id: 113,
                title: "Comprobación de actualizaciones",
                description: "Consulta releases oficiales al iniciar.",
                value: if settings.auto_check_updates {
                    "Activada"
                } else {
                    "Desactivada"
                }
                .to_owned(),
                toggle: None,
            },
        ],
        _ => vec![
            SettingRow {
                id: 114,
                title: "Ciacco Desktop",
                description: "Interfaz nativa Rust con núcleo Ciacco v5.",
                value: "v5.1.0 · preview".to_owned(),
                toggle: None,
            },
            SettingRow {
                id: 115,
                title: "Núcleo",
                description: "Audio, biblioteca, cola y DSP compartidos con el escritorio.",
                value: "ciacco-core 5.0.1".to_owned(),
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
        rows: &[0, 2],
    },
    GroupSpec {
        heading: "Letras y actualizaciones",
        rows: &[1, 3],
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

fn group_height(row_count: usize) -> f32 {
    CARD_PADDING
        + CARD_HEADING_HEIGHT
        + CARD_HEADING_GAP
        + row_count as f32 * PREFERENCE_ROW_HEIGHT
        + CARD_BOTTOM_PADDING
}

fn approx_text_width(value: &str, size: f32) -> f32 {
    let units: f32 = value
        .chars()
        .map(|character| {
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
        })
        .sum();
    units * size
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
        y: motion_heading.bottom() + MOTION_CHILD_GAP,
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
    let lite_row = Rect {
        x: right_x,
        y: intensity_row.bottom() + MOTION_CHILD_GAP,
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
            groups: Vec::new(),
            search_heading: None,
            search_hint: None,
            search_results: Vec::new(),
            content_height: (content_top - stage.y) + body_height + CONTENT_BOTTOM_PADDING,
        };
    }

    let specs = rows(model);
    let section_specs = group_specs(section);
    let heights = [
        group_height(section_specs[0].rows.len()),
        group_height(section_specs[1].rows.len()),
    ];
    let scroll = model.scroll.stage;
    let mut group_top = content_top - scroll;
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
        let row_w = (bounds.w - CARD_SIDE_PADDING * 2.0).max(0.0);
        let mut row_rects = Vec::with_capacity(section_specs[side].rows.len());
        for (position, row_index) in section_specs[side].rows.iter().copied().enumerate() {
            let Some(row) = specs.get(row_index) else {
                continue;
            };
            let rect = Rect {
                x: row_x,
                y: first_row_y + position as f32 * PREFERENCE_ROW_HEIGHT,
                w: row_w,
                h: PREFERENCE_ROW_HEIGHT,
            };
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
    let body_height = heights[0] + CARD_GAP + heights[1];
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

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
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
    if let Some(appearance) = &geometry.appearance {
        return appearance_hit_test(appearance, x, y);
    }
    for group in &geometry.groups {
        for row in &group.rows {
            if row.rect.contains(x, y) && action_for(row.id).is_some() {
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
    let theme = model.theme;
    let actionable = action_for(row.id).is_some();
    let hovered = actionable && model.hover == Some(ControlId::SettingsToggle(row.id));
    if hovered {
        renderer.draw_rect(rect.x, rect.y + 2.0, rect.w, rect.h - 4.0, 9.0, theme.hover);
    }
    let value_w = (rect.w * 0.34)
        .clamp(100.0, 230.0)
        .min((rect.w - 120.0).max(60.0));
    let control_w = if row.toggle.is_some() {
        TOGGLE_WIDTH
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
        theme.text,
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
        theme.text_secondary,
    );
    if row.toggle.is_some() {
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

    draw_scrollbar(renderer, model, &geometry);
    renderer.pop_clip();
}

const PLUGIN_CARD_HEIGHT: f32 = 196.0;
const PLUGIN_CARD_GAP: f32 = 16.0;

struct PluginsGeometry {
    eyebrow: Rect,
    title: Rect,
    subtitle: Rect,
    cards: Vec<Rect>,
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
    let cards_top = subtitle.bottom() + 20.0;
    let columns = if width >= 680.0 { 2 } else { 1 };
    let card_w = if columns == 2 {
        ((width - PLUGIN_CARD_GAP) * 0.5).max(0.0)
    } else {
        width
    };
    let cards = (0..2)
        .map(|index| {
            let column = index % columns;
            let row = index / columns;
            Rect {
                x: left + column as f32 * (card_w + PLUGIN_CARD_GAP),
                y: cards_top + row as f32 * (PLUGIN_CARD_HEIGHT + PLUGIN_CARD_GAP),
                w: card_w,
                h: PLUGIN_CARD_HEIGHT,
            }
        })
        .collect();
    PluginsGeometry {
        eyebrow,
        title,
        subtitle,
        cards,
    }
}

struct PluginCardData {
    title: &'static str,
    description: &'static str,
    icon: &'static str,
    badge: &'static str,
    warning: bool,
    metrics: Vec<(String, &'static str)>,
}

fn plugin_cards(model: &ViewModel<'_>) -> [PluginCardData; 2] {
    let settings = model.settings;
    let internet = settings.internet_enabled;
    let online_catalogue = internet && settings.plugin_catalogue_online;
    let registries = settings.plugin_registries.len();
    let library = PluginCardData {
        title: "Biblioteca local",
        description: "Tu colección seguirá disponible aunque desactives el acceso a Internet.",
        icon: "music",
        badge: "Activo",
        warning: false,
        metrics: vec![
            (model.library.track_count().to_string(), "Canciones"),
            (model.library.album_count().to_string(), "Álbumes"),
            (model.library.artist_count().to_string(), "Artistas"),
        ],
    };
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
    let internet_label = if internet { "Activo" } else { "Bloqueado" };
    let catalogue_label = if !internet {
        "Bloqueado"
    } else if online_catalogue {
        "En línea"
    } else {
        "Local"
    };
    let catalogue = PluginCardData {
        title: "Catálogo de plugins",
        description,
        icon: "plugin",
        badge,
        warning,
        metrics: vec![
            (internet_label.to_owned(), "Internet"),
            (catalogue_label.to_owned(), "Catálogo"),
            (registries.to_string(), "Repositorios"),
        ],
    };
    [library, catalogue]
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
        card.badge,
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
    let title = ellipsis(card.title, fit_chars(title_w, 16.0));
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
    let description = ellipsis(card.description, fit_chars(description_w, 12.0));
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
    text(
        renderer,
        "Instala, activa y gestiona los permisos de los servicios conectados a Ciacco.",
        geometry.subtitle,
        13.5,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    for (card, rect) in cards.iter().zip(&geometry.cards) {
        draw_plugin_card(renderer, model, card, *rect, pigment);
    }
    renderer.pop_clip();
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
                current_cover_path: None,
                effect: None,
                single_click_play: true,
                dpr: 1.0,
            }
        }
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
            let fixture = Fixtures::new(1280.0, 800.0, section);
            let model = fixture.model();
            let geometry = geometry(&model);
            let specs = rows(&model);
            for group in &geometry.groups {
                for row in &group.rows {
                    let point_y = row.rect.y + row.rect.h * 0.5;
                    if action_for(row.id).is_some() {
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
    fn plugin_cards_reflect_real_internet_and_registry_state() {
        let mut fixture = Fixtures::new(1280.0, 800.0, 0);
        fixture.settings.internet_enabled = false;
        fixture.settings.plugin_registries =
            vec!["https://plugins.example/registry.json".to_owned()];
        let blocked = fixture.model();
        let blocked_cards = plugin_cards(&blocked);
        assert_eq!(blocked_cards[1].badge, "Bloqueado");
        assert!(blocked_cards[1].warning);
        assert_eq!(blocked_cards[1].metrics[2].0, "1");

        fixture.settings.internet_enabled = true;
        fixture.settings.plugin_catalogue_online = false;
        let local = fixture.model();
        let local_cards = plugin_cards(&local);
        assert_eq!(local_cards[1].badge, "Solo local");
        assert!(!local_cards[1].warning);
        assert_eq!(local_cards[1].metrics[1].0, "Local");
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
}
