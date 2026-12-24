use std::collections::HashSet;
use std::ops::Range;

use crate::render::{Align, Color, Renderer, Weight};

const BG: Color = Color::rgb(15, 13, 21);
const PANEL: Color = Color::rgb(30, 24, 41);
const ACCENT: Color = Color::rgb(242, 194, 235);
const ACCENT_WARM: Color = Color::rgb(255, 207, 203);
const TEXT: Color = Color::rgb(248, 244, 253);
const TEXT_SOFT: Color = Color::rgba(234, 224, 244, 172);
const MUTED: Color = Color::rgba(234, 224, 244, 158);
const FAINT: Color = Color::rgba(234, 224, 244, 92);
const HAIRLINE: Color = Color::rgba(255, 255, 255, 18);
const SELECTED: Color = Color::rgba(242, 194, 235, 24);
const SUBTLE: Color = Color::rgba(255, 255, 255, 5);
const INSET: Color = Color::rgba(15, 13, 21, 120);
const PLACEHOLDER: Color = Color::rgba(242, 194, 235, 48);
const PLACEHOLDER_WARM: Color = Color::rgba(255, 207, 203, 42);

const EQ_VALUES: [f32; 10] = [-1.5, 1.0, 2.5, 0.5, -0.5, 1.5, 3.0, 2.0, 0.0, -1.0];
const EQ_LABELS: [&str; 10] = [
    "-1.5", "+1.0", "+2.5", "+0.5", "-0.5", "+1.5", "+3.0", "+2.0", "0.0", "-1.0",
];
const EQ_FREQUENCIES: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
const EQ_PRESETS: [(&str, f32, bool); 5] = [
    ("Plano", 62.0, true),
    ("Cálido", 66.0, false),
    ("Voz", 56.0, false),
    ("Club", 58.0, false),
    ("Adaptativo", 92.0, false),
];
const COMP_BANDS: [(&str, &str, f32, f32, &str); 3] = [
    ("GRAVES", "2.4:1", 0.64, 0.18, "Umbral -16 dB · 8 ms"),
    ("MEDIOS", "2.8:1", 0.48, 0.30, "Umbral -18 dB · 12 ms"),
    ("AGUDOS", "2.1:1", 0.36, 0.12, "Umbral -20 dB · 6 ms"),
];
const SEARCH_CHIPS: [(&str, f32, bool); 5] = [
    ("Todo", 58.0, true),
    ("Pistas", 64.0, false),
    ("Álbumes", 80.0, false),
    ("Artistas", 82.0, false),
    ("Letras", 66.0, false),
];
const STUDIO_TOOLS: [(&str, f32, bool); 4] = [
    ("Seleccionar", 92.0, true),
    ("Tiempo", 68.0, false),
    ("Sílabas", 74.0, false),
    ("Marcar", 64.0, false),
];
const STUDIO_LINES: [&str; 10] = [
    "La ciudad enciende su pulso lento",
    "y el aire guarda un rumor de mar",
    "Cruzo la noche con pasos de cobre",
    "buscando un norte que pueda nombrar",
    "Cada ventana sostiene un destello",
    "de algo que entonces solía sonar",
    "Si el mundo cabe dentro de un verso",
    "dejo que el ritmo me vuelva a encontrar",
    "Y cuando el eco se vuelve camino",
    "la luz aprende por fin a cantar",
];
const STUDIO_NUMBERS: [&str; 10] = ["01", "02", "03", "04", "05", "06", "07", "08", "09", "10"];

struct SettingSpec {
    section: &'static str,
    title: &'static str,
    description: &'static str,
    enabled: bool,
}

