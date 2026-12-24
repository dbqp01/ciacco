use crate::gfx::{Align, FontFace, Renderer, Weight};
use crate::layout::Rect;
use crate::state::{LibraryData, Route};
use crate::theme::{
    accent_wash, hsl_color, raster_pixels, readable_ink, vivid_accent, Theme, COVER_RADIUS,
    RADIUS_LG, RADIUS_MD, RADIUS_SM,
};

use super::common::{
    border, ellipsis, format_duration, icon, icon_stroked, text, text_centered, text_face,
    text_face_centered, text_face_tracked, text_tracked,
};
use super::{icons, ControlId, CoverLookup, ViewModel};

const ALBUM_GAP: f32 = 22.0;
const ALBUM_MIN_CELL: f32 = 164.0;
const ALBUM_CELL_EXTRA: f32 = 82.0;
const ARTIST_MIN_CELL: f32 = 136.0;
const SONG_ROW_HEIGHT: f32 = 52.0;
const TABLE_HEADER_HEIGHT: f32 = 36.0;
const PLAYLIST_ROW_HEIGHT: f32 = 56.0;

#[derive(Clone, Copy)]
struct HeaderGeometry {
    title: Rect,
    meta: Rect,
    divider: Rect,
}

struct AlbumGeometry {
    stage: Rect,
    collection: Rect,
    detail: Rect,
    header: HeaderGeometry,
    grid_area: Rect,
    cells: Vec<(usize, Rect)>,
    card_w: f32,
    selected: Option<usize>,
    hero_sleeve: Rect,
    hero_meta: Rect,
    play_button: Rect,
    shuffle_button: Rect,
    detail_divider: Rect,
    track_list: Rect,
    track_rows: Vec<(usize, Rect)>,
    total_height: f32,
}

struct ArtistTile {
    index: usize,
    rect: Rect,
    portrait: Rect,
    title: Rect,
    subtitle: Rect,
}

struct ArtistGeometry {
    kicker: Rect,
    kicker_index: Rect,
    title: Rect,
    pill: Rect,
    pill_label: String,
    summary: Rect,
    divider: Rect,
    list_area: Rect,
    tiles: Vec<ArtistTile>,
    total_height: f32,
}

struct CardGridGeometry {
    header: HeaderGeometry,
    list_area: Rect,
    cells: Vec<(usize, Rect)>,
    card_w: f32,
    total_height: f32,
}

#[derive(Clone, Copy)]
struct SongColumns {
    show_year: bool,
    number_width: f32,
    title_x: f32,
    album_x: f32,
    album_width: f32,
    year_x: f32,
    duration_x: f32,
    duration_width: f32,
}

struct SongGeometry {
    title: Rect,
    summary: Rect,
    summary_text: String,
    play_button: Rect,
    shuffle_button: Rect,
    filter_field: Rect,
    table_header: Rect,
    list_area: Rect,
    columns: SongColumns,
    rows: Vec<(usize, usize, Rect)>,
    total_height: f32,
}

struct PlaylistGeometry {
    stage: Rect,
    pane: Rect,
    header: HeaderGeometry,
    list_area: Rect,
    rows: Vec<(usize, Rect)>,
    total_height: f32,
}

