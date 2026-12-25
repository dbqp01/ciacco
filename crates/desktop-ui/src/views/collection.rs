use crate::gfx::{Align, FontFace, Renderer, Weight};
use crate::layout::Rect;
use crate::state::{PlaylistDialogFocus, PlaylistDialogKind, Route};
use crate::theme::{
    accent_wash, hsl_color, raster_pixels, readable_ink, vivid_accent, Theme, COVER_RADIUS,
    RADIUS_LG, RADIUS_MD, RADIUS_SM,
};
use ciacco_core::library::{
    fold_text, GenreSelection, TrackListScope, ALL_GENRES_LABEL, UNTAGGED_GENRE_LABEL,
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
const SONG_SCOPE_BAR_HEIGHT: f32 = 30.0;
const SONG_SCOPE_BUTTON_GAP: f32 = 8.0;
const SONG_SCOPE_TOP: f32 = 52.0;
const SONG_SCOPE_ACTIONS_TOP: f32 = 90.0;
const SONG_SCOPE_TABLE_TOP: f32 = 138.0;
const PLAYLIST_ROW_HEIGHT: f32 = 56.0;
const PLAYLIST_TRACK_HEIGHT: f32 = 52.0;
const PLAYLIST_TRACK_GAP: f32 = 4.0;
const PLAYLIST_ACTION_SIZE: f32 = 30.0;
const PLAYLIST_ACTION_GAP: f32 = 4.0;
const PLAYLIST_IMPORT_WIDTH: f32 = 76.0;
const PLAYLIST_IMPORT_HEIGHT: f32 = 30.0;
const PLAYLIST_PICKER_ROW: f32 = 42.0;
const PLAYLIST_PICKER_ROWS: usize = 3;
const PLAYLIST_PICKER_HEADER_HEIGHT: f32 = 38.0;
const PLAYLIST_PICKER_SEARCH_HEIGHT: f32 = 34.0;
const PLAYLIST_PICKER_SEARCH_GAP: f32 = 8.0;
const FOLDER_ACTION_HEIGHT: f32 = 30.0;
const FOLDER_ACTION_GAP: f32 = 4.0;
const FOLDER_ACTION_BLOCK_EXTRA: f32 = 38.0;
const GENRE_ALBUM_CARD_HEIGHT: f32 = 56.0;
const GENRE_ALBUM_CARD_GAP: f32 = 8.0;
const GENRE_ALBUM_ROW_GAP: f32 = 6.0;
const GENRE_ALBUM_MIN_WIDTH: f32 = 188.0;
const GENRE_SHELF_LABEL_HEIGHT: f32 = 16.0;
const GENRE_SHELF_LABEL_GAP: f32 = 6.0;
const GENRE_SHELF_BOTTOM_GAP: f32 = 10.0;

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
    filter_field: Rect,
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
    filter_field: Rect,
    list_area: Rect,
    cells: Vec<(usize, Rect)>,
    card_w: f32,
    has_folder_actions: bool,
    total_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DetailKind {
    Genre,
    Folder,
}

struct DetailGeometry {
    stage: Rect,
    kind: DetailKind,
    back_button: Rect,
    title: Rect,
    title_text: String,
    title_size: f32,
    summary: Rect,
    summary_text: String,
    play_button: Rect,
    shuffle_button: Rect,
    folder_toggle: Option<Rect>,
    crumbs: Vec<(Rect, String)>,
    up_button: Option<Rect>,
    subfolders: Vec<(Rect, String, usize)>,
    filter_field: Rect,
    scroll_area: Rect,
    genre_shelf_label: Option<Rect>,
    genre_album_cards: Vec<(usize, Rect)>,
    genre_album_count: usize,
    selected_genre_album: Option<usize>,
    table_header: Rect,
    empty_area: Rect,
    columns: SongColumns,
    rows: Vec<(usize, usize, Rect)>,
    unfiltered_total: usize,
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
    scope_path: Option<Rect>,
    scope_clear: Option<Rect>,
    scope_subfolders: Option<Rect>,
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
    new_button: Rect,
    list_area: Rect,
    rows: Vec<(usize, Rect)>,
    total_height: f32,
}

struct PlaylistDialogGeometry {
    panel: Rect,
    field: Option<Rect>,
    submit: Rect,
    cancel: Rect,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManagedPlaylistTrack {
    pub title: String,
    pub artist: String,
    pub playable: bool,
}

impl ManagedPlaylistTrack {
    pub fn new(title: impl Into<String>, artist: impl Into<String>, playable: bool) -> Self {
        Self {
            title: title.into(),
            artist: artist.into(),
            playable,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManagedPlaylistCandidate {
    pub track_index: usize,
    pub title: String,
    pub artist: String,
}

impl ManagedPlaylistCandidate {
    pub fn new(track_index: usize, title: impl Into<String>, artist: impl Into<String>) -> Self {
        Self {
            track_index,
            title: title.into(),
            artist: artist.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ManagedPlaylistControl {
    AddToggle,
    AddClose,
    AddSearch,
    AddCandidate(usize),
    Retry,
    PlayTrack(usize),
    RemoveTrack(usize),
    MoveTrackUp(usize),
    MoveTrackDown(usize),
}

#[derive(Clone, Debug)]
pub struct ManagedPlaylistView<'a> {
    pub name: &'a str,
    pub tracks: &'a [ManagedPlaylistTrack],
    pub error: Option<&'a str>,
    pub notice: Option<&'a str>,
    pub add_open: bool,
    pub add_candidates: &'a [ManagedPlaylistCandidate],
    pub add_query: &'a str,
    pub add_query_focused: bool,
    pub track_scroll: f32,
    pub add_scroll: f32,
    pub hover: Option<ManagedPlaylistControl>,
    pub playing_index: Option<usize>,
}

impl<'a> Default for ManagedPlaylistView<'a> {
    fn default() -> Self {
        Self {
            name: "",
            tracks: &[],
            error: None,
            notice: None,
            add_open: false,
            add_candidates: &[],
            add_query: "",
            add_query_focused: false,
            track_scroll: 0.0,
            add_scroll: 0.0,
            hover: None,
            playing_index: None,
        }
    }
}

struct ManagedPickerGeometry {
    panel: Rect,
    header: Rect,
    close: Rect,
    search: Rect,
    body: Rect,
    rows: Vec<(usize, Rect)>,
    scroll_max: f32,
}

struct ManagedPlaylistGeometry {
    detail: Rect,
    title: Rect,
    meta: Rect,
    divider: Rect,
    add_button: Rect,
    add_label: &'static str,
    banner: Option<Rect>,
    picker: Option<ManagedPickerGeometry>,
    list_area: Rect,
    rows: Vec<(usize, Rect)>,
    track_scroll_max: f32,
}

fn playlist_is_custom(model: &ViewModel<'_>, playlist: &ciacco_core::models::Playlist) -> bool {
    model.ui.custom_playlist_paths.contains(&playlist.path)
}

fn playlist_rename_rect(row: Rect) -> Rect {
    Rect {
        x: row.right() - 4.0 - 26.0 - 6.0 - 26.0,
        y: row.y + (row.h - 26.0) * 0.5,
        w: 26.0,
        h: 26.0,
    }
}

fn playlist_delete_rect(row: Rect) -> Rect {
    Rect {
        x: row.right() - 4.0 - 26.0,
        y: row.y + (row.h - 26.0) * 0.5,
        w: 26.0,
        h: 26.0,
    }
}

fn playlist_import_rect(row: Rect) -> Rect {
    Rect {
        x: row.right() - 8.0 - PLAYLIST_IMPORT_WIDTH,
        y: row.y + (row.h - PLAYLIST_IMPORT_HEIGHT) * 0.5,
        w: PLAYLIST_IMPORT_WIDTH,
        h: PLAYLIST_IMPORT_HEIGHT,
    }
}

fn playlist_dialog_geometry(
    geometry: &PlaylistGeometry,
    kind: &PlaylistDialogKind,
) -> PlaylistDialogGeometry {
    let width = (geometry.stage.w - 32.0).clamp(320.0, 460.0);
    let has_field = !matches!(kind, PlaylistDialogKind::Delete { .. });
    let height = if has_field { 204.0 } else { 184.0 };
    let panel = Rect {
        x: geometry.stage.x + (geometry.stage.w - width) * 0.5,
        y: geometry.stage.y + (geometry.stage.h - height) * 0.5,
        w: width,
        h: height,
    };
    let cancel = Rect {
        x: panel.right() - 18.0 - 84.0,
        y: panel.bottom() - 48.0,
        w: 84.0,
        h: 32.0,
    };
    let submit = Rect {
        x: cancel.x - 8.0 - 92.0,
        y: cancel.y,
        w: 92.0,
        h: 32.0,
    };
    let field = has_field.then_some(Rect {
        x: panel.x + 18.0,
        y: panel.y + 86.0,
        w: panel.w - 36.0,
        h: 40.0,
    });
    PlaylistDialogGeometry {
        panel,
        field,
        submit,
        cancel,
    }
}

enum CollectionGeometry {
    Albums(AlbumGeometry),
    Artists(ArtistGeometry),
    Songs(SongGeometry),
    Detail(DetailGeometry),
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
    if let Some(index) = model.ui.selected_album_key.as_deref().and_then(|key| {
        model
            .library
            .albums
            .iter()
            .position(|album| album.key == key)
    }) {
        return Some(index);
    }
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
    let total_artists = model.library.artists.len();
    let needle = fold_text(model.ui.collection_filter.trim());
    let filtered: Vec<usize> = (0..total_artists)
        .filter(|&index| {
            needle.is_empty()
                || model
                    .library
                    .artists
                    .get(index)
                    .is_some_and(|artist| fold_text(&artist.name).contains(&needle))
        })
        .collect();
    let pill_label = if needle.is_empty() && total_artists == 1 {
        "1 artista".to_owned()
    } else if needle.is_empty() || filtered.len() == total_artists {
        format!("{total_artists} artistas")
    } else {
        format!("{} de {total_artists}", filtered.len())
    };
    let filter_width = (stage.w - side_inset * 2.0 - 330.0).clamp(120.0, 240.0);
    let filter_field = Rect {
        x: stage.right() - side_inset - filter_width,
        y: stage.y + 24.0,
        w: filter_width,
        h: 32.0,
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
    let total_rows = filtered.len().div_ceil(columns.max(1));
    let scroll = model.scroll.stage.max(0.0);
    let first_row = ((scroll / row_height.max(1.0)).floor() as usize).min(total_rows);
    let visible_rows = (list_area.h / row_height.max(1.0)).ceil() as usize + 2;
    let last_row = (first_row + visible_rows).min(total_rows);
    let tile_height = (row_height - 18.0).max(0.0);
    let mut tiles = Vec::new();
    for row in first_row..last_row {
        for column in 0..columns {
            let Some(index) = filtered.get(row * columns + column).copied() else {
                break;
            };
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
        filter_field,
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

impl DetailKind {
    fn is_folder(self) -> bool {
        matches!(self, Self::Folder)
    }

    fn back_label(self) -> &'static str {
        match self {
            Self::Genre => "Todos los géneros",
            Self::Folder => "Todas las carpetas",
        }
    }

    fn filter_placeholder(self) -> &'static str {
        match self {
            Self::Genre => "Buscar en este género",
            Self::Folder => "Buscar en esta carpeta",
        }
    }
}

fn folder_display_fallback(path: &str) -> String {
    let name = path
        .trim_end_matches(|character: char| character == '\\' || character == '/')
        .rsplit(|character: char| character == '\\' || character == '/')
        .next()
        .unwrap_or(path);
    if name.is_empty() {
        "Carpeta".to_owned()
    } else {
        name.to_owned()
    }
}

fn selected_genre_selection(model: &ViewModel<'_>) -> Option<GenreSelection> {
    model.ui.selected_genre.clone()
}

fn genre_title(selection: &GenreSelection) -> String {
    match selection {
        GenreSelection::All => ALL_GENRES_LABEL.to_owned(),
        GenreSelection::Untagged => UNTAGGED_GENRE_LABEL.to_owned(),
        GenreSelection::Tagged(name) => name.clone(),
    }
}

fn genre_visible_albums(model: &ViewModel<'_>) -> Vec<usize> {
    selected_genre_selection(model)
        .map(|selection| {
            model
                .library
                .genre_album_indices(&selection, &model.ui.collection_filter)
        })
        .unwrap_or_default()
}

fn selected_genre_album_index(model: &ViewModel<'_>) -> Option<usize> {
    let key = model.ui.selected_genre_album.as_deref()?;
    genre_visible_albums(model).into_iter().find(|&index| {
        model
            .library
            .albums
            .get(index)
            .is_some_and(|album| album.key == key)
    })
}

fn genre_album_columns(width: f32) -> usize {
    ((width + GENRE_ALBUM_CARD_GAP) / (GENRE_ALBUM_MIN_WIDTH + GENRE_ALBUM_CARD_GAP))
        .floor()
        .clamp(1.0, 6.0) as usize
}

fn detail_indices(model: &ViewModel<'_>, kind: DetailKind) -> Vec<usize> {
    match kind {
        DetailKind::Genre => {
            let Some(selection) = selected_genre_selection(model) else {
                return Vec::new();
            };
            let album_key = selected_genre_album_index(model)
                .and_then(|index| model.library.albums.get(index))
                .map(|album| album.key.as_str());
            model
                .library
                .genre_track_list_for(&selection, album_key, &model.ui.collection_filter)
                .indices
        }
        DetailKind::Folder => model
            .ui
            .selected_folder
            .as_deref()
            .and_then(|path| {
                model.library.folder_browser_at(
                    path,
                    model.ui.folder_include_subfolders,
                    &model.ui.collection_filter,
                )
            })
            .map(|browser| browser.tracks.indices)
            .unwrap_or_default(),
    }
}

fn detail_unfiltered_total(model: &ViewModel<'_>, kind: DetailKind) -> usize {
    match kind {
        DetailKind::Genre => {
            let Some(selection) = selected_genre_selection(model) else {
                return 0;
            };
            let album_key = selected_genre_album_index(model)
                .and_then(|index| model.library.albums.get(index))
                .map(|album| album.key.as_str());
            model
                .library
                .genre_track_list_for(&selection, album_key, "")
                .len()
        }
        DetailKind::Folder => model
            .ui
            .selected_folder
            .as_deref()
            .and_then(|path| {
                model
                    .library
                    .folder_browser_at(path, model.ui.folder_include_subfolders, "")
            })
            .map_or(0, |browser| browser.tracks.len()),
    }
}

fn detail_summary(
    model: &ViewModel<'_>,
    kind: DetailKind,
    selected: &str,
    indices: &[usize],
    unfiltered_total: usize,
) -> String {
    let filtered = !model.ui.collection_filter.trim().is_empty();
    let count = if filtered {
        format!(
            "{} de {} {}",
            indices.len(),
            unfiltered_total,
            if unfiltered_total == 1 {
                "canción"
            } else {
                "canciones"
            }
        )
    } else if indices.len() == 1 {
        "1 canción".to_owned()
    } else {
        format!("{} canciones", indices.len())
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
    let mut summary = if total_ms == 0 {
        count
    } else {
        format!("{count} · {}", duration_summary(total_ms))
    };
    if kind.is_folder() && !selected.is_empty() {
        summary.push_str("  ·  ");
        summary.push_str(selected);
    }
    summary
}

fn detail_back_width(label: &str, max_width: f32) -> f32 {
    (approx_text_width(label, 12.0) * 1.04 + 58.0)
        .max(138.0)
        .min(max_width.max(0.0))
}

fn folder_toggle_width() -> f32 {
    (approx_text_width("Incluir subcarpetas", 12.0) * 1.04 + 50.0).max(154.0)
}

fn detail_geometry(model: &ViewModel<'_>, kind: DetailKind) -> DetailGeometry {
    let stage = model.layout.stage;
    let (genre_albums, selected_genre_album) = if kind == DetailKind::Genre {
        let albums = genre_visible_albums(model);
        let selected = model.ui.selected_genre_album.as_deref().and_then(|key| {
            albums.iter().copied().find(|&index| {
                model
                    .library
                    .albums
                    .get(index)
                    .is_some_and(|album| album.key == key)
            })
        });
        (albums, selected)
    } else {
        (Vec::new(), None)
    };
    let selected = match kind {
        DetailKind::Genre => "",
        DetailKind::Folder => model.ui.selected_folder.as_deref().unwrap_or(""),
    };
    let folder_browser = (kind == DetailKind::Folder)
        .then(|| {
            model.library.folder_browser_at(
                selected,
                model.ui.folder_include_subfolders,
                &model.ui.collection_filter,
            )
        })
        .flatten();
    let unfiltered_total = detail_unfiltered_total(model, kind);
    let indices = detail_indices(model, kind);
    let title_text = match kind {
        DetailKind::Genre => model
            .ui
            .selected_genre
            .as_ref()
            .map(genre_title)
            .unwrap_or_else(|| "Género".to_owned()),
        DetailKind::Folder => folder_browser
            .as_ref()
            .and_then(|browser| browser.crumbs.last().map(|crumb| crumb.name.clone()))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| folder_display_fallback(selected)),
    };
    let side = if stage.w <= 640.0 { 16.0 } else { 24.0 };
    let content_x = stage.x + side;
    let content_w = (stage.w - side * 2.0).max(0.0);
    let content_right = content_x + content_w;
    let back_button = Rect {
        x: content_x,
        y: stage.y + 8.0,
        w: detail_back_width(kind.back_label(), content_w),
        h: 30.0,
    };
    let title_size = if stage.w <= 700.0 { 24.0 } else { 28.0 };
    let title = Rect {
        x: content_x,
        y: back_button.bottom() + 6.0,
        w: content_w,
        h: title_size + 6.0,
    };
    let summary = Rect {
        x: content_x,
        y: title.bottom() + 2.0,
        w: content_w,
        h: 18.0,
    };
    let summary_text = detail_summary(model, kind, selected, &indices, unfiltered_total);
    let mut crumb_geoms: Vec<(Rect, String)> = Vec::new();
    let mut up_button = None;
    let mut subfolder_geoms: Vec<(Rect, String, usize)> = Vec::new();
    let mut navigation_bottom = summary.bottom() + 6.0;
    if let Some(browser) = &folder_browser {
        let mut row_y = summary.bottom() + 6.0;
        let mut x = content_x;
        if browser.up.is_some() {
            let width = 72.0_f32.min(content_w.max(1.0));
            up_button = Some(Rect {
                x,
                y: row_y,
                w: width,
                h: 26.0,
            });
            x += width + 6.0;
        }
        for crumb in &browser.crumbs {
            let width = (approx_text_width(&crumb.name, 12.0) + 22.0).clamp(36.0, 190.0);
            if x + width > content_right && x > content_x {
                x = content_x;
                row_y += 30.0;
            }
            crumb_geoms.push((
                Rect {
                    x,
                    y: row_y,
                    w: width,
                    h: 26.0,
                },
                crumb.name.clone(),
            ));
            x += width + 6.0;
        }
        if up_button.is_some() || !crumb_geoms.is_empty() {
            navigation_bottom = row_y + 26.0;
        }
        if !browser.subfolders.is_empty() {
            let mut chip_x = content_x;
            let mut chip_y = navigation_bottom + 6.0;
            let mut last_bottom = chip_y;
            for entry in &browser.subfolders {
                let label = format!("{}  {}", entry.name, entry.track_count);
                let width = (approx_text_width(&label, 12.0) + 24.0).clamp(72.0, 226.0);
                if chip_x + width > content_right && chip_x > content_x {
                    chip_x = content_x;
                    chip_y += 32.0;
                }
                subfolder_geoms.push((
                    Rect {
                        x: chip_x,
                        y: chip_y,
                        w: width,
                        h: 26.0,
                    },
                    entry.name.clone(),
                    entry.track_count,
                ));
                last_bottom = chip_y + 26.0;
                chip_x += width + 6.0;
            }
            navigation_bottom = last_bottom;
        }
        navigation_bottom += 6.0;
    }
    let action_y = if folder_browser.is_some() {
        navigation_bottom
    } else {
        summary.bottom() + 6.0
    };
    let play_button = Rect {
        x: content_x,
        y: action_y,
        w: action_button_width("Reproducir").min(content_w),
        h: 34.0,
    };
    let shuffle_x = play_button.right() + 8.0;
    let shuffle_button = Rect {
        x: shuffle_x,
        y: action_y,
        w: action_button_width("Aleatorio").min((content_right - shuffle_x).max(0.0)),
        h: 34.0,
    };
    let folder_toggle = kind.is_folder().then(|| {
        let x = shuffle_button.right() + 10.0;
        Rect {
            x,
            y: action_y,
            w: folder_toggle_width().min((content_right - x).max(0.0)),
            h: 34.0,
        }
    });
    let controls_right = folder_toggle.map_or(shuffle_button.right(), |rect| rect.right());
    let filter_available = (content_right - controls_right - 12.0).max(0.0);
    let (filter_field, scroll_top) = if filter_available >= 160.0 {
        let filter_w = filter_available.min(300.0);
        (
            Rect {
                x: content_right - filter_w,
                y: action_y,
                w: filter_w,
                h: 34.0,
            },
            action_y + 34.0 + 10.0,
        )
    } else {
        let filter_y = action_y + 34.0 + 8.0;
        (
            Rect {
                x: content_x,
                y: filter_y,
                w: content_w.min(360.0),
                h: 34.0,
            },
            filter_y + 34.0 + 10.0,
        )
    };
    let scroll_area = Rect {
        x: content_x,
        y: scroll_top,
        w: content_w,
        h: (stage.bottom() - scroll_top).max(0.0),
    };
    let genre_album_count = genre_albums.len();
    let album_columns = genre_album_columns(content_w);
    let album_rows = genre_album_count.div_ceil(album_columns.max(1));
    let album_card_w = ((content_w
        - GENRE_ALBUM_CARD_GAP * album_columns.saturating_sub(1) as f32)
        / album_columns as f32)
        .max(0.0);
    let genre_shelf_height = if album_rows == 0 {
        0.0
    } else {
        GENRE_SHELF_LABEL_HEIGHT
            + GENRE_SHELF_LABEL_GAP
            + album_rows as f32 * GENRE_ALBUM_CARD_HEIGHT
            + album_rows.saturating_sub(1) as f32 * GENRE_ALBUM_ROW_GAP
            + GENRE_SHELF_BOTTOM_GAP
    };
    let columns = song_columns(content_w, model.layout.width);
    let rows_origin_y = scroll_top + genre_shelf_height + TABLE_HEADER_HEIGHT + 8.0;
    let total_height =
        (rows_origin_y + indices.len() as f32 * SONG_ROW_HEIGHT + 16.0 - stage.y).max(0.0);
    let max_scroll = (total_height - stage.h).max(0.0);
    let scroll = model.scroll.stage.max(0.0).min(max_scroll);
    let table_header = Rect {
        x: content_x,
        y: scroll_top + genre_shelf_height - scroll,
        w: content_w,
        h: TABLE_HEADER_HEIGHT,
    };
    let empty_y = scroll_top + genre_shelf_height + TABLE_HEADER_HEIGHT + 8.0 - scroll;
    let empty_area = Rect {
        x: content_x,
        y: empty_y,
        w: content_w,
        h: (stage.bottom() - empty_y).max(0.0),
    };
    let genre_shelf_label = (genre_album_count > 0).then_some(Rect {
        x: content_x,
        y: scroll_top - scroll,
        w: content_w,
        h: GENRE_SHELF_LABEL_HEIGHT,
    });
    let mut genre_album_cards = Vec::with_capacity(genre_album_count);
    for (position, album_index) in genre_albums.iter().copied().enumerate() {
        let row = position / album_columns;
        let column = position % album_columns;
        let card = Rect {
            x: content_x + column as f32 * (album_card_w + GENRE_ALBUM_CARD_GAP),
            y: scroll_top
                + GENRE_SHELF_LABEL_HEIGHT
                + GENRE_SHELF_LABEL_GAP
                + row as f32 * (GENRE_ALBUM_CARD_HEIGHT + GENRE_ALBUM_ROW_GAP)
                - scroll,
            w: album_card_w,
            h: GENRE_ALBUM_CARD_HEIGHT,
        };
        if card.bottom() > scroll_area.y + 0.01 && card.y < scroll_area.bottom() - 0.01 {
            genre_album_cards.push((album_index, card));
        }
    }
    let rows_view_top = rows_origin_y - scroll;
    let rows_visible_height = if rows_view_top < scroll_area.bottom() {
        (scroll_area.bottom() - rows_view_top.max(scroll_area.y)).max(0.0)
    } else {
        0.0
    };
    let first_row = (((scroll_area.y - rows_view_top).max(0.0) / SONG_ROW_HEIGHT).floor() as usize)
        .min(indices.len());
    let visible_rows = if rows_visible_height > 0.0 {
        (rows_visible_height / SONG_ROW_HEIGHT).ceil() as usize + 2
    } else {
        0
    };
    let row_count = (first_row + visible_rows)
        .min(indices.len())
        .saturating_sub(first_row);
    let mut rows = Vec::with_capacity(row_count);
    for (position, library_index) in indices
        .iter()
        .copied()
        .enumerate()
        .skip(first_row)
        .take(row_count)
    {
        rows.push((
            position + 1,
            library_index,
            Rect {
                x: scroll_area.x,
                y: rows_origin_y + position as f32 * SONG_ROW_HEIGHT - scroll,
                w: scroll_area.w,
                h: SONG_ROW_HEIGHT,
            },
        ));
    }
    DetailGeometry {
        stage,
        kind,
        back_button,
        title,
        title_text,
        title_size,
        summary,
        summary_text,
        play_button,
        shuffle_button,
        folder_toggle,
        crumbs: crumb_geoms,
        up_button,
        subfolders: subfolder_geoms,
        filter_field,
        scroll_area,
        genre_shelf_label,
        genre_album_cards,
        genre_album_count,
        selected_genre_album,
        table_header,
        empty_area,
        columns,
        rows,
        unfiltered_total,
        total_height,
    }
}

pub fn list_indices(model: &ViewModel<'_>) -> Vec<usize> {
    match model.ui.route {
        Route::Songs => match model.ui.songs_root_scope.as_deref() {
            Some(scope) => model
                .library
                .folder_browser_at(
                    scope,
                    model.ui.folder_include_subfolders,
                    &model.ui.collection_filter,
                )
                .map(|browser| browser.tracks.indices)
                .unwrap_or_default(),
            None => {
                model
                    .library
                    .visible_tracks(TrackListScope::Songs, &model.ui.collection_filter)
                    .indices
            }
        },
        Route::Favorites => {
            model
                .library
                .visible_tracks(TrackListScope::Favorites, &model.ui.collection_filter)
                .indices
        }
        Route::Genres if model.ui.selected_genre.is_some() => {
            detail_indices(model, DetailKind::Genre)
        }
        Route::Folders if model.ui.selected_folder.is_some() => {
            detail_indices(model, DetailKind::Folder)
        }
        _ => Vec::new(),
    }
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

fn song_scope_button_width(label: &str) -> f32 {
    (approx_text_width(label, 12.5) * 1.04 + 36.0).max(92.0)
}

fn song_geometry(model: &ViewModel<'_>) -> SongGeometry {
    let stage = model.layout.stage;
    let label = model.ui.route.label();
    let has_scope = model.ui.route == Route::Songs && model.ui.songs_root_scope.is_some();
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
    let scope_y = stage.y + SONG_SCOPE_TOP;
    let (scope_path, scope_clear, scope_subfolders) = if has_scope {
        let scope_x = stage.x + 28.0;
        let scope_w = (stage.w - 56.0).max(0.0);
        let subfolders_width = song_scope_button_width("Subcarpetas: sí")
            .max(song_scope_button_width("Subcarpetas: no"))
            .min(scope_w);
        let clear_width = song_scope_button_width("Ver todas")
            .min((scope_w - subfolders_width - SONG_SCOPE_BUTTON_GAP).max(0.0));
        let subfolders_x = scope_x + scope_w - subfolders_width;
        let clear_x = (subfolders_x - SONG_SCOPE_BUTTON_GAP - clear_width).max(scope_x);
        let path_width = (clear_x - SONG_SCOPE_BUTTON_GAP - scope_x).max(0.0);
        (
            Some(Rect {
                x: scope_x,
                y: scope_y,
                w: path_width,
                h: SONG_SCOPE_BAR_HEIGHT,
            }),
            Some(Rect {
                x: clear_x,
                y: scope_y,
                w: clear_width,
                h: SONG_SCOPE_BAR_HEIGHT,
            }),
            Some(Rect {
                x: subfolders_x,
                y: scope_y,
                w: subfolders_width,
                h: SONG_SCOPE_BAR_HEIGHT,
            }),
        )
    } else {
        (None, None, None)
    };
    let actions_y = stage.y
        + if has_scope {
            SONG_SCOPE_ACTIONS_TOP
        } else {
            56.0
        };
    let table_top = stage.y
        + if has_scope {
            SONG_SCOPE_TABLE_TOP
        } else {
            104.0
        };
    let play_button = Rect {
        x: stage.x + 28.0,
        y: actions_y,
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
        y: table_top,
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
        scope_path,
        scope_clear,
        scope_subfolders,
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

fn grid_count(model: &ViewModel<'_>, folders: bool) -> usize {
    if folders {
        model
            .library
            .folder_choices(&model.ui.collection_filter)
            .len()
    } else {
        model
            .library
            .genre_choices(&model.ui.collection_filter)
            .len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FolderActionRects {
    remove: Rect,
    reveal: Rect,
    songs: Rect,
}

fn folder_action_rects(card: Rect, cover_height: f32) -> FolderActionRects {
    let width = ((card.w - FOLDER_ACTION_GAP * 2.0) / 3.0).max(0.0);
    let y = card.y + cover_height + 52.0;
    let reveal_x = card.x + width + FOLDER_ACTION_GAP;
    let songs_x = reveal_x + width + FOLDER_ACTION_GAP;
    FolderActionRects {
        remove: Rect {
            x: card.x,
            y,
            w: width,
            h: FOLDER_ACTION_HEIGHT,
        },
        reveal: Rect {
            x: reveal_x,
            y,
            w: width,
            h: FOLDER_ACTION_HEIGHT,
        },
        songs: Rect {
            x: songs_x,
            y,
            w: width,
            h: FOLDER_ACTION_HEIGHT,
        },
    }
}

fn card_grid_geometry(model: &ViewModel<'_>, folders: bool) -> CardGridGeometry {
    let stage = model.layout.stage;
    let label = model.ui.route.label();
    let count = grid_count(model, folders);
    let has_folder_actions = folders && !model.library.folder_roots.is_empty();
    let header = header_geometry(
        stage,
        stage.x + 24.0,
        (stage.w - 48.0).max(0.0),
        label,
        28.0,
        count,
    );
    let filter_w = (stage.w - 48.0 - 340.0)
        .clamp(120.0, 240.0)
        .min((stage.w - 48.0).max(1.0));
    let filter_field = Rect {
        x: (stage.right() - 24.0 - filter_w).max(stage.x + 24.0),
        y: stage.y + 24.0,
        w: filter_w,
        h: 32.0,
    };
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
    let action_extra = if has_folder_actions {
        FOLDER_ACTION_BLOCK_EXTRA
    } else {
        0.0
    };
    let card_h = card_w + 54.0 + action_extra;
    let cell_h = (cell_w - gap + ALBUM_CELL_EXTRA + action_extra).max(1.0);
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
        filter_field,
        list_area,
        cells,
        card_w,
        has_folder_actions,
        total_height,
    }
}

fn playlist_pane_width(stage: Rect) -> f32 {
    if stage.w < 760.0 {
        let max = stage.w.max(0.0);
        (stage.w * 0.34).round().clamp(220.0_f32.min(max), max)
    } else {
        272.0_f32.min(stage.w.max(0.0))
    }
}

fn playlist_geometry(model: &ViewModel<'_>) -> PlaylistGeometry {
    let stage = model.layout.stage;
    let pane_width = playlist_pane_width(stage);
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
    let new_button = Rect {
        x: stage.right() - 24.0 - 112.0,
        y: stage.y + 14.0,
        w: 112.0,
        h: 34.0,
    };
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
        new_button,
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
        Route::Genres if model.ui.selected_genre.is_some() => {
            CollectionGeometry::Detail(detail_geometry(model, DetailKind::Genre))
        }
        Route::Folders if model.ui.selected_folder.is_some() => {
            CollectionGeometry::Detail(detail_geometry(model, DetailKind::Folder))
        }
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
        CollectionGeometry::Detail(geometry) => geometry.total_height,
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
            if geometry.filter_field.contains(x, y) {
                return Some(ControlId::CollectionFilter);
            }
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
            if geometry.scope_clear.is_some_and(|rect| rect.contains(x, y)) {
                return Some(ControlId::SongsScopeClear);
            }
            if geometry
                .scope_subfolders
                .is_some_and(|rect| rect.contains(x, y))
            {
                return Some(ControlId::SongsSubfoldersToggle);
            }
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
        CollectionGeometry::Detail(geometry) => {
            if !geometry.stage.contains(x, y) {
                return None;
            }
            if geometry.back_button.contains(x, y) {
                return Some(ControlId::CollectionBack);
            }
            if geometry.up_button.is_some_and(|up| up.contains(x, y)) {
                return Some(ControlId::CollectionUp);
            }
            for (index, (rect, _)) in geometry.crumbs.iter().enumerate() {
                if rect.contains(x, y) {
                    return Some(ControlId::CollectionCrumb(index));
                }
            }
            for (index, (rect, _, _)) in geometry.subfolders.iter().enumerate() {
                if rect.contains(x, y) {
                    return Some(ControlId::CollectionSubfolder(index));
                }
            }
            if geometry.play_button.contains(x, y) {
                return Some(ControlId::CollectionPlay(false));
            }
            if geometry.shuffle_button.contains(x, y) {
                return Some(ControlId::CollectionPlay(true));
            }
            if geometry
                .folder_toggle
                .is_some_and(|toggle| toggle.contains(x, y))
            {
                return Some(ControlId::CollectionFolderToggle);
            }
            if geometry.filter_field.contains(x, y) {
                return Some(ControlId::CollectionFilter);
            }
            if !geometry.scroll_area.contains(x, y) {
                return None;
            }
            for (album_index, rect) in &geometry.genre_album_cards {
                if rect.contains(x, y) {
                    return Some(ControlId::CollectionGenreAlbum(*album_index));
                }
            }
            for (_, index, rect) in &geometry.rows {
                if !rect.contains(x, y) {
                    continue;
                }
                let index = *index;
                let row = model.library.tracks.get(index);
                let current = row.is_some_and(|row| model.player.track_id == Some(row.track.id));
                let loved = row.is_some_and(|row| row.track.love > 0);
                if (current || loved || model.hover == Some(ControlId::ContentTrack(index)))
                    && song_love_rect(*rect).contains(x, y)
                {
                    return Some(ControlId::ContentHeart(index));
                }
                return Some(ControlId::ContentTrack(index));
            }
            None
        }
        CollectionGeometry::Grid(geometry) => {
            if geometry.filter_field.contains(x, y) {
                return Some(ControlId::CollectionFilter);
            }
            if !geometry.list_area.contains(x, y) {
                return None;
            }
            let folders = model.ui.route == Route::Folders;
            let folder_choices =
                folders.then(|| model.library.folder_choices(&model.ui.collection_filter));
            geometry.cells.into_iter().find_map(|(index, rect)| {
                if !rect.contains(x, y) {
                    return None;
                }
                if !folders {
                    return Some(ControlId::CollectionGenre(index));
                }
                if geometry.has_folder_actions {
                    if let Some(choice) = folder_choices
                        .as_ref()
                        .and_then(|choices| choices.get(index))
                    {
                        if model.library.folder_roots.get(choice.index).is_some() {
                            let actions = folder_action_rects(rect, geometry.card_w);
                            if actions.remove.contains(x, y) {
                                return Some(ControlId::CollectionFolderRemove(choice.index));
                            }
                            if actions.reveal.contains(x, y) {
                                return Some(ControlId::CollectionFolderReveal(choice.index));
                            }
                            if actions.songs.contains(x, y) {
                                return Some(ControlId::CollectionFolderSongs(choice.index));
                            }
                        }
                    }
                }
                Some(ControlId::CollectionFolder(index))
            })
        }
        CollectionGeometry::Playlists(geometry) => {
            if !geometry.stage.contains(x, y) {
                return None;
            }
            if let Some(kind) = model.ui.playlist_dialog.as_ref() {
                let dialog = playlist_dialog_geometry(&geometry, kind);
                if dialog.field.is_some_and(|field| field.contains(x, y)) {
                    return Some(ControlId::PlaylistDialogField);
                }
                if dialog.submit.contains(x, y) {
                    return Some(ControlId::PlaylistDialogSubmit);
                }
                if dialog.cancel.contains(x, y) {
                    return Some(ControlId::PlaylistDialogCancel);
                }
                return None;
            }
            if geometry.new_button.contains(x, y) {
                return Some(ControlId::PlaylistNew);
            }
            if !geometry.list_area.contains(x, y) {
                return None;
            }
            geometry.rows.into_iter().find_map(|(index, rect)| {
                if !rect.contains(x, y) {
                    return None;
                }
                let playlist = model.library.playlists.get(index)?;
                let custom = playlist_is_custom(model, playlist);
                if custom && playlist_rename_rect(rect).contains(x, y) {
                    return Some(ControlId::PlaylistEdit(index));
                }
                if custom && playlist_delete_rect(rect).contains(x, y) {
                    return Some(ControlId::PlaylistDelete(index));
                }
                if !custom && playlist_import_rect(rect).contains(x, y) {
                    return Some(ControlId::PlaylistImport(index));
                }
                Some(ControlId::CollectionPlaylist(index))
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
        CollectionGeometry::Detail(geometry) => {
            draw_detail(renderer, model, &geometry, covers);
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
    let filter = geometry.filter_field;
    renderer.draw_rect(
        filter.x,
        filter.y,
        filter.w,
        filter.h,
        16.0,
        theme.glass_input,
    );
    border(renderer, filter, 16.0, theme.glass_border_strong);
    icon(
        renderer,
        icons::SEARCH,
        Rect {
            x: filter.x + 13.0,
            y: filter.y + 9.0,
            w: 14.0,
            h: 14.0,
        },
        theme.muted,
    );
    let filter_empty = model.ui.collection_filter.trim().is_empty();
    text(
        renderer,
        &ellipsis(
            if filter_empty {
                "Filtrar artistas"
            } else {
                model.ui.collection_filter.as_str()
            },
            30,
        ),
        Rect {
            x: filter.x + 34.0,
            y: filter.y + 7.0,
            w: (filter.w - 46.0).max(0.0),
            h: 18.0,
        },
        12.5,
        Weight::Normal,
        Align::Left,
        if filter_empty {
            theme.muted
        } else {
            theme.text
        },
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
    if geometry.tiles.is_empty() && !filter_empty {
        draw_empty_state(
            renderer,
            theme,
            geometry.list_area,
            icons::SEARCH,
            "Sin artistas que coincidan",
            "Prueba con otro nombre o borra el filtro.",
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

fn draw_song_scope_row(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &SongGeometry) {
    let (Some(path_rect), Some(clear), Some(subfolders)) = (
        geometry.scope_path,
        geometry.scope_clear,
        geometry.scope_subfolders,
    ) else {
        return;
    };
    let theme = model.theme;
    if path_rect.w > 0.0 {
        renderer.draw_rect(
            path_rect.x,
            path_rect.y,
            path_rect.w,
            path_rect.h,
            9.0,
            theme.glass_card,
        );
        border(renderer, path_rect, 9.0, theme.glass_border);
        icon(
            renderer,
            icons::FOLDER,
            Rect {
                x: path_rect.x + 12.0,
                y: path_rect.y + (path_rect.h - 14.0) * 0.5,
                w: 14.0,
                h: 14.0,
            },
            theme.muted,
        );
        let scope = model.ui.songs_root_scope.as_deref().unwrap_or("");
        let label = format!("Alcance: {scope}");
        let text_width = (path_rect.w - 46.0).max(0.0);
        if text_width > 0.0 {
            let max_chars = ((text_width / 6.4).floor() as usize).clamp(6, 120);
            text_centered(
                renderer,
                &ellipsis(&label, max_chars),
                Rect {
                    x: path_rect.x + 34.0,
                    y: path_rect.y,
                    w: text_width,
                    h: path_rect.h,
                },
                12.0,
                Weight::Normal,
                Align::Left,
                theme.text_secondary,
            );
        }
    }
    if clear.w > 0.0 {
        draw_playlist_button(
            renderer,
            model,
            clear,
            "Ver todas",
            ControlId::SongsScopeClear,
            false,
        );
    }
    if subfolders.w > 0.0 {
        draw_playlist_button(
            renderer,
            model,
            subfolders,
            if model.ui.folder_include_subfolders {
                "Subcarpetas: sí"
            } else {
                "Subcarpetas: no"
            },
            ControlId::SongsSubfoldersToggle,
            model.ui.folder_include_subfolders,
        );
    }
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
    draw_song_scope_row(renderer, model, geometry);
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

fn draw_folder_action_button(
    renderer: &mut Renderer,
    theme: &Theme,
    rect: Rect,
    label: &str,
    hovered: bool,
    destructive: bool,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let fill = if hovered && destructive {
        theme
            .danger
            .with_alpha(if theme.dark { 0.18 } else { 0.12 })
    } else if hovered {
        theme.hover
    } else {
        theme.glass_card
    };
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 6.0, fill);
    border(
        renderer,
        rect,
        6.0,
        if hovered && destructive {
            theme.danger
        } else if hovered {
            theme.accent
        } else {
            theme.glass_border
        },
    );
    text_centered(
        renderer,
        &ellipsis(label, 12),
        rect,
        10.0,
        Weight::SemiBold,
        Align::Center,
        if hovered && destructive {
            theme.danger
        } else if hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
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
    let count = grid_count(model, folders);
    let genre_choices = if folders {
        Vec::new()
    } else {
        model.library.genre_choices(&model.ui.collection_filter)
    };
    let folder_choices = if folders {
        model.library.folder_choices(&model.ui.collection_filter)
    } else {
        Vec::new()
    };
    draw_header(renderer, theme, &geometry.header, label, count, -0.6);
    draw_filter_input(
        renderer,
        model,
        geometry.filter_field,
        if folders {
            "Filtrar carpetas"
        } else {
            "Filtrar géneros"
        },
    );
    if count == 0 {
        let filtered = !model.ui.collection_filter.trim().is_empty();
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
            } else if filtered {
                if folders {
                    "No se encontraron carpetas"
                } else {
                    "No se encontraron géneros"
                }
            } else if folders {
                "Todavía no hay carpetas"
            } else {
                "Todavía no hay géneros"
            },
            if model.loading {
                ""
            } else if filtered {
                "Prueba con otro filtro o límpialo."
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
        let (title, subtitle, artwork, control, folder_root_index) = if folders {
            let Some(item) = folder_choices.get(*index) else {
                continue;
            };
            (
                item.name.clone(),
                format!("{} pistas", item.track_count),
                item.artwork_path.clone(),
                ControlId::CollectionFolder(*index),
                Some(item.index),
            )
        } else {
            let Some(item) = genre_choices.get(*index) else {
                continue;
            };
            (
                item.label.clone(),
                format!("{} pistas", item.track_count),
                item.artwork_path.clone(),
                ControlId::CollectionGenre(*index),
                None,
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
        if folders && geometry.has_folder_actions {
            if let Some(root_index) = folder_root_index
                .filter(|&root_index| model.library.folder_roots.get(root_index).is_some())
            {
                let actions = folder_action_rects(*rect, geometry.card_w);
                draw_folder_action_button(
                    renderer,
                    theme,
                    actions.remove,
                    "Quitar",
                    model.hover == Some(ControlId::CollectionFolderRemove(root_index)),
                    true,
                );
                draw_folder_action_button(
                    renderer,
                    theme,
                    actions.reveal,
                    "Explorar",
                    model.hover == Some(ControlId::CollectionFolderReveal(root_index)),
                    false,
                );
                draw_folder_action_button(
                    renderer,
                    theme,
                    actions.songs,
                    "Canciones",
                    model.hover == Some(ControlId::CollectionFolderSongs(root_index)),
                    false,
                );
            }
        }
    }
    renderer.pop_clip();
}

fn draw_detail_back_button(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &DetailGeometry,
) {
    let theme = model.theme;
    let back = geometry.back_button;
    let hovered = model.hover == Some(ControlId::CollectionBack);
    let radius = back.h * 0.5;
    renderer.draw_rect(
        back.x,
        back.y,
        back.w,
        back.h,
        radius,
        if hovered {
            theme.glass_card_hover
        } else {
            theme.glass_card
        },
    );
    border(
        renderer,
        back,
        radius,
        if hovered {
            theme.glass_border_strong
        } else {
            theme.glass_border
        },
    );
    let ink = if hovered {
        theme.text
    } else {
        theme.text_secondary
    };
    let icon_size = 14.0;
    icon(
        renderer,
        icons::BACK,
        Rect {
            x: back.x + 12.0,
            y: back.y + (back.h - icon_size) * 0.5,
            w: icon_size,
            h: icon_size,
        },
        ink,
    );
    let label_rect = Rect {
        x: back.x + 32.0,
        y: back.y,
        w: (back.w - 42.0).max(0.0),
        h: back.h,
    };
    let max_chars = ((label_rect.w / 6.4).floor() as usize).max(4);
    text_centered(
        renderer,
        &ellipsis(geometry.kind.back_label(), max_chars),
        label_rect,
        12.0,
        Weight::Medium,
        Align::Left,
        ink,
    );
}

fn draw_detail_filter(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &DetailGeometry) {
    draw_filter_input(
        renderer,
        model,
        geometry.filter_field,
        geometry.kind.filter_placeholder(),
    );
}

fn draw_filter_input(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    filter: Rect,
    placeholder: &str,
) {
    let theme = model.theme;
    let radius = filter.h * 0.5;
    renderer.draw_rect(
        filter.x,
        filter.y,
        filter.w,
        filter.h,
        radius,
        theme.glass_input,
    );
    border(
        renderer,
        filter,
        radius,
        if model.hover == Some(ControlId::CollectionFilter) {
            theme.accent
        } else {
            theme.glass_border_strong
        },
    );
    icon(
        renderer,
        icons::SEARCH,
        Rect {
            x: filter.x + 15.0,
            y: filter.y + (filter.h - 14.0) * 0.5,
            w: 14.0,
            h: 14.0,
        },
        theme.muted,
    );
    let empty = model.ui.collection_filter.is_empty();
    let shown = if empty {
        placeholder
    } else {
        model.ui.collection_filter.as_str()
    };
    let max_chars = (((filter.w - 52.0).max(0.0) / 6.8).floor() as usize).clamp(4, 44);
    text(
        renderer,
        &ellipsis(shown, max_chars),
        Rect {
            x: filter.x + 38.0,
            y: filter.y + (filter.h - 18.0) * 0.5,
            w: (filter.w - 52.0).max(0.0),
            h: 18.0,
        },
        13.0,
        Weight::Normal,
        Align::Left,
        if empty { theme.muted } else { theme.text },
    );
}

fn draw_detail_navigation(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &DetailGeometry,
) {
    let theme = model.theme;
    if let Some(up) = geometry.up_button {
        let hovered = model.hover == Some(ControlId::CollectionUp);
        renderer.draw_rect(
            up.x,
            up.y,
            up.w,
            up.h,
            RADIUS_SM,
            if hovered {
                theme.glass_card_hover
            } else {
                theme.glass_card
            },
        );
        border(
            renderer,
            up,
            RADIUS_SM,
            if hovered {
                theme.glass_border_strong
            } else {
                theme.glass_border
            },
        );
        let ink = if hovered {
            theme.text
        } else {
            theme.text_secondary
        };
        icon(
            renderer,
            icons::BACK,
            Rect {
                x: up.x + 8.0,
                y: up.y + (up.h - 12.0) * 0.5,
                w: 12.0,
                h: 12.0,
            },
            ink,
        );
        text(
            renderer,
            &ellipsis("Subir", 8),
            Rect {
                x: up.x + 24.0,
                y: up.y,
                w: (up.w - 30.0).max(0.0),
                h: up.h,
            },
            12.0,
            Weight::SemiBold,
            Align::Left,
            ink,
        );
    }
    for (index, (rect, label)) in geometry.crumbs.iter().enumerate() {
        let hovered = model.hover == Some(ControlId::CollectionCrumb(index));
        let current = index + 1 == geometry.crumbs.len();
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            RADIUS_SM,
            if hovered {
                theme.glass_card_hover
            } else {
                theme.glass_card
            },
        );
        border(
            renderer,
            *rect,
            RADIUS_SM,
            if current || hovered {
                theme.glass_border_strong
            } else {
                theme.glass_border
            },
        );
        let max_chars = (((rect.w - 16.0).max(0.0) / 6.4).floor() as usize).clamp(3, 28);
        text(
            renderer,
            &ellipsis(label, max_chars),
            Rect {
                x: rect.x + 8.0,
                y: rect.y,
                w: (rect.w - 16.0).max(0.0),
                h: rect.h,
            },
            12.0,
            if current {
                Weight::SemiBold
            } else {
                Weight::Normal
            },
            Align::Left,
            if current {
                theme.text
            } else {
                theme.text_secondary
            },
        );
    }
    for (index, (rect, name, count)) in geometry.subfolders.iter().enumerate() {
        let hovered = model.hover == Some(ControlId::CollectionSubfolder(index));
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            RADIUS_SM,
            if hovered {
                theme.glass_card_hover
            } else {
                theme.glass_card
            },
        );
        border(
            renderer,
            *rect,
            RADIUS_SM,
            if hovered {
                theme.glass_border_strong
            } else {
                theme.glass_border
            },
        );
        icon(
            renderer,
            icons::FOLDER,
            Rect {
                x: rect.x + 8.0,
                y: rect.y + (rect.h - 13.0) * 0.5,
                w: 13.0,
                h: 13.0,
            },
            if hovered {
                theme.text
            } else {
                theme.text_secondary
            },
        );
        let count_text = count.to_string();
        let count_width = approx_text_width(&count_text, 12.0).max(10.0);
        let name_width = (rect.w - 26.0 - count_width - 18.0).max(0.0);
        let max_chars = ((name_width / 6.3).floor() as usize).clamp(2, 24);
        text(
            renderer,
            &ellipsis(name, max_chars),
            Rect {
                x: rect.x + 26.0,
                y: rect.y,
                w: name_width,
                h: rect.h,
            },
            12.0,
            Weight::Medium,
            Align::Left,
            theme.text,
        );
        text(
            renderer,
            &count_text,
            Rect {
                x: rect.right() - count_width - 8.0,
                y: rect.y,
                w: count_width,
                h: rect.h,
            },
            12.0,
            Weight::Normal,
            Align::Right,
            theme.muted,
        );
    }
}

fn draw_folder_toggle(renderer: &mut Renderer, model: &ViewModel<'_>, rect: Rect) {
    let theme = model.theme;
    let active = model.ui.folder_include_subfolders;
    let hovered = model.hover == Some(ControlId::CollectionFolderToggle);
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        RADIUS_SM,
        if hovered {
            theme.glass_card_hover
        } else {
            theme.glass_card
        },
    );
    border(
        renderer,
        rect,
        RADIUS_SM,
        if active || hovered {
            theme.glass_border_strong
        } else {
            theme.glass_border
        },
    );
    let box_size = 18.0;
    let check = Rect {
        x: rect.x + 12.0,
        y: rect.y + (rect.h - box_size) * 0.5,
        w: box_size,
        h: box_size,
    };
    if active {
        renderer.draw_rect(check.x, check.y, check.w, check.h, 5.0, theme.accent);
        icon(
            renderer,
            icons::CHECK,
            check.inset(3.0),
            readable_ink(theme.accent),
        );
    } else {
        renderer.draw_rect(check.x, check.y, check.w, check.h, 5.0, theme.glass_input);
        border(renderer, check, 5.0, theme.glass_border_strong);
    }
    let label_rect = Rect {
        x: check.right() + 8.0,
        y: rect.y,
        w: (rect.right() - check.right() - 18.0).max(0.0),
        h: rect.h,
    };
    let max_chars = ((label_rect.w / 5.2).floor() as usize).clamp(4, 32);
    text_centered(
        renderer,
        &ellipsis("Incluir subcarpetas", max_chars),
        label_rect,
        12.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
}

fn draw_detail_table_header(
    renderer: &mut Renderer,
    theme: &Theme,
    table: Rect,
    columns: SongColumns,
) {
    renderer.draw_rect(
        table.x,
        table.y,
        table.w,
        table.h,
        RADIUS_MD,
        theme.glass_card,
    );
    border(renderer, table, RADIUS_MD, theme.glass_border);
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
}

#[allow(clippy::too_many_arguments)]
fn draw_detail_track_row(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    row_number: usize,
    library_index: usize,
    rect: Rect,
    columns: SongColumns,
) {
    let theme = model.theme;
    let Some(row) = model.library.tracks.get(library_index) else {
        return;
    };
    let current = model.player.track_id == Some(row.track.id);
    let hovered = matches!(
        model.hover,
        Some(ControlId::ContentTrack(index) | ControlId::ContentHeart(index))
            if index == library_index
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
        let love = song_love_rect(rect);
        let love_hovered = model.hover == Some(ControlId::ContentHeart(library_index));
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

fn draw_genre_album_shelf(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &DetailGeometry,
    covers: CoverLookup<'_>,
) {
    if geometry.genre_album_count == 0 {
        return;
    }
    let theme = model.theme;
    if let Some(label) = geometry.genre_shelf_label {
        text_face(
            renderer,
            &format!("Álbumes del género · {}", geometry.genre_album_count),
            label,
            10.5,
            Weight::SemiBold,
            FontFace::Ui,
            Align::Left,
            theme.muted,
        );
    }
    for (album_index, rect) in &geometry.genre_album_cards {
        let Some(album) = model.library.albums.get(*album_index) else {
            continue;
        };
        let selected = geometry.selected_genre_album == Some(*album_index);
        let hovered = model.hover == Some(ControlId::CollectionGenreAlbum(*album_index));
        let fill = if selected {
            theme
                .accent
                .with_alpha(if theme.dark { 0.18 } else { 0.12 })
        } else if hovered {
            theme.glass_card_hover
        } else {
            theme.glass_card
        };
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 9.0, fill);
        border(
            renderer,
            *rect,
            9.0,
            if selected {
                theme.accent
            } else if hovered {
                theme.glass_border_strong
            } else {
                theme.glass_border
            },
        );
        let cover = Rect {
            x: rect.x + 6.0,
            y: rect.y + 6.0,
            w: 44.0,
            h: 44.0,
        };
        draw_cover(
            renderer,
            model,
            covers,
            album.artwork_path.as_deref(),
            cover,
            6.0,
        );
        let text_x = cover.right() + 9.0;
        let text_w = (rect.right() - 8.0 - text_x).max(0.0);
        text(
            renderer,
            &ellipsis(&album.title, 28),
            Rect {
                x: text_x,
                y: rect.y + 9.0,
                w: text_w,
                h: 17.0,
            },
            12.0,
            Weight::SemiBold,
            Align::Left,
            if selected {
                theme.accent_ink
            } else {
                theme.text
            },
        );
        text(
            renderer,
            &ellipsis(&album.artist, 24),
            Rect {
                x: text_x,
                y: rect.y + 27.0,
                w: text_w,
                h: 16.0,
            },
            11.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
}

fn draw_detail(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &DetailGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    draw_detail_back_button(renderer, model, geometry);
    let title_chars =
        ((geometry.title.w / (geometry.title_size * 0.52)).floor() as usize).clamp(8, 72);
    text_face_tracked(
        renderer,
        &ellipsis(&geometry.title_text, title_chars),
        geometry.title,
        geometry.title_size,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.55,
    );
    let summary_chars = ((geometry.summary.w / 6.2).floor() as usize).clamp(16, 150);
    text(
        renderer,
        &ellipsis(&geometry.summary_text, summary_chars),
        geometry.summary,
        12.5,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    draw_detail_navigation(renderer, model, geometry);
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
    if let Some(toggle) = geometry.folder_toggle {
        draw_folder_toggle(renderer, model, toggle);
    }
    draw_detail_filter(renderer, model, geometry);
    renderer.push_clip(
        geometry.scroll_area.x,
        geometry.scroll_area.y,
        geometry.scroll_area.w,
        geometry.scroll_area.h,
    );
    draw_genre_album_shelf(renderer, model, geometry, covers);
    draw_detail_table_header(renderer, theme, geometry.table_header, geometry.columns);
    if geometry.rows.is_empty() {
        let filtered = !model.ui.collection_filter.trim().is_empty();
        let (glyph, title, body) = if model.loading {
            (
                if geometry.kind.is_folder() {
                    icons::FOLDER
                } else {
                    icons::GENRES
                },
                "Cargando biblioteca…",
                "",
            )
        } else if geometry.unfiltered_total == 0 {
            match geometry.kind {
                DetailKind::Genre => (
                    icons::GENRES,
                    "No hay canciones en este género",
                    "Elige otro género o vuelve a la lista.",
                ),
                DetailKind::Folder => (
                    icons::FOLDER,
                    "No hay canciones en esta carpeta",
                    "Activa «Incluir subcarpetas» o elige otra carpeta.",
                ),
            }
        } else if filtered {
            (
                icons::MUSIC,
                "No se encontraron canciones",
                "Prueba con otro título, artista, álbum o ruta.",
            )
        } else {
            (icons::MUSIC, "No hay canciones para mostrar", "")
        };
        draw_empty_state(renderer, theme, geometry.empty_area, glyph, title, body);
        renderer.pop_clip();
        return;
    }
    for (row_number, library_index, rect) in &geometry.rows {
        draw_detail_track_row(
            renderer,
            model,
            covers,
            *row_number,
            *library_index,
            *rect,
            geometry.columns,
        );
    }
    renderer.pop_clip();
}

fn draw_playlist_button(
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
    let focused = model.ui.playlist_dialog.is_some()
        && match control {
            ControlId::PlaylistDialogSubmit => {
                model.ui.playlist_dialog_focus == PlaylistDialogFocus::Submit
            }
            ControlId::PlaylistDialogCancel => {
                model.ui.playlist_dialog_focus == PlaylistDialogFocus::Cancel
            }
            _ => false,
        };
    if focused {
        border(
            renderer,
            Rect {
                x: rect.x - 2.0,
                y: rect.y - 2.0,
                w: rect.w + 4.0,
                h: rect.h + 4.0,
            },
            11.0,
            theme.accent,
        );
    }
    text_centered(
        renderer,
        label,
        rect,
        12.5,
        Weight::SemiBold,
        Align::Center,
        if primary {
            readable_ink(fill)
        } else {
            theme.text
        },
    );
}

fn draw_playlist_name_field(renderer: &mut Renderer, model: &ViewModel<'_>, field: Rect) {
    let theme = model.theme;
    let focused = model.ui.playlist_dialog_focus == PlaylistDialogFocus::Field;
    renderer.draw_rect(
        field.x,
        field.y,
        field.w,
        field.h,
        9.0,
        theme.bg.with_alpha(if theme.dark { 0.72 } else { 0.62 }),
    );
    border(
        renderer,
        field,
        9.0,
        if focused { theme.accent } else { theme.border },
    );
    let draft = &model.ui.playlist_draft;
    let len = draft.len();
    let mut cursor = model.ui.playlist_cursor.min(len);
    while cursor > 0 && !draft.is_char_boundary(cursor) {
        cursor -= 1;
    }
    let size = 13.0;
    let weight = Weight::Normal;
    let inner_x = field.x + 12.0;
    let inner_w = (field.w - 24.0).max(1.0);
    let mut view_start = 0usize;
    if !draft.is_empty() {
        let mut caret_width = if cursor >= view_start {
            renderer.measure_text_width(&draft[view_start..cursor], size, weight, FontFace::Ui)
        } else {
            0.0
        };
        while view_start < cursor && caret_width > inner_w - 3.0 {
            let Some(ch) = draft[view_start..].chars().next() else {
                break;
            };
            view_start += ch.len_utf8();
            caret_width = if cursor >= view_start {
                renderer.measure_text_width(&draft[view_start..cursor], size, weight, FontFace::Ui)
            } else {
                0.0
            };
        }
    }
    renderer.push_clip(inner_x, field.y, inner_w, field.h);
    let text_bounds = Rect {
        x: inner_x,
        y: field.y,
        w: inner_w,
        h: field.h,
    };
    if draft.is_empty() {
        text_centered(
            renderer,
            "Nombre de la lista",
            text_bounds,
            size,
            weight,
            Align::Left,
            theme.muted,
        );
    } else {
        if let Some(selection) = model.ui.playlist_selection() {
            let mut sel_start = selection.start.clamp(view_start, len);
            let mut sel_end = selection.end.clamp(view_start, len);
            while sel_start > view_start && !draft.is_char_boundary(sel_start) {
                sel_start -= 1;
            }
            while sel_end > sel_start && !draft.is_char_boundary(sel_end) {
                sel_end -= 1;
            }
            if sel_start < sel_end {
                let x1 = inner_x
                    + renderer.measure_text_width(
                        &draft[view_start..sel_start],
                        size,
                        weight,
                        FontFace::Ui,
                    );
                let x2 = inner_x
                    + renderer.measure_text_width(
                        &draft[view_start..sel_end],
                        size,
                        weight,
                        FontFace::Ui,
                    );
                renderer.draw_rect(
                    x1,
                    field.y + 8.0,
                    (x2 - x1).max(2.0),
                    field.h - 16.0,
                    3.0,
                    theme.accent.with_alpha(0.34),
                );
            }
        }
        text_centered(
            renderer,
            &draft[view_start..],
            text_bounds,
            size,
            weight,
            Align::Left,
            theme.text,
        );
    }
    if focused {
        let caret_x = inner_x
            + renderer.measure_text_width(&draft[view_start..cursor], size, weight, FontFace::Ui);
        renderer.draw_rect(caret_x, field.y + 9.0, 2.0, field.h - 18.0, 1.0, theme.text);
    }
    renderer.pop_clip();
}

fn draw_playlist_dialog(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &PlaylistGeometry,
    kind: &PlaylistDialogKind,
) {
    let theme = model.theme;
    renderer.draw_rect(
        geometry.stage.x,
        geometry.stage.y,
        geometry.stage.w,
        geometry.stage.h,
        0.0,
        theme.bg.with_alpha(if theme.dark { 0.58 } else { 0.42 }),
    );
    let dialog = playlist_dialog_geometry(geometry, kind);
    let panel = dialog.panel;
    renderer.draw_rect(
        panel.x,
        panel.y,
        panel.w,
        panel.h,
        16.0,
        theme
            .elevated
            .with_alpha(if theme.dark { 0.98 } else { 0.99 }),
    );
    border(renderer, panel, 16.0, theme.border);
    if let PlaylistDialogKind::Delete { name, .. } = kind {
        let subtitle = format!(
            "¿Eliminar «{}»? Se borrará su archivo y no se puede deshacer.",
            ellipsis(name, 40)
        );
        draw_playlist_delete_dialog(
            renderer,
            model,
            panel,
            dialog.submit,
            dialog.cancel,
            subtitle,
            "Eliminar",
        );
        return;
    }
    let (title, subtitle, submit_label) = match kind {
        PlaylistDialogKind::Create => (
            "Nueva lista",
            "Escribe un nombre. Podrás guardar canciones en ella después.",
            "Crear",
        ),
        PlaylistDialogKind::Rename { .. } => (
            "Renombrar lista",
            "El nuevo nombre se aplica al archivo de lista gestionado por Ciacco.",
            "Guardar",
        ),
        PlaylistDialogKind::Delete { .. } => unreachable!("handled above"),
    };
    text(
        renderer,
        title,
        Rect {
            x: panel.x + 18.0,
            y: panel.y + 16.0,
            w: panel.w - 36.0,
            h: 28.0,
        },
        20.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        &ellipsis(subtitle, 70),
        Rect {
            x: panel.x + 18.0,
            y: panel.y + 48.0,
            w: panel.w - 36.0,
            h: 22.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    if let Some(field) = dialog.field {
        draw_playlist_name_field(renderer, model, field);
    }
    if let Some(error) = model.ui.playlist_error.as_deref() {
        text_centered(
            renderer,
            &ellipsis(error, 66),
            Rect {
                x: panel.x + 18.0,
                y: dialog.submit.y - 27.0,
                w: panel.w - 36.0,
                h: 21.0,
            },
            11.8,
            Weight::Medium,
            Align::Left,
            theme.warning,
        );
    }
    draw_playlist_button(
        renderer,
        model,
        dialog.submit,
        submit_label,
        ControlId::PlaylistDialogSubmit,
        true,
    );
    draw_playlist_button(
        renderer,
        model,
        dialog.cancel,
        "Cancelar",
        ControlId::PlaylistDialogCancel,
        false,
    );
}

fn draw_playlist_delete_dialog(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    panel: Rect,
    submit: Rect,
    cancel: Rect,
    subtitle: String,
    submit_label: &str,
) {
    let theme = model.theme;
    text(
        renderer,
        "Eliminar lista",
        Rect {
            x: panel.x + 18.0,
            y: panel.y + 18.0,
            w: panel.w - 36.0,
            h: 28.0,
        },
        20.0,
        Weight::SemiBold,
        Align::Left,
        theme.warning,
    );
    text_centered(
        renderer,
        &ellipsis(&subtitle, 90),
        Rect {
            x: panel.x + 18.0,
            y: panel.y + 62.0,
            w: panel.w - 36.0,
            h: 26.0,
        },
        13.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    if let Some(error) = model.ui.playlist_error.as_deref() {
        text_centered(
            renderer,
            &ellipsis(error, 70),
            Rect {
                x: panel.x + 18.0,
                y: submit.y - 25.0,
                w: panel.w - 36.0,
                h: 20.0,
            },
            11.8,
            Weight::Medium,
            Align::Left,
            theme.warning,
        );
    }
    draw_playlist_button(
        renderer,
        model,
        submit,
        submit_label,
        ControlId::PlaylistDialogSubmit,
        true,
    );
    draw_playlist_button(
        renderer,
        model,
        cancel,
        "Cancelar",
        ControlId::PlaylistDialogCancel,
        false,
    );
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
    draw_playlist_button(
        renderer,
        model,
        geometry.new_button,
        "Nueva lista",
        ControlId::PlaylistNew,
        true,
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
        if let Some(kind) = model.ui.playlist_dialog.as_ref() {
            draw_playlist_dialog(renderer, model, geometry, kind);
        }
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
        let custom = playlist_is_custom(model, playlist);
        let action_hovered = custom
            && matches!(
                model.hover,
                Some(ControlId::PlaylistEdit(i) | ControlId::PlaylistDelete(i)) if i == *index
            );
        let hovered = model.hover == Some(ControlId::CollectionPlaylist(*index)) || action_hovered;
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
        let action_width = if custom {
            72.0
        } else {
            PLAYLIST_IMPORT_WIDTH + 8.0
        };
        let text_width = (rect.w - 64.0 - action_width).max(56.0);
        let title_chars = ((text_width / 6.6).floor() as usize).clamp(6, 30);
        text(
            renderer,
            &ellipsis(&playlist.name, title_chars),
            Rect {
                x: rect.x + 54.0,
                y: rect.y + 8.0,
                w: text_width,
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
                w: text_width,
                h: 18.0,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
        if custom {
            let rename = playlist_rename_rect(*rect);
            let delete = playlist_delete_rect(*rect);
            let action_ink = if hovered {
                theme.text_secondary
            } else {
                theme.muted
            };
            if model.hover == Some(ControlId::PlaylistEdit(*index)) {
                renderer.draw_rect(rename.x, rename.y, rename.w, rename.h, 6.0, theme.hover);
            }
            if model.hover == Some(ControlId::PlaylistDelete(*index)) {
                renderer.draw_rect(delete.x, delete.y, delete.w, delete.h, 6.0, theme.hover);
            }
            text_centered(
                renderer,
                "✎",
                rename,
                13.0,
                Weight::SemiBold,
                Align::Center,
                action_ink,
            );
            icon_stroked(renderer, icons::DELETE, delete.inset(5.0), 1.6, action_ink);
        } else {
            draw_playlist_button(
                renderer,
                model,
                playlist_import_rect(*rect),
                "Importar",
                ControlId::PlaylistImport(*index),
                false,
            );
        }
    }
    renderer.pop_clip();
    if let Some(kind) = model.ui.playlist_dialog.as_ref() {
        draw_playlist_dialog(renderer, model, geometry, kind);
    }
}

pub fn managed_playlist_editor_rect(model: &ViewModel<'_>) -> Rect {
    let stage = model.layout.stage;
    let pane_width = playlist_pane_width(stage);
    Rect {
        x: stage.x + pane_width,
        y: stage.y,
        w: (stage.w - pane_width).max(0.0),
        h: stage.h,
    }
}

fn managed_candidate_add_rect(row: Rect) -> Rect {
    Rect {
        x: row.right() - 8.0 - 72.0,
        y: row.y + (row.h - 26.0) * 0.5,
        w: 72.0,
        h: 26.0,
    }
}

fn managed_row_action_rects(row: Rect) -> (Rect, Rect, Rect) {
    let y = row.y + (row.h - PLAYLIST_ACTION_SIZE) * 0.5;
    let remove = Rect {
        x: row.right() - 6.0 - PLAYLIST_ACTION_SIZE,
        y,
        w: PLAYLIST_ACTION_SIZE,
        h: PLAYLIST_ACTION_SIZE,
    };
    let down = Rect {
        x: remove.x - PLAYLIST_ACTION_GAP - PLAYLIST_ACTION_SIZE,
        y,
        w: PLAYLIST_ACTION_SIZE,
        h: PLAYLIST_ACTION_SIZE,
    };
    let up = Rect {
        x: down.x - PLAYLIST_ACTION_GAP - PLAYLIST_ACTION_SIZE,
        y,
        w: PLAYLIST_ACTION_SIZE,
        h: PLAYLIST_ACTION_SIZE,
    };
    (up, down, remove)
}

fn managed_playlist_geometry(
    model: &ViewModel<'_>,
    view: &ManagedPlaylistView<'_>,
) -> ManagedPlaylistGeometry {
    let detail = managed_playlist_editor_rect(model);
    let add_label = if detail.w < 430.0 {
        "Añadir"
    } else {
        "Añadir canciones"
    };
    let add_width = if detail.w < 430.0 { 86.0 } else { 144.0 };
    let add_x = (detail.right() - 148.0 - add_width).max(detail.x + 20.0);
    let add_button = Rect {
        x: add_x,
        y: detail.y + 14.0,
        w: add_width.min((detail.right() - 20.0 - add_x).max(0.0)),
        h: 34.0,
    };
    let title_x = detail.x + 22.0;
    let title = Rect {
        x: title_x,
        y: detail.y + 12.0,
        w: (add_button.x - 12.0 - title_x).max(0.0),
        h: 26.0,
    };
    let meta = Rect {
        x: title_x,
        y: detail.y + 39.0,
        w: title.w,
        h: 18.0,
    };
    let divider = Rect {
        x: detail.x + 20.0,
        y: detail.y + 64.0,
        w: (detail.w - 40.0).max(0.0),
        h: 1.0,
    };
    let banner_text = view
        .error
        .filter(|message| !message.trim().is_empty())
        .or_else(|| view.notice.filter(|message| !message.trim().is_empty()));
    let banner = banner_text.map(|_| Rect {
        x: detail.x + 20.0,
        y: divider.bottom() + 8.0,
        w: (detail.w - 40.0).max(0.0),
        h: 30.0,
    });
    let mut next_y = banner
        .map(|rect| rect.bottom() + 10.0)
        .unwrap_or(divider.bottom() + 10.0);

    let picker = view.add_open.then(|| {
        let panel = Rect {
            x: detail.x + 20.0,
            y: next_y,
            w: (detail.w - 40.0).max(0.0),
            h: 0.0,
        };
        let header_h = PLAYLIST_PICKER_HEADER_HEIGHT;
        let visible_count = view.add_candidates.len().min(PLAYLIST_PICKER_ROWS);
        let body_h = if view.add_candidates.is_empty() {
            44.0
        } else {
            visible_count as f32 * PLAYLIST_PICKER_ROW
        };
        let panel = Rect {
            h: header_h + PLAYLIST_PICKER_SEARCH_HEIGHT + PLAYLIST_PICKER_SEARCH_GAP + body_h + 8.0,
            ..panel
        };
        let header = Rect {
            x: panel.x + 14.0,
            y: panel.y + 6.0,
            w: (panel.w - 14.0 - 8.0 - 26.0 - 12.0).max(0.0),
            h: 26.0,
        };
        let close = Rect {
            x: panel.right() - 8.0 - 26.0,
            y: panel.y + 6.0,
            w: 26.0,
            h: 26.0,
        };
        let search = Rect {
            x: panel.x + 10.0,
            y: panel.y + header_h,
            w: (panel.w - 20.0).max(0.0),
            h: PLAYLIST_PICKER_SEARCH_HEIGHT,
        };
        let body = Rect {
            x: panel.x + 8.0,
            y: search.bottom() + PLAYLIST_PICKER_SEARCH_GAP,
            w: (panel.w - 16.0).max(0.0),
            h: body_h,
        };
        let add_scroll = view.add_scroll.max(0.0);
        let content_height =
            (view.add_candidates.len() as f32 * PLAYLIST_PICKER_ROW - PLAYLIST_TRACK_GAP).max(0.0);
        let scroll_max = (content_height - body.h).max(0.0);
        let first =
            ((add_scroll / PLAYLIST_PICKER_ROW).floor() as usize).min(view.add_candidates.len());
        let visible = ((body.h / PLAYLIST_PICKER_ROW).ceil() as usize + 2)
            .min(view.add_candidates.len().saturating_sub(first));
        let mut rows = Vec::with_capacity(visible);
        for index in first..first + visible {
            rows.push((
                index,
                Rect {
                    x: body.x,
                    y: body.y + index as f32 * PLAYLIST_PICKER_ROW - add_scroll,
                    w: body.w,
                    h: PLAYLIST_PICKER_ROW - PLAYLIST_TRACK_GAP,
                },
            ));
        }
        ManagedPickerGeometry {
            panel,
            header,
            close,
            search,
            body,
            rows,
            scroll_max,
        }
    });
    if let Some(picker) = &picker {
        next_y = picker.panel.bottom() + 10.0;
    }

    let list_area = Rect {
        x: detail.x + 16.0,
        y: next_y,
        w: (detail.w - 32.0).max(0.0),
        h: (detail.bottom() - 12.0 - next_y).max(0.0),
    };
    let track_scroll = view.track_scroll.max(0.0);
    let track_content_height =
        (view.tracks.len() as f32 * PLAYLIST_TRACK_HEIGHT - PLAYLIST_TRACK_GAP).max(0.0);
    let track_scroll_max = (track_content_height - list_area.h).max(0.0);
    let first = ((track_scroll / PLAYLIST_TRACK_HEIGHT).floor() as usize).min(view.tracks.len());
    let visible = ((list_area.h / PLAYLIST_TRACK_HEIGHT).ceil() as usize + 2)
        .min(view.tracks.len().saturating_sub(first));
    let mut rows = Vec::with_capacity(visible);
    for index in first..first + visible {
        rows.push((
            index,
            Rect {
                x: list_area.x,
                y: list_area.y + index as f32 * PLAYLIST_TRACK_HEIGHT - track_scroll,
                w: list_area.w,
                h: PLAYLIST_TRACK_HEIGHT - PLAYLIST_TRACK_GAP,
            },
        ));
    }

    ManagedPlaylistGeometry {
        detail,
        title,
        meta,
        divider,
        add_button,
        add_label,
        banner,
        picker,
        list_area,
        rows,
        track_scroll_max,
    }
}

pub fn managed_playlist_scroll_limits(
    model: &ViewModel<'_>,
    view: &ManagedPlaylistView<'_>,
) -> (f32, f32) {
    let geometry = managed_playlist_geometry(model, view);
    let add_scroll_max = geometry
        .picker
        .as_ref()
        .map_or(0.0, |picker| picker.scroll_max);
    (geometry.track_scroll_max, add_scroll_max)
}

pub fn managed_playlist_picker_contains(
    model: &ViewModel<'_>,
    view: &ManagedPlaylistView<'_>,
    x: f32,
    y: f32,
) -> bool {
    let geometry = managed_playlist_geometry(model, view);
    geometry
        .picker
        .as_ref()
        .is_some_and(|picker| picker.search.contains(x, y) || picker.body.contains(x, y))
}

pub fn managed_playlist_hit_test(
    model: &ViewModel<'_>,
    view: &ManagedPlaylistView<'_>,
    x: f32,
    y: f32,
) -> Option<ManagedPlaylistControl> {
    let geometry = managed_playlist_geometry(model, view);
    if !geometry.detail.contains(x, y) {
        return None;
    }
    if view.error.is_some_and(|message| !message.trim().is_empty())
        && geometry.banner.is_some_and(|banner| banner.contains(x, y))
    {
        return Some(ManagedPlaylistControl::Retry);
    }
    if geometry.add_button.contains(x, y) {
        return Some(ManagedPlaylistControl::AddToggle);
    }
    if let Some(picker) = &geometry.picker {
        if picker.close.contains(x, y) {
            return Some(ManagedPlaylistControl::AddClose);
        }
        if picker.search.contains(x, y) {
            return Some(ManagedPlaylistControl::AddSearch);
        }
        if picker.body.contains(x, y) {
            for (index, row) in &picker.rows {
                if row.contains(x, y) {
                    return managed_candidate_add_rect(*row)
                        .contains(x, y)
                        .then_some(ManagedPlaylistControl::AddCandidate(*index));
                }
            }
            return None;
        }
    }
    if geometry.list_area.contains(x, y) {
        for (index, row) in &geometry.rows {
            if !row.contains(x, y) {
                continue;
            }
            let (up, down, remove) = managed_row_action_rects(*row);
            if up.contains(x, y) {
                return (*index > 0).then_some(ManagedPlaylistControl::MoveTrackUp(*index));
            }
            if down.contains(x, y) {
                return (*index + 1 < view.tracks.len())
                    .then_some(ManagedPlaylistControl::MoveTrackDown(*index));
            }
            if remove.contains(x, y) {
                return Some(ManagedPlaylistControl::RemoveTrack(*index));
            }
            let playable = view.tracks.get(*index).is_some_and(|track| track.playable);
            return playable.then_some(ManagedPlaylistControl::PlayTrack(*index));
        }
    }
    None
}

fn draw_managed_pill(
    renderer: &mut Renderer,
    theme: &Theme,
    rect: Rect,
    label: &str,
    hovered: bool,
    primary: bool,
    font_size: f32,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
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
        font_size,
        Weight::SemiBold,
        Align::Center,
        if primary {
            readable_ink(fill)
        } else {
            theme.text
        },
    );
}

fn draw_managed_track_action(
    renderer: &mut Renderer,
    theme: &Theme,
    rect: Rect,
    hovered: bool,
    enabled: bool,
    control: ManagedPlaylistControl,
) {
    if hovered && enabled {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 6.0, theme.hover);
    }
    let destructive = matches!(control, ManagedPlaylistControl::RemoveTrack(_));
    let color = if !enabled {
        theme.muted.with_alpha(0.28)
    } else if hovered && destructive {
        theme.danger
    } else if hovered {
        theme.text
    } else {
        theme.text_secondary
    };
    match control {
        ManagedPlaylistControl::MoveTrackUp(_) => text_centered(
            renderer,
            "↑",
            rect,
            13.5,
            Weight::SemiBold,
            Align::Center,
            color,
        ),
        ManagedPlaylistControl::MoveTrackDown(_) => text_centered(
            renderer,
            "↓",
            rect,
            13.5,
            Weight::SemiBold,
            Align::Center,
            color,
        ),
        ManagedPlaylistControl::RemoveTrack(_) => {
            icon_stroked(renderer, icons::DELETE, rect.inset(6.0), 1.6, color);
        }
        _ => {}
    }
}

fn draw_managed_scrollbar(
    renderer: &mut Renderer,
    theme: &Theme,
    viewport: Rect,
    content_height: f32,
    scroll: f32,
    scroll_max: f32,
) {
    if scroll_max <= 0.0 || viewport.h <= 0.0 || content_height <= 0.0 {
        return;
    }
    let track_x = viewport.right() - 5.0;
    let track_y = viewport.y + 4.0;
    let track_h = (viewport.h - 8.0).max(0.0);
    renderer.draw_rect(track_x, track_y, 4.0, track_h, 2.0, theme.glass_border);
    let thumb_h = (track_h * viewport.h / content_height).clamp(24.0_f32.min(track_h), track_h);
    let thumb_y = track_y + (track_h - thumb_h) * (scroll / scroll_max).clamp(0.0, 1.0);
    renderer.draw_rect(track_x, thumb_y, 4.0, thumb_h, 2.0, theme.muted);
}

fn draw_managed_add_search(
    renderer: &mut Renderer,
    theme: &Theme,
    field: Rect,
    query: &str,
    focused: bool,
    hovered: bool,
) {
    if field.w <= 0.0 || field.h <= 0.0 {
        return;
    }
    renderer.draw_rect(field.x, field.y, field.w, field.h, 9.0, theme.glass_input);
    border(
        renderer,
        field,
        9.0,
        if focused {
            theme.accent
        } else if hovered {
            theme.glass_border_strong
        } else {
            theme.glass_border
        },
    );
    icon(
        renderer,
        icons::SEARCH,
        Rect {
            x: field.x + 11.0,
            y: field.y + (field.h - 14.0) * 0.5,
            w: 14.0,
            h: 14.0,
        },
        theme.muted,
    );
    let inner_x = field.x + 34.0;
    let inner_w = (field.w - 46.0).max(0.0);
    if inner_w <= 0.0 {
        return;
    }
    let inner_right = inner_x + inner_w;
    let size = 12.5;
    let weight = Weight::Normal;
    renderer.push_clip(inner_x, field.y, inner_w, field.h);
    if query.is_empty() {
        text_centered(
            renderer,
            "Filtrar canciones…",
            Rect {
                x: inner_x,
                y: field.y,
                w: inner_w,
                h: field.h,
            },
            size,
            weight,
            Align::Left,
            theme.muted,
        );
        if focused {
            renderer.draw_rect(inner_x, field.y + 8.0, 2.0, field.h - 16.0, 1.0, theme.text);
        }
    } else {
        let width = renderer.measure_text_width(query, size, weight, FontFace::Ui);
        let text_x = if width + 5.0 > inner_w {
            inner_right - width - 2.0
        } else {
            inner_x
        };
        text_centered(
            renderer,
            query,
            Rect {
                x: text_x,
                y: field.y,
                w: (inner_right - text_x).max(1.0),
                h: field.h,
            },
            size,
            weight,
            Align::Left,
            theme.text,
        );
        if focused {
            let caret_x = (text_x + width).min(inner_right - 2.0);
            renderer.draw_rect(caret_x, field.y + 8.0, 2.0, field.h - 16.0, 1.0, theme.text);
        }
    }
    renderer.pop_clip();
}

pub fn draw_managed_playlist(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    view: &ManagedPlaylistView<'_>,
) {
    let geometry = managed_playlist_geometry(model, view);
    if geometry.detail.w <= 1.0 || geometry.detail.h <= 1.0 {
        return;
    }
    let theme = model.theme;
    renderer.push_clip(
        geometry.detail.x,
        geometry.detail.y,
        geometry.detail.w,
        geometry.detail.h,
    );
    text_face(
        renderer,
        &ellipsis(view.name, 48),
        geometry.title,
        20.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let meta_text = if view.tracks.len() == 1 {
        "1 canción · lista nativa".to_owned()
    } else {
        format!("{} canciones · lista nativa", view.tracks.len())
    };
    text_centered(
        renderer,
        &meta_text,
        geometry.meta,
        12.0,
        Weight::Normal,
        Align::Left,
        theme.muted,
    );
    draw_managed_pill(
        renderer,
        theme,
        geometry.add_button,
        geometry.add_label,
        view.hover == Some(ManagedPlaylistControl::AddToggle),
        true,
        12.5,
    );
    renderer.draw_rect(
        geometry.divider.x,
        geometry.divider.y,
        geometry.divider.w,
        1.0,
        0.0,
        theme.glass_border,
    );

    if let Some(rect) = geometry.banner {
        let error = view.error.filter(|message| !message.trim().is_empty());
        let notice = view.notice.filter(|message| !message.trim().is_empty());
        let message = error.or(notice).unwrap_or("");
        let retry_hovered = error.is_some() && view.hover == Some(ManagedPlaylistControl::Retry);
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 8.0, theme.elevated);
        border(
            renderer,
            rect,
            8.0,
            if retry_hovered {
                theme.accent
            } else if error.is_some() {
                theme.danger
            } else {
                theme.border
            },
        );
        let label = if error.is_some() {
            format!("{message}  ·  Reintentar")
        } else {
            message.to_owned()
        };
        text_centered(
            renderer,
            &ellipsis(&label, 120),
            Rect {
                x: rect.x + 12.0,
                y: rect.y,
                w: (rect.w - 24.0).max(0.0),
                h: rect.h,
            },
            12.0,
            Weight::Medium,
            Align::Left,
            if error.is_some() {
                theme.text
            } else {
                theme.text_secondary
            },
        );
    }

    if let Some(picker) = &geometry.picker {
        renderer.draw_rect(
            picker.panel.x,
            picker.panel.y,
            picker.panel.w,
            picker.panel.h,
            12.0,
            theme.elevated,
        );
        border(renderer, picker.panel, 12.0, theme.border);
        let title = if view.name.trim().is_empty() {
            "Añadir canciones".to_owned()
        } else {
            format!("Añadir a «{}»", ellipsis(view.name, 34))
        };
        text_centered(
            renderer,
            &ellipsis(&title, 56),
            picker.header,
            13.0,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        let close_hovered = view.hover == Some(ManagedPlaylistControl::AddClose);
        if close_hovered {
            renderer.draw_rect(
                picker.close.x,
                picker.close.y,
                picker.close.w,
                picker.close.h,
                6.0,
                theme.hover,
            );
        }
        icon(
            renderer,
            icons::CLOSE,
            picker.close.inset(6.0),
            if close_hovered {
                theme.text
            } else {
                theme.text_secondary
            },
        );
        draw_managed_add_search(
            renderer,
            theme,
            picker.search,
            view.add_query,
            view.add_query_focused,
            view.hover == Some(ManagedPlaylistControl::AddSearch),
        );
        renderer.push_clip(picker.body.x, picker.body.y, picker.body.w, picker.body.h);
        if view.add_candidates.is_empty() {
            text_centered(
                renderer,
                if view.add_query.trim().is_empty() {
                    "No hay canciones nuevas para añadir."
                } else {
                    "No hay canciones que coincidan con el filtro."
                },
                Rect {
                    x: picker.body.x + 8.0,
                    y: picker.body.y,
                    w: (picker.body.w - 16.0).max(0.0),
                    h: picker.body.h,
                },
                12.0,
                Weight::Normal,
                Align::Center,
                theme.muted,
            );
        } else {
            for (index, row) in &picker.rows {
                let Some(candidate) = view.add_candidates.get(*index) else {
                    continue;
                };
                let add = managed_candidate_add_rect(*row);
                let hovered = view.hover == Some(ManagedPlaylistControl::AddCandidate(*index));
                renderer.draw_rect(
                    row.x,
                    row.y,
                    row.w,
                    row.h,
                    8.0,
                    if hovered {
                        theme.hover
                    } else {
                        theme.glass_card
                    },
                );
                let text_x = row.x + 12.0;
                let text_w = (add.x - 10.0 - text_x).max(0.0);
                let title = if candidate.title.trim().is_empty() {
                    "Pista sin título"
                } else {
                    candidate.title.as_str()
                };
                text_centered(
                    renderer,
                    &ellipsis(title, 64),
                    Rect {
                        x: text_x,
                        y: row.y + 4.0,
                        w: text_w,
                        h: 18.0,
                    },
                    12.5,
                    Weight::SemiBold,
                    Align::Left,
                    theme.text,
                );
                let artist = if candidate.artist.trim().is_empty() {
                    "Artista desconocido"
                } else {
                    candidate.artist.as_str()
                };
                text_centered(
                    renderer,
                    &ellipsis(artist, 70),
                    Rect {
                        x: text_x,
                        y: row.y + 22.0,
                        w: text_w,
                        h: 16.0,
                    },
                    11.5,
                    Weight::Normal,
                    Align::Left,
                    theme.text_secondary,
                );
                draw_managed_pill(renderer, theme, add, "Agregar", hovered, true, 11.5);
            }
        }
        renderer.pop_clip();
        if picker.scroll_max > 0.0 {
            let content_height = (view.add_candidates.len() as f32 * PLAYLIST_PICKER_ROW
                - PLAYLIST_TRACK_GAP)
                .max(0.0);
            draw_managed_scrollbar(
                renderer,
                theme,
                picker.body,
                content_height,
                view.add_scroll.max(0.0),
                picker.scroll_max,
            );
        }
    }

    if geometry.list_area.h > 0.0 {
        renderer.push_clip(
            geometry.list_area.x,
            geometry.list_area.y,
            geometry.list_area.w,
            geometry.list_area.h,
        );
        if view.tracks.is_empty() {
            draw_empty_state(
                renderer,
                theme,
                geometry.list_area,
                icons::LIST,
                "Esta lista está vacía",
                if view.add_open {
                    "Elige una canción de tu biblioteca arriba para agregarla."
                } else {
                    "Usa «Añadir canciones» para agregar pistas de tu biblioteca."
                },
            );
        } else {
            for (index, row) in &geometry.rows {
                let Some(track) = view.tracks.get(*index) else {
                    continue;
                };
                let (up, down, remove) = managed_row_action_rects(*row);
                let action_hovered = matches!(
                    view.hover,
                    Some(
                        ManagedPlaylistControl::RemoveTrack(i)
                            | ManagedPlaylistControl::MoveTrackUp(i)
                            | ManagedPlaylistControl::MoveTrackDown(i)
                    ) if i == *index
                );
                let row_hovered =
                    view.hover == Some(ManagedPlaylistControl::PlayTrack(*index)) || action_hovered;
                let current = view.playing_index == Some(*index);
                if current {
                    renderer.draw_rect(
                        row.x,
                        row.y,
                        row.w,
                        row.h,
                        8.0,
                        theme
                            .accent
                            .with_alpha(if theme.dark { 0.14 } else { 0.09 }),
                    );
                } else if row_hovered {
                    renderer.draw_rect(row.x, row.y, row.w, row.h, 8.0, theme.hover);
                }
                text_face_centered(
                    renderer,
                    &(*index + 1).to_string(),
                    Rect {
                        x: row.x + 6.0,
                        y: row.y,
                        w: 30.0,
                        h: row.h,
                    },
                    12.0,
                    Weight::SemiBold,
                    FontFace::Mono,
                    Align::Center,
                    if current { theme.accent } else { theme.muted },
                );
                let text_x = row.x + 42.0;
                let text_w = (up.x - 10.0 - text_x).max(0.0);
                let title = if track.title.trim().is_empty() {
                    "Pista sin título"
                } else {
                    track.title.as_str()
                };
                text_centered(
                    renderer,
                    &ellipsis(title, 78),
                    Rect {
                        x: text_x,
                        y: row.y + 4.0,
                        w: text_w,
                        h: 22.0,
                    },
                    13.0,
                    Weight::SemiBold,
                    Align::Left,
                    theme.text,
                );
                let artist_text = if track.artist.trim().is_empty() {
                    if track.playable {
                        "Artista desconocido".to_owned()
                    } else {
                        "No disponible".to_owned()
                    }
                } else if track.playable {
                    track.artist.clone()
                } else {
                    format!("{} · No disponible", track.artist)
                };
                text_centered(
                    renderer,
                    &ellipsis(&artist_text, 88),
                    Rect {
                        x: text_x,
                        y: row.y + 24.0,
                        w: text_w,
                        h: 18.0,
                    },
                    12.0,
                    Weight::Normal,
                    Align::Left,
                    if track.playable {
                        theme.text_secondary
                    } else {
                        theme.muted
                    },
                );
                draw_managed_track_action(
                    renderer,
                    theme,
                    up,
                    view.hover == Some(ManagedPlaylistControl::MoveTrackUp(*index)),
                    *index > 0,
                    ManagedPlaylistControl::MoveTrackUp(*index),
                );
                draw_managed_track_action(
                    renderer,
                    theme,
                    down,
                    view.hover == Some(ManagedPlaylistControl::MoveTrackDown(*index)),
                    *index + 1 < view.tracks.len(),
                    ManagedPlaylistControl::MoveTrackDown(*index),
                );
                draw_managed_track_action(
                    renderer,
                    theme,
                    remove,
                    view.hover == Some(ManagedPlaylistControl::RemoveTrack(*index)),
                    true,
                    ManagedPlaylistControl::RemoveTrack(*index),
                );
            }
        }
        renderer.pop_clip();
        if geometry.track_scroll_max > 0.0 {
            let content_height =
                (view.tracks.len() as f32 * PLAYLIST_TRACK_HEIGHT - PLAYLIST_TRACK_GAP).max(0.0);
            draw_managed_scrollbar(
                renderer,
                theme,
                geometry.list_area,
                content_height,
                view.track_scroll.max(0.0),
                geometry.track_scroll_max,
            );
        }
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
    use crate::state::LibraryData;
    use crate::state::{FolderGroup, TrackRow, UiState};
    use crate::views::ScrollState;
    use ciacco_core::contracts::{PlayerSnapshot, QueueItem};
    use ciacco_core::library::{folder_path_is_within, folder_paths_equal};
    use ciacco_core::models::{AppSettings, PlaybackProgress, Track};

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
            plugins: &[],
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
            lyrics_resolution: None,
            current_cover_path: None,
            effect: None,
            single_click_play: true,
            dpr: 1.25,
            managed_playlist: None,
            local_align_status: None,
            bundled_plugins: &[],
            plugin_catalogue: &[],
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
        assert!((approx_text_width("Álbumes", 28.0) - 109.0).abs() < 2.0);
        assert!((approx_text_width("Artistas", 34.0) - 127.0).abs() < 2.0);
    }

    struct ListFixture {
        theme: Theme,
        layout: ShellLayout,
        player: PlayerSnapshot,
        queue: Vec<QueueItem>,
        progress: PlaybackProgress,
        settings: AppSettings,
        scroll: ScrollState,
    }

    impl ListFixture {
        fn new() -> Self {
            Self {
                theme: Theme::dark(),
                layout: ShellLayout::compute(1280.0, 800.0, false, false),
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

        fn model<'a>(&'a self, ui: &'a UiState, library: &'a LibraryData) -> ViewModel<'a> {
            ViewModel {
                theme: &self.theme,
                palettes: None,
                layout: self.layout,
                ui,
                library,
                plugins: &[],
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

    #[test]
    fn list_indices_use_core_natural_order_scope_and_folded_filter() {
        let mut first = Track {
            id: 1,
            title: "Zeta 2".into(),
            artists: vec!["Ana".into()],
            album_title: "Uno".into(),
            album_key: "Ana|Uno".into(),
            genres: vec!["Canción".into()],
            love: 1,
            ..Track::default()
        };
        first.file_name = "zeta.flac".into();
        let mut second = Track {
            id: 2,
            title: "Alba 10".into(),
            artists: vec!["Beto".into()],
            album_title: "Dos".into(),
            album_key: "Beto|Dos".into(),
            genres: vec!["Rock".into()],
            ..Track::default()
        };
        second.file_name = "alba10.flac".into();
        let mut third = Track {
            id: 3,
            title: "Alba 2".into(),
            artists: vec!["Carla".into()],
            album_title: "Tres".into(),
            album_key: "Carla|Tres".into(),
            genres: vec!["Canción".into()],
            love: 1,
            ..Track::default()
        };
        third.file_name = "alba2.flac".into();
        let library = LibraryData::from_library(
            vec![
                TrackRow::new(first, None),
                TrackRow::new(second, None),
                TrackRow::new(third, None),
            ],
            Vec::new(),
        );
        let fixture = ListFixture::new();
        let mut ui = UiState {
            route: Route::Songs,
            ..UiState::default()
        };
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![2, 1, 0]);

        ui.collection_filter = "CANCION".into();
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![2, 0]);

        ui.route = Route::Favorites;
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![2, 0]);
        ui.collection_filter = "carla".into();
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![2]);

        ui.route = Route::Albums;
        assert!(list_indices(&fixture.model(&ui, &library)).is_empty());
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

    #[test]
    fn playlist_dialog_and_row_actions_fit_and_distinguish_custom_lists() {
        let stage = Rect {
            x: 236.0,
            y: 72.0,
            w: 1024.0,
            h: 656.0,
        };
        let geometry = PlaylistGeometry {
            stage,
            pane: Rect {
                x: stage.x,
                y: stage.y,
                w: 272.0,
                h: stage.h,
            },
            header: HeaderGeometry {
                title: Rect::EMPTY,
                meta: Rect::EMPTY,
                divider: Rect::EMPTY,
            },
            new_button: Rect {
                x: stage.right() - 136.0,
                y: stage.y + 14.0,
                w: 112.0,
                h: 34.0,
            },
            list_area: Rect::EMPTY,
            rows: Vec::new(),
            total_height: stage.h,
        };
        assert!(geometry.new_button.right() <= stage.right());
        let create = playlist_dialog_geometry(&geometry, &PlaylistDialogKind::Create);
        assert!(stage.contains(create.panel.x, create.panel.y));
        assert!(create.panel.right() <= stage.right());
        assert!(create.panel.bottom() <= stage.bottom());
        let field = create.field.expect("campo de nombre");
        assert!(create.panel.contains(field.x, field.y));
        assert!(create.submit.right() < create.cancel.x);
        let delete = playlist_dialog_geometry(
            &geometry,
            &PlaylistDialogKind::Delete {
                path: "lista.m3u8".into(),
                name: "Lista".into(),
            },
        );
        assert!(delete.field.is_none());
        assert!(delete.panel.h < create.panel.h);
        assert!(delete.panel.contains(delete.cancel.x, delete.cancel.y));

        let row = Rect {
            x: 246.0,
            y: 130.0,
            w: 252.0,
            h: 56.0,
        };
        let rename = playlist_rename_rect(row);
        let remove = playlist_delete_rect(row);
        assert!(row.contains(rename.x, rename.y));
        assert!(rename.right() < remove.x);
        assert!(remove.right() <= row.right());
        let custom = ciacco_core::models::Playlist {
            name: "Mía".into(),
            path: "Mía.m3u8".into(),
            folder_name: "Mis listas".into(),
            track_count: 2,
        };
        let scanned = ciacco_core::models::Playlist {
            path: "Escaneada.m3u8".into(),
            folder_name: "Mis listas".into(),
            ..custom.clone()
        };
        let mut ui = UiState::default();
        ui.custom_playlist_paths.insert(custom.path.clone());
        let library = LibraryData::default();
        let fixture = ListFixture::new();
        let model = fixture.model(&ui, &library);
        assert!(playlist_is_custom(&model, &custom));
        assert!(!playlist_is_custom(&model, &scanned));
    }

    fn center(rect: Rect) -> (f32, f32) {
        (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
    }

    #[test]
    fn managed_playlist_tracks_keep_duplicate_occurrences_and_accessible_actions() {
        let tracks = vec![
            ManagedPlaylistTrack::new("Uno", "Ana", true),
            ManagedPlaylistTrack::new("Uno", "Ana", true),
            ManagedPlaylistTrack::new("Perdida", "", false),
        ];
        let view = ManagedPlaylistView {
            name: "Mix",
            tracks: &tracks,
            ..ManagedPlaylistView::default()
        };
        let fixture = ListFixture::new();
        let ui = UiState::default();
        let library = LibraryData::default();
        let model = fixture.model(&ui, &library);
        let stage = fixture.layout.stage;
        let detail = managed_playlist_editor_rect(&model);
        close(detail.x, stage.x + playlist_pane_width(stage));
        close(detail.right(), stage.right());
        assert!(detail.is_within(stage));

        let geometry = managed_playlist_geometry(&model, &view);
        assert!(geometry.add_button.is_within(detail));
        assert!(geometry.divider.is_within(detail));
        assert!(geometry.list_area.is_within(detail));
        assert_eq!(geometry.rows.len(), 3);
        for (_, row) in &geometry.rows {
            let (up, down, remove) = managed_row_action_rects(*row);
            assert!(up.is_within(*row));
            assert!(down.is_within(*row));
            assert!(remove.is_within(*row));
            close(up.w, 30.0);
            close(up.h, 30.0);
            assert!(up.right() < down.x);
            assert!(down.right() < remove.x);
        }

        let hit = |x: f32, y: f32| managed_playlist_hit_test(&model, &view, x, y);
        assert_eq!(
            hit(center(geometry.add_button).0, center(geometry.add_button).1),
            Some(ManagedPlaylistControl::AddToggle)
        );
        let first = geometry.rows[0].1;
        let second = geometry.rows[1].1;
        let third = geometry.rows[2].1;
        assert_eq!(
            hit(first.x + 60.0, first.y + first.h * 0.5),
            Some(ManagedPlaylistControl::PlayTrack(0))
        );
        assert_eq!(
            hit(second.x + 60.0, second.y + second.h * 0.5),
            Some(ManagedPlaylistControl::PlayTrack(1))
        );
        let (up_first, down_first, remove_first) = managed_row_action_rects(first);
        assert_eq!(hit(center(up_first).0, center(up_first).1), None);
        assert_eq!(
            hit(center(down_first).0, center(down_first).1),
            Some(ManagedPlaylistControl::MoveTrackDown(0))
        );
        assert_eq!(
            hit(center(remove_first).0, center(remove_first).1),
            Some(ManagedPlaylistControl::RemoveTrack(0))
        );
        let (up_second, _, _) = managed_row_action_rects(second);
        assert_eq!(
            hit(center(up_second).0, center(up_second).1),
            Some(ManagedPlaylistControl::MoveTrackUp(1))
        );
        let (_, down_third, remove_third) = managed_row_action_rects(third);
        assert_eq!(hit(center(down_third).0, center(down_third).1), None);
        assert_eq!(
            hit(center(remove_third).0, center(remove_third).1),
            Some(ManagedPlaylistControl::RemoveTrack(2))
        );
        assert_eq!(hit(third.x + 60.0, third.y + third.h * 0.5), None);
        assert_eq!(hit(detail.x - 2.0, detail.y + 20.0), None);
    }

    #[test]
    fn managed_playlist_picker_routes_add_and_scrolls_to_later_candidates() {
        let tracks = vec![
            ManagedPlaylistTrack::new("Uno", "Ana", true),
            ManagedPlaylistTrack::new("Dos", "Beto", true),
        ];
        let candidates: Vec<ManagedPlaylistCandidate> = (0..6)
            .map(|index| {
                ManagedPlaylistCandidate::new(index, format!("Candidata {index}"), "Autora")
            })
            .collect();
        let mut view = ManagedPlaylistView {
            name: "Mix",
            tracks: &tracks,
            add_open: true,
            add_candidates: &candidates,
            ..ManagedPlaylistView::default()
        };
        let fixture = ListFixture::new();
        let ui = UiState::default();
        let library = LibraryData::default();
        let model = fixture.model(&ui, &library);
        let geometry = managed_playlist_geometry(&model, &view);
        let picker = geometry.picker.as_ref().expect("selector abierto");
        assert!(picker.panel.is_within(geometry.detail));
        assert!(picker.header.is_within(picker.panel));
        assert!(picker.close.is_within(picker.panel));
        assert!(picker.search.is_within(picker.panel));
        assert!(picker.body.is_within(picker.panel));
        assert!(picker.search.y >= picker.header.bottom());
        assert!(picker.search.bottom() < picker.body.y);
        assert!(picker.body.bottom() < picker.panel.bottom());
        assert!(geometry.list_area.y > picker.panel.bottom());
        assert_eq!(geometry.rows.len(), 2);
        assert_eq!(
            managed_playlist_hit_test(
                &model,
                &view,
                center(picker.search).0,
                center(picker.search).1
            ),
            Some(ManagedPlaylistControl::AddSearch)
        );
        assert!(managed_playlist_picker_contains(
            &model,
            &view,
            center(picker.search).0,
            center(picker.search).1
        ));
        let closed = ManagedPlaylistView {
            add_open: false,
            ..view.clone()
        };
        let search_center = center(picker.search);
        assert_eq!(
            managed_playlist_hit_test(&model, &closed, search_center.0, search_center.1),
            Some(ManagedPlaylistControl::PlayTrack(1))
        );

        let row_two = picker
            .rows
            .iter()
            .find(|(index, _)| *index == 2)
            .map(|(_, row)| *row)
            .expect("fila visible");
        let add_two = managed_candidate_add_rect(row_two);
        assert!(managed_playlist_picker_contains(
            &model,
            &view,
            center(row_two).0,
            center(row_two).1
        ));
        assert_eq!(
            managed_playlist_hit_test(&model, &view, center(add_two).0, center(add_two).1),
            Some(ManagedPlaylistControl::AddCandidate(2))
        );
        assert_eq!(
            managed_playlist_hit_test(&model, &view, row_two.x + 12.0, row_two.y + 12.0),
            None
        );
        assert_eq!(
            managed_playlist_hit_test(
                &model,
                &view,
                center(picker.close).0,
                center(picker.close).1
            ),
            Some(ManagedPlaylistControl::AddClose)
        );
        assert_eq!(
            managed_playlist_hit_test(
                &model,
                &view,
                center(geometry.add_button).0,
                center(geometry.add_button).1
            ),
            Some(ManagedPlaylistControl::AddToggle)
        );

        let (_, add_scroll_max) = managed_playlist_scroll_limits(&model, &view);
        assert!(add_scroll_max > 0.0);
        view.add_scroll = add_scroll_max;
        let scrolled = managed_playlist_geometry(&model, &view);
        let picker = scrolled.picker.as_ref().expect("selector abierto");
        assert_eq!(
            managed_playlist_hit_test(
                &model,
                &view,
                center(picker.search).0,
                center(picker.search).1
            ),
            Some(ManagedPlaylistControl::AddSearch)
        );
        let last = picker
            .rows
            .iter()
            .find(|(index, _)| *index == 5)
            .map(|(_, row)| *row)
            .expect("última fila al final del scroll");
        let add_last = managed_candidate_add_rect(last);
        assert_eq!(
            managed_playlist_hit_test(&model, &view, center(add_last).0, center(add_last).1),
            Some(ManagedPlaylistControl::AddCandidate(5))
        );
        let (_, clamped_add_max) = managed_playlist_scroll_limits(&model, &view);
        assert_eq!(clamped_add_max, add_scroll_max);
    }

    #[test]
    fn managed_playlist_search_fits_compact_window_with_banner() {
        let mut fixture = ListFixture::new();
        fixture.layout = ShellLayout::compute(960.0, 620.0, false, false);
        let candidates: Vec<ManagedPlaylistCandidate> = (0..6)
            .map(|index| {
                ManagedPlaylistCandidate::new(index, format!("Candidata {index}"), "Autora")
            })
            .collect();
        let view = ManagedPlaylistView {
            name: "Lista compacta",
            error: Some("No se pudo guardar el último cambio."),
            add_open: true,
            add_candidates: &candidates,
            add_query: "candidata",
            add_query_focused: true,
            ..ManagedPlaylistView::default()
        };
        let ui = UiState::default();
        let library = LibraryData::default();
        let model = fixture.model(&ui, &library);
        let geometry = managed_playlist_geometry(&model, &view);
        let picker = geometry.picker.as_ref().expect("selector abierto");
        assert!(picker.panel.is_within(geometry.detail));
        assert!(picker.search.is_within(picker.panel));
        assert!(picker.body.is_within(picker.panel));
        assert!(picker.body.h >= PLAYLIST_PICKER_ROWS as f32 * PLAYLIST_PICKER_ROW);
        assert_eq!(
            picker
                .rows
                .iter()
                .map(|(index, _)| *index)
                .take(3)
                .collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert!(geometry.list_area.y > picker.panel.bottom());
        assert!(geometry.list_area.is_within(geometry.detail));
        assert_eq!(
            managed_playlist_hit_test(
                &model,
                &view,
                center(picker.search).0,
                center(picker.search).1
            ),
            Some(ManagedPlaylistControl::AddSearch)
        );
        let (_, add_max) = managed_playlist_scroll_limits(&model, &view);
        assert!(add_max > 0.0);
    }

    #[test]
    fn managed_playlist_layout_fits_compact_window_with_banner_and_empty_list() {
        let mut fixture = ListFixture::new();
        fixture.layout = ShellLayout::compute(960.0, 620.0, false, false);
        let view = ManagedPlaylistView {
            name: "Una lista con un nombre bastante largo para la cabecera",
            notice: Some("Cambios guardados."),
            ..ManagedPlaylistView::default()
        };
        let ui = UiState::default();
        let library = LibraryData::default();
        let model = fixture.model(&ui, &library);
        let geometry = managed_playlist_geometry(&model, &view);
        assert!(geometry.detail.is_within(fixture.layout.stage));
        assert!(geometry.add_button.is_within(geometry.detail));
        assert!(geometry.title.w > 0.0);
        assert!(geometry
            .banner
            .is_some_and(|banner| banner.is_within(geometry.detail)));
        assert!(geometry.list_area.is_within(geometry.detail));
        assert!(geometry.rows.is_empty());
        assert_eq!(managed_playlist_scroll_limits(&model, &view), (0.0, 0.0));
        assert_eq!(
            managed_playlist_hit_test(
                &model,
                &view,
                center(geometry.add_button).0,
                center(geometry.add_button).1
            ),
            Some(ManagedPlaylistControl::AddToggle)
        );
    }

    fn detail_track(
        id: i64,
        title: &str,
        artist: &str,
        album: &str,
        path: &str,
        love: i32,
    ) -> Track {
        Track {
            id,
            title: title.into(),
            artists: vec![artist.into()],
            album_title: album.into(),
            album_key: format!("{artist}|{album}"),
            path: path.into(),
            love,
            duration_ms: 60_000,
            ..Track::default()
        }
    }

    fn detail_library() -> LibraryData {
        let mut uno = detail_track(1, "Uno", "Ana", "Álbum Uno", r"C:\Musica\uno.flac", 1);
        uno.genres = vec!["Pop".into()];
        let mut dos = detail_track(
            2,
            "Canción Ñandú",
            "Beto",
            "Sub Álbum",
            r"C:\Musica\Sub\dos.flac",
            0,
        );
        dos.genres = vec!["Rock".into()];
        let mut tres = detail_track(3, "Fuera", "Carla", "Otro", r"C:\Musica2\tres.flac", 0);
        tres.genres = vec!["Pop".into()];
        let mut cuatro = detail_track(
            4,
            "Cuatro",
            "Dani",
            "Sub Álbum",
            r"C:\Musica\Sub\cuatro.flac",
            0,
        );
        cuatro.genres = vec!["Rock".into()];
        LibraryData::from_tracks_with_roots(
            [uno, dos, tres, cuatro],
            Vec::new(),
            vec![
                ciacco_core::models::Folder {
                    path: r"C:\Musica".into(),
                    show_in_collection: true,
                    ..ciacco_core::models::Folder::default()
                },
                ciacco_core::models::Folder {
                    path: r"C:\Musica2".into(),
                    show_in_collection: true,
                    ..ciacco_core::models::Folder::default()
                },
            ],
        )
    }

    #[test]
    fn normalized_folder_matching_respects_separator_and_case_rules() {
        assert!(folder_paths_equal(r"C:\Musica", "c:/musica/"));
        assert!(folder_path_is_within(r"C:\Musica\Sub", r"C:\Musica"));
        assert!(folder_path_is_within("c:/musica/sub/", r"C:\Musica"));
        assert!(folder_path_is_within(r"C:\Musica\Sub", r"C:\"));
        assert!(!folder_path_is_within(r"C:\Musica2\Sub", r"C:\Musica"));
        assert!(!folder_path_is_within(r"C:\Musica", r"C:\Musica\Sub"));
        assert!(folder_path_is_within("/Music/Sub", "/Music"));
        assert!(!folder_path_is_within("/music/Sub", "/Music"));
    }

    #[test]
    fn folder_detail_resolves_exact_and_subtree_without_prefix_leak_and_filters() {
        let library = detail_library();
        let fixture = ListFixture::new();
        let mut ui = UiState {
            route: Route::Folders,
            selected_folder: Some(r"C:\Musica".into()),
            folder_include_subfolders: false,
            ..UiState::default()
        };
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![0]);

        ui.folder_include_subfolders = true;
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![3, 1, 0]);

        ui.selected_folder = Some("c:/musica".into());
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![3, 1, 0]);

        ui.selected_folder = Some(r"C:\Musica2".into());
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![2]);

        ui.selected_folder = Some(r"C:\Musica".into());
        ui.collection_filter = "SUB".into();
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![3, 1]);

        ui.collection_filter = "cancion nandu".into();
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![1]);

        ui.collection_filter = "carla".into();
        assert!(list_indices(&fixture.model(&ui, &library)).is_empty());

        ui.collection_filter.clear();
        ui.folder_include_subfolders = false;
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![0]);
    }

    #[test]
    fn collection_grids_filter_choices_without_losing_controls() {
        let library = detail_library();
        let fixture = ListFixture::new();
        let mut ui = UiState {
            route: Route::Genres,
            collection_filter: "pop".into(),
            ..UiState::default()
        };
        let model = fixture.model(&ui, &library);
        let grid = match geometry(&model) {
            CollectionGeometry::Grid(geometry) => geometry,
            _ => panic!("rejilla de géneros"),
        };
        assert_eq!(grid.cells.len(), 2);
        assert!(grid.filter_field.is_within(fixture.layout.stage));
        assert_eq!(
            hit_test(
                &model,
                center(grid.filter_field).0,
                center(grid.filter_field).1
            ),
            Some(ControlId::CollectionFilter)
        );
        let pop_cell = grid.cells[1].1;
        assert_eq!(
            hit_test(&model, center(pop_cell).0, center(pop_cell).1),
            Some(ControlId::CollectionGenre(1))
        );

        ui.route = Route::Folders;
        ui.collection_filter = "musica2".into();
        let model = fixture.model(&ui, &library);
        let grid = match geometry(&model) {
            CollectionGeometry::Grid(geometry) => geometry,
            _ => panic!("rejilla de carpetas"),
        };
        assert_eq!(grid.cells.len(), 1);
        assert_eq!(
            hit_test(&model, center(grid.cells[0].1).0, center(grid.cells[0].1).1),
            Some(ControlId::CollectionFolder(0))
        );
        ui.collection_filter = "no existe".into();
        let model = fixture.model(&ui, &library);
        let grid = match geometry(&model) {
            CollectionGeometry::Grid(geometry) => geometry,
            _ => panic!("rejilla vacía"),
        };
        assert!(grid.cells.is_empty());
        assert_eq!(
            hit_test(
                &model,
                center(grid.filter_field).0,
                center(grid.filter_field).1
            ),
            Some(ControlId::CollectionFilter)
        );
    }

    #[test]
    fn genre_detail_preserves_group_order_and_folds_filter() {
        let library = detail_library();
        let fixture = ListFixture::new();
        let mut ui = UiState {
            route: Route::Genres,
            selected_genre: Some(GenreSelection::tagged("Rock")),
            ..UiState::default()
        };
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![1, 3]);

        ui.selected_genre = Some(GenreSelection::tagged("Pop"));
        ui.collection_filter = "ALBUM UNO".into();
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![0]);

        ui.collection_filter = "carla".into();
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![2]);

        ui.collection_filter.clear();
        ui.selected_genre = None;
        assert!(list_indices(&fixture.model(&ui, &library)).is_empty());

        ui.route = Route::Folders;
        ui.selected_folder = None;
        assert!(list_indices(&fixture.model(&ui, &library)).is_empty());
    }

    #[test]
    fn detail_view_fits_target_widths_and_routes_controls_and_rows() {
        let library = detail_library();
        let ui = UiState {
            route: Route::Folders,
            selected_folder: Some(r"C:\Musica".into()),
            folder_include_subfolders: true,
            ..UiState::default()
        };
        let mut fixture = ListFixture::new();
        for (width, height) in [(1280.0, 800.0), (960.0, 620.0)] {
            fixture.layout = ShellLayout::compute(width, height, false, false);
            fixture.scroll = ScrollState::default();
            let mut model = fixture.model(&ui, &library);
            let detail = match geometry(&model) {
                CollectionGeometry::Detail(geometry) => geometry,
                _ => panic!("se esperaba la subvista de detalle"),
            };
            let stage = fixture.layout.stage;
            assert_eq!(detail.stage, stage);
            assert!(detail.back_button.is_within(stage));
            assert!(detail.title.is_within(stage));
            assert!(detail.summary.is_within(stage));
            assert!(detail.play_button.is_within(stage));
            assert!(detail.shuffle_button.is_within(stage));
            assert!(detail.filter_field.is_within(stage));
            let toggle = detail.folder_toggle.expect("toggle de subcarpetas");
            assert!(toggle.is_within(stage));
            assert!(detail.play_button.right() <= detail.shuffle_button.x);
            assert!(detail.shuffle_button.right() <= toggle.x);
            assert!(toggle.right() <= detail.filter_field.x);
            assert!(detail.back_button.bottom() <= detail.title.y);
            assert!(detail.title.bottom() <= detail.summary.y);
            assert!(detail.summary.bottom() <= detail.play_button.y);
            assert!(detail.table_header.bottom() < detail.empty_area.y);
            assert!(detail.scroll_area.is_within(stage));
            assert!(detail.empty_area.is_within(stage));
            assert_eq!(detail.title_text, "Musica");
            assert!(detail.summary_text.contains(r"C:\Musica"));
            assert_eq!(
                detail
                    .rows
                    .iter()
                    .map(|(_, index, _)| *index)
                    .collect::<Vec<_>>(),
                vec![3, 1, 0]
            );
            close(detail.total_height, content_height(&model));
            assert_eq!(
                hit_test(
                    &model,
                    center(detail.back_button).0,
                    center(detail.back_button).1
                ),
                Some(ControlId::CollectionBack)
            );
            assert_eq!(
                hit_test(
                    &model,
                    center(detail.play_button).0,
                    center(detail.play_button).1
                ),
                Some(ControlId::CollectionPlay(false))
            );
            assert_eq!(
                hit_test(
                    &model,
                    center(detail.shuffle_button).0,
                    center(detail.shuffle_button).1
                ),
                Some(ControlId::CollectionPlay(true))
            );
            assert_eq!(
                hit_test(&model, center(toggle).0, center(toggle).1),
                Some(ControlId::CollectionFolderToggle)
            );
            assert_eq!(
                hit_test(
                    &model,
                    center(detail.filter_field).0,
                    center(detail.filter_field).1
                ),
                Some(ControlId::CollectionFilter)
            );
            assert_eq!(
                hit_test(
                    &model,
                    center(detail.rows[0].2).0,
                    center(detail.rows[0].2).1
                ),
                Some(ControlId::ContentTrack(3))
            );
            let loved = detail
                .rows
                .iter()
                .find(|(_, index, _)| *index == 0)
                .map(|(_, _, rect)| *rect)
                .expect("pista marcada visible");
            assert_eq!(
                hit_test(
                    &model,
                    center(song_love_rect(loved)).0,
                    center(song_love_rect(loved)).1
                ),
                Some(ControlId::ContentHeart(0))
            );
            let second = detail.rows[1].2;
            assert_eq!(
                hit_test(&model, center(second).0, center(second).1),
                Some(ControlId::ContentTrack(1))
            );
            assert_eq!(
                hit_test(
                    &model,
                    center(song_love_rect(second)).0,
                    center(song_love_rect(second)).1
                ),
                Some(ControlId::ContentTrack(1))
            );
            model.hover = Some(ControlId::ContentTrack(1));
            assert_eq!(
                hit_test(
                    &model,
                    center(song_love_rect(second)).0,
                    center(song_love_rect(second)).1
                ),
                Some(ControlId::ContentHeart(1))
            );
            assert_eq!(detail.crumbs.len(), 1);
            assert_eq!(
                hit_test(
                    &model,
                    center(detail.crumbs[0].0).0,
                    center(detail.crumbs[0].0).1
                ),
                Some(ControlId::CollectionCrumb(0))
            );
            assert_eq!(detail.subfolders.len(), 1);
            assert_eq!(
                hit_test(
                    &model,
                    center(detail.subfolders[0].0).0,
                    center(detail.subfolders[0].0).1
                ),
                Some(ControlId::CollectionSubfolder(0))
            );
            assert_eq!(hit_test(&model, stage.x + 1.0, stage.y + 1.0), None);
        }
    }

    #[test]
    fn detail_scrolls_by_filtered_list_and_hit_tests_visible_rows() {
        let library = LibraryData {
            tracks: (0..20)
                .map(|index| {
                    TrackRow::new(
                        Track {
                            id: index as i64 + 1,
                            title: format!("Pista {index}"),
                            path: format!(r"C:\Lista\{index}.flac"),
                            duration_ms: 60_000,
                            ..Track::default()
                        },
                        None,
                    )
                })
                .collect(),
            folders: vec![FolderGroup {
                name: "Lista".into(),
                path: r"C:\Lista".into(),
                track_indices: (0..20).collect(),
                artwork_path: None,
            }],
            ..LibraryData::default()
        };
        let ui = UiState {
            route: Route::Folders,
            selected_folder: Some(r"C:\Lista".into()),
            folder_include_subfolders: false,
            ..UiState::default()
        };
        let mut fixture = ListFixture::new();
        fixture.layout = ShellLayout::compute(960.0, 620.0, false, false);
        let initial_height = {
            let initial_model = fixture.model(&ui, &library);
            content_height(&initial_model)
        };
        let max_scroll = (initial_height - fixture.layout.stage.h).max(0.0);
        assert!(max_scroll > 0.0);
        fixture.scroll.stage = max_scroll;
        let model = fixture.model(&ui, &library);
        let detail = match geometry(&model) {
            CollectionGeometry::Detail(geometry) => geometry,
            _ => panic!("se esperaba la subvista de detalle"),
        };
        assert!(detail.rows.len() < library.tracks.len());
        let last = detail.rows.last().copied().expect("última fila visible");
        let expected_last = library
            .folder_browser_at(r"C:\Lista", false, "")
            .and_then(|browser| browser.tracks.indices.last().copied())
            .expect("última pista del orden de carpeta");
        assert_eq!(last.1, expected_last);
        assert!(last.2.bottom() <= detail.scroll_area.bottom() + 0.01);
        assert_eq!(
            hit_test(&model, center(last.2).0, center(last.2).1),
            Some(ControlId::ContentTrack(expected_last))
        );
    }

    #[test]
    fn detail_empty_and_filtered_empty_keep_controls_and_back_available() {
        let library = detail_library();
        let fixture = ListFixture::new();
        let mut ui = UiState {
            route: Route::Genres,
            selected_genre: Some(GenreSelection::tagged("Pop")),
            collection_filter: "inexistente".into(),
            ..UiState::default()
        };
        let model = fixture.model(&ui, &library);
        assert!(list_indices(&model).is_empty());
        let detail = match geometry(&model) {
            CollectionGeometry::Detail(geometry) => geometry,
            _ => panic!("se esperaba la subvista de detalle"),
        };
        assert!(detail.rows.is_empty());
        assert_eq!(detail.unfiltered_total, 2);
        assert!(detail.summary_text.starts_with("0 de 2 canciones"));
        assert_eq!(
            hit_test(
                &model,
                center(detail.back_button).0,
                center(detail.back_button).1
            ),
            Some(ControlId::CollectionBack)
        );
        assert_eq!(
            hit_test(
                &model,
                center(detail.filter_field).0,
                center(detail.filter_field).1
            ),
            Some(ControlId::CollectionFilter)
        );

        ui.route = Route::Folders;
        ui.selected_genre = None;
        ui.selected_folder = Some(r"C:\NoExiste".into());
        ui.folder_include_subfolders = true;
        ui.collection_filter.clear();
        let model = fixture.model(&ui, &library);
        assert!(list_indices(&model).is_empty());
        let detail = match geometry(&model) {
            CollectionGeometry::Detail(geometry) => geometry,
            _ => panic!("se esperaba la subvista de detalle"),
        };
        assert!(detail.rows.is_empty());
        assert_eq!(detail.unfiltered_total, 0);
        assert_eq!(detail.title_text, "NoExiste");
        assert_eq!(
            hit_test(
                &model,
                center(detail.back_button).0,
                center(detail.back_button).1
            ),
            Some(ControlId::CollectionBack)
        );
    }

    #[test]
    fn genre_shelf_uses_visible_album_identity_for_selection_and_hit_test() {
        let library = detail_library();
        let rock = GenreSelection::tagged("Rock");
        let visible = library.genre_album_indices(&rock, "");
        assert_eq!(visible.len(), 2);
        let beto_album = visible
            .iter()
            .copied()
            .find(|&index| library.albums[index].artist == "Beto")
            .expect("álbum de Beto");
        let dani_album = visible
            .iter()
            .copied()
            .find(|&index| library.albums[index].artist == "Dani")
            .expect("álbum de Dani");
        assert_ne!(beto_album, dani_album);
        let beto_key = library.albums[beto_album].key.clone();
        let dani_key = library.albums[dani_album].key.clone();
        let beto_indices = library
            .genre_track_list_for(&rock, Some(&beto_key), "")
            .indices;
        let dani_indices = library
            .genre_track_list_for(&rock, Some(&dani_key), "")
            .indices;
        let all_indices = library.genre_track_list_for(&rock, None, "").indices;
        assert_ne!(beto_indices, dani_indices);

        let mut fixture = ListFixture::new();
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            fixture.layout = ShellLayout::compute(width, height, false, false);
            fixture.scroll = ScrollState::default();
            let mut ui = UiState {
                route: Route::Genres,
                selected_genre: Some(rock.clone()),
                selected_genre_album: Some(beto_key.clone()),
                ..UiState::default()
            };
            {
                let model = fixture.model(&ui, &library);
                let detail = match geometry(&model) {
                    CollectionGeometry::Detail(geometry) => geometry,
                    _ => panic!("se esperaba el detalle de género"),
                };
                assert_eq!(detail.genre_album_count, 2);
                assert_eq!(detail.genre_album_cards.len(), 2);
                assert_eq!(detail.selected_genre_album, Some(beto_album));
                assert!(detail.genre_shelf_label.is_some());
                assert!(detail.scroll_area.is_within(fixture.layout.stage));
                assert!(detail.table_header.y > detail.scroll_area.y);
                assert_eq!(
                    detail
                        .genre_album_cards
                        .iter()
                        .map(|(index, _)| *index)
                        .collect::<Vec<_>>(),
                    visible
                );
                assert!(detail
                    .genre_album_cards
                    .iter()
                    .all(|(_, card)| card.is_within(detail.scroll_area)));
                let beto_rect = detail
                    .genre_album_cards
                    .iter()
                    .find(|(index, _)| *index == beto_album)
                    .map(|(_, rect)| *rect)
                    .expect("tarjeta del álbum seleccionado");
                assert_eq!(
                    hit_test(&model, center(beto_rect).0, center(beto_rect).1),
                    Some(ControlId::CollectionGenreAlbum(beto_album))
                );
                assert_eq!(list_indices(&model), beto_indices);
            }

            ui.selected_genre_album = Some(dani_key.clone());
            {
                let model = fixture.model(&ui, &library);
                let detail = match geometry(&model) {
                    CollectionGeometry::Detail(geometry) => geometry,
                    _ => panic!("se esperaba el detalle de género"),
                };
                assert_eq!(detail.selected_genre_album, Some(dani_album));
                assert_eq!(list_indices(&model), dani_indices);
            }

            ui.selected_genre_album = Some("clave-inexistente".into());
            {
                let model = fixture.model(&ui, &library);
                let detail = match geometry(&model) {
                    CollectionGeometry::Detail(geometry) => geometry,
                    _ => panic!("se esperaba el detalle de género"),
                };
                assert_eq!(detail.selected_genre_album, None);
                assert_eq!(list_indices(&model), all_indices);
            }
        }

        let empty_library = LibraryData::default();
        let ui = UiState {
            route: Route::Genres,
            selected_genre: Some(GenreSelection::tagged("Pop")),
            ..UiState::default()
        };
        let model = fixture.model(&ui, &empty_library);
        let detail = match geometry(&model) {
            CollectionGeometry::Detail(geometry) => geometry,
            _ => panic!("se esperaba el detalle de género"),
        };
        assert_eq!(detail.genre_album_count, 0);
        assert!(detail.genre_shelf_label.is_none());
        assert!(detail.genre_album_cards.is_empty());
        assert_eq!(detail.table_header.y, detail.scroll_area.y);
    }

    #[test]
    fn folder_root_actions_use_stable_indices_and_stay_separate_from_open() {
        let library = detail_library();
        let mut fixture = ListFixture::new();
        let ui = UiState {
            route: Route::Folders,
            collection_filter: "musica2".into(),
            ..UiState::default()
        };
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            fixture.layout = ShellLayout::compute(width, height, false, false);
            fixture.scroll = ScrollState::default();
            let model = fixture.model(&ui, &library);
            let grid = match geometry(&model) {
                CollectionGeometry::Grid(geometry) => geometry,
                _ => panic!("se esperaba la rejilla de carpetas"),
            };
            assert!(grid.has_folder_actions);
            assert_eq!(grid.cells.len(), 1);
            let (choice_position, card) = grid.cells[0];
            assert_eq!(choice_position, 0);
            let choice = library
                .folder_choices(&ui.collection_filter)
                .get(choice_position)
                .cloned()
                .expect("coincidencia filtrada");
            assert_eq!(choice.index, 1);
            assert!(card.is_within(grid.list_area));
            let actions = folder_action_rects(card, grid.card_w);
            let ordered = [actions.remove, actions.reveal, actions.songs];
            for rect in ordered {
                assert!(rect.is_within(card));
                close(rect.h, FOLDER_ACTION_HEIGHT);
            }
            assert!(ordered[0].right() < ordered[1].x);
            assert!(ordered[1].right() < ordered[2].x);
            assert_eq!(
                hit_test(&model, center(actions.remove).0, center(actions.remove).1),
                Some(ControlId::CollectionFolderRemove(1))
            );
            assert_eq!(
                hit_test(&model, center(actions.reveal).0, center(actions.reveal).1),
                Some(ControlId::CollectionFolderReveal(1))
            );
            assert_eq!(
                hit_test(&model, center(actions.songs).0, center(actions.songs).1),
                Some(ControlId::CollectionFolderSongs(1))
            );
            let cover = Rect {
                x: card.x,
                y: card.y,
                w: grid.card_w,
                h: grid.card_w,
            };
            assert_eq!(
                hit_test(&model, center(cover).0, center(cover).1),
                Some(ControlId::CollectionFolder(0))
            );
            assert!(!actions.reveal.contains(card.x + 4.0, card.y + 4.0));
        }

        let mut legacy_track =
            detail_track(9, "Legacy", "Ana", "Suelto", r"C:\Legacy\suelto.flac", 0);
        legacy_track.genres = vec!["Pop".into()];
        let legacy_library =
            LibraryData::from_library(vec![TrackRow::new(legacy_track, None)], Vec::new());
        let legacy_ui = UiState {
            route: Route::Folders,
            ..UiState::default()
        };
        let model = fixture.model(&legacy_ui, &legacy_library);
        let grid = match geometry(&model) {
            CollectionGeometry::Grid(geometry) => geometry,
            _ => panic!("se esperaba la rejilla de carpetas"),
        };
        assert!(!grid.has_folder_actions);
        assert_eq!(grid.cells.len(), 1);
        let card = grid.cells[0].1;
        let hypothetical = folder_action_rects(card, grid.card_w);
        for rect in [hypothetical.remove, hypothetical.reveal, hypothetical.songs] {
            assert!(!matches!(
                hit_test(&model, center(rect).0, center(rect).1),
                Some(
                    ControlId::CollectionFolderRemove(_)
                        | ControlId::CollectionFolderReveal(_)
                        | ControlId::CollectionFolderSongs(_)
                )
            ));
        }
        assert_eq!(
            hit_test(&model, center(card).0, center(card).1),
            Some(ControlId::CollectionFolder(0))
        );
    }

    #[test]
    fn songs_root_scope_reorders_and_filters_like_folder_browser() {
        let library = detail_library();
        let fixture = ListFixture::new();
        let mut ui = UiState {
            route: Route::Songs,
            ..UiState::default()
        };
        let all = list_indices(&fixture.model(&ui, &library));
        assert_eq!(
            all,
            library.visible_tracks(TrackListScope::Songs, "").indices
        );
        assert_eq!(all, vec![1, 3, 2, 0]);

        ui.songs_root_scope = Some(r"C:\Musica".into());
        ui.folder_include_subfolders = false;
        let direct = list_indices(&fixture.model(&ui, &library));
        assert_eq!(direct, vec![0]);

        ui.folder_include_subfolders = true;
        let nested = list_indices(&fixture.model(&ui, &library));
        assert_eq!(nested, vec![3, 1, 0]);
        assert_ne!(nested, all);
        assert_eq!(
            nested,
            library
                .folder_browser_at(r"C:\Musica", true, "")
                .expect("raíz de canciones")
                .tracks
                .indices
        );

        ui.collection_filter = "cuatro".into();
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![3]);
        ui.collection_filter = "fuera".into();
        assert!(list_indices(&fixture.model(&ui, &library)).is_empty());

        ui.songs_root_scope = Some(r"C:\Musica2".into());
        ui.folder_include_subfolders = false;
        assert_eq!(list_indices(&fixture.model(&ui, &library)), vec![2]);

        ui.songs_root_scope = None;
        ui.collection_filter.clear();
        assert_eq!(list_indices(&fixture.model(&ui, &library)), all);
    }

    #[test]
    fn external_playlist_rows_expose_import_without_stealing_row_or_custom_actions() {
        let playlists: Vec<ciacco_core::models::Playlist> = (0..14)
            .map(|index| ciacco_core::models::Playlist {
                name: format!("Lista {index} con un nombre suficientemente largo"),
                path: format!("lista-{index}.m3u8"),
                folder_name: "Listas importadas".into(),
                track_count: index + 1,
            })
            .collect();
        let library = LibraryData::from_library(Vec::new(), playlists.clone());
        let mut ui = UiState {
            route: Route::Playlists,
            ..UiState::default()
        };
        ui.custom_playlist_paths.insert(playlists[1].path.clone());
        ui.custom_playlist_paths.insert(playlists[12].path.clone());
        let mut fixture = ListFixture::new();

        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            fixture.layout = ShellLayout::compute(width, height, false, false);
            fixture.scroll = ScrollState::default();
            let model = fixture.model(&ui, &library);
            let geometry = match geometry(&model) {
                CollectionGeometry::Playlists(geometry) => geometry,
                _ => panic!("se esperaba la vista de listas"),
            };
            let external = geometry
                .rows
                .iter()
                .find(|(index, _)| *index == 0)
                .map(|(_, rect)| *rect)
                .expect("lista externa visible");
            let custom = geometry
                .rows
                .iter()
                .find(|(index, _)| *index == 1)
                .map(|(_, rect)| *rect)
                .expect("lista nativa visible");
            assert!(external.is_within(geometry.list_area));
            assert!(custom.is_within(geometry.list_area));

            let import = playlist_import_rect(external);
            assert!(import.is_within(external));
            close(import.w, 76.0);
            close(import.h, 30.0);
            assert!(import.x > external.x + 54.0 + 56.0);
            assert_eq!(
                hit_test(&model, center(import).0, center(import).1),
                Some(ControlId::PlaylistImport(0))
            );
            let row_click = (external.x + 100.0, center(external).1);
            assert_eq!(
                hit_test(&model, row_click.0, row_click.1),
                Some(ControlId::CollectionPlaylist(0))
            );
            assert_ne!(
                hit_test(&model, row_click.0, row_click.1),
                Some(ControlId::PlaylistImport(0))
            );

            let rename = playlist_rename_rect(custom);
            let delete = playlist_delete_rect(custom);
            assert_eq!(
                hit_test(&model, center(rename).0, center(rename).1),
                Some(ControlId::PlaylistEdit(1))
            );
            assert_eq!(
                hit_test(&model, center(delete).0, center(delete).1),
                Some(ControlId::PlaylistDelete(1))
            );
            assert_eq!(
                hit_test(&model, custom.x + 100.0, center(custom).1),
                Some(ControlId::CollectionPlaylist(1))
            );
            let hypothetical_import = playlist_import_rect(custom);
            assert_eq!(
                hit_test(
                    &model,
                    center(hypothetical_import).0,
                    center(hypothetical_import).1
                ),
                Some(ControlId::PlaylistEdit(1))
            );
        }

        fixture.layout = ShellLayout::compute(960.0, 620.0, false, false);
        let max_scroll = {
            let model = fixture.model(&ui, &library);
            (content_height(&model) - fixture.layout.stage.h).max(0.0)
        };
        assert!(max_scroll > 0.0);
        fixture.scroll.stage = max_scroll;
        let model = fixture.model(&ui, &library);
        let geometry = match geometry(&model) {
            CollectionGeometry::Playlists(geometry) => geometry,
            _ => panic!("se esperaba la vista de listas"),
        };
        let last_external = geometry
            .rows
            .iter()
            .find(|(index, _)| *index == 13)
            .map(|(_, rect)| *rect)
            .expect("última lista externa tras scroll");
        let last_import = playlist_import_rect(last_external);
        assert!(last_external.is_within(geometry.list_area));
        assert!(last_import.is_within(last_external));
        assert_eq!(
            hit_test(&model, center(last_import).0, center(last_import).1),
            Some(ControlId::PlaylistImport(13))
        );
        assert_eq!(
            hit_test(&model, last_external.x + 100.0, center(last_external).1),
            Some(ControlId::CollectionPlaylist(13))
        );
        let last_custom = geometry
            .rows
            .iter()
            .find(|(index, _)| *index == 12)
            .map(|(_, rect)| *rect)
            .expect("lista nativa tras scroll");
        let rename = playlist_rename_rect(last_custom);
        let delete = playlist_delete_rect(last_custom);
        assert_eq!(
            hit_test(&model, center(rename).0, center(rename).1),
            Some(ControlId::PlaylistEdit(12))
        );
        assert_eq!(
            hit_test(&model, center(delete).0, center(delete).1),
            Some(ControlId::PlaylistDelete(12))
        );
    }

    #[test]
    fn songs_scope_header_fits_and_separates_controls_from_actions() {
        let library = detail_library();
        let long_scope = concat!(
            r"C:\Música\Biblioteca principal\Colecciones largas\Discografía completa",
            r"\Edición especial\Volumen 12\Grabaciones en directo\Archivo histórico",
            r"\Selección definitiva\Carpeta con un nombre muy extenso"
        );
        let mut fixture = ListFixture::new();
        let mut ui = UiState {
            route: Route::Songs,
            songs_root_scope: Some(long_scope.into()),
            folder_include_subfolders: true,
            ..UiState::default()
        };
        let mut clear_point = (0.0, 0.0);
        let mut subfolders_point = (0.0, 0.0);
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            fixture.layout = ShellLayout::compute(width, height, false, false);
            fixture.scroll = ScrollState::default();
            let model = fixture.model(&ui, &library);
            let song = match geometry(&model) {
                CollectionGeometry::Songs(geometry) => geometry,
                _ => panic!("se esperaba la vista de canciones"),
            };
            let stage = fixture.layout.stage;
            let path = song.scope_path.expect("ruta de alcance visible");
            let clear = song.scope_clear.expect("botón Ver todas visible");
            let subfolders = song
                .scope_subfolders
                .expect("control de subcarpetas visible");
            for rect in [path, clear, subfolders] {
                assert!(rect.is_within(stage));
                close(rect.h, SONG_SCOPE_BAR_HEIGHT);
                assert!(rect.y >= song.title.bottom());
                assert!(rect.bottom() <= song.play_button.y);
            }
            assert!(path.w > 200.0);
            assert!(path.right() < clear.x);
            assert!(clear.right() < subfolders.x);
            assert!(subfolders.right() <= stage.right() - 20.0);
            let scope_label = format!("Alcance: {long_scope}");
            assert!(approx_text_width(&scope_label, 12.0) > path.w - 46.0);
            assert!(song.play_button.bottom() < song.table_header.y);
            assert!(song.shuffle_button.right() < song.filter_field.x);
            assert_eq!(song.table_header.y, stage.y + SONG_SCOPE_TABLE_TOP);
            assert!(song.list_area.is_within(stage));

            assert_eq!(hit_test(&model, center(path).0, center(path).1), None);
            assert_eq!(
                hit_test(&model, center(clear).0, center(clear).1),
                Some(ControlId::SongsScopeClear)
            );
            assert_eq!(
                hit_test(&model, center(subfolders).0, center(subfolders).1),
                Some(ControlId::SongsSubfoldersToggle)
            );
            assert_eq!(
                hit_test(
                    &model,
                    center(song.play_button).0,
                    center(song.play_button).1
                ),
                Some(ControlId::CollectionPlay(false))
            );
            assert_eq!(
                hit_test(
                    &model,
                    center(song.shuffle_button).0,
                    center(song.shuffle_button).1
                ),
                Some(ControlId::CollectionPlay(true))
            );
            assert_eq!(
                hit_test(
                    &model,
                    center(song.filter_field).0,
                    center(song.filter_field).1
                ),
                Some(ControlId::CollectionFilter)
            );
            if width == 960.0 {
                clear_point = center(clear);
                subfolders_point = center(subfolders);
            }
        }

        ui.folder_include_subfolders = false;
        fixture.layout = ShellLayout::compute(960.0, 620.0, false, false);
        {
            let model = fixture.model(&ui, &library);
            let song = match geometry(&model) {
                CollectionGeometry::Songs(geometry) => geometry,
                _ => panic!("se esperaba la vista de canciones"),
            };
            assert!(song.scope_subfolders.is_some());
            let toggle = song.scope_subfolders.expect("toggle");
            assert_eq!(
                hit_test(&model, center(toggle).0, center(toggle).1),
                Some(ControlId::SongsSubfoldersToggle)
            );
        }

        ui.songs_root_scope = None;
        let model = fixture.model(&ui, &library);
        let song = match geometry(&model) {
            CollectionGeometry::Songs(geometry) => geometry,
            _ => panic!("se esperaba la vista de canciones"),
        };
        assert!(song.scope_path.is_none());
        assert!(song.scope_clear.is_none());
        assert!(song.scope_subfolders.is_none());
        assert_eq!(song.play_button.y, fixture.layout.stage.y + 56.0);
        assert_eq!(song.table_header.y, fixture.layout.stage.y + 104.0);
        for point in [clear_point, subfolders_point] {
            assert!(!matches!(
                hit_test(&model, point.0, point.1),
                Some(ControlId::SongsScopeClear | ControlId::SongsSubfoldersToggle)
            ));
        }

        let favorites_ui = UiState {
            route: Route::Favorites,
            songs_root_scope: Some(long_scope.into()),
            ..UiState::default()
        };
        let model = fixture.model(&favorites_ui, &library);
        let song = match geometry(&model) {
            CollectionGeometry::Songs(geometry) => geometry,
            _ => panic!("se esperaba la vista de favoritas"),
        };
        assert!(song.scope_path.is_none());
        assert!(song.scope_clear.is_none());
        assert!(song.scope_subfolders.is_none());
        assert_eq!(song.play_button.y, fixture.layout.stage.y + 56.0);
    }
}