const SETTING_ROWS: [SettingSpec; 10] = [
    SettingSpec {
        section: "Aspecto",
        title: "Tema adaptativo",
        description: "Sigue la paleta de la portada activa",
        enabled: true,
    },
    SettingSpec {
        section: "Aspecto",
        title: "Movimiento reducido",
        description: "Atenúa animaciones y transiciones de fondo",
        enabled: false,
    },
    SettingSpec {
        section: "Reproducción",
        title: "Fundido entre pistas",
        description: "Crossfade suave de 1,5 segundos",
        enabled: true,
    },
    SettingSpec {
        section: "Reproducción",
        title: "Reanudar al abrir",
        description: "Recuerda la posición y el orden de la cola",
        enabled: true,
    },
    SettingSpec {
        section: "Audio",
        title: "Salida exclusiva",
        description: "Libera el dispositivo para PCM directo",
        enabled: false,
    },
    SettingSpec {
        section: "Audio",
        title: "Normalización",
        description: "Iguala el volumen percibido entre álbumes",
        enabled: true,
    },
    SettingSpec {
        section: "Red/Privacidad",
        title: "Descubrimiento local",
        description: "Procesa hábitos sin telemetría remota",
        enabled: true,
    },
    SettingSpec {
        section: "Red/Privacidad",
        title: "Carátulas remotas",
        description: "Descarga portadas solo bajo demanda",
        enabled: false,
    },
    SettingSpec {
        section: "Avanzado",
        title: "Caché de texturas",
        description: "Mantiene un límite estricto de 24 MiB",
        enabled: true,
    },
    SettingSpec {
        section: "Avanzado",
        title: "Registro de diagnóstico",
        description: "Escribe métricas locales acotadas",
        enabled: false,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeavyView {
    Home,
    Albums,
    Artists,
    Search,
    Queue,
    Equalizer,
    Settings,
    Studio,
}

pub const ALL_VIEWS: [HeavyView; 8] = [
    HeavyView::Home,
    HeavyView::Albums,
    HeavyView::Artists,
    HeavyView::Search,
    HeavyView::Queue,
    HeavyView::Equalizer,
    HeavyView::Settings,
    HeavyView::Studio,
];

impl HeavyView {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Albums => "albums",
            Self::Artists => "artists",
            Self::Search => "search",
            Self::Queue => "queue",
            Self::Equalizer => "equalizer",
            Self::Settings => "settings",
            Self::Studio => "studio",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Inicio",
            Self::Albums => "Álbumes",
            Self::Artists => "Artistas",
            Self::Search => "Buscar",
            Self::Queue => "Cola",
            Self::Equalizer => "Ecualizador",
            Self::Settings => "Ajustes",
            Self::Studio => "Studio de letras",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub ox: f32,
    pub oy: f32,
    pub sidebar_width: f32,
    pub main_x: f32,
    pub main_w: f32,
    pub list_y: f32,
    pub list_h: f32,
    pub row_h: f32,
}

impl Layout {
    pub fn from_metrics_like(width: u32, height: u32) -> Self {
        let width = width as f32;
        let height = height as f32;
        let scale = (width / 1120.0).min(height / 700.0).max(0.1);
        let ox = (width - 1120.0 * scale) * 0.5;
        let oy = (height - 700.0 * scale) * 0.5;
        let sidebar_width = 220.0 * scale;
        let main_x = ox + 252.0 * scale;
        let main_w = 1120.0 * scale - 252.0 * scale - 36.0 * scale;
        let list_y = oy + 154.0 * scale;
        let list_h = 516.0 * scale;
        Self {
            width,
            height,
            scale,
            ox,
            oy,
            sidebar_width,
            main_x,
            main_w,
            list_y,
            list_h,
            row_h: 58.0 * scale,
        }
    }
}

pub trait ViewRow {
    fn view_title(&self) -> &str;
    fn view_artist_label(&self) -> &str;
    fn view_album(&self) -> &str;
    fn view_duration_ms(&self) -> u64;
    fn view_cover_path(&self) -> Option<&str>;
}

#[derive(Clone, Copy)]
struct CoverBox {
    x: f32,
    y: f32,
    size: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    view: HeavyView,
    renderer: &mut crate::render::Renderer,
    layout: Layout,
    rows: &[impl ViewRow],
    current_index: usize,
    playing: bool,
    scroll_y: f32,
    cover: &mut dyn FnMut(&str, u32) -> Option<u64>,
) {
    let scale = layout.scale;
    if !scale.is_finite() || scale <= 0.0 || !layout.main_w.is_finite() || layout.main_w <= 0.0 {
        return;
    }

    renderer.push_clip(layout.main_x, layout.oy, layout.main_w, 700.0 * scale);
    match view {
        HeavyView::Home => draw_home(renderer, layout, rows, current_index, playing, cover),
        HeavyView::Albums => draw_albums(renderer, layout, rows, scroll_y, cover),
        HeavyView::Artists => draw_artists(renderer, layout, rows, scroll_y, cover),
        HeavyView::Search => {
            draw_search(renderer, layout, rows, current_index, scroll_y, cover);
        }
        HeavyView::Queue => {
            draw_queue(
                renderer,
                layout,
                rows,
                current_index,
                playing,
                scroll_y,
                cover,
            );
        }
        HeavyView::Equalizer => draw_equalizer(renderer, layout),
        HeavyView::Settings => draw_settings(renderer, layout, scroll_y),
        HeavyView::Studio => draw_studio(renderer, layout, rows, current_index, cover),
    }
    renderer.pop_clip();
}

fn draw_cover(
    renderer: &mut Renderer,
    cover: &mut dyn FnMut(&str, u32) -> Option<u64>,
    path: Option<&str>,
    bounds: CoverBox,
    pixels: u32,
    radius: f32,
    placeholder: Color,
) {
    if let Some(path) = path.filter(|path| !path.is_empty()) {
        if let Some(id) = cover(path, pixels) {
            renderer.draw_texture(id, bounds.x, bounds.y, bounds.size, bounds.size, 1.0);
            return;
        }
    }
    renderer.draw_rect(
        bounds.x,
        bounds.y,
        bounds.size,
        bounds.size,
        radius,
        placeholder,
    );
}

fn texture_pixels(size: f32) -> u32 {
    size.round().clamp(24.0, 1024.0) as u32
}

fn normalized_scroll(scroll_y: f32) -> f32 {
    if scroll_y.is_finite() {
        scroll_y.max(0.0)
    } else {
        0.0
    }
}

fn viewport_range(
    len: usize,
    row_height: f32,
    scroll_y: f32,
    viewport_height: f32,
) -> Range<usize> {
    if len == 0 || row_height <= 0.0 || viewport_height <= 0.0 {
        return 0..0;
    }
    let scroll = normalized_scroll(scroll_y);
    let first = ((scroll / row_height).floor() as usize).min(len);
    let last = (((scroll + viewport_height) / row_height).ceil() as usize).min(len);
    first..last
}

fn intersects_vertically(y: f32, height: f32, clip_top: f32, clip_bottom: f32) -> bool {
    y < clip_bottom && y + height > clip_top
}

fn format_duration(milliseconds: u64) -> String {
    let total_seconds = milliseconds / 1000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    format!("{minutes}:{seconds:02}")
}

fn draw_home<R: ViewRow>(
    renderer: &mut Renderer,
    layout: Layout,
    rows: &[R],
    current_index: usize,
    playing: bool,
    cover: &mut dyn FnMut(&str, u32) -> Option<u64>,
) {
    let s = layout.scale;
    let x = layout.main_x;
    let width = layout.main_w;

    renderer.draw_text(
        HeavyView::Home.title(),
        x,
        layout.oy + 28.0 * s,
        width,
        44.0 * s,
        32.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    renderer.draw_text(
        "Tu biblioteca, en primer plano",
        x,
        layout.oy + 72.0 * s,
        width,
        18.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );

    let hero_y = layout.oy + 100.0 * s;
    let hero_h = 206.0 * s;
    renderer.draw_rect(x, hero_y, width, hero_h, 22.0 * s, PANEL);
    renderer.draw_rect(
        x + 10.0 * s,
        hero_y + 12.0 * s,
        4.0 * s,
        hero_h - 24.0 * s,
        2.0 * s,
        ACCENT,
    );

    let hero_row = rows.first();
    let hero_title = hero_row
        .map(|row| row.view_title())
        .filter(|title| !title.is_empty())
        .unwrap_or("Biblioteca lista");
    let hero_artist = hero_row
        .map(|row| row.view_artist_label())
        .filter(|artist| !artist.is_empty())
        .unwrap_or("Sin pistas cargadas");
    let hero_album = hero_row
        .map(|row| row.view_album())
        .filter(|album| !album.is_empty())
        .unwrap_or("Biblioteca local");

    let cover_size = 190.0 * s;
    let cover_x = x + 20.0 * s;
    let cover_y = hero_y + 8.0 * s;
    draw_cover(
        renderer,
        cover,
        hero_row.and_then(|row| row.view_cover_path()),
        CoverBox {
            x: cover_x,
            y: cover_y,
            size: cover_size,
        },
        texture_pixels(cover_size),
        16.0 * s,
        PLACEHOLDER,
    );

    let text_x = cover_x + cover_size + 26.0 * s;
    let text_w = (x + width - text_x - 22.0 * s).max(160.0 * s);
    renderer.draw_text(
        "DESTACADO DE LA BIBLIOTECA",
        text_x,
        hero_y + 18.0 * s,
        text_w,
        16.0 * s,
        10.0 * s,
        Weight::SemiBold,
        Align::Left,
        ACCENT,
    );
    renderer.draw_text(
        hero_title,
        text_x,
        hero_y + 43.0 * s,
        text_w,
        44.0 * s,
        30.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    renderer.draw_text(
        hero_artist,
        text_x,
        hero_y + 91.0 * s,
        text_w,
        27.0 * s,
        16.0 * s,
        Weight::Normal,
        Align::Left,
        ACCENT_WARM,
    );
    renderer.draw_text(
        hero_album,
        text_x,
        hero_y + 120.0 * s,
        text_w,
        20.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );

    let status_y = hero_y + 150.0 * s;
    renderer.draw_rect(text_x, status_y, text_w, 42.0 * s, 12.0 * s, INSET);
    renderer.draw_rect(
        text_x + 13.0 * s,
        status_y + 17.0 * s,
        8.0 * s,
        8.0 * s,
        4.0 * s,
        if playing { ACCENT } else { FAINT },
    );
    renderer.draw_text(
        if playing {
            "Reproduciendo ahora"
        } else {
            "En pausa"
        },
        text_x + 30.0 * s,
        status_y + 6.0 * s,
        text_w - 44.0 * s,
        18.0 * s,
        11.5 * s,
        Weight::SemiBold,
        Align::Left,
        if playing { ACCENT } else { MUTED },
    );
    let current_title = rows
        .get(current_index)
        .map(|row| row.view_title())
        .filter(|title| !title.is_empty());
    renderer.draw_text(
        if let Some(title) = current_title {
            title
        } else if playing {
            "Señal activa · salida local"
        } else {
            "Listo para continuar"
        },
        text_x + 30.0 * s,
        status_y + 23.0 * s,
        text_w - 44.0 * s,
        14.0 * s,
        9.5 * s,
        Weight::Normal,
        Align::Left,
        FAINT,
    );

    renderer.draw_text(
        "ÁLBUMES RECIENTES",
        x,
        layout.oy + 318.0 * s,
        width,
        16.0 * s,
        10.0 * s,
        Weight::SemiBold,
        Align::Left,
        MUTED,
    );

    let grid_y = layout.oy + 342.0 * s;
    let gap = 18.0 * s;
    let cell_w = (width - 3.0 * gap) / 4.0;
    let grid_cover = 128.0 * s;
    let row_pitch = 156.0 * s;
    let mut seen: HashSet<&str> = HashSet::with_capacity(8);
    let mut shown = 0usize;
    for row in rows {
        if shown >= 8 {
            break;
        }
        let album = row.view_album();
        let key = if album.is_empty() {
            row.view_title()
        } else {
            album
        };
        if !seen.insert(key) {
            continue;
        }
        let column = shown % 4;
        let line = shown / 4;
        let cell_x = x + column as f32 * (cell_w + gap);
        let cell_y = grid_y + line as f32 * row_pitch;
        let cover_x = cell_x + (cell_w - grid_cover) * 0.5;
        draw_cover(
            renderer,
            cover,
            row.view_cover_path(),
            CoverBox {
                x: cover_x,
                y: cell_y,
                size: grid_cover,
            },
            texture_pixels(grid_cover),
            14.0 * s,
            if shown.is_multiple_of(2) {
                PLACEHOLDER
            } else {
                PLACEHOLDER_WARM
            },
        );
        renderer.draw_text(
            key,
            cell_x,
            cell_y + grid_cover + 7.0 * s,
            cell_w,
            20.0 * s,
            12.5 * s,
            Weight::SemiBold,
            Align::Center,
            TEXT,
        );
        shown += 1;
    }
    if shown == 0 {
        renderer.draw_text(
            "Aún no hay álbumes para mostrar",
            x,
            grid_y + 70.0 * s,
            width,
            28.0 * s,
            15.0 * s,
            Weight::Normal,
            Align::Center,
            MUTED,
        );
    }
}

fn draw_albums<R: ViewRow>(
    renderer: &mut Renderer,
    layout: Layout,
    rows: &[R],
    scroll_y: f32,
    cover: &mut dyn FnMut(&str, u32) -> Option<u64>,
) {
    let s = layout.scale;
    let x = layout.main_x;
    let width = layout.main_w;

    renderer.draw_text(
        HeavyView::Albums.title(),
        x,
        layout.oy + 30.0 * s,
        width,
        42.0 * s,
        32.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    renderer.draw_text(
        "Portadas únicas · biblioteca local",
        x,
        layout.oy + 74.0 * s,
        width,
        18.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );
    renderer.draw_rect(x, layout.oy + 118.0 * s, width, s, 0.0, HAIRLINE);

    let gap = 18.0 * s;
    let columns = ((width / (176.0 * s)).floor() as usize).clamp(2, 5);
    let cell_w = (width - gap * (columns - 1) as f32) / columns as f32;
    let cover_size = (cell_w - 18.0 * s).max(32.0 * s);
    let card_h = cover_size + 64.0 * s;
    let row_pitch = card_h + 10.0 * s;
    let scroll = normalized_scroll(scroll_y);
    let first_row = (scroll / row_pitch).floor() as usize;
    let last_row = ((scroll + layout.list_h) / row_pitch).ceil() as usize;

    renderer.push_clip(x, layout.list_y, width, layout.list_h);
    let list_bottom = layout.list_y + layout.list_h;
    let mut seen: HashSet<&str> = HashSet::new();
    let mut unique_index = 0usize;
    for row in rows {
        let album = row.view_album();
        let key = if album.is_empty() {
            row.view_title()
        } else {
            album
        };
        if !seen.insert(key) {
            continue;
        }
        let column = unique_index % columns;
        let grid_row = unique_index / columns;
        if grid_row >= last_row {
            break;
        }
        if grid_row >= first_row {
            let cell_x = x + column as f32 * (cell_w + gap);
            let cell_y = layout.list_y + grid_row as f32 * row_pitch - scroll;
            if intersects_vertically(cell_y, card_h, layout.list_y, list_bottom) {
                renderer.draw_rect(cell_x, cell_y, cell_w, card_h, 16.0 * s, PANEL);
                let cover_y = cell_y + 9.0 * s;
                if intersects_vertically(cover_y, cover_size, layout.list_y, list_bottom) {
                    draw_cover(
                        renderer,
                        cover,
                        row.view_cover_path(),
                        CoverBox {
                            x: cell_x + 9.0 * s,
                            y: cover_y,
                            size: cover_size,
                        },
                        texture_pixels(cover_size),
                        12.0 * s,
                        if unique_index.is_multiple_of(2) {
                            PLACEHOLDER
                        } else {
                            PLACEHOLDER_WARM
                        },
                    );
                }
                let title_y = cell_y + cover_size + 18.0 * s;
                if intersects_vertically(title_y, 20.0 * s, layout.list_y, list_bottom) {
                    renderer.draw_text(
                        key,
                        cell_x + 12.0 * s,
                        title_y,
                        cell_w - 24.0 * s,
                        20.0 * s,
                        13.0 * s,
                        Weight::SemiBold,
                        Align::Left,
                        TEXT,
                    );
                }
                let artist_y = cell_y + cover_size + 39.0 * s;
                if intersects_vertically(artist_y, 17.0 * s, layout.list_y, list_bottom) {
                    renderer.draw_text(
                        row.view_artist_label(),
                        cell_x + 12.0 * s,
                        artist_y,
                        cell_w - 24.0 * s,
                        17.0 * s,
                        10.5 * s,
                        Weight::Normal,
                        Align::Left,
                        MUTED,
                    );
                }
            }
        }
        unique_index += 1;
    }
    renderer.pop_clip();

    if rows.is_empty() {
        renderer.draw_text(
            "Aún no hay álbumes en la biblioteca",
            x,
            layout.list_y + 80.0 * s,
            width,
            30.0 * s,
            15.0 * s,
            Weight::Normal,
            Align::Center,
            MUTED,
        );
    }
}

fn draw_artists<R: ViewRow>(
    renderer: &mut Renderer,
    layout: Layout,
    rows: &[R],
    scroll_y: f32,
    cover: &mut dyn FnMut(&str, u32) -> Option<u64>,
) {
    let s = layout.scale;
    let x = layout.main_x;
    let width = layout.main_w;

    renderer.draw_text(
        HeavyView::Artists.title(),
        x,
        layout.oy + 30.0 * s,
        width,
        42.0 * s,
        32.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    renderer.draw_text(
        "Voces y proyectos · orden alfabético",
        x,
        layout.oy + 74.0 * s,
        width,
        18.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );
    renderer.draw_rect(x, layout.oy + 118.0 * s, width, s, 0.0, HAIRLINE);

    let gap = 18.0 * s;
    let columns = ((width / (176.0 * s)).floor() as usize).clamp(2, 5);
    let cell_w = (width - gap * (columns - 1) as f32) / columns as f32;
    let cover_size = (cell_w - 46.0 * s).max(48.0 * s);
    let card_h = cover_size + 66.0 * s;
    let row_pitch = card_h + 10.0 * s;
    let scroll = normalized_scroll(scroll_y);
    let first_row = (scroll / row_pitch).floor() as usize;
    let last_row = ((scroll + layout.list_h) / row_pitch).ceil() as usize;

    renderer.push_clip(x, layout.list_y, width, layout.list_h);
    let list_bottom = layout.list_y + layout.list_h;
    let mut seen: HashSet<&str> = HashSet::new();
    let mut unique_index = 0usize;
    for row in rows {
        let artist = row.view_artist_label();
        let key = if artist.is_empty() {
            row.view_title()
        } else {
            artist
        };
        if !seen.insert(key) {
            continue;
        }
        let column = unique_index % columns;
        let grid_row = unique_index / columns;
        if grid_row >= last_row {
            break;
        }
        if grid_row >= first_row {
            let cell_x = x + column as f32 * (cell_w + gap);
            let cell_y = layout.list_y + grid_row as f32 * row_pitch - scroll;
            if intersects_vertically(cell_y, card_h, layout.list_y, list_bottom) {
                renderer.draw_rect(cell_x, cell_y, cell_w, card_h, 18.0 * s, PANEL);
                let cover_x = cell_x + (cell_w - cover_size) * 0.5;
                let cover_y = cell_y + 12.0 * s;
                if intersects_vertically(cover_y, cover_size, layout.list_y, list_bottom) {
                    draw_cover(
                        renderer,
                        cover,
                        row.view_cover_path(),
                        CoverBox {
                            x: cover_x,
                            y: cover_y,
                            size: cover_size,
                        },
                        texture_pixels(cover_size),
                        cover_size * 0.5,
                        if unique_index.is_multiple_of(2) {
                            PLACEHOLDER
                        } else {
                            PLACEHOLDER_WARM
                        },
                    );
                }
                let title_y = cover_y + cover_size + 14.0 * s;
                if intersects_vertically(title_y, 22.0 * s, layout.list_y, list_bottom) {
                    renderer.draw_text(
                        key,
                        cell_x + 12.0 * s,
                        title_y,
                        cell_w - 24.0 * s,
                        22.0 * s,
                        13.5 * s,
                        Weight::SemiBold,
                        Align::Center,
                        TEXT,
                    );
                }
            }
        }
        unique_index += 1;
    }
    renderer.pop_clip();

    if rows.is_empty() {
        renderer.draw_text(
            "Aún no hay artistas en la biblioteca",
            x,
            layout.list_y + 80.0 * s,
            width,
            30.0 * s,
            15.0 * s,
            Weight::Normal,
            Align::Center,
            MUTED,
        );
    }
}

fn draw_search<R: ViewRow>(
    renderer: &mut Renderer,
    layout: Layout,
    rows: &[R],
    current_index: usize,
    scroll_y: f32,
    cover: &mut dyn FnMut(&str, u32) -> Option<u64>,
) {
    let s = layout.scale;
    let x = layout.main_x;
    let width = layout.main_w;

    renderer.draw_text(
        HeavyView::Search.title(),
        x,
        layout.oy + 30.0 * s,
        width,
        42.0 * s,
        32.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    renderer.draw_text(
        "Encuentra pistas, álbumes y artistas",
        x,
        layout.oy + 74.0 * s,
        width,
        18.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );

    let search_y = layout.oy + 104.0 * s;
    renderer.draw_rect(
        x,
        search_y,
        width,
        46.0 * s,
        14.0 * s,
        Color::rgba(242, 194, 235, 28),
    );
    renderer.draw_rect(
        x + s,
        search_y + s,
        width - 2.0 * s,
        44.0 * s,
        13.0 * s,
        PANEL,
    );
    renderer.draw_rect(
        x + 16.0 * s,
        search_y + 14.0 * s,
        3.0 * s,
        18.0 * s,
        1.5 * s,
        ACCENT,
    );
    renderer.draw_text(
        "Buscar pistas, álbumes, artistas o letras…",
        x + 30.0 * s,
        search_y + 11.0 * s,
        width - 112.0 * s,
        24.0 * s,
        13.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );
    renderer.draw_rect(
        x + width - 68.0 * s,
        search_y + 10.0 * s,
        52.0 * s,
        26.0 * s,
        8.0 * s,
        INSET,
    );
    renderer.draw_text(
        "Ctrl K",
        x + width - 68.0 * s,
        search_y + 16.0 * s,
        52.0 * s,
        16.0 * s,
        10.5 * s,
        Weight::SemiBold,
        Align::Center,
        MUTED,
    );

    let chips_y = layout.oy + 164.0 * s;
    let mut chip_x = x;
    for (label, chip_width, active) in SEARCH_CHIPS {
        let chip_w = chip_width * s;
        renderer.draw_rect(
            chip_x,
            chips_y,
            chip_w,
            28.0 * s,
            14.0 * s,
            if active { SELECTED } else { SUBTLE },
        );
        renderer.draw_text(
            label,
            chip_x,
            chips_y + 6.0 * s,
            chip_w,
            18.0 * s,
            11.5 * s,
            if active {
                Weight::SemiBold
            } else {
                Weight::Normal
            },
            Align::Center,
            if active { ACCENT } else { MUTED },
        );
        chip_x += (chip_width + 8.0) * s;
    }

    renderer.draw_text(
        "RESULTADOS",
        x,
        layout.oy + 204.0 * s,
        120.0 * s,
        16.0 * s,
        10.0 * s,
        Weight::SemiBold,
        Align::Left,
        ACCENT,
    );
    renderer.draw_text(
        "Ordenados por relevancia",
        x + width * 0.5,
        layout.oy + 204.0 * s,
        width * 0.5,
        16.0 * s,
        10.0 * s,
        Weight::Normal,
        Align::Right,
        FAINT,
    );

    let list_top = layout.oy + 226.0 * s;
    let list_h = (layout.oy + 700.0 * s - list_top).max(0.0);
    let row_h = 62.0 * s;
    let scroll = normalized_scroll(scroll_y);
    let thumb = 48.0 * s;
    let title_w = (width * 0.40 - 68.0 * s).max(120.0 * s);
    renderer.push_clip(x, list_top, width, list_h);
    let list_bottom = list_top + list_h;
    for index in viewport_range(rows.len(), row_h, scroll_y, list_h) {
        let row = &rows[index];
        let row_y = list_top + index as f32 * row_h - scroll;
        if !intersects_vertically(row_y, row_h, list_top, list_bottom) {
            continue;
        }
        if index == current_index {
            renderer.draw_rect(
                x,
                row_y + 2.0 * s,
                width,
                row_h - 4.0 * s,
                12.0 * s,
                SELECTED,
            );
        } else if index.is_multiple_of(2) {
            renderer.draw_rect(x, row_y + 2.0 * s, width, row_h - 4.0 * s, 12.0 * s, SUBTLE);
        }
        let thumb_y = row_y + 7.0 * s;
        if intersects_vertically(thumb_y, thumb, list_top, list_bottom) {
            draw_cover(
                renderer,
                cover,
                row.view_cover_path(),
                CoverBox {
                    x: x + 7.0 * s,
                    y: thumb_y,
                    size: thumb,
                },
                texture_pixels(thumb),
                10.0 * s,
                if index.is_multiple_of(2) {
                    PLACEHOLDER
                } else {
                    PLACEHOLDER_WARM
                },
            );
        }
        renderer.draw_text(
            row.view_title(),
            x + 68.0 * s,
            row_y + 9.0 * s,
            title_w,
            22.0 * s,
            14.0 * s,
            Weight::SemiBold,
            Align::Left,
            if index == current_index {
                ACCENT_WARM
            } else {
                TEXT
            },
        );
        renderer.draw_text(
            row.view_artist_label(),
            x + 68.0 * s,
            row_y + 31.0 * s,
            title_w,
            18.0 * s,
            11.5 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );
        let album = row.view_album();
        renderer.draw_text(
            if album.is_empty() {
                "Sin álbum"
            } else {
                album
            },
            x + width * 0.5,
            row_y + 21.0 * s,
            width * 0.31,
            20.0 * s,
            11.5 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );
        let duration = format_duration(row.view_duration_ms());
        renderer.draw_text(
            &duration,
            x + width - 72.0 * s,
            row_y + 21.0 * s,
            60.0 * s,
            20.0 * s,
            11.5 * s,
            Weight::Normal,
            Align::Right,
            MUTED,
        );
    }
    renderer.pop_clip();

    if rows.is_empty() {
        renderer.draw_text(
            "Sin resultados locales",
            x,
            list_top + 80.0 * s,
            width,
            30.0 * s,
            15.0 * s,
            Weight::Normal,
            Align::Center,
            MUTED,
        );
    }
}

fn draw_queue<R: ViewRow>(
    renderer: &mut Renderer,
    layout: Layout,
    rows: &[R],
    current_index: usize,
    playing: bool,
    scroll_y: f32,
    cover: &mut dyn FnMut(&str, u32) -> Option<u64>,
) {
    let s = layout.scale;
    let x = layout.main_x;
    let width = layout.main_w;
    let status_w = 168.0 * s;

    renderer.draw_text(
        HeavyView::Queue.title(),
        x,
        layout.oy + 30.0 * s,
        (width - status_w - 18.0 * s).max(120.0 * s),
        42.0 * s,
        32.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    let status_x = x + width - status_w;
    let status_y = layout.oy + 38.0 * s;
    renderer.draw_rect(
        status_x,
        status_y,
        status_w,
        30.0 * s,
        15.0 * s,
        if playing { SELECTED } else { SUBTLE },
    );
    renderer.draw_rect(
        status_x + 12.0 * s,
        status_y + 11.0 * s,
        8.0 * s,
        8.0 * s,
        4.0 * s,
        if playing { ACCENT } else { FAINT },
    );
    renderer.draw_text(
        if playing { "Reproduciendo" } else { "En pausa" },
        status_x + 27.0 * s,
        status_y + 6.0 * s,
        status_w - 38.0 * s,
        18.0 * s,
        11.5 * s,
        Weight::SemiBold,
        Align::Left,
        if playing { ACCENT } else { MUTED },
    );
    renderer.draw_text(
        "Orden de reproducción · biblioteca local",
        x,
        layout.oy + 76.0 * s,
        width,
        18.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );
    renderer.draw_rect(x, layout.oy + 118.0 * s, width, s, 0.0, HAIRLINE);

    let row_h = layout.row_h;
    let scroll = normalized_scroll(scroll_y);
    let thumb = 44.0 * s;
    let title_w = (width - 68.0 * s - 184.0 * s).max(120.0 * s);
    renderer.push_clip(x, layout.list_y, width, layout.list_h);
    let list_bottom = layout.list_y + layout.list_h;
    for index in viewport_range(rows.len(), row_h, scroll_y, layout.list_h) {
        let row = &rows[index];
        let row_y = layout.list_y + index as f32 * row_h - scroll;
        if !intersects_vertically(row_y, row_h, layout.list_y, list_bottom) {
            continue;
        }
        let is_current = index == current_index;
        if is_current {
            renderer.draw_rect(
                x,
                row_y + 2.0 * s,
                width,
                row_h - 4.0 * s,
                12.0 * s,
                SELECTED,
            );
            renderer.draw_rect(
                x,
                row_y + 9.0 * s,
                3.0 * s,
                row_h - 18.0 * s,
                1.5 * s,
                ACCENT,
            );
        } else if index.is_multiple_of(2) {
            renderer.draw_rect(x, row_y + 2.0 * s, width, row_h - 4.0 * s, 12.0 * s, SUBTLE);
        }
        let thumb_y = row_y + 7.0 * s;
        if intersects_vertically(thumb_y, thumb, layout.list_y, list_bottom) {
            draw_cover(
                renderer,
                cover,
                row.view_cover_path(),
                CoverBox {
                    x: x + 12.0 * s,
                    y: thumb_y,
                    size: thumb,
                },
                texture_pixels(thumb),
                10.0 * s,
                if index.is_multiple_of(2) {
                    PLACEHOLDER
                } else {
                    PLACEHOLDER_WARM
                },
            );
        }
        renderer.draw_text(
            row.view_title(),
            x + 68.0 * s,
            row_y + 10.0 * s,
            title_w,
            22.0 * s,
            14.5 * s,
            Weight::SemiBold,
            Align::Left,
            if is_current && playing {
                ACCENT_WARM
            } else {
                TEXT
            },
        );
        renderer.draw_text(
            row.view_artist_label(),
            x + 68.0 * s,
            row_y + 32.0 * s,
            title_w,
            17.0 * s,
            11.5 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );
        if is_current {
            renderer.draw_rect(
                x + width - 160.0 * s,
                row_y + 18.0 * s,
                78.0 * s,
                22.0 * s,
                11.0 * s,
                Color::rgba(242, 194, 235, 28),
            );
            renderer.draw_text(
                "EN CURSO",
                x + width - 160.0 * s,
                row_y + 22.0 * s,
                78.0 * s,
                15.0 * s,
                9.0 * s,
                Weight::SemiBold,
                Align::Center,
                ACCENT,
            );
        }
        let duration = format_duration(row.view_duration_ms());
        renderer.draw_text(
            &duration,
            x + width - 72.0 * s,
            row_y + 19.0 * s,
            60.0 * s,
            20.0 * s,
            11.5 * s,
            Weight::Normal,
            Align::Right,
            MUTED,
        );
    }
    renderer.pop_clip();

    if rows.is_empty() {
        renderer.draw_text(
            "La cola está vacía",
            x,
            layout.list_y + 80.0 * s,
            width,
            30.0 * s,
            15.0 * s,
            Weight::Normal,
            Align::Center,
            MUTED,
        );
    }
}

fn draw_equalizer(renderer: &mut Renderer, layout: Layout) {
    let s = layout.scale;
    let x = layout.main_x;
    let width = layout.main_w;

    renderer.draw_text(
        HeavyView::Equalizer.title(),
        x,
        layout.oy + 30.0 * s,
        (width - 150.0 * s).max(160.0 * s),
        42.0 * s,
        32.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    let active_x = x + width - 128.0 * s;
    let active_y = layout.oy + 38.0 * s;
    renderer.draw_rect(active_x, active_y, 128.0 * s, 28.0 * s, 14.0 * s, SELECTED);
    renderer.draw_text(
        "PROCESO ACTIVO",
        active_x,
        active_y + 6.0 * s,
        128.0 * s,
        16.0 * s,
        9.5 * s,
        Weight::SemiBold,
        Align::Center,
        ACCENT,
    );
    renderer.draw_text(
        "Curva de diez bandas · ajuste en tiempo real",
        x,
        layout.oy + 74.0 * s,
        width,
        18.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );

    let preset_y = layout.oy + 112.0 * s;
    renderer.draw_text(
        "PRESETS",
        x,
        preset_y + 8.0 * s,
        60.0 * s,
        16.0 * s,
        9.5 * s,
        Weight::SemiBold,
        Align::Left,
        MUTED,
    );
    let mut chip_x = x + 72.0 * s;
    for (label, chip_width, active) in EQ_PRESETS {
        let chip_w = chip_width * s;
        renderer.draw_rect(
            chip_x,
            preset_y,
            chip_w,
            28.0 * s,
            14.0 * s,
            if active { SELECTED } else { SUBTLE },
        );
        renderer.draw_text(
            label,
            chip_x,
            preset_y + 6.0 * s,
            chip_w,
            18.0 * s,
            11.0 * s,
            if active {
                Weight::SemiBold
            } else {
                Weight::Normal
            },
            Align::Center,
            if active { ACCENT } else { MUTED },
        );
        chip_x += (chip_width + 8.0) * s;
    }

    let panel_y = layout.list_y;
    let panel_h = 236.0 * s;
    renderer.draw_rect(x, panel_y, width, panel_h, 18.0 * s, PANEL);
    renderer.draw_text(
        "ECUALIZADOR GRÁFICO",
        x + 18.0 * s,
        panel_y + 13.0 * s,
        240.0 * s,
        17.0 * s,
        10.0 * s,
        Weight::SemiBold,
        Align::Left,
        ACCENT,
    );
    renderer.draw_text(
        "PREAMP  +0.0 dB",
        x + width - 170.0 * s,
        panel_y + 13.0 * s,
        152.0 * s,
        17.0 * s,
        9.5 * s,
        Weight::Normal,
        Align::Right,
        MUTED,
    );

    let plot_x = x + 28.0 * s;
    let plot_w = width - 56.0 * s;
    let column_w = plot_w / 10.0;
    let track_top = panel_y + 66.0 * s;
    let track_h = 112.0 * s;
    let zero_y = track_top + track_h * 0.5;
    renderer.draw_rect(plot_x, track_top, plot_w, s, 0.0, HAIRLINE);
    renderer.draw_rect(
        plot_x,
        zero_y,
        plot_w,
        s,
        0.0,
        Color::rgba(242, 194, 235, 28),
    );
    renderer.draw_rect(plot_x, track_top + track_h, plot_w, s, 0.0, HAIRLINE);

    for index in 0..10 {
        let center_x = plot_x + (index as f32 + 0.5) * column_w;
        let value = EQ_VALUES[index].clamp(-12.0, 12.0);
        let normalized = (value / 12.0).clamp(-1.0, 1.0);
        let value_y = zero_y - normalized * track_h * 0.5;
        let color = if value >= 0.0 { ACCENT } else { ACCENT_WARM };
        renderer.draw_rect(
            center_x - 3.5 * s,
            track_top,
            7.0 * s,
            track_h,
            3.5 * s,
            Color::rgba(15, 13, 21, 150),
        );
        let fill_top = value_y.min(zero_y);
        let fill_h = (value_y - zero_y).abs().max(3.0 * s);
        renderer.draw_rect(
            center_x - 2.5 * s,
            fill_top,
            5.0 * s,
            fill_h,
            2.5 * s,
            color,
        );
        renderer.draw_rect(
            center_x - 12.0 * s,
            value_y - 4.0 * s,
            24.0 * s,
            8.0 * s,
            4.0 * s,
            color,
        );
        renderer.draw_text(
            EQ_LABELS[index],
            plot_x + index as f32 * column_w,
            panel_y + 40.0 * s,
            column_w,
            16.0 * s,
            10.0 * s,
            Weight::SemiBold,
            Align::Center,
            color,
        );
        renderer.draw_text(
            EQ_FREQUENCIES[index],
            plot_x + index as f32 * column_w,
            panel_y + 190.0 * s,
            column_w,
            16.0 * s,
            10.0 * s,
            Weight::Normal,
            Align::Center,
            MUTED,
        );
    }

    let comp_y = layout.oy + 404.0 * s;
    let comp_h = 240.0 * s;
    renderer.draw_rect(x, comp_y, width, comp_h, 18.0 * s, PANEL);
    renderer.draw_text(
        "COMPRESOR MULTIBANDA",
        x + 18.0 * s,
        comp_y + 13.0 * s,
        270.0 * s,
        17.0 * s,
        10.0 * s,
        Weight::SemiBold,
        Align::Left,
        ACCENT,
    );
    renderer.draw_text(
        "3 BANDAS · DETECCIÓN AUTOMÁTICA",
        x + width - 282.0 * s,
        comp_y + 13.0 * s,
        264.0 * s,
        17.0 * s,
        9.5 * s,
        Weight::Normal,
        Align::Right,
        MUTED,
    );

    let col_top = comp_y + 46.0 * s;
    let col_h = 176.0 * s;
    let col_gap = 12.0 * s;
    let col_w = (width - 36.0 * s - 2.0 * col_gap) / 3.0;
    for (index, (name, ratio, level, reduction, detail)) in COMP_BANDS.iter().enumerate() {
        let col_x = x + 18.0 * s + index as f32 * (col_w + col_gap);
        renderer.draw_rect(col_x, col_top, col_w, col_h, 12.0 * s, INSET);
        renderer.draw_text(
            name,
            col_x + 14.0 * s,
            col_top + 12.0 * s,
            col_w - 110.0 * s,
            18.0 * s,
            11.0 * s,
            Weight::SemiBold,
            Align::Left,
            TEXT,
        );
        renderer.draw_text(
            ratio,
            col_x + col_w - 94.0 * s,
            col_top + 12.0 * s,
            80.0 * s,
            18.0 * s,
            10.0 * s,
            Weight::Normal,
            Align::Right,
            MUTED,
        );

        renderer.draw_text(
            "NIVEL",
            col_x + 14.0 * s,
            col_top + 44.0 * s,
            46.0 * s,
            16.0 * s,
            9.0 * s,
            Weight::SemiBold,
            Align::Left,
            FAINT,
        );
        let meter_x = col_x + 64.0 * s;
        let meter_w = (col_w - 78.0 * s).max(40.0 * s);
        renderer.draw_rect(
            meter_x,
            col_top + 49.0 * s,
            meter_w,
            7.0 * s,
            3.5 * s,
            Color::rgba(255, 255, 255, 18),
        );
        renderer.draw_rect(
            meter_x,
            col_top + 49.0 * s,
            meter_w * level,
            7.0 * s,
            3.5 * s,
            ACCENT,
        );

        renderer.draw_text(
            "RED.",
            col_x + 14.0 * s,
            col_top + 67.0 * s,
            46.0 * s,
            16.0 * s,
            9.0 * s,
            Weight::SemiBold,
            Align::Left,
            FAINT,
        );
        renderer.draw_rect(
            meter_x,
            col_top + 72.0 * s,
            meter_w,
            7.0 * s,
            3.5 * s,
            Color::rgba(255, 255, 255, 18),
        );
        renderer.draw_rect(
            meter_x,
            col_top + 72.0 * s,
            meter_w * reduction,
            7.0 * s,
            3.5 * s,
            ACCENT_WARM,
        );
        renderer.draw_text(
            detail,
            col_x + 14.0 * s,
            col_top + 104.0 * s,
            col_w - 28.0 * s,
            17.0 * s,
            10.0 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );
        renderer.draw_rect(
            col_x + 14.0 * s,
            col_top + 136.0 * s,
            58.0 * s,
            22.0 * s,
            11.0 * s,
            SELECTED,
        );
        renderer.draw_text(
            "ACTIVO",
            col_x + 14.0 * s,
            col_top + 140.0 * s,
            58.0 * s,
            15.0 * s,
            8.5 * s,
            Weight::SemiBold,
            Align::Center,
            ACCENT,
        );
    }
}

fn draw_settings(renderer: &mut Renderer, layout: Layout, scroll_y: f32) {
    let s = layout.scale;
    let x = layout.main_x;
    let width = layout.main_w;

    renderer.draw_text(
        HeavyView::Settings.title(),
        x,
        layout.oy + 30.0 * s,
        width,
        42.0 * s,
        32.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    renderer.draw_text(
        "Interfaz, reproducción, audio y privacidad",
        x,
        layout.oy + 74.0 * s,
        width,
        18.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );
    renderer.draw_rect(x, layout.oy + 118.0 * s, width, s, 0.0, HAIRLINE);

    let row_step = 50.0 * s;
    let card_h = 45.0 * s;
    let scroll = normalized_scroll(scroll_y);
    let text_x = x + 136.0 * s;
    let text_w = (width - 136.0 * s - 76.0 * s).max(120.0 * s);
    renderer.push_clip(x, layout.list_y, width, layout.list_h);
    for index in viewport_range(SETTING_ROWS.len(), row_step, scroll_y, layout.list_h) {
        let setting = &SETTING_ROWS[index];
        let card_y = layout.list_y + index as f32 * row_step - scroll + 2.0 * s;
        let new_group = index == 0 || SETTING_ROWS[index - 1].section != setting.section;
        renderer.draw_rect(x, card_y, width, card_h, 12.0 * s, PANEL);
        if new_group {
            renderer.draw_rect(x, card_y, 3.0 * s, card_h, 1.5 * s, ACCENT);
            renderer.draw_text(
                setting.section,
                x + 14.0 * s,
                card_y + 13.0 * s,
                100.0 * s,
                17.0 * s,
                10.5 * s,
                Weight::SemiBold,
                Align::Left,
                ACCENT,
            );
        }
        renderer.draw_rect(x + 122.0 * s, card_y + 9.0 * s, s, 27.0 * s, 0.0, HAIRLINE);
        renderer.draw_text(
            setting.title,
            text_x,
            card_y + 4.0 * s,
            text_w,
            18.0 * s,
            13.0 * s,
            Weight::SemiBold,
            Align::Left,
            TEXT,
        );
        renderer.draw_text(
            setting.description,
            text_x,
            card_y + 23.0 * s,
            text_w,
            16.0 * s,
            10.5 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );

        let toggle_x = x + width - 56.0 * s;
        let toggle_y = card_y + 11.5 * s;
        renderer.draw_rect(
            toggle_x,
            toggle_y,
            40.0 * s,
            22.0 * s,
            11.0 * s,
            if setting.enabled {
                ACCENT
            } else {
                Color::rgba(255, 255, 255, 24)
            },
        );
        renderer.draw_rect(
            toggle_x + if setting.enabled { 21.0 * s } else { 3.0 * s },
            toggle_y + 3.0 * s,
            16.0 * s,
            16.0 * s,
            8.0 * s,
            if setting.enabled { BG } else { MUTED },
        );
    }
    renderer.pop_clip();
}

fn draw_studio<R: ViewRow>(
    renderer: &mut Renderer,
    layout: Layout,
    rows: &[R],
    current_index: usize,
    cover: &mut dyn FnMut(&str, u32) -> Option<u64>,
) {
    let s = layout.scale;
    let x = layout.main_x;
    let width = layout.main_w;

    renderer.draw_text(
        HeavyView::Studio.title(),
        x,
        layout.oy + 30.0 * s,
        (width - 150.0 * s).max(180.0 * s),
        42.0 * s,
        32.0 * s,
        Weight::Bold,
        Align::Left,
        TEXT,
    );
    let draft_x = x + width - 132.0 * s;
    let draft_y = layout.oy + 38.0 * s;
    renderer.draw_rect(draft_x, draft_y, 132.0 * s, 28.0 * s, 14.0 * s, SELECTED);
    renderer.draw_text(
        "BORRADOR LOCAL",
        draft_x,
        draft_y + 6.0 * s,
        132.0 * s,
        16.0 * s,
        9.5 * s,
        Weight::SemiBold,
        Align::Center,
        ACCENT,
    );
    renderer.draw_text(
        "Editor asistido · alineación por sílabas",
        x,
        layout.oy + 74.0 * s,
        width,
        18.0 * s,
        12.0 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );

    let toolbar_y = layout.oy + 104.0 * s;
    let toolbar_h = 38.0 * s;
    renderer.draw_rect(
        x,
        toolbar_y,
        width,
        toolbar_h,
        12.0 * s,
        Color::rgba(30, 24, 41, 190),
    );
    let mut button_x = x + 8.0 * s;
    for (label, button_width, active) in STUDIO_TOOLS {
        let button_w = button_width * s;
        renderer.draw_rect(
            button_x,
            toolbar_y + 6.0 * s,
            button_w,
            26.0 * s,
            9.0 * s,
            if active {
                SELECTED
            } else {
                Color::rgba(255, 255, 255, 6)
            },
        );
        renderer.draw_text(
            label,
            button_x,
            toolbar_y + 12.0 * s,
            button_w,
            17.0 * s,
            10.5 * s,
            if active {
                Weight::SemiBold
            } else {
                Weight::Normal
            },
            Align::Center,
            if active { ACCENT } else { MUTED },
        );
        button_x += (button_width + 6.0) * s;
    }
    renderer.draw_text(
        "Autoguardado local",
        x + width - 164.0 * s,
        toolbar_y + 11.0 * s,
        148.0 * s,
        16.0 * s,
        9.5 * s,
        Weight::Normal,
        Align::Right,
        MUTED,
    );

    let editor_y = layout.list_y;
    let editor_h = layout.list_h;
    let side_w = 214.0 * s;
    let gap = 16.0 * s;
    let editor_w = (width - side_w - gap).max(280.0 * s);
    renderer.draw_rect(x, editor_y, editor_w, editor_h, 18.0 * s, PANEL);
    renderer.draw_text(
        "LETRA SINCRONIZADA",
        x + 18.0 * s,
        editor_y + 14.0 * s,
        220.0 * s,
        17.0 * s,
        10.0 * s,
        Weight::SemiBold,
        Align::Left,
        ACCENT,
    );
    renderer.draw_text(
        "4/4 · 96 BPM",
        x + editor_w - 138.0 * s,
        editor_y + 14.0 * s,
        120.0 * s,
        17.0 * s,
        9.5 * s,
        Weight::Normal,
        Align::Right,
        MUTED,
    );
    renderer.draw_rect(
        x + 18.0 * s,
        editor_y + 36.0 * s,
        editor_w - 36.0 * s,
        s,
        0.0,
        HAIRLINE,
    );

    let active_line = current_index % STUDIO_LINES.len();
    renderer.push_clip(x, editor_y, editor_w, editor_h);
    for index in 0..STUDIO_LINES.len() {
        let line_y = editor_y + 44.0 * s + index as f32 * 43.0 * s;
        let active = index == active_line;
        if active {
            renderer.draw_rect(
                x + 8.0 * s,
                line_y,
                editor_w - 16.0 * s,
                34.0 * s,
                9.0 * s,
                SELECTED,
            );
            renderer.draw_rect(
                x + 8.0 * s,
                line_y + 5.0 * s,
                3.0 * s,
                24.0 * s,
                1.5 * s,
                ACCENT,
            );
        }
        renderer.draw_text(
            STUDIO_NUMBERS[index],
            x + 15.0 * s,
            line_y + 9.0 * s,
            26.0 * s,
            18.0 * s,
            10.0 * s,
            Weight::SemiBold,
            Align::Right,
            if active { ACCENT } else { FAINT },
        );
        renderer.draw_text(
            STUDIO_LINES[index],
            x + 52.0 * s,
            line_y + 6.0 * s,
            (editor_w - 68.0 * s).max(80.0 * s),
            24.0 * s,
            14.0 * s,
            if active {
                Weight::SemiBold
            } else {
                Weight::Normal
            },
            Align::Left,
            if active { TEXT } else { TEXT_SOFT },
        );
    }
    renderer.pop_clip();

    let side_x = x + editor_w + gap;
    renderer.draw_rect(side_x, editor_y, side_w, editor_h, 18.0 * s, PANEL);
    renderer.draw_text(
        "PISTA ACTIVA",
        side_x + 16.0 * s,
        editor_y + 14.0 * s,
        side_w - 32.0 * s,
        17.0 * s,
        10.0 * s,
        Weight::SemiBold,
        Align::Left,
        ACCENT,
    );

    let current = rows.get(current_index);
    let cover_size = (side_w - 32.0 * s).max(48.0 * s);
    let cover_x = side_x + 16.0 * s;
    let cover_y = editor_y + 38.0 * s;
    draw_cover(
        renderer,
        cover,
        current.and_then(|row| row.view_cover_path()),
        CoverBox {
            x: cover_x,
            y: cover_y,
            size: cover_size,
        },
        texture_pixels(cover_size),
        14.0 * s,
        PLACEHOLDER,
    );

    let track_title = current
        .map(|row| row.view_title())
        .filter(|title| !title.is_empty())
        .unwrap_or("Sin pista seleccionada");
    let track_artist = current
        .map(|row| row.view_artist_label())
        .filter(|artist| !artist.is_empty())
        .unwrap_or("Elige una pista de la cola");
    let track_album = current
        .map(|row| row.view_album())
        .filter(|album| !album.is_empty())
        .unwrap_or("Biblioteca local");
    renderer.draw_text(
        track_title,
        side_x + 16.0 * s,
        cover_y + cover_size + 12.0 * s,
        side_w - 32.0 * s,
        22.0 * s,
        14.0 * s,
        Weight::SemiBold,
        Align::Left,
        TEXT,
    );
    renderer.draw_text(
        track_artist,
        side_x + 16.0 * s,
        cover_y + cover_size + 34.0 * s,
        side_w - 32.0 * s,
        18.0 * s,
        11.5 * s,
        Weight::Normal,
        Align::Left,
        ACCENT_WARM,
    );
    renderer.draw_text(
        track_album,
        side_x + 16.0 * s,
        cover_y + cover_size + 54.0 * s,
        side_w - 32.0 * s,
        17.0 * s,
        10.5 * s,
        Weight::Normal,
        Align::Left,
        MUTED,
    );
    renderer.draw_rect(
        side_x + 16.0 * s,
        editor_y + 304.0 * s,
        side_w - 32.0 * s,
        s,
        0.0,
        HAIRLINE,
    );
    renderer.draw_text(
        "ALINEACIÓN",
        side_x + 16.0 * s,
        editor_y + 316.0 * s,
        100.0 * s,
        16.0 * s,
        9.5 * s,
        Weight::SemiBold,
        Align::Left,
        MUTED,
    );
    renderer.draw_text(
        "98 %",
        side_x + side_w - 76.0 * s,
        editor_y + 316.0 * s,
        60.0 * s,
        16.0 * s,
        10.0 * s,
        Weight::SemiBold,
        Align::Right,
        ACCENT,
    );
    let progress_w = side_w - 32.0 * s;
    renderer.draw_rect(
        side_x + 16.0 * s,
        editor_y + 338.0 * s,
        progress_w,
        6.0 * s,
        3.0 * s,
        Color::rgba(255, 255, 255, 20),
    );
    renderer.draw_rect(
        side_x + 16.0 * s,
        editor_y + 338.0 * s,
        progress_w * 0.98,
        6.0 * s,
        3.0 * s,
        ACCENT,
    );
    renderer.draw_rect(
        side_x + 16.0 * s,
        editor_y + 362.0 * s,
        progress_w,
        28.0 * s,
        14.0 * s,
        SELECTED,
    );
    renderer.draw_text(
        "Guardado local",
        side_x + 16.0 * s,
        editor_y + 367.0 * s,
        progress_w,
        18.0 * s,
        10.5 * s,
        Weight::SemiBold,
        Align::Center,
        ACCENT,
    );
    let scroll_bar_x = side_x + side_w - 26.0 * s;
    renderer.draw_rect(
        scroll_bar_x,
        editor_y + 48.0 * s,
        4.0 * s,
        editor_h - 96.0 * s,
        2.0 * s,
        Color::rgba(255, 255, 255, 15),
    );
    renderer.draw_rect(
        scroll_bar_x,
        editor_y + 48.0 * s + active_line as f32 * 38.0 * s,
        4.0 * s,
        44.0 * s,
        2.0 * s,
        ACCENT,
    );
    renderer.draw_text(
        "10 líneas · 96 BPM",
        side_x + 16.0 * s,
        editor_y + 432.0 * s,
        progress_w,
        16.0 * s,
        10.0 * s,
        Weight::Normal,
        Align::Center,
        MUTED,
    );
    renderer.draw_text(
        "Vista previa local",
        side_x + 16.0 * s,
        editor_y + 458.0 * s,
        progress_w,
        16.0 * s,
        10.0 * s,
        Weight::Normal,
        Align::Center,
        FAINT,
    );
}