enum CollectionGeometry {
    Albums(AlbumGeometry),
    Artists(ArtistGeometry),
    Songs(SongGeometry),
    Grid(CardGridGeometry),
    Playlists(PlaylistGeometry),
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

fn title_rect(x: f32, y: f32, value: &str, size: f32) -> Rect {
    Rect {
        x,
        y,
        w: (approx_text_width(value, size) + 4.0).max(1.0),
        h: size + 6.0,
    }
}

fn action_button_width(label: &str) -> f32 {
    // `ActionButton.qml`: 14 dp glyph + 6 dp spacing + 13 dp/600 caption +
    // 12 dp padding on each side.
    (approx_text_width(label, 13.0) * 1.04 + 44.0).max(96.0)
}

fn album_action_button_width(label: &str, minimum: f32, available: f32) -> f32 {
    // `AlbumsView.qml` gives AlbumAction a larger minimum target than the
    // generic ActionButton (118 dp play, 108 dp shuffle).
    (approx_text_width(label, 12.0) * 1.04 + 42.0)
        .max(minimum)
        .min(available.max(0.0))
}

fn header_geometry(
    stage: Rect,
    x: f32,
    width: f32,
    label: &str,
    size: f32,
    count: usize,
) -> HeaderGeometry {
    let title = title_rect(x, stage.y + 18.0, label, size);
    let count_text = count.to_string();
    let meta = Rect {
        x: title.x + approx_text_width(label, size) + 10.0,
        y: stage.y + 18.0 + size * 0.34,
        w: (approx_text_width(&count_text, 16.0) + 12.0).max(0.0),
        h: 22.0,
    };
    let divider = Rect {
        x,
        y: stage.y + 66.0,
        w: width.max(0.0),
        h: 1.0,
    };
    HeaderGeometry {
        title,
        meta,
        divider,
    }
}

fn album_detail_width(stage_width: f32) -> f32 {
    let width = (stage_width * 0.38).clamp(336.0, 460.0);
    width.min(stage_width.max(0.0))
}

fn album_grid_columns(grid_width: f32) -> usize {
    ((grid_width / (ALBUM_MIN_CELL + ALBUM_GAP)).floor() as usize).max(1)
}

pub fn selected_album_index(model: &ViewModel<'_>) -> Option<usize> {
    if let Some(index) = model
        .ui
        .selected_album
        .filter(|index| *index < model.library.albums.len())
    {
        return Some(index);
    }
    if let Some(index) = model
        .library
        .album_order
        .first()
        .copied()
        .filter(|index| *index < model.library.albums.len())
    {
        return Some(index);
    }
    (!model.library.albums.is_empty()).then_some(0)
}

fn album_geometry(model: &ViewModel<'_>) -> AlbumGeometry {
    let stage = model.layout.stage;
    let detail_width = album_detail_width(stage.w);
    let collection = Rect {
        x: stage.x,
        y: stage.y,
        w: (stage.w - detail_width).max(0.0),
        h: stage.h,
    };
    let detail = Rect {
        x: collection.right(),
        y: stage.y,
        w: detail_width,
        h: stage.h,
    };
    let header = header_geometry(
        stage,
        collection.x + 24.0,
        (collection.w - 48.0).max(0.0),
        "Álbumes",
        28.0,
        model.library.albums.len(),
    );
    let grid_y = stage.y + 77.0;
    let grid_area = Rect {
        x: collection.x + 24.0,
        y: grid_y,
        w: (collection.w - 26.0).max(0.0),
        h: (stage.bottom() - grid_y).max(0.0),
    };
    let columns = album_grid_columns(grid_area.w);
    let cell_w = if columns > 0 {
        grid_area.w / columns as f32
    } else {
        0.0
    };
    let card_w = (cell_w - ALBUM_GAP - 16.0).max(0.0);
    let card_h = card_w + 54.0;
    let cell_h = (cell_w - ALBUM_GAP + ALBUM_CELL_EXTRA).max(1.0);
    let album_count = model.library.albums.len();
    let ordered_count = if model.library.album_order.is_empty() {
        album_count
    } else {
        model.library.album_order.len().min(album_count)
    };
    let total_rows = ordered_count.div_ceil(columns.max(1));
    let scroll = model.scroll.stage.max(0.0);
    let first_row = ((scroll / cell_h).floor() as usize).min(total_rows);
    let visible_rows = (grid_area.h / cell_h).ceil() as usize + 2;
    let last_row = (first_row + visible_rows).min(total_rows);
    let mut cells = Vec::new();
    for row in first_row..last_row {
        for column in 0..columns {
            let position = row * columns + column;
            if position >= ordered_count {
                break;
            }
            let index = model
                .library
                .album_order
                .get(position)
                .copied()
                .unwrap_or(position);
            if index >= album_count {
                continue;
            }
            cells.push((
                index,
                Rect {
                    x: grid_area.x + column as f32 * cell_w + 8.0,
                    y: grid_area.y + row as f32 * cell_h + 8.0 - scroll,
                    w: card_w,
                    h: card_h,
                },
            ));
        }
    }
    let selected = selected_album_index(model);
    let sleeve_size = if detail_width < 360.0 { 96.0 } else { 112.0 };
    let hero_sleeve = Rect {
        x: detail.x + 22.0,
        y: stage.y + 22.0,
        w: sleeve_size,
        h: sleeve_size,
    };
    let hero_meta = Rect {
        x: hero_sleeve.right() + 18.0,
        y: stage.y + 20.0,
        w: (detail.right() - (hero_sleeve.right() + 18.0) - 20.0).max(0.0),
        h: sleeve_size,
    };
    let actions_y = hero_sleeve.bottom() + 16.0;
    let actions_width = (detail.w - 44.0).max(0.0);
    let play_button = Rect {
        x: detail.x + 22.0,
        y: actions_y,
        w: album_action_button_width("Reproducir", 118.0, actions_width),
        h: 34.0,
    };
    let shuffle_button = Rect {
        x: play_button.right() + 8.0,
        y: actions_y,
        w: album_action_button_width(
            "Aleatorio",
            108.0,
            (actions_width - play_button.w - 8.0).max(0.0),
        ),
        h: 34.0,
    };
    let detail_divider = Rect {
        x: detail.x + 22.0,
        y: actions_y + 34.0 + 16.0,
        w: (detail.w - 44.0).max(0.0),
        h: 1.0,
    };
    let list_y = detail_divider.bottom() + 10.0;
    let track_list = Rect {
        x: detail.x + 12.0,
        y: list_y,
        w: (detail.w - 24.0).max(0.0),
        h: (stage.bottom() - list_y).max(0.0),
    };
    let mut track_rows = Vec::new();
    if let Some(album) = selected.and_then(|index| model.library.albums.get(index)) {
        let mut row_y = list_y;
        for track_index in &album.track_indices {
            let Some(row) = model.library.tracks.get(*track_index) else {
                continue;
            };
            let artist_differs = row.artist_label.trim() != album.artist.trim();
            let row_height = if artist_differs { 56.0 } else { 44.0 };
            track_rows.push((
                *track_index,
                Rect {
                    x: track_list.x,
                    y: row_y,
                    w: track_list.w,
                    h: row_height,
                },
            ));
            row_y += row_height;
        }
    }
    let total_height = (grid_y + total_rows as f32 * cell_h + 28.0 - stage.y).max(0.0);
    AlbumGeometry {
        stage,
        collection,
        detail,
        header,
        grid_area,
        cells,
        card_w,
        selected,
        hero_sleeve,
        hero_meta,
        play_button,
        shuffle_button,
        detail_divider,
        track_list,
        track_rows,
        total_height,
    }
}

fn artist_columns(stage_width: f32) -> (usize, f32, f32, f32) {
    let stacked = stage_width <= 560.0;
    let side_inset = if stacked { 20.0 } else { 30.0 };
    let tile_gap = if stacked { 16.0 } else { 22.0 };
    let available = (stage_width - side_inset * 2.0).max(0.0);
    let columns = ((available + tile_gap) / (ARTIST_MIN_CELL + tile_gap))
        .floor()
        .max(2.0) as usize;
    let card_width =
        ((available - tile_gap * columns.saturating_sub(1) as f32) / columns as f32).max(1.0);
    (columns, card_width, side_inset, tile_gap)
}

const ARTIST_HEADER_CLIP_LIFT: f32 = 8.0;
const ARTIST_HEADER_LIFT: f32 = 5.6;

fn artist_kicker_width() -> f32 {
    let label = "TU MÚSICA";
    approx_text_width(label, 10.0) + 1.8 * label.chars().count().saturating_sub(1) as f32
}

fn artist_title_advance(size: f32) -> f32 {
    let label = "Artistas";
    (approx_text_width(label, size)
        - 0.8 * label.chars().count().saturating_sub(1) as f32
        - size * 0.075)
        .max(1.0)
}

fn artist_pill_width(label: &str) -> f32 {
    approx_text_width(label, 12.0) * 0.855 + 18.0
}

fn artist_geometry(model: &ViewModel<'_>) -> ArtistGeometry {
    let stage = model.layout.stage;
    let stacked = stage.w <= 560.0;
    let side_inset = if stacked { 20.0 } else { 30.0 };
    let tile_gap = if stacked { 16.0 } else { 22.0 };
    let (columns, card_width, _, _) = artist_columns(stage.w);
    let title_size = if stacked { 28.0 } else { 34.0 };
    let kicker = Rect {
        x: stage.x + side_inset,
        y: stage.y - ARTIST_HEADER_LIFT,
        w: artist_kicker_width().max(1.0),
        h: 16.0,
    };
    let kicker_index = Rect {
        x: kicker.right() + 8.0,
        y: stage.y - ARTIST_HEADER_LIFT,
        w: 28.0,
        h: 16.0,
    };
    let title_advance = artist_title_advance(title_size);
    let title = title_rect(stage.x + side_inset, stage.y + 17.2, "Artistas", title_size);
    let pill_label = if model.library.artists.len() == 1 {
        "1 artista".to_owned()
    } else {
        format!("{} artistas", model.library.artists.len())
    };
    let pill = Rect {
        x: title.x + title_advance + 12.0,
        y: stage.y + 29.2,
        w: artist_pill_width(&pill_label),
        h: 24.0,
    };
    let summary = Rect {
        x: stage.x + side_inset,
        y: stage.y + 71.5,
        w: (stage.w - side_inset * 2.0).max(0.0),
        h: 18.0,
    };
    let divider = Rect {
        x: stage.x + side_inset,
        y: stage.y + 112.0,
        w: (stage.w - side_inset * 2.0).max(0.0),
        h: 1.0,
    };
    let list_y = stage.y + 134.0;
    let list_area = Rect {
        x: stage.x + side_inset,
        y: list_y,
        w: (stage.w - side_inset * 2.0).max(0.0),
        h: (stage.bottom() - list_y).max(0.0),
    };
    let row_height = card_width.min(168.0) + 66.0;
    let total_rows = model.library.artists.len().div_ceil(columns.max(1));
    let scroll = model.scroll.stage.max(0.0);
    let first_row = ((scroll / row_height.max(1.0)).floor() as usize).min(total_rows);
    let visible_rows = (list_area.h / row_height.max(1.0)).ceil() as usize + 2;
    let last_row = (first_row + visible_rows).min(total_rows);
    let tile_height = (row_height - 18.0).max(0.0);
    let mut tiles = Vec::new();
    for row in first_row..last_row {
        for column in 0..columns {
            let index = row * columns + column;
            if index >= model.library.artists.len() {
                break;
            }
            let rect = Rect {
                x: list_area.x + column as f32 * (card_width + tile_gap),
                y: list_y + row as f32 * row_height + 12.0 - scroll,
                w: card_width,
                h: tile_height,
            };
            let portrait_edge = (card_width - 16.0)
                .clamp(40.0, 156.0)
                .min(card_width.max(1.0));
            let portrait = Rect {
                x: rect.x + (rect.w - portrait_edge) * 0.5,
                y: rect.y + 8.0,
                w: portrait_edge,
                h: portrait_edge,
            };
            tiles.push(ArtistTile {
                index,
                rect,
                portrait,
                title: Rect {
                    x: rect.x + 6.0,
                    y: portrait.bottom() + 10.0,
                    w: (rect.w - 12.0).max(0.0),
                    h: 19.0,
                },
                subtitle: Rect {
                    x: rect.x + 6.0,
                    y: portrait.bottom() + 30.0,
                    w: (rect.w - 12.0).max(0.0),
                    h: 17.0,
                },
            });
        }
    }
    let total_height = (list_y + total_rows as f32 * row_height + 24.0 - stage.y).max(0.0);
    ArtistGeometry {
        kicker,
        kicker_index,
        title,
        pill,
        pill_label,
        summary,
        divider,
        list_area,
        tiles,
        total_height,
    }
}

fn song_columns(table_width: f32, window_width: f32) -> SongColumns {
    let show_year = window_width > 1000.0;
    let number_width = if show_year { 36.0 } else { 32.0 };
    let duration_margin = 12.0 + 96.0 + 12.0;
    let album_gap = if show_year { 12.0 + 52.0 + 12.0 } else { 12.0 };
    let title_x = 12.0 + number_width + 12.0;
    let album_end = (table_width - duration_margin - 60.0 - album_gap).max(0.0);
    let album_width = ((album_end - title_x - 12.0).max(0.0)
        * if show_year { 1.4 / 3.8 } else { 1.0 / 3.0 })
    .round()
    .max(0.0);
    let album_x = (album_end - album_width).max(0.0);
    let duration_width = 60.0;
    let duration_x = (table_width - duration_margin - duration_width).max(0.0);
    let year_x = (duration_x - 12.0 - 52.0).max(0.0);
    SongColumns {
        show_year,
        number_width,
        title_x,
        album_x,
        album_width,
        year_x,
        duration_x,
        duration_width,
    }
}

fn song_love_rect(row: Rect) -> Rect {
    // `TrackRow.qml` reserves a circular 30 dp heart action before the
    // overflow button. The duration column ends 120 dp before the table edge,
    // leaving this action gutter clear.
    Rect {
        x: row.right() - 72.0,
        y: row.y + (row.h - 30.0) * 0.5,
        w: 30.0,
        h: 30.0,
    }
}

fn fold_text(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .map(|character| match character {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

fn ordered_indices(order: &[usize], len: usize) -> Vec<usize> {
    if order.is_empty() {
        (0..len).collect()
    } else {
        order.iter().copied().filter(|index| *index < len).collect()
    }
}

pub fn list_indices(model: &ViewModel<'_>) -> Vec<usize> {
    let indices: Vec<usize> = match model.ui.route {
        Route::Songs => ordered_indices(&model.library.song_order, model.library.tracks.len()),
        Route::Favorites => ordered_indices(&model.library.song_order, model.library.tracks.len())
            .into_iter()
            .filter(|index| {
                model
                    .library
                    .tracks
                    .get(*index)
                    .is_some_and(|row| row.track.love > 0)
            })
            .collect(),
        _ => Vec::new(),
    };
    let query = fold_text(model.ui.collection_filter.trim());
    if query.is_empty() {
        return indices;
    }
    indices
        .into_iter()
        .filter(|index| {
            let Some(row) = model.library.tracks.get(*index) else {
                return false;
            };
            let haystack = fold_text(&format!(
                "{} {} {} {} {}",
                row.track.title,
                row.track.album_title,
                row.track.file_name,
                row.artist_label,
                row.track.genres.join(" ")
            ));
            haystack.contains(&query)
        })
        .collect()
}

fn duration_summary(milliseconds: u64) -> String {
    let minutes = ((milliseconds as f64) / 60_000.0).round() as u64;
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {} min", minutes / 60, minutes % 60)
    }
}

fn song_summary(model: &ViewModel<'_>, indices: &[usize]) -> String {
    let count = indices.len();
    let label = if count == 1 {
        "1 canción".to_owned()
    } else {
        format!("{count} canciones")
    };
    let total_ms = indices.iter().fold(0_u64, |total, index| {
        total.saturating_add(
            model
                .library
                .tracks
                .get(*index)
                .map_or(0, |row| row.track.duration_ms),
        )
    });
    if total_ms == 0 {
        label
    } else {
        format!("{label} · {}", duration_summary(total_ms))
    }
}

fn song_geometry(model: &ViewModel<'_>) -> SongGeometry {
    let stage = model.layout.stage;
    let label = model.ui.route.label();
    // `TracksView.qml`'s display title uses -0.65 dp tracking and a 12 dp row
    // gap before the count. The estimate below is tuned to that advance so the
    // count starts at the same x as Qt instead of colliding with the heading.
    let title_width = approx_text_width(label, 28.0) + 2.7;
    let title = Rect {
        x: stage.x + 28.0,
        y: stage.y + 7.4,
        w: title_width + 10.0,
        h: 34.0,
    };
    let play_button = Rect {
        x: stage.x + 28.0,
        y: stage.y + 56.0,
        w: action_button_width("Reproducir"),
        h: 34.0,
    };
    let shuffle_button = Rect {
        x: play_button.right() + 8.0,
        y: play_button.y,
        w: action_button_width("Aleatorio"),
        h: 34.0,
    };
    let table_header = Rect {
        x: stage.x + 20.0,
        y: stage.y + 104.0,
        w: (stage.w - 40.0).max(0.0),
        h: TABLE_HEADER_HEIGHT,
    };
    let filter_x = shuffle_button.right() + 12.0;
    let filter_field = Rect {
        x: filter_x,
        y: play_button.y,
        w: ((table_header.right() - 8.0) - filter_x).clamp(0.0, 360.0),
        h: 34.0,
    };
    let indices = list_indices(model);
    let summary_text = song_summary(model, &indices);
    let summary = Rect {
        x: title.x + title_width + 12.0,
        y: stage.y + 24.0,
        w: (stage.right() - (title.x + title_width + 12.0) - 20.0).max(0.0),
        h: 24.0,
    };
    let list_y = table_header.bottom() + 8.0;
    let list_area = Rect {
        x: table_header.x,
        y: list_y,
        w: table_header.w,
        h: (stage.bottom() - list_y).max(0.0),
    };
    let columns = song_columns(table_header.w, model.layout.width);
    let scroll = model.scroll.stage.max(0.0);
    let first_row = ((scroll / SONG_ROW_HEIGHT).floor() as usize).min(indices.len());
    let visible_rows = (list_area.h / SONG_ROW_HEIGHT).ceil() as usize + 2;
    let mut rows = Vec::new();
    for (row, library_index) in indices
        .iter()
        .copied()
        .enumerate()
        .skip(first_row)
        .take(visible_rows)
    {
        rows.push((
            row + 1,
            library_index,
            Rect {
                x: list_area.x,
                y: list_y + row as f32 * SONG_ROW_HEIGHT - scroll,
                w: list_area.w,
                h: SONG_ROW_HEIGHT,
            },
        ));
    }
    let total_height = (list_y + indices.len() as f32 * SONG_ROW_HEIGHT + 16.0 - stage.y).max(0.0);
    SongGeometry {
        title,
        summary,
        summary_text,
        play_button,
        shuffle_button,
        filter_field,
        table_header,
        list_area,
        columns,
        rows,
        total_height,
    }
}

fn grid_count(library: &LibraryData, folders: bool) -> usize {
    if folders {
        library.folders.len()
    } else {
        library.genres.len()
    }
}

fn card_grid_geometry(model: &ViewModel<'_>, folders: bool) -> CardGridGeometry {
    let stage = model.layout.stage;
    let label = model.ui.route.label();
    let count = grid_count(model.library, folders);
    let header = header_geometry(
        stage,
        stage.x + 24.0,
        (stage.w - 48.0).max(0.0),
        label,
        28.0,
        count,
    );
    let list_y = stage.y + 77.0;
    let list_area = Rect {
        x: stage.x + 24.0,
        y: list_y,
        w: (stage.w - 46.0).max(0.0),
        h: (stage.bottom() - list_y).max(0.0),
    };
    let gap = 18.0;
    let columns = ((list_area.w / (154.0 + gap)).floor() as usize).clamp(2, 8);
    let cell_w = list_area.w / columns as f32;
    let card_w = (cell_w - gap - 14.0).max(0.0);
    let card_h = card_w + 54.0;
    let cell_h = (cell_w - gap + ALBUM_CELL_EXTRA).max(1.0);
    let total_rows = count.div_ceil(columns.max(1));
    let scroll = model.scroll.stage.max(0.0);
    let first_row = ((scroll / cell_h).floor() as usize).min(total_rows);
    let visible_rows = (list_area.h / cell_h).ceil() as usize + 2;
    let last_row = (first_row + visible_rows).min(total_rows);
    let mut cells = Vec::new();
    for row in first_row..last_row {
        for column in 0..columns {
            let index = row * columns + column;
            if index >= count {
                break;
            }
            cells.push((
                index,
                Rect {
                    x: list_area.x + column as f32 * cell_w + 7.0,
                    y: list_area.y + row as f32 * cell_h + 7.0 - scroll,
                    w: card_w,
                    h: card_h,
                },
            ));
        }
    }
    let total_height = (list_y + total_rows as f32 * cell_h + 24.0 - stage.y).max(0.0);
    CardGridGeometry {
        header,
        list_area,
        cells,
        card_w,
        total_height,
    }
}

fn playlist_geometry(model: &ViewModel<'_>) -> PlaylistGeometry {
    let stage = model.layout.stage;
    let pane_width = if stage.w < 760.0 {
        (stage.w * 0.34).round().clamp(220.0, stage.w.max(0.0))
    } else {
        272.0_f32.min(stage.w.max(0.0))
    };
    let pane = Rect {
        x: stage.x,
        y: stage.y,
        w: pane_width,
        h: stage.h,
    };
    let title = title_rect(pane.x + 16.0, stage.y + 18.0, "Listas locales", 24.0);
    let header = HeaderGeometry {
        title,
        meta: Rect {
            x: title.x + approx_text_width("Listas locales", 24.0) + 8.0,
            y: stage.y + 27.0,
            w: 40.0,
            h: 20.0,
        },
        divider: Rect {
            x: pane.x + 16.0,
            y: stage.y + 62.0,
            w: (pane.w - 32.0).max(0.0),
            h: 1.0,
        },
    };
    let list_y = header.divider.bottom() + 8.0;
    let list_area = Rect {
        x: pane.x + 10.0,
        y: list_y,
        w: (pane.w - 20.0).max(0.0),
        h: (stage.bottom() - list_y).max(0.0),
    };
    let count = model.library.playlists.len();
    let scroll = model.scroll.stage.max(0.0);
    let first_row = ((scroll / PLAYLIST_ROW_HEIGHT).floor() as usize).min(count);
    let visible_rows = (list_area.h / PLAYLIST_ROW_HEIGHT).ceil() as usize + 2;
    let mut rows = Vec::new();
    for index in first_row..(first_row + visible_rows).min(count) {
        rows.push((
            index,
            Rect {
                x: list_area.x,
                y: list_y + index as f32 * PLAYLIST_ROW_HEIGHT - scroll,
                w: list_area.w,
                h: PLAYLIST_ROW_HEIGHT,
            },
        ));
    }
    let total_height = (list_y + count as f32 * PLAYLIST_ROW_HEIGHT + 16.0 - stage.y).max(0.0);
    PlaylistGeometry {
        stage,
        pane,
        header,
        list_area,
        rows,
        total_height,
    }
}

fn geometry(model: &ViewModel<'_>) -> CollectionGeometry {
    match model.ui.route {
        Route::Albums => CollectionGeometry::Albums(album_geometry(model)),
        Route::Artists => CollectionGeometry::Artists(artist_geometry(model)),
        Route::Songs | Route::Favorites => CollectionGeometry::Songs(song_geometry(model)),
        Route::Playlists => CollectionGeometry::Playlists(playlist_geometry(model)),
        Route::Genres => CollectionGeometry::Grid(card_grid_geometry(model, false)),
        Route::Folders => CollectionGeometry::Grid(card_grid_geometry(model, true)),
        _ => CollectionGeometry::Grid(card_grid_geometry(model, false)),
    }
}

pub fn content_height(model: &ViewModel<'_>) -> f32 {
    match geometry(model) {
        CollectionGeometry::Albums(geometry) => geometry.total_height,
        CollectionGeometry::Artists(geometry) => geometry.total_height,
        CollectionGeometry::Songs(geometry) => geometry.total_height,
        CollectionGeometry::Grid(geometry) => geometry.total_height,
        CollectionGeometry::Playlists(geometry) => geometry.total_height,
    }
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    match geometry(model) {
        CollectionGeometry::Albums(geometry) => {
            if !geometry.stage.contains(x, y) {
                return None;
            }
            if geometry.play_button.contains(x, y) {
                return geometry.selected.map(ControlId::CollectionAlbum);
            }
            if geometry.shuffle_button.contains(x, y) {
                return geometry.selected.map(ControlId::AlbumShuffle);
            }
            if geometry.track_list.contains(x, y) {
                for (track_index, rect) in &geometry.track_rows {
                    if rect.contains(x, y) {
                        return Some(ControlId::ContentTrack(*track_index));
                    }
                }
            }
            if geometry.grid_area.contains(x, y) {
                for (index, rect) in &geometry.cells {
                    if rect.contains(x, y) {
                        let cover_bottom = rect.y + geometry.card_w;
                        let play_button = Rect {
                            x: rect.right() - 46.0,
                            y: cover_bottom - 46.0,
                            w: 38.0,
                            h: 38.0,
                        };
                        if play_button.contains(x, y) {
                            return Some(ControlId::CollectionAlbum(*index));
                        }
                        return Some(ControlId::SelectAlbum(*index));
                    }
                }
            }
            None
        }
        CollectionGeometry::Artists(geometry) => {
            if !geometry.list_area.contains(x, y) {
                return None;
            }
            for tile in &geometry.tiles {
                if tile.rect.contains(x, y) {
                    return Some(ControlId::CollectionArtist(tile.index));
                }
            }
            None
        }
        CollectionGeometry::Songs(geometry) => {
            if geometry.filter_field.contains(x, y) {
                return Some(ControlId::CollectionFilter);
            }
            if geometry.play_button.contains(x, y) {
                return Some(ControlId::CollectionPlay(false));
            }
            if geometry.shuffle_button.contains(x, y) {
                return Some(ControlId::CollectionPlay(true));
            }
            if !geometry.list_area.contains(x, y) {
                return None;
            }
            for (_, index, rect) in geometry.rows {
                if !rect.contains(x, y) {
                    continue;
                }
                let row = model.library.tracks.get(index);
                let current = row.is_some_and(|row| model.player.track_id == Some(row.track.id));
                let loved = row.is_some_and(|row| row.track.love > 0);
                if (current || loved || model.hover == Some(ControlId::ContentTrack(index)))
                    && song_love_rect(rect).contains(x, y)
                {
                    return Some(ControlId::ContentHeart(index));
                }
                return Some(ControlId::ContentTrack(index));
            }
            None
        }
        CollectionGeometry::Grid(geometry) => {
            if !geometry.list_area.contains(x, y) {
                return None;
            }
            let folders = model.ui.route == Route::Folders;
            geometry.cells.into_iter().find_map(|(index, rect)| {
                rect.contains(x, y).then_some(if folders {
                    ControlId::CollectionFolder(index)
                } else {
                    ControlId::CollectionGenre(index)
                })
            })
        }
        CollectionGeometry::Playlists(geometry) => {
            if !geometry.list_area.contains(x, y) {
                return None;
            }
            geometry.rows.into_iter().find_map(|(index, rect)| {
                rect.contains(x, y)
                    .then_some(ControlId::CollectionPlaylist(index))
            })
        }
    }
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let stage = model.layout.stage;
    let geometry = geometry(model);
    let clip_top = if matches!(&geometry, CollectionGeometry::Artists(_)) {
        stage.y - ARTIST_HEADER_CLIP_LIFT
    } else {
        stage.y
    };
    renderer.push_clip(
        stage.x,
        clip_top,
        stage.w,
        (stage.bottom() - clip_top).max(0.0),
    );
    match geometry {
        CollectionGeometry::Albums(geometry) => {
            draw_albums(renderer, model, &geometry, covers);
        }
        CollectionGeometry::Artists(geometry) => {
            draw_artists(renderer, model, &geometry, covers);
        }
        CollectionGeometry::Songs(geometry) => {
            draw_songs(renderer, model, &geometry, covers);
        }
        CollectionGeometry::Grid(geometry) => {
            draw_card_grid(renderer, model, &geometry, covers);
        }
        CollectionGeometry::Playlists(geometry) => {
            draw_playlists(renderer, model, &geometry);
        }
    }
    renderer.pop_clip();
}

fn draw_header(
    renderer: &mut Renderer,
    theme: &Theme,
    header: &HeaderGeometry,
    label: &str,
    count: usize,
    tracking: f32,
) {
    text_face_tracked(
        renderer,
        label,
        header.title,
        28.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
        tracking,
    );
    text_face(
        renderer,
        &count.to_string(),
        header.meta,
        16.0,
        Weight::Normal,
        FontFace::Editorial,
        Align::Left,
        theme.muted,
    );
    renderer.draw_rect(
        header.divider.x,
        header.divider.y,
        header.divider.w,
        header.divider.h,
        0.0,
        theme.glass_border,
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActionButtonKind {
    Collection,
    AlbumDetail,
}

#[allow(clippy::too_many_arguments)]
fn draw_action_button(
    renderer: &mut Renderer,
    theme: &Theme,
    rect: Rect,
    label: &str,
    glyph: &str,
    primary: bool,
    hovered: bool,
    kind: ActionButtonKind,
) {
    // `ActionButton.qml` (collection toolbars) uses the raw accent and a 13 dp
    // caption. `AlbumsView.qml`'s AlbumAction instead uses vividAccent and a
    // 12 dp caption, which is why its neutral fallback becomes white.
    let (accent, caption_size, icon_size, caption_weight) = match kind {
        ActionButtonKind::Collection => (theme.accent, 13.0, 14.0, Weight::SemiBold),
        ActionButtonKind::AlbumDetail => (
            vivid_accent(theme.accent, theme.dark),
            12.0,
            13.0,
            Weight::SemiBold,
        ),
    };
    let fill = if primary {
        if hovered && kind == ActionButtonKind::Collection {
            accent.lerp(crate::theme::Color::WHITE, 0.07)
        } else {
            accent
        }
    } else if hovered {
        theme.glass_card_hover
    } else {
        theme.glass_card
    };
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_SM, fill);
    border(
        renderer,
        rect,
        RADIUS_SM,
        if primary {
            theme.glass_highlight_soft
        } else {
            theme.glass_border_strong
        },
    );
    let ink = if primary {
        readable_ink(fill)
    } else {
        theme.text
    };
    let caption_width =
        renderer.measure_text_width(label, caption_size, caption_weight, FontFace::Ui);
    let row_width = icon_size + 6.0 + caption_width;
    let row_x = rect.x + ((rect.w - row_width) * 0.5).max(0.0);
    icon(
        renderer,
        glyph,
        Rect {
            x: row_x,
            y: rect.y + (rect.h - icon_size) * 0.5,
            w: icon_size,
            h: icon_size,
        },
        ink,
    );
    text_centered(
        renderer,
        label,
        Rect {
            x: row_x + icon_size + 6.0,
            y: rect.y,
            w: caption_width.max(1.0),
            h: rect.h,
        },
        caption_size,
        caption_weight,
        Align::Left,
        ink,
    );
}

fn draw_albums(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &AlbumGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    renderer.push_clip(
        geometry.collection.x,
        geometry.collection.y,
        geometry.collection.w,
        geometry.collection.h,
    );
    draw_header(
        renderer,
        theme,
        &geometry.header,
        "Álbumes",
        model.library.albums.len(),
        -0.65,
    );
    if model.library.albums.is_empty() {
        draw_empty_state(
            renderer,
            theme,
            geometry.collection,
            icons::ALBUM,
            if model.loading {
                "Cargando biblioteca…"
            } else {
                "Todavía no hay álbumes"
            },
            if model.loading {
                ""
            } else {
                "Agrega una carpeta de música para explorar tus álbumes."
            },
        );
    } else {
        renderer.push_clip(
            geometry.grid_area.x,
            geometry.grid_area.y,
            geometry.grid_area.w,
            geometry.grid_area.h,
        );
        for (index, rect) in &geometry.cells {
            let Some(album) = model.library.albums.get(*index) else {
                continue;
            };
            let selected = geometry.selected == Some(*index);
            let hovered = matches!(
                model.hover,
                Some(ControlId::SelectAlbum(hovered_index))
                    | Some(ControlId::CollectionAlbum(hovered_index))
                    if hovered_index == *index
            );
            let outer = rect.inset(-8.0);
            if selected {
                renderer.draw_rect(
                    outer.x,
                    outer.y,
                    outer.w,
                    outer.h,
                    RADIUS_LG,
                    theme.accent_soft,
                );
                border(renderer, outer, RADIUS_LG, theme.accent_ring);
            } else if hovered {
                renderer.draw_rect(
                    outer.x,
                    outer.y,
                    outer.w,
                    outer.h,
                    RADIUS_LG,
                    theme.glass_card_hover,
                );
                border(renderer, outer, RADIUS_LG, theme.glass_border);
            }
            let cover = Rect {
                x: rect.x,
                y: rect.y,
                w: geometry.card_w,
                h: geometry.card_w,
            };
            draw_cover(
                renderer,
                model,
                covers,
                album.artwork_path.as_deref(),
                cover,
                COVER_RADIUS,
            );
            let playing_album = model.player.track_id.is_some_and(|track_id| {
                album.track_indices.iter().any(|track_index| {
                    model
                        .library
                        .tracks
                        .get(*track_index)
                        .is_some_and(|row| row.track.id == track_id)
                })
            });
            if playing_album {
                draw_album_playing_badge(renderer, model, cover);
            }
            if hovered {
                let play_button = Rect {
                    x: cover.right() - 46.0,
                    y: cover.bottom() - 46.0,
                    w: 38.0,
                    h: 38.0,
                };
                let accent = vivid_accent(theme.accent, theme.dark);
                renderer.draw_rect(
                    play_button.x,
                    play_button.y,
                    play_button.w,
                    play_button.h,
                    play_button.w * 0.5,
                    accent,
                );
                icon(
                    renderer,
                    icons::PLAY,
                    Rect {
                        x: play_button.x + 11.0,
                        y: play_button.y + 11.0,
                        w: 16.0,
                        h: 16.0,
                    },
                    readable_ink(accent),
                );
            }
            let title = ellipsis(&album.title, 34);
            text(
                renderer,
                &title,
                Rect {
                    x: cover.x,
                    y: cover.bottom() + 10.0,
                    w: geometry.card_w.max(0.0),
                    h: 20.0,
                },
                14.0,
                Weight::Numeric(650),
                Align::Left,
                theme.text,
            );
            let artist = if album.artist.trim().is_empty() {
                "Artista desconocido"
            } else {
                album.artist.as_str()
            };
            text(
                renderer,
                &ellipsis(artist, 34),
                Rect {
                    x: cover.x,
                    y: cover.bottom() + 31.0,
                    w: geometry.card_w.max(0.0),
                    h: 18.0,
                },
                12.0,
                Weight::Normal,
                Align::Left,
                theme.text_secondary,
            );
        }
        renderer.pop_clip();
    }
    renderer.pop_clip();
    draw_album_detail(renderer, model, geometry, covers);
}

fn draw_album_detail(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &AlbumGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let detail = geometry.detail;
    let background = accent_wash(
        theme.side,
        theme.ambient,
        if theme.dark { 0.22 } else { 0.14 },
        0.92,
    );
    renderer.draw_rect(detail.x, detail.y, detail.w, detail.h, 0.0, background);
    renderer.draw_rect(detail.x, detail.y, 1.0, detail.h, 0.0, theme.glass_border);
    let Some(album) = geometry
        .selected
        .and_then(|index| model.library.albums.get(index))
    else {
        text(
            renderer,
            "Elige un álbum para ver sus canciones.",
            Rect {
                x: detail.x + 20.0,
                y: detail.y + detail.h * 0.5 - 12.0,
                w: (detail.w - 40.0).max(0.0),
                h: 24.0,
            },
            13.0,
            Weight::Normal,
            Align::Center,
            theme.muted,
        );
        return;
    };
    let sleeve = geometry.hero_sleeve;
    renderer.draw_rect(
        sleeve.x + 6.0,
        sleeve.y + 7.0,
        sleeve.w,
        sleeve.h,
        RADIUS_SM,
        theme.accent_glow,
    );
    draw_cover(
        renderer,
        model,
        covers,
        album.artwork_path.as_deref(),
        sleeve,
        RADIUS_SM,
    );
    border(renderer, sleeve, RADIUS_SM, theme.glass_border_strong);
    let meta = geometry.hero_meta;
    text_face_tracked(
        renderer,
        &ellipsis(&album.title, 26),
        Rect {
            x: meta.x,
            y: meta.y,
            w: meta.w,
            h: 28.0,
        },
        21.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.48,
    );
    let artist = if album.artist.trim().is_empty() {
        "Artista desconocido"
    } else {
        album.artist.as_str()
    };
    text(
        renderer,
        &ellipsis(artist, 28),
        Rect {
            x: meta.x,
            y: meta.y + 33.0,
            w: meta.w,
            h: 19.0,
        },
        13.0,
        Weight::Medium,
        Align::Left,
        theme.text_secondary,
    );
    let total_ms = album.track_indices.iter().fold(0_u64, |total, index| {
        total.saturating_add(
            model
                .library
                .tracks
                .get(*index)
                .map_or(0, |row| row.track.duration_ms),
        )
    });
    let mut parts = Vec::new();
    if album.year > 0 {
        parts.push(album.year.to_string());
    }
    parts.push(if album.track_indices.len() == 1 {
        "1 canción".to_owned()
    } else {
        format!("{} canciones", album.track_indices.len())
    });
    if total_ms > 0 {
        parts.push(format_duration(total_ms));
    }
    let meta_label = parts.join(" · ").to_uppercase();
    text_face_tracked(
        renderer,
        &meta_label,
        Rect {
            x: meta.x,
            y: meta.y + 56.0,
            w: meta.w,
            h: 17.0,
        },
        11.0,
        Weight::SemiBold,
        FontFace::Mono,
        Align::Left,
        theme.muted,
        0.7,
    );
    let selected_index = geometry.selected.unwrap_or(0);
    draw_action_button(
        renderer,
        theme,
        geometry.play_button,
        "Reproducir",
        icons::PLAY,
        true,
        model.hover == Some(ControlId::CollectionAlbum(selected_index)),
        ActionButtonKind::AlbumDetail,
    );
    draw_action_button(
        renderer,
        theme,
        geometry.shuffle_button,
        "Aleatorio",
        icons::SHUFFLE,
        false,
        model.hover == Some(ControlId::AlbumShuffle(selected_index)),
        ActionButtonKind::AlbumDetail,
    );
    renderer.draw_rect(
        geometry.detail_divider.x,
        geometry.detail_divider.y,
        geometry.detail_divider.w,
        1.0,
        0.0,
        theme.glass_border,
    );
    renderer.push_clip(
        geometry.track_list.x,
        geometry.track_list.y,
        geometry.track_list.w,
        geometry.track_list.h,
    );
    for (track_index, rect) in &geometry.track_rows {
        let Some(row) = model.library.tracks.get(*track_index) else {
            continue;
        };
        let current = model.player.track_id == Some(row.track.id);
        let hovered = model.hover == Some(ControlId::ContentTrack(*track_index));
        if current {
            renderer.draw_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                RADIUS_SM,
                theme
                    .accent
                    .with_alpha(if theme.dark { 0.11 } else { 0.09 }),
            );
        } else if hovered {
            renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_SM, theme.hover);
        }
        let marker = Rect {
            x: rect.x + 10.0,
            y: rect.y + (rect.h - 18.0) * 0.5,
            w: 22.0,
            h: 18.0,
        };
        if current {
            draw_equalizer_bars(renderer, model, marker, theme.accent);
        } else if row.track.track_number > 0 {
            text_face_centered(
                renderer,
                &row.track.track_number.to_string(),
                marker,
                13.0,
                Weight::Normal,
                FontFace::Mono,
                Align::Center,
                theme.muted,
            );
        }
        let artist_differs = row.artist_label.trim() != album.artist.trim();
        let title_color = if current {
            vivid_accent(theme.accent, theme.dark)
        } else {
            theme.text
        };
        let title_y = if artist_differs {
            rect.y + 8.0
        } else {
            rect.y + (rect.h - 20.0) * 0.5
        };
        text(
            renderer,
            &ellipsis(&row.track.title, 44),
            Rect {
                x: rect.x + 56.0,
                y: title_y,
                w: (rect.w - 56.0 - 78.0).max(0.0),
                h: 20.0,
            },
            14.0,
            Weight::SemiBold,
            Align::Left,
            title_color,
        );
        if artist_differs {
            text(
                renderer,
                &ellipsis(&row.artist_label, 40),
                Rect {
                    x: rect.x + 56.0,
                    y: rect.y + 28.0,
                    w: (rect.w - 56.0 - 78.0).max(0.0),
                    h: 18.0,
                },
                12.0,
                Weight::Normal,
                Align::Left,
                theme.text_secondary,
            );
        }
        if row.track.love > 0 {
            icon(
                renderer,
                icons::HEART_FILLED,
                Rect {
                    x: rect.right() - 76.0,
                    y: rect.y + (rect.h - 16.0) * 0.5,
                    w: 16.0,
                    h: 16.0,
                },
                theme.love,
            );
        }
        text_face_centered(
            renderer,
            &format_duration(row.track.duration_ms),
            Rect {
                x: rect.right() - 68.0,
                y: rect.y,
                w: 52.0,
                h: rect.h,
            },
            12.0,
            Weight::Normal,
            FontFace::Mono,
            Align::Right,
            theme.muted,
        );
    }
    renderer.pop_clip();
}

fn draw_album_playing_badge(renderer: &mut Renderer, model: &ViewModel<'_>, cover: Rect) {
    let badge = Rect {
        x: cover.x + 8.0,
        y: cover.y + 8.0,
        w: 32.0,
        h: 22.0,
    };
    renderer.draw_rect(
        badge.x,
        badge.y,
        badge.w,
        badge.h,
        5.0,
        model.theme.bg.with_alpha(0.8),
    );
    border(renderer, badge, 5.0, model.theme.border_strong);
    let middle = Rect {
        x: badge.x + (badge.w - 13.0) * 0.5,
        y: badge.y + 5.0,
        w: 13.0,
        h: 12.0,
    };
    draw_equalizer_bars(renderer, model, middle, model.theme.accent);
}

fn draw_equalizer_bars(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    bounds: Rect,
    color: crate::theme::Color,
) {
    let live = model.player.playing;
    let levels = if live {
        [
            model.progress.meters.level_low,
            model.progress.meters.level_mid,
            model.progress.meters.level_high,
        ]
    } else {
        [0.35, 0.62, 0.44]
    };
    let bar_width = 2.5;
    let gap = 2.0;
    let total_width = bar_width * 3.0 + gap * 2.0;
    let start_x = bounds.x + (bounds.w - total_width) * 0.5;
    for (index, level) in levels.into_iter().enumerate() {
        let scale = if level.is_finite() {
            level.clamp(0.24, 1.0)
        } else {
            0.24
        };
        let height = bounds.h * scale;
        renderer.draw_rect(
            start_x + index as f32 * (bar_width + gap),
            bounds.bottom() - height,
            bar_width,
            height,
            1.25,
            if live {
                vivid_accent(color, model.theme.dark)
            } else {
                model.theme.muted
            },
        );
    }
}

fn draw_artists(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &ArtistGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    text_tracked(
        renderer,
        "TU MÚSICA",
        geometry.kicker,
        10.0,
        Weight::Bold,
        Align::Left,
        theme.text_secondary,
        1.8,
    );
    text_face(
        renderer,
        "02",
        geometry.kicker_index,
        12.0,
        Weight::Normal,
        FontFace::Editorial,
        Align::Left,
        theme.muted,
    );
    let title_size = if model.layout.stage.w <= 560.0 {
        28.0
    } else {
        34.0
    };
    text_face_tracked(
        renderer,
        "Artistas",
        geometry.title,
        title_size,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.8,
    );
    renderer.draw_rect(
        geometry.pill.x,
        geometry.pill.y,
        geometry.pill.w,
        geometry.pill.h,
        geometry.pill.h * 0.5,
        theme.glass_card,
    );
    border(
        renderer,
        geometry.pill,
        geometry.pill.h * 0.5,
        theme.glass_border,
    );
    text_centered(
        renderer,
        &geometry.pill_label,
        geometry.pill,
        12.0,
        Weight::Medium,
        Align::Center,
        theme.text_secondary,
    );
    let albums_label = if model.library.album_count() == 1 {
        "1 álbum".to_owned()
    } else {
        format!("{} álbumes", model.library.album_count())
    };
    let songs_label = if model.library.track_count() == 1 {
        "1 canción".to_owned()
    } else {
        format!("{} canciones", model.library.track_count())
    };
    text(
        renderer,
        &format!("{albums_label}  ·  {songs_label}"),
        geometry.summary,
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    renderer.draw_rect(
        geometry.divider.x,
        geometry.divider.y,
        geometry.divider.w,
        1.0,
        0.0,
        theme.border,
    );
    if model.library.artists.is_empty() {
        draw_empty_state(
            renderer,
            theme,
            geometry.list_area,
            icons::ARTISTS,
            if model.loading {
                "Cargando biblioteca…"
            } else {
                "Todavía no hay artistas"
            },
            if model.loading {
                ""
            } else {
                "Agrega una carpeta de música para explorar tus artistas."
            },
        );
        return;
    }
    renderer.push_clip(
        geometry.list_area.x,
        geometry.list_area.y,
        geometry.list_area.w,
        geometry.list_area.h,
    );
    for tile in &geometry.tiles {
        let Some(artist) = model.library.artists.get(tile.index) else {
            continue;
        };
        let hovered = model.hover == Some(ControlId::CollectionArtist(tile.index));
        if hovered {
            renderer.draw_rect(
                tile.rect.x,
                tile.rect.y,
                tile.rect.w,
                tile.rect.h,
                RADIUS_MD,
                theme.glass_card_hover,
            );
            border(renderer, tile.rect, RADIUS_MD, theme.glass_border);
        }
        draw_artist_portrait(
            renderer,
            model,
            covers,
            &artist.name,
            artist.artwork_path.as_deref(),
            tile.portrait,
        );
        text(
            renderer,
            &ellipsis(&artist.name, 26),
            tile.title,
            13.0,
            Weight::Bold,
            Align::Center,
            theme.text,
        );
        let songs = if artist.track_indices.len() == 1 {
            "1 canción".to_owned()
        } else {
            format!("{} canciones", artist.track_indices.len())
        };
        text(
            renderer,
            &songs,
            tile.subtitle,
            12.0,
            Weight::Normal,
            Align::Center,
            theme.muted,
        );
    }
    renderer.pop_clip();
}

fn draw_artist_portrait(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    name: &str,
    path: Option<&str>,
    rect: Rect,
) {
    let theme = model.theme;
    if let Some(id) = draw_cover_texture(model, covers, path, rect) {
        renderer.draw_rounded_texture(id, rect.x, rect.y, rect.w, rect.h, rect.w * 0.5);
        border(
            renderer,
            rect,
            rect.w * 0.5,
            if theme.dark {
                crate::theme::Color::WHITE.with_alpha(0.10)
            } else {
                crate::theme::Color::BLACK.with_alpha(0.08)
            },
        );
        return;
    }
    let hash = name.to_lowercase().chars().fold(0_u32, |hash, character| {
        (hash.wrapping_mul(31).wrapping_add(character as u32)) % 360
    });
    let hue = hash as f32 / 360.0;
    let top = if theme.dark {
        hsl_color(hue, 0.44, 0.25)
    } else {
        hsl_color(hue, 0.38, 0.84)
    };
    let bottom = if theme.dark {
        hsl_color((hue + 0.08).rem_euclid(1.0), 0.36, 0.14)
    } else {
        hsl_color((hue + 0.08).rem_euclid(1.0), 0.30, 0.73)
    };
    renderer.draw_gradient_v(rect.x, rect.y, rect.w, rect.h, rect.w * 0.5, top, bottom);
    let initial = name
        .trim()
        .chars()
        .next()
        .map(|character| character.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "#".to_owned());
    text_face_centered(
        renderer,
        &initial,
        rect,
        (rect.w * 0.34).round().max(17.0),
        Weight::Bold,
        FontFace::Display,
        Align::Center,
        theme.text,
    );
    border(
        renderer,
        rect,
        rect.w * 0.5,
        if theme.dark {
            crate::theme::Color::WHITE.with_alpha(0.10)
        } else {
            crate::theme::Color::BLACK.with_alpha(0.08)
        },
    );
}

fn draw_songs(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &SongGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    text_face_tracked(
        renderer,
        model.ui.route.label(),
        geometry.title,
        28.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.65,
    );
    text(
        renderer,
        &geometry.summary_text,
        geometry.summary,
        13.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    draw_action_button(
        renderer,
        theme,
        geometry.play_button,
        "Reproducir",
        icons::PLAY,
        true,
        model.hover == Some(ControlId::CollectionPlay(false)),
        ActionButtonKind::Collection,
    );
    draw_action_button(
        renderer,
        theme,
        geometry.shuffle_button,
        "Aleatorio",
        icons::SHUFFLE,
        false,
        model.hover == Some(ControlId::CollectionPlay(true)),
        ActionButtonKind::Collection,
    );
    let filter = geometry.filter_field;
    renderer.draw_rect(
        filter.x,
        filter.y,
        filter.w,
        filter.h,
        17.0,
        theme.glass_input,
    );
    border(renderer, filter, 17.0, theme.glass_border_strong);
    icon(
        renderer,
        icons::SEARCH,
        Rect {
            x: filter.x + 15.0,
            y: filter.y + 10.0,
            w: 14.0,
            h: 14.0,
        },
        theme.muted,
    );
    let filter_empty = model.ui.collection_filter.is_empty();
    let filter_text = if filter_empty {
        "Buscar en estas canciones"
    } else {
        model.ui.collection_filter.as_str()
    };
    text(
        renderer,
        &ellipsis(filter_text, 48),
        Rect {
            x: filter.x + 38.0,
            y: filter.y + 8.0,
            w: (filter.w - 52.0).max(0.0),
            h: 18.0,
        },
        13.0,
        Weight::Normal,
        Align::Left,
        if filter_empty {
            theme.muted
        } else {
            theme.text
        },
    );
    let table = geometry.table_header;
    renderer.draw_rect(
        table.x,
        table.y,
        table.w,
        table.h,
        RADIUS_MD,
        theme.glass_card,
    );
    border(renderer, table, RADIUS_MD, theme.glass_border);
    let columns = geometry.columns;
    let header_height = table.h;
    text_face_centered(
        renderer,
        "#",
        Rect {
            x: table.x + 12.0,
            y: table.y,
            w: columns.number_width,
            h: header_height,
        },
        11.0,
        Weight::Normal,
        FontFace::Mono,
        Align::Right,
        theme.muted,
    );
    let title_header = Rect {
        x: table.x + columns.title_x,
        y: table.y,
        w: 72.0,
        h: header_height,
    };
    text_centered(
        renderer,
        "Título",
        title_header,
        11.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        "^",
        Rect {
            x: title_header.x + approx_text_width("Título", 11.0) + 6.0,
            y: title_header.y,
            w: 12.0,
            h: header_height,
        },
        11.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        "Álbum",
        Rect {
            x: table.x + columns.album_x,
            y: table.y,
            w: columns.album_width.max(48.0),
            h: header_height,
        },
        11.0,
        Weight::SemiBold,
        Align::Left,
        theme.muted,
    );
    if columns.show_year {
        text_centered(
            renderer,
            "Año",
            Rect {
                x: table.x + columns.year_x,
                y: table.y,
                w: 52.0,
                h: header_height,
            },
            11.0,
            Weight::SemiBold,
            Align::Right,
            theme.muted,
        );
    }
    text_centered(
        renderer,
        "Duración",
        Rect {
            x: table.x + columns.duration_x,
            y: table.y,
            w: columns.duration_width,
            h: header_height,
        },
        11.0,
        Weight::SemiBold,
        Align::Right,
        theme.muted,
    );
    if geometry.rows.is_empty() {
        let filtered = !model.ui.collection_filter.trim().is_empty();
        draw_empty_state(
            renderer,
            theme,
            geometry.list_area,
            if model.ui.route == Route::Favorites {
                icons::HEART
            } else {
                icons::MUSIC
            },
            if model.loading {
                "Cargando biblioteca…"
            } else if filtered {
                "No se encontraron canciones"
            } else {
                "No hay canciones en tu biblioteca"
            },
            if model.loading {
                ""
            } else if filtered {
                "Prueba con otro título, artista, álbum o género."
            } else {
                "Añade una carpeta con canciones de tu equipo."
            },
        );
        return;
    }
    renderer.push_clip(
        geometry.list_area.x,
        geometry.list_area.y,
        geometry.list_area.w,
        geometry.list_area.h,
    );
    for (row_number, library_index, rect) in &geometry.rows {
        let Some(row) = model.library.tracks.get(*library_index) else {
            continue;
        };
        let current = model.player.track_id == Some(row.track.id);
        let hovered = matches!(
            model.hover,
            Some(ControlId::ContentTrack(index) | ControlId::ContentHeart(index))
                if index == *library_index
        );
        if current {
            renderer.draw_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                RADIUS_SM,
                theme
                    .accent
                    .with_alpha(if theme.dark { 0.11 } else { 0.09 }),
            );
        } else if hovered {
            renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_SM, theme.hover);
        }
        let marker = Rect {
            x: rect.x + 12.0,
            y: rect.y,
            w: columns.number_width,
            h: rect.h,
        };
        if current {
            draw_equalizer_bars(
                renderer,
                model,
                Rect {
                    x: marker.x + (marker.w - 12.0) * 0.5,
                    y: rect.y + (rect.h - 14.0) * 0.5,
                    w: 12.0,
                    h: 14.0,
                },
                theme.accent,
            );
        } else {
            text_face_centered(
                renderer,
                &row_number.to_string(),
                marker,
                14.0,
                Weight::Normal,
                FontFace::Editorial,
                Align::Right,
                theme.muted,
            );
        }
        let cover = Rect {
            x: rect.x + (12.0 + columns.number_width + 12.0),
            y: rect.y + (SONG_ROW_HEIGHT - 36.0) * 0.5,
            w: 36.0,
            h: 36.0,
        };
        draw_cover(
            renderer,
            model,
            covers,
            row.artwork_path.as_deref(),
            cover,
            6.0,
        );
        if hovered {
            renderer.draw_rect(
                cover.x,
                cover.y,
                cover.w,
                cover.h,
                6.0,
                theme.bg.with_alpha(0.55),
            );
            icon(
                renderer,
                icons::PLAY,
                Rect {
                    x: cover.x + 10.0,
                    y: cover.y + 10.0,
                    w: 16.0,
                    h: 16.0,
                },
                theme.text,
            );
        }
        let text_x = cover.right() + 12.0;
        let text_w = (rect.x + columns.album_x - 12.0 - text_x).max(0.0);
        let title_color = if current {
            theme.accent_ink
        } else {
            theme.text
        };
        text(
            renderer,
            &ellipsis(&row.track.title, 48),
            Rect {
                x: text_x,
                y: rect.y + 10.0,
                w: text_w,
                h: 20.0,
            },
            14.0,
            Weight::SemiBold,
            Align::Left,
            title_color,
        );
        text(
            renderer,
            &ellipsis(&row.artist_label, 42),
            Rect {
                x: text_x,
                y: rect.y + 30.0,
                w: text_w,
                h: 17.0,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
        text_centered(
            renderer,
            &ellipsis(&row.track.album_title, 38),
            Rect {
                x: rect.x + columns.album_x,
                y: rect.y,
                w: columns.album_width.max(0.0),
                h: rect.h,
            },
            14.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
        if columns.show_year {
            text_face_centered(
                renderer,
                &if row.track.year > 0 {
                    row.track.year.to_string()
                } else {
                    "—".to_owned()
                },
                Rect {
                    x: rect.x + columns.year_x,
                    y: rect.y,
                    w: 52.0,
                    h: rect.h,
                },
                13.0,
                Weight::Normal,
                FontFace::Mono,
                Align::Right,
                theme.muted,
            );
        }
        if current || hovered || row.track.love > 0 {
            let love = song_love_rect(*rect);
            let love_hovered = model.hover == Some(ControlId::ContentHeart(*library_index));
            if love_hovered {
                renderer.draw_ellipse(love.x, love.y, love.w, love.h, theme.hover);
            }
            icon_stroked(
                renderer,
                if row.track.love > 0 {
                    icons::HEART_FILLED
                } else {
                    icons::HEART
                },
                love.inset(7.5),
                2.15,
                if row.track.love > 0 || love_hovered {
                    theme.love
                } else {
                    theme.text_secondary
                },
            );
        }
        text_face_centered(
            renderer,
            &format_duration(row.track.duration_ms),
            Rect {
                x: rect.x + columns.duration_x,
                y: rect.y,
                w: columns.duration_width,
                h: rect.h,
            },
            12.0,
            Weight::Normal,
            FontFace::Mono,
            Align::Right,
            theme.muted,
        );
    }
    renderer.pop_clip();
}

fn draw_card_grid(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &CardGridGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let folders = model.ui.route == Route::Folders;
    let label = model.ui.route.label();
    let count = grid_count(model.library, folders);
    draw_header(renderer, theme, &geometry.header, label, count, -0.6);
    if count == 0 {
        draw_empty_state(
            renderer,
            theme,
            geometry.list_area,
            if folders {
                icons::FOLDER
            } else {
                icons::GENRES
            },
            if model.loading {
                "Cargando biblioteca…"
            } else if folders {
                "Todavía no hay carpetas"
            } else {
                "Todavía no hay géneros"
            },
            if model.loading {
                ""
            } else if folders {
                "Agrega una carpeta de música para explorar sus archivos."
            } else {
                "Tus canciones no tienen una etiqueta de género."
            },
        );
        return;
    }
    renderer.push_clip(
        geometry.list_area.x,
        geometry.list_area.y,
        geometry.list_area.w,
        geometry.list_area.h,
    );
    for (index, rect) in &geometry.cells {
        let (title, subtitle, artwork, control) = if folders {
            let Some(item) = model.library.folders.get(*index) else {
                continue;
            };
            (
                item.name.clone(),
                format!("{} pistas", item.track_indices.len()),
                item.artwork_path.clone(),
                ControlId::CollectionFolder(*index),
            )
        } else {
            let Some(item) = model.library.genres.get(*index) else {
                continue;
            };
            (
                item.name.clone(),
                format!("{} pistas", item.track_indices.len()),
                item.artwork_path.clone(),
                ControlId::CollectionGenre(*index),
            )
        };
        let hovered = model.hover == Some(control);
        if hovered {
            let outer = rect.inset(-7.0);
            renderer.draw_rect(
                outer.x,
                outer.y,
                outer.w,
                outer.h,
                RADIUS_LG,
                theme.glass_card_hover,
            );
            border(renderer, outer, RADIUS_LG, theme.glass_border);
        }
        let cover = Rect {
            x: rect.x,
            y: rect.y,
            w: geometry.card_w,
            h: geometry.card_w,
        };
        draw_cover(
            renderer,
            model,
            covers,
            artwork.as_deref(),
            cover,
            COVER_RADIUS,
        );
        text(
            renderer,
            &ellipsis(&title, 30),
            Rect {
                x: rect.x,
                y: cover.bottom() + 9.0,
                w: geometry.card_w.max(0.0),
                h: 20.0,
            },
            14.0,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        text(
            renderer,
            &subtitle,
            Rect {
                x: rect.x,
                y: cover.bottom() + 29.0,
                w: geometry.card_w.max(0.0),
                h: 18.0,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
    renderer.pop_clip();
}

fn draw_playlists(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &PlaylistGeometry) {
    let theme = model.theme;
    renderer.draw_rect(
        geometry.pane.x,
        geometry.pane.y,
        geometry.pane.w,
        geometry.pane.h,
        0.0,
        theme.side,
    );
    renderer.draw_rect(
        geometry.pane.right(),
        geometry.stage.y,
        1.0,
        geometry.stage.h,
        0.0,
        theme.glass_border,
    );
    text_face(
        renderer,
        "Listas locales",
        geometry.header.title,
        24.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    text_face(
        renderer,
        &model.library.playlists.len().to_string(),
        geometry.header.meta,
        15.0,
        Weight::Normal,
        FontFace::Editorial,
        Align::Left,
        theme.muted,
    );
    renderer.draw_rect(
        geometry.header.divider.x,
        geometry.header.divider.y,
        geometry.header.divider.w,
        1.0,
        0.0,
        theme.glass_border,
    );
    if model.library.playlists.is_empty() {
        let right = Rect {
            x: geometry.pane.right(),
            y: geometry.stage.y,
            w: (geometry.stage.right() - geometry.pane.right()).max(0.0),
            h: geometry.stage.h,
        };
        draw_empty_state(
            renderer,
            theme,
            right,
            icons::LIST,
            if model.loading {
                "Cargando biblioteca…"
            } else {
                "No hay listas aquí"
            },
            if model.loading {
                ""
            } else {
                "Las listas que crees aquí se guardan localmente en Ciacco."
            },
        );
        return;
    }
    renderer.push_clip(
        geometry.list_area.x,
        geometry.list_area.y,
        geometry.list_area.w,
        geometry.list_area.h,
    );
    for (index, rect) in &geometry.rows {
        let Some(playlist) = model.library.playlists.get(*index) else {
            continue;
        };
        let hovered = model.hover == Some(ControlId::CollectionPlaylist(*index));
        if hovered {
            renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_MD, theme.hover);
        }
        let icon_tile = Rect {
            x: rect.x + 10.0,
            y: rect.y + (rect.h - 34.0) * 0.5,
            w: 34.0,
            h: 34.0,
        };
        renderer.draw_rect(
            icon_tile.x,
            icon_tile.y,
            icon_tile.w,
            icon_tile.h,
            RADIUS_SM,
            theme.glass_card,
        );
        border(renderer, icon_tile, RADIUS_SM, theme.glass_border);
        icon(
            renderer,
            icons::LIST,
            Rect {
                x: icon_tile.x + 9.5,
                y: icon_tile.y + 9.5,
                w: 15.0,
                h: 15.0,
            },
            theme.text_secondary,
        );
        text(
            renderer,
            &ellipsis(&playlist.name, 30),
            Rect {
                x: rect.x + 54.0,
                y: rect.y + 8.0,
                w: (rect.w - 64.0).max(0.0),
                h: 20.0,
            },
            13.0,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        text(
            renderer,
            &format!("{} pistas", playlist.track_count),
            Rect {
                x: rect.x + 54.0,
                y: rect.y + 29.0,
                w: (rect.w - 64.0).max(0.0),
                h: 18.0,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
    renderer.pop_clip();
}

fn draw_empty_state(
    renderer: &mut Renderer,
    theme: &Theme,
    area: Rect,
    glyph: &str,
    title: &str,
    body: &str,
) {
    if area.w <= 0.0 || area.h <= 0.0 {
        return;
    }
    let center_x = area.x + area.w * 0.5;
    let center_y = area.y + area.h * 0.42;
    icon(
        renderer,
        glyph,
        Rect {
            x: center_x - 17.0,
            y: center_y - 44.0,
            w: 34.0,
            h: 34.0,
        },
        theme.muted,
    );
    text_centered(
        renderer,
        title,
        Rect {
            x: area.x + 20.0,
            y: center_y,
            w: (area.w - 40.0).max(0.0),
            h: 26.0,
        },
        16.0,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
    if !body.is_empty() {
        text_centered(
            renderer,
            body,
            Rect {
                x: area.x + 20.0,
                y: center_y + 30.0,
                w: (area.w - 40.0).max(0.0),
                h: 22.0,
            },
            12.0,
            Weight::Normal,
            Align::Center,
            theme.text_secondary,
        );
    }
}

fn draw_cover_texture(
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    path: Option<&str>,
    rect: Rect,
) -> Option<u64> {
    let pixels = raster_pixels(rect.w.max(rect.h), model.dpr, 1.0);
    path.and_then(|path| covers(Some(path), pixels))
}

fn draw_cover(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    path: Option<&str>,
    rect: Rect,
    radius: f32,
) {
    if let Some(id) = draw_cover_texture(model, covers, path, rect) {
        renderer.draw_rounded_texture(id, rect.x, rect.y, rect.w, rect.h, radius);
        return;
    }
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, radius, model.theme.cover_bg);
    let icon_size = (rect.w.min(rect.h) * 0.44).max(10.0);
    icon(
        renderer,
        icons::ALBUM,
        Rect {
            x: rect.x + (rect.w - icon_size) * 0.5,
            y: rect.y + (rect.h - icon_size) * 0.5,
            w: icon_size,
            h: icon_size,
        },
        model.theme.muted,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ShellLayout;

    fn close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.05,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn album_detail_and_columns_follow_qt_breakpoints() {
        close(album_detail_width(896.0), 340.48);
        close(album_detail_width(1064.0), 404.32);
        close(album_detail_width(1320.0), 460.0);

        assert_eq!(album_grid_columns(529.52), 2);
        assert_eq!(album_grid_columns(633.68), 3);
        assert_eq!(album_grid_columns(834.0), 4);
    }

    #[test]
    fn song_columns_match_wide_and_compact_layouts() {
        let wide = song_columns(1024.0, 1280.0);
        assert!(wide.show_year);
        close(wide.album_x, 512.0);
        close(wide.album_width, 256.0);
        close(wide.year_x, 780.0);
        close(wide.duration_x, 844.0);

        let compact = song_columns(856.0, 960.0);
        assert!(!compact.show_year);
        close(compact.album_x, 465.0);
        close(compact.album_width, 199.0);
        close(compact.duration_x, 676.0);
    }

    #[test]
    fn artist_grid_keeps_six_and_five_columns_at_target_widths() {
        assert_eq!(artist_columns(1064.0).0, 6);
        assert_eq!(artist_columns(896.0).0, 5);
        close(artist_columns(1064.0).1, 149.0);
    }

    #[test]
    fn artist_overview_copy_uses_tracked_label_and_measured_pill_widths() {
        close(artist_kicker_width(), 71.8);
        close(artist_title_advance(34.0), 118.67);
        close(artist_title_advance(28.0), 96.74);
        close(artist_pill_width("26 artistas"), 69.6);
    }

    #[test]
    fn artist_overview_header_stays_inside_the_clipped_stage() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let ui = crate::state::UiState::default();
        let library = crate::state::LibraryData::default();
        let player = ciacco_core::contracts::PlayerSnapshot::default();
        let progress = ciacco_core::models::PlaybackProgress {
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
            meters: ciacco_core::models::AudioMeters::default(),
        };
        let queue = Vec::new();
        let settings = ciacco_core::models::AppSettings::default();
        let theme = Theme::dark();
        let scroll = crate::views::ScrollState::default();
        let model = ViewModel {
            palettes: None,
            theme: &theme,
            layout,
            ui: &ui,
            library: &library,
            player: &player,
            queue: &queue,
            progress: &progress,
            settings: &settings,
            loading: false,
            scroll: &scroll,
            hover: None,
            now_tab: 0,
            now_quiet: 0.0,
            current_disliked: false,
            lyrics: &[],
            current_cover_path: None,
            effect: None,
            single_click_play: true,
            dpr: 1.25,
        };
        let geometry = artist_geometry(&model);
        assert!(geometry.kicker.y >= layout.stage.y - ARTIST_HEADER_CLIP_LIFT);
        assert!(geometry.kicker_index.y >= layout.stage.y - ARTIST_HEADER_CLIP_LIFT);
        assert!(geometry.title.bottom() <= geometry.summary.y);
        assert!(geometry.pill.bottom() <= geometry.divider.y);
    }

    #[test]
    fn summary_uses_editorial_duration_and_singular_count() {
        assert_eq!(duration_summary(5_160_000), "1 h 26 min");
        assert_eq!(duration_summary(180_000), "3 min");
        assert_eq!(fold_text("Canción Ñandú"), "cancion nandu");
        assert_eq!(ordered_indices(&[2, 0, 3], 4), vec![2, 0, 3]);
        assert_eq!(ordered_indices(&[2, 9, 0], 4), vec![2, 0]);
        assert_eq!(ordered_indices(&[], 3), vec![0, 1, 2]);
        assert!((approx_text_width("Álbumes", 28.0) - 109.0).abs() < 2.0);
        assert!((approx_text_width("Artistas", 34.0) - 127.0).abs() < 2.0);
    }

    #[test]
    fn song_love_action_owns_a_clear_30dp_target_after_duration() {
        for (row, window_width) in [
            (
                Rect {
                    x: 236.0,
                    y: 182.0,
                    w: 1024.0,
                    h: 52.0,
                },
                1280.0,
            ),
            (
                Rect {
                    x: 84.0,
                    y: 166.0,
                    w: 856.0,
                    h: 52.0,
                },
                960.0,
            ),
        ] {
            let columns = song_columns(row.w, window_width);
            let duration = Rect {
                x: row.x + columns.duration_x,
                y: row.y,
                w: columns.duration_width,
                h: row.h,
            };
            let love = song_love_rect(row);
            assert!((love.w - 30.0).abs() < 0.001 && (love.h - 30.0).abs() < 0.001);
            assert!(love.x >= duration.right());
            assert!(love.right() <= row.right());
            assert!((love.y + love.h * 0.5 - (row.y + row.h * 0.5)).abs() < 0.001);
        }
    }
}
