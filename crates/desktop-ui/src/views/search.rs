use crate::gfx::{Align, FontFace, Renderer, Weight};
use crate::layout::Rect;
use crate::theme::raster_pixels;

use super::common::{
    border, ellipsis, format_duration, icon, text, text_centered, text_face_centered,
    text_face_centered_tracked,
};
use super::{icons, ControlId, CoverLookup, ViewModel};

const PAGE_PADDING: f32 = 30.0;
const MAX_CONTENT_WIDTH: f32 = 1120.0;
const HEADER_TOP: f32 = 22.0;
const HEADER_TITLE_HEIGHT: f32 = 36.0;
const SUMMARY_HEIGHT: f32 = 36.0;
const RESULT_GAP: f32 = 24.0;
const HERO_HEIGHT: f32 = 180.0;
const HERO_NARROW_HEIGHT: f32 = 150.0;
const TRACK_ROW_HEIGHT: f32 = 60.0;
const EMPTY_HEIGHT: f32 = 240.0;
const PRIMER_HEIGHT: f32 = 148.0;
const SHORTCUT_HEIGHT: f32 = 44.0;
const SHORTCUT_GAP: f32 = 8.0;

const CLEAR_WIDTH: f32 = 77.0;
const CLEAR_HEIGHT: f32 = 28.0;
const ACTION_WIDTH: f32 = 110.0;
const ACTION_HEIGHT: f32 = 35.0;

const RADIUS_CARD: f32 = 16.0;
const RADIUS_CONTROL: f32 = 8.0;
const RADIUS_ROW: f32 = 8.0;
const RADIUS_COVER: f32 = 8.0;
const RADIUS_ROW_COVER: f32 = 6.0;
const COLLECTION_ROW_HEIGHT: f32 = 70.0;
const COMPACT_BAR_GAP: f32 = 8.0;
const COMPACT_CANCEL_WIDTH: f32 = 76.0;
const COMPACT_BAR_HEIGHT: f32 = 44.0;
const COMPACT_HEADER_GAP: f32 = 24.6;

const SEARCH_TABS: [&str; 5] = ["Todos", "Canciones", "Álbumes", "Artistas", "Listas"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SearchRow {
    Track(usize, usize),
    Album(usize),
    Artist(usize),
    Playlist(usize),
}

struct SearchGeometry {
    stage: Rect,
    top_input: Option<Rect>,
    top_clear: Option<Rect>,
    top_cancel: Option<Rect>,
    title: Rect,
    caption: Rect,
    clear: Option<Rect>,
    tabs: Vec<(usize, Rect)>,
    divider: Rect,
    results_viewport: Rect,
    hero: Option<(usize, Rect)>,
    headings: Vec<(Rect, &'static str)>,
    rows: Vec<(SearchRow, Rect)>,
    empty: Option<Rect>,
    empty_clear: Option<Rect>,
    primer: Option<Rect>,
    shortcuts_heading: Option<Rect>,
    shortcut_cards: Vec<(Rect, &'static str, &'static str)>,
    total_height: f32,
}

fn content_measure(stage: Rect) -> (f32, f32) {
    let width = (stage.w - PAGE_PADDING * 2.0).clamp(0.0, MAX_CONTENT_WIDTH);
    (stage.x + (stage.w - width) * 0.5, width)
}

fn shortcut_columns(width: f32) -> usize {
    if width >= 620.0 {
        2
    } else {
        1
    }
}

fn tab_width(label: &str) -> f32 {
    let advance = label
        .chars()
        .map(|character| match character {
            'A' | 'Á' => 8.3,
            'C' => 8.4,
            'L' => 6.5,
            'T' => 7.3,
            'a' => 7.4,
            'b' | 'd' | 'p' | 'q' => 7.6,
            'c' => 6.8,
            'e' => 7.0,
            'f' => 4.5,
            'g' | 'h' | 'n' => 7.5,
            'i' => 3.1,
            'j' => 3.2,
            'k' => 6.6,
            'l' => 3.0,
            'm' => 11.7,
            'o' => 7.8,
            'r' => 4.8,
            's' => 6.3,
            't' => 4.6,
            'u' => 7.4,
            'v' => 6.5,
            'w' => 9.6,
            'x' | 'y' => 6.3,
            'z' => 6.0,
            _ => 7.0,
        })
        .sum::<f32>();
    (advance + 17.0).max(46.0)
}

fn tab_rects(summary: Rect) -> Vec<(usize, Rect)> {
    let mut x = summary.x;
    SEARCH_TABS
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            let width = tab_width(label).min((summary.right() - x).max(0.0));
            let rect = Rect {
                x,
                y: summary.y,
                w: width.max(0.0),
                h: summary.h,
            };
            x += width + 4.0;
            (index, rect)
        })
        .collect()
}

fn normalized_artist(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "Artista desconocido".to_owned()
    } else {
        value.to_owned()
    }
}

fn score_part(value: &str, needle: &str) -> u8 {
    let value = value.trim().to_lowercase();
    let needle = needle.trim().to_lowercase();
    if value.is_empty() {
        0
    } else if value == needle {
        4
    } else if value.starts_with(&needle) {
        3
    } else if value.contains(&needle) {
        2
    } else {
        0
    }
}

fn match_score(title: &str, artist: &str, album: &str, needle: &str) -> u8 {
    let title = score_part(title, needle);
    let artist = score_part(artist, needle);
    let album = score_part(album, needle);
    let primary = (title * 3).max(artist * 2).max(album * 2);
    let secondary = title.max(artist).max(album);
    primary.saturating_add(secondary)
}

fn ranked_results(model: &ViewModel<'_>, needle: &str) -> Vec<usize> {
    let mut scored: Vec<(usize, u8)> = model
        .library
        .search(needle)
        .into_iter()
        .map(|index| {
            let score = model.library.tracks.get(index).map_or(0, |row| {
                match_score(
                    &row.track.title,
                    &row.artist_label,
                    &row.track.album_title,
                    needle,
                )
            });
            (index, score)
        })
        .collect();
    scored.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    scored.into_iter().map(|(index, _)| index).collect()
}

fn matches_text(value: &str, needle: &str) -> bool {
    value.to_lowercase().contains(needle)
}

fn matching_albums(model: &ViewModel<'_>, needle: &str) -> Vec<usize> {
    model
        .library
        .albums
        .iter()
        .enumerate()
        .filter_map(|(index, album)| {
            (matches_text(&album.title, needle) || matches_text(&album.artist, needle))
                .then_some(index)
        })
        .collect()
}

fn matching_artists(model: &ViewModel<'_>, needle: &str) -> Vec<usize> {
    model
        .library
        .artists
        .iter()
        .enumerate()
        .filter_map(|(index, artist)| matches_text(&artist.name, needle).then_some(index))
        .collect()
}

fn matching_playlists(model: &ViewModel<'_>, needle: &str) -> Vec<usize> {
    model
        .library
        .playlists
        .iter()
        .enumerate()
        .filter_map(|(index, playlist)| {
            (matches_text(&playlist.name, needle) || matches_text(&playlist.folder_name, needle))
                .then_some(index)
        })
        .collect()
}

fn control_for_row(row: SearchRow) -> Option<ControlId> {
    match row {
        SearchRow::Track(index, _) => Some(ControlId::ContentTrack(index)),
        SearchRow::Album(index) => Some(ControlId::CollectionAlbum(index)),
        SearchRow::Artist(index) => Some(ControlId::CollectionArtist(index)),
        SearchRow::Playlist(_) => None,
    }
}

fn geometry(model: &ViewModel<'_>) -> SearchGeometry {
    let stage = model.layout.stage;
    let (left, width) = content_measure(stage);
    let compact = model.layout.compact;
    let top_input = compact.then(|| {
        let cancel_x = stage.right() - 12.0 - COMPACT_CANCEL_WIDTH;
        Rect {
            x: stage.x + 12.0,
            y: stage.y + 10.0,
            w: (cancel_x - COMPACT_BAR_GAP - (stage.x + 12.0)).max(120.0),
            h: COMPACT_BAR_HEIGHT,
        }
    });
    let query = model.ui.search_query.trim();
    let has_query = !query.is_empty();
    let top_clear = top_input.and_then(|input| {
        has_query.then_some(Rect {
            x: input.right() - 44.0,
            y: input.y,
            w: 44.0,
            h: input.h,
        })
    });
    let top_cancel = compact.then(|| Rect {
        x: stage.right() - 12.0 - COMPACT_CANCEL_WIDTH,
        y: stage.y + 10.0,
        w: COMPACT_CANCEL_WIDTH,
        h: COMPACT_BAR_HEIGHT,
    });
    let top = if let Some(input) = top_input {
        input.bottom() + COMPACT_HEADER_GAP
    } else {
        stage.y + HEADER_TOP
    };
    let needle = query.to_lowercase();

    let title = Rect {
        x: left,
        y: top,
        w: (width - if has_query { CLEAR_WIDTH + 12.0 } else { 0.0 }).max(0.0),
        h: HEADER_TITLE_HEIGHT,
    };
    let clear = has_query.then_some(Rect {
        x: left + width - CLEAR_WIDTH,
        y: top + 4.0,
        w: CLEAR_WIDTH,
        h: CLEAR_HEIGHT,
    });
    let caption = Rect {
        x: left,
        y: top + HEADER_TITLE_HEIGHT + 6.0,
        w: width,
        h: 18.0,
    };
    let summary = has_query.then_some(Rect {
        x: left,
        y: caption.bottom() + 6.0,
        w: width,
        h: SUMMARY_HEIGHT,
    });
    let tabs = summary.map(tab_rects).unwrap_or_default();
    let divider_y = summary.map_or(caption.bottom() + 10.0, |rect| rect.bottom() + 6.0);
    let divider = Rect {
        x: left,
        y: divider_y,
        w: width,
        h: 1.0,
    };
    let results_top = divider.bottom() + RESULT_GAP;
    let results_viewport = Rect {
        x: stage.x,
        y: results_top,
        w: stage.w,
        h: (stage.bottom() - results_top).max(0.0),
    };
    let scroll = model.scroll.stage;
    let content_top = results_top - scroll;

    let tracks = if has_query {
        ranked_results(model, &needle)
    } else {
        Vec::new()
    };
    let albums = if has_query {
        matching_albums(model, &needle)
    } else {
        Vec::new()
    };
    let artists = if has_query {
        matching_artists(model, &needle)
    } else {
        Vec::new()
    };
    let playlists = if has_query {
        matching_playlists(model, &needle)
    } else {
        Vec::new()
    };
    let mut hero = None;
    let mut headings = Vec::new();
    let mut rows = Vec::new();
    let mut empty = None;
    let mut empty_clear = None;
    let mut primer = None;
    let mut shortcuts_heading = None;
    let mut shortcut_cards = Vec::new();
    let total_height;

    if !has_query {
        if model.library.tracks.is_empty() {
            let empty_rect = Rect {
                x: left,
                y: content_top,
                w: width,
                h: EMPTY_HEIGHT,
            };
            empty = Some(empty_rect);
            total_height = (results_top + EMPTY_HEIGHT + 32.0 - stage.y).max(stage.h);
        } else {
            let primer_rect = Rect {
                x: left,
                y: content_top,
                w: width,
                h: PRIMER_HEIGHT,
            };
            primer = Some(primer_rect);
            let heading_y = content_top + PRIMER_HEIGHT + 26.0;
            shortcuts_heading = Some(Rect {
                x: left,
                y: heading_y,
                w: width,
                h: 30.0,
            });
            let columns = shortcut_columns(width);
            let card_width =
                ((width - SHORTCUT_GAP * (columns - 1) as f32) / columns as f32).max(120.0);
            let grid_top = heading_y + 38.0;
            let shortcuts = [
                ("Ctrl K", "Enfocar el buscador"),
                ("Esc", "Volver a la vista anterior"),
                ("Espacio", "Reproducir o pausar"),
                ("F", "Abrir En reproducción"),
            ];
            for (index, (key, description)) in shortcuts.into_iter().enumerate() {
                let column = index % columns;
                let row = index / columns;
                shortcut_cards.push((
                    Rect {
                        x: left + column as f32 * (card_width + SHORTCUT_GAP),
                        y: grid_top + row as f32 * (SHORTCUT_HEIGHT + SHORTCUT_GAP),
                        w: card_width,
                        h: SHORTCUT_HEIGHT,
                    },
                    key,
                    description,
                ));
            }
            let grid_rows = shortcut_cards.len().div_ceil(columns);
            let content_bottom = results_top
                + PRIMER_HEIGHT
                + 26.0
                + 38.0
                + grid_rows as f32 * SHORTCUT_HEIGHT
                + grid_rows.saturating_sub(1) as f32 * SHORTCUT_GAP;
            total_height = (content_bottom + 32.0 - stage.y).max(stage.h);
        }
    } else {
        let tab = model.ui.search_tab.min(SEARCH_TABS.len() - 1);
        let show_tracks = tab == 0 || tab == 1;
        let show_albums = tab == 0 || tab == 2;
        let show_artists = tab == 0 || tab == 3;
        let show_playlists = tab == 0 || tab == 4;
        let visible_count = (if show_tracks && !tracks.is_empty() {
            1
        } else {
            0
        }) + (if show_albums && !albums.is_empty() {
            1
        } else {
            0
        }) + (if show_artists && !artists.is_empty() {
            1
        } else {
            0
        }) + (if show_playlists && !playlists.is_empty() {
            1
        } else {
            0
        });
        if visible_count == 0 {
            let empty_rect = Rect {
                x: left,
                y: content_top,
                w: width,
                h: EMPTY_HEIGHT,
            };
            empty = Some(empty_rect);
            empty_clear = Some(Rect {
                x: left + (width - 150.0) * 0.5,
                y: empty_rect.y + 166.0,
                w: 150.0,
                h: ACTION_HEIGHT,
            });
            total_height = (results_top + EMPTY_HEIGHT + 32.0 - stage.y).max(stage.h);
        } else {
            let is_visible =
                |rect: Rect| rect.bottom() >= results_viewport.y && rect.y <= stage.bottom();
            let mut cursor = results_top;
            if show_tracks && !tracks.is_empty() {
                let hero_height = if width < 520.0 {
                    HERO_NARROW_HEIGHT
                } else {
                    HERO_HEIGHT
                };
                let hero_rect = Rect {
                    x: left,
                    y: results_top - scroll,
                    w: width,
                    h: hero_height,
                };
                hero = Some((tracks[0], hero_rect));
                cursor = results_top + hero_height;
                if tracks.len() > 1 {
                    cursor += 28.0;
                    let heading = Rect {
                        x: left,
                        y: cursor - scroll,
                        w: width,
                        h: 30.0,
                    };
                    if is_visible(heading) {
                        headings.push((heading, "Canciones"));
                    }
                    cursor += 38.0;
                    for (order, index) in tracks.iter().copied().enumerate().skip(1) {
                        let rect = Rect {
                            x: left,
                            y: cursor - scroll,
                            w: width,
                            h: TRACK_ROW_HEIGHT,
                        };
                        if is_visible(rect) {
                            rows.push((SearchRow::Track(index, order), rect));
                        }
                        cursor += TRACK_ROW_HEIGHT;
                    }
                }
            }

            if show_albums && !albums.is_empty() {
                if cursor > results_top {
                    cursor += 28.0;
                }
                let heading = Rect {
                    x: left,
                    y: cursor - scroll,
                    w: width,
                    h: 30.0,
                };
                if is_visible(heading) {
                    headings.push((heading, "Álbumes"));
                }
                cursor += 38.0;
                for index in albums {
                    let rect = Rect {
                        x: left,
                        y: cursor - scroll,
                        w: width,
                        h: COLLECTION_ROW_HEIGHT,
                    };
                    if is_visible(rect) {
                        rows.push((SearchRow::Album(index), rect));
                    }
                    cursor += COLLECTION_ROW_HEIGHT;
                }
            }

            if show_artists && !artists.is_empty() {
                if cursor > results_top {
                    cursor += 28.0;
                }
                let heading = Rect {
                    x: left,
                    y: cursor - scroll,
                    w: width,
                    h: 30.0,
                };
                if is_visible(heading) {
                    headings.push((heading, "Artistas"));
                }
                cursor += 38.0;
                for index in artists {
                    let rect = Rect {
                        x: left,
                        y: cursor - scroll,
                        w: width,
                        h: COLLECTION_ROW_HEIGHT,
                    };
                    if is_visible(rect) {
                        rows.push((SearchRow::Artist(index), rect));
                    }
                    cursor += COLLECTION_ROW_HEIGHT;
                }
            }

            if show_playlists && !playlists.is_empty() {
                if cursor > results_top {
                    cursor += 28.0;
                }
                let heading = Rect {
                    x: left,
                    y: cursor - scroll,
                    w: width,
                    h: 30.0,
                };
                if is_visible(heading) {
                    headings.push((heading, "Listas"));
                }
                cursor += 38.0;
                for index in playlists {
                    let rect = Rect {
                        x: left,
                        y: cursor - scroll,
                        w: width,
                        h: COLLECTION_ROW_HEIGHT,
                    };
                    if is_visible(rect) {
                        rows.push((SearchRow::Playlist(index), rect));
                    }
                    cursor += COLLECTION_ROW_HEIGHT;
                }
            }
            total_height = (cursor + 32.0 - stage.y).max(stage.h);
        }
    }

    SearchGeometry {
        stage,
        top_input,
        top_clear,
        top_cancel,
        title,
        caption,
        clear,
        tabs,
        divider,
        results_viewport,
        hero,
        headings,
        rows,
        empty,
        empty_clear,
        primer,
        shortcuts_heading,
        shortcut_cards,
        total_height,
    }
}

pub fn content_height(model: &ViewModel<'_>) -> f32 {
    geometry(model).total_height
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    let geometry = geometry(model);
    if !geometry.stage.contains(x, y) {
        return None;
    }
    if geometry.top_clear.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::SearchClear);
    }
    if geometry.top_input.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::SearchField);
    }
    if geometry.top_cancel.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::WindowBack);
    }
    if geometry.clear.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::SearchClear);
    }
    if let Some((index, _)) = geometry
        .tabs
        .iter()
        .copied()
        .find(|(_, rect)| rect.contains(x, y))
    {
        return Some(ControlId::SearchTab(index));
    }
    if !geometry.results_viewport.contains(x, y) {
        return None;
    }
    if geometry.empty_clear.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::SearchClear);
    }
    if let Some((index, rect)) = geometry.hero {
        if rect.contains(x, y) {
            return Some(ControlId::ContentTrack(index));
        }
    }
    geometry
        .rows
        .into_iter()
        .find_map(|(row, rect)| rect.contains(x, y).then(|| control_for_row(row)).flatten())
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let theme = model.theme;
    let geometry = geometry(model);
    let query = model.ui.search_query.trim();
    renderer.push_clip(
        geometry.stage.x,
        geometry.stage.y,
        geometry.stage.w,
        geometry.stage.h,
    );

    if let (Some(input), Some(cancel)) = (geometry.top_input, geometry.top_cancel) {
        draw_compact_search_bar(renderer, model, input, cancel, geometry.top_clear);
    }

    let title = if query.is_empty() { "Buscar" } else { query };
    text_face_centered_tracked(
        renderer,
        &ellipsis(title, 70),
        geometry.title,
        23.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.6,
    );
    if let Some(clear) = geometry.clear {
        draw_clear_button(renderer, model, clear, "Limpiar");
    }
    text(
        renderer,
        "Solo se busca en tu biblioteca.",
        geometry.caption,
        13.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    for (index, rect) in &geometry.tabs {
        let selected = model.ui.search_tab.min(SEARCH_TABS.len() - 1) == *index;
        let hovered = model.hover == Some(ControlId::SearchTab(*index));
        if hovered && !selected {
            renderer.draw_rect(
                rect.x,
                rect.y + 2.0,
                rect.w,
                rect.h - 4.0,
                16.0,
                theme.glass_card_hover,
            );
        }
        text_centered(
            renderer,
            SEARCH_TABS[*index],
            *rect,
            14.0,
            if selected {
                Weight::Numeric(650)
            } else {
                Weight::Medium
            },
            Align::Center,
            if selected || hovered {
                theme.text
            } else {
                theme.text_secondary
            },
        );
        if selected {
            let line_w = (rect.w - 16.0).clamp(22.0, 36.0);
            renderer.draw_rect(
                rect.x + (rect.w - line_w) * 0.5,
                rect.bottom() - 3.0,
                line_w,
                2.0,
                1.0,
                theme.accent,
            );
        }
    }
    renderer.draw_rect(
        geometry.divider.x,
        geometry.divider.y,
        geometry.divider.w,
        geometry.divider.h,
        0.0,
        theme.border,
    );

    renderer.push_clip(
        geometry.results_viewport.x,
        geometry.results_viewport.y,
        geometry.results_viewport.w,
        geometry.results_viewport.h,
    );
    if query.is_empty() {
        if let Some(empty) = geometry.empty {
            if model.library.tracks.is_empty() {
                draw_empty_state(
                    renderer,
                    model,
                    empty,
                    None,
                    if model.loading {
                        "Cargando biblioteca…"
                    } else {
                        "Busca en tu música"
                    },
                    if model.loading {
                        "Leyendo tus carpetas locales."
                    } else {
                        "Añade música local para encontrar canciones, álbumes y artistas."
                    },
                );
            }
        } else {
            if let Some(primer) = geometry.primer {
                draw_primer(renderer, model, primer);
            }
            if let Some(heading) = geometry.shortcuts_heading {
                text_face_centered(
                    renderer,
                    "Atajos",
                    heading,
                    18.0,
                    Weight::SemiBold,
                    FontFace::Display,
                    Align::Left,
                    theme.text,
                );
            }
            for (rect, key, description) in &geometry.shortcut_cards {
                renderer.draw_rect(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    RADIUS_CONTROL,
                    theme.glass_card,
                );
                border(renderer, *rect, RADIUS_CONTROL, theme.glass_border);
                let key_width = (key.chars().count() as f32 * 7.0 + 18.0).max(54.0);
                let key_rect = Rect {
                    x: rect.x + 10.0,
                    y: rect.y + 8.0,
                    w: key_width,
                    h: 28.0,
                };
                renderer.draw_rect(
                    key_rect.x,
                    key_rect.y,
                    key_rect.w,
                    key_rect.h,
                    7.0,
                    theme.glass_inset,
                );
                border(renderer, key_rect, 7.0, theme.glass_inset_border);
                text_centered(
                    renderer,
                    key,
                    key_rect,
                    11.0,
                    Weight::SemiBold,
                    Align::Center,
                    theme.text,
                );
                text_centered(
                    renderer,
                    description,
                    Rect {
                        x: key_rect.right() + 12.0,
                        y: rect.y,
                        w: (rect.right() - key_rect.right() - 22.0).max(0.0),
                        h: rect.h,
                    },
                    12.5,
                    Weight::Normal,
                    Align::Left,
                    theme.text_secondary,
                );
            }
        }
    } else if let Some(empty) = geometry.empty {
        draw_empty_state(
            renderer,
            model,
            empty,
            geometry.empty_clear,
            "Sin resultados",
            "Prueba con otro título, artista o género.",
        );
    } else {
        if let Some((index, rect)) = geometry.hero {
            draw_hero(renderer, model, covers, index, rect);
        }
        for (heading, label) in &geometry.headings {
            text_face_centered(
                renderer,
                label,
                *heading,
                18.0,
                Weight::SemiBold,
                FontFace::Display,
                Align::Left,
                theme.text,
            );
        }
        for (row, rect) in &geometry.rows {
            match *row {
                SearchRow::Track(index, order) => {
                    draw_track_row(renderer, model, covers, index, *rect, order)
                }
                SearchRow::Album(index) => draw_collection_row(
                    renderer,
                    model,
                    covers,
                    CollectionVisual::Album(index),
                    *rect,
                ),
                SearchRow::Artist(index) => draw_collection_row(
                    renderer,
                    model,
                    covers,
                    CollectionVisual::Artist(index),
                    *rect,
                ),
                SearchRow::Playlist(index) => draw_collection_row(
                    renderer,
                    model,
                    covers,
                    CollectionVisual::Playlist(index),
                    *rect,
                ),
            }
        }
    }
    renderer.pop_clip();
    renderer.pop_clip();
}

#[derive(Clone, Copy)]
enum CollectionVisual {
    Album(usize),
    Artist(usize),
    Playlist(usize),
}

fn draw_compact_search_bar(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    input: Rect,
    cancel: Rect,
    inner_clear: Option<Rect>,
) {
    let theme = model.theme;
    let query = model.ui.search_query.trim();
    let input_hovered = model.hover == Some(ControlId::SearchField);
    let cancel_hovered = model.hover == Some(ControlId::WindowBack);
    renderer.draw_rect(
        input.x,
        input.y,
        input.w,
        input.h,
        RADIUS_CONTROL,
        theme.glass_card_hover,
    );
    border(renderer, input, RADIUS_CONTROL, theme.accent_ring);
    icon(
        renderer,
        icons::SEARCH,
        Rect {
            x: input.x + 15.0,
            y: input.y + (input.h - 17.0) * 0.5,
            w: 17.0,
            h: 17.0,
        },
        if input_hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    let search_label = if query.is_empty() {
        "Buscar".to_owned()
    } else {
        ellipsis(query, 90)
    };
    text_centered(
        renderer,
        &search_label,
        Rect {
            x: input.x + 43.0,
            y: input.y,
            w: (input.right() - input.x - 90.0).max(0.0),
            h: input.h,
        },
        15.0,
        Weight::Normal,
        Align::Left,
        if query.is_empty() {
            theme.text_secondary
        } else {
            theme.text
        },
    );
    if !query.is_empty() {
        if let Some(clear) = inner_clear {
            let clear_hovered = model.hover == Some(ControlId::SearchClear);
            if clear_hovered {
                renderer.draw_ellipse(clear.x, clear.y, clear.w, clear.h, theme.hover);
            }
            icon(
                renderer,
                icons::CLOSE,
                Rect {
                    x: clear.x + (clear.w - 16.0) * 0.5,
                    y: clear.y + (clear.h - 16.0) * 0.5,
                    w: 16.0,
                    h: 16.0,
                },
                if clear_hovered {
                    theme.text
                } else {
                    theme.text_secondary
                },
            );
        }
    }
    if cancel_hovered {
        renderer.draw_rect(
            cancel.x,
            cancel.y,
            cancel.w,
            cancel.h,
            RADIUS_CONTROL,
            theme.hover,
        );
    }
    text_centered(
        renderer,
        "Cancelar",
        cancel,
        14.0,
        Weight::Numeric(600),
        Align::Center,
        theme.text,
    );
}

fn draw_collection_row(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    visual: CollectionVisual,
    rect: Rect,
) {
    let theme = model.theme;
    let (title, meta, artwork, cover_radius, fallback_glyph, interactive, hovered) = match visual {
        CollectionVisual::Album(index) => {
            let Some(album) = model.library.albums.get(index) else {
                return;
            };
            let hovered = model.hover == Some(ControlId::CollectionAlbum(index));
            (
                album.title.as_str(),
                format!(
                    "{} · {} canciones · Local",
                    album.artist,
                    album.track_indices.len()
                ),
                album.artwork_path.as_deref(),
                RADIUS_COVER,
                icons::ALBUM,
                true,
                hovered,
            )
        }
        CollectionVisual::Artist(index) => {
            let Some(artist) = model.library.artists.get(index) else {
                return;
            };
            let hovered = model.hover == Some(ControlId::CollectionArtist(index));
            (
                artist.name.as_str(),
                format!("{} canciones · Local", artist.track_indices.len()),
                artist.artwork_path.as_deref(),
                25.0,
                icons::ARTISTS,
                true,
                hovered,
            )
        }
        CollectionVisual::Playlist(index) => {
            let Some(playlist) = model.library.playlists.get(index) else {
                return;
            };
            (
                playlist.name.as_str(),
                format!("{} pistas · Local", playlist.track_count),
                None,
                RADIUS_COVER,
                icons::LIST,
                false,
                false,
            )
        }
    };

    let row = Rect {
        x: rect.x,
        y: rect.y + 1.0,
        w: rect.w,
        h: rect.h - 2.0,
    };
    if interactive {
        renderer.draw_rect(
            row.x,
            row.y,
            row.w,
            row.h,
            RADIUS_ROW,
            if hovered {
                theme.glass_card_hover
            } else {
                theme.glass_card
            },
        );
        border(
            renderer,
            row,
            RADIUS_ROW,
            if hovered {
                theme.glass_border_strong
            } else {
                theme.glass_border
            },
        );
    } else {
        renderer.draw_rect(rect.x, rect.bottom() - 1.0, rect.w, 1.0, 0.0, theme.border);
    }

    let cover = Rect {
        x: rect.x + 10.0,
        y: rect.y + 10.0,
        w: 50.0,
        h: 50.0,
    };
    draw_cover(
        renderer,
        model,
        covers,
        artwork,
        cover,
        fallback_glyph,
        cover_radius,
    );
    let text_x = cover.right() + 12.0;
    let text_right = rect.right() - if interactive { 40.0 } else { 18.0 };
    let text_width = (text_right - text_x).max(60.0);
    text_centered(
        renderer,
        &ellipsis(title, 48),
        Rect {
            x: text_x,
            y: rect.y + 14.0,
            w: text_width,
            h: 22.0,
        },
        15.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        &ellipsis(&meta, 60),
        Rect {
            x: text_x,
            y: rect.y + 37.0,
            w: text_width,
            h: 18.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    if interactive {
        icon(
            renderer,
            icons::CHEVRON_RIGHT,
            Rect {
                x: rect.right() - 26.0,
                y: rect.y + (rect.h - 14.0) * 0.5,
                w: 14.0,
                h: 14.0,
            },
            if hovered {
                theme.text
            } else {
                theme.text_secondary
            },
        );
    }
}

fn draw_clear_button(renderer: &mut Renderer, model: &ViewModel<'_>, rect: Rect, label: &str) {
    let theme = model.theme;
    let hovered = model.hover == Some(ControlId::SearchClear);
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        RADIUS_CONTROL,
        if hovered {
            theme.glass_card_hover
        } else {
            theme.glass_card
        },
    );
    border(renderer, rect, RADIUS_CONTROL, theme.glass_border_strong);
    icon(
        renderer,
        icons::CLOSE,
        Rect {
            x: rect.x + 10.0,
            y: rect.y + (rect.h - 12.0) * 0.5,
            w: 12.0,
            h: 12.0,
        },
        if hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    text_centered(
        renderer,
        label,
        Rect {
            x: rect.x + 27.0,
            y: rect.y,
            w: rect.w - 35.0,
            h: rect.h,
        },
        12.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
}

fn draw_primer(renderer: &mut Renderer, model: &ViewModel<'_>, rect: Rect) {
    let theme = model.theme;
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        RADIUS_CARD,
        theme.glass_card,
    );
    border(renderer, rect, RADIUS_CARD, theme.glass_border_strong);
    let inset = 22.0;
    let inner_width = (rect.w - inset * 2.0).max(0.0);
    text_face_centered(
        renderer,
        "Busca canciones, artistas, álbumes o listas",
        Rect {
            x: rect.x + inset,
            y: rect.y + 18.0,
            w: inner_width,
            h: 32.0,
        },
        24.0,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let body = if model.layout.compact {
        "Escribe en el buscador de arriba. Usa artist:, album: o genre: para acotar."
    } else {
        "Escribe en el buscador lateral. Usa artist:, album: o genre: para acotar."
    };
    text(
        renderer,
        body,
        Rect {
            x: rect.x + inset,
            y: rect.y + 58.0,
            w: inner_width,
            h: 36.0,
        },
        13.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    text(
        renderer,
        "Filtros: artist:  ·  album:  ·  genre:  ·  > comandos",
        Rect {
            x: rect.x + inset,
            y: rect.y + 104.0,
            w: inner_width,
            h: 24.0,
        },
        12.0,
        Weight::SemiBold,
        Align::Left,
        theme.accent,
    );
}

fn draw_empty_state(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    action: Option<Rect>,
    title: &str,
    body: &str,
) {
    let theme = model.theme;
    let content_height = if action.is_some() { 146.0 } else { 102.0 };
    let top = rect.y + ((rect.h - content_height) * 0.5).max(18.0);
    let center_x = rect.x + rect.w * 0.5;
    icon(
        renderer,
        if model.ui.search_query.trim().is_empty() && model.library.tracks.is_empty() {
            icons::FOLDER
        } else {
            icons::SEARCH
        },
        Rect {
            x: center_x - 15.0,
            y: top,
            w: 30.0,
            h: 30.0,
        },
        theme.faint,
    );
    text_face_centered(
        renderer,
        title,
        Rect {
            x: rect.x,
            y: top + 40.0,
            w: rect.w,
            h: 32.0,
        },
        24.0,
        Weight::SemiBold,
        FontFace::Display,
        Align::Center,
        theme.text,
    );
    text(
        renderer,
        body,
        Rect {
            x: rect.x + 20.0,
            y: top + 76.0,
            w: (rect.w - 40.0).max(0.0),
            h: 22.0,
        },
        13.0,
        Weight::Normal,
        Align::Center,
        theme.text_secondary,
    );
    if let Some(action) = action {
        draw_clear_button(renderer, model, action, "Limpiar búsqueda");
    }
}

fn draw_cover(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    path: Option<&str>,
    rect: Rect,
    fallback_glyph: &str,
    radius: f32,
) {
    let pixels = raster_pixels(rect.w, model.dpr, 1.0);
    if let Some(id) = path.and_then(|path| covers(Some(path), pixels)) {
        renderer.draw_rounded_texture(id, rect.x, rect.y, rect.w, rect.h, radius);
        return;
    }
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, radius, model.theme.cover_bg);
    let glyph = rect.w.min(rect.h) * 0.36;
    icon(
        renderer,
        fallback_glyph,
        Rect {
            x: rect.x + (rect.w - glyph) * 0.5,
            y: rect.y + (rect.h - glyph) * 0.5,
            w: glyph,
            h: glyph,
        },
        model.theme.muted,
    );
}

fn draw_hero(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    index: usize,
    rect: Rect,
) {
    let Some(row) = model.library.tracks.get(index) else {
        return;
    };
    let theme = model.theme;
    let hovered = model.hover == Some(ControlId::ContentTrack(index));
    let narrow = rect.w < 520.0;
    let accent = row
        .artwork_path
        .as_ref()
        .and_then(|path| model.palettes?.get(path)?.as_ref())
        .and_then(|p| crate::theme::parse_hex_color(&p.accent))
        .unwrap_or(theme.accent);
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_CARD, theme.hero);
    if rect.w > 80.0 && rect.h > 20.0 {
        let glow = Rect {
            x: rect.x + 18.0,
            y: rect.y + 1.0,
            w: rect.w - 36.0,
            h: rect.h - 2.0,
        };
        renderer.draw_radial_glow(
            glow.x,
            glow.y,
            glow.w,
            glow.h,
            rect.x + rect.w * 0.56,
            rect.y + rect.h * 0.40,
            (rect.w * 0.48).max(40.0),
            (rect.h * 1.7).max(40.0),
            accent.with_alpha(if theme.dark { 0.27 } else { 0.13 }),
            accent.with_alpha(0.0),
        );
    }
    if hovered {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_CARD, theme.hover);
    }

    let cover_size = if narrow { 68.0 } else { 116.0 };
    let cover = Rect {
        x: rect.x + if narrow { 16.0 } else { 28.0 },
        y: rect.y
            + if narrow {
                16.0
            } else {
                (rect.h - cover_size) * 0.5
            },
        w: cover_size,
        h: cover_size,
    };
    renderer.draw_rect(rect.x + 1.0, cover.y, 2.0, cover.h, 1.0, theme.accent);
    draw_cover(
        renderer,
        model,
        covers,
        row.artwork_path.as_deref(),
        cover,
        icons::ALBUM,
        RADIUS_COVER,
    );
    border(renderer, rect, RADIUS_CARD, theme.glass_border_strong);

    let copy_x = cover.right() + if narrow { 14.0 } else { 28.0 };
    let copy_width = (rect.right() - copy_x - if narrow { 16.0 } else { 28.0 }).max(0.0);
    let title_size = if narrow { 20.0 } else { 32.0 };
    text_face_centered(
        renderer,
        &ellipsis(&row.track.title, if narrow { 32 } else { 56 }),
        Rect {
            x: copy_x,
            y: rect.y + if narrow { 12.0 } else { 23.6 },
            w: copy_width,
            h: title_size + 8.0,
        },
        title_size,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let artist = normalized_artist(&row.artist_label);
    let meta = format!(
        "Canción — {}, {}",
        ellipsis(&artist, 52),
        format_duration(row.track.duration_ms)
    );
    text_centered(
        renderer,
        &meta,
        Rect {
            x: copy_x,
            y: rect.y + if narrow { 43.0 } else { 70.4 },
            w: copy_width,
            h: 19.0,
        },
        14.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    text_centered(
        renderer,
        "En tu biblioteca",
        Rect {
            x: copy_x,
            y: rect.y + if narrow { 64.0 } else { 93.4 },
            w: copy_width,
            h: 16.0,
        },
        11.0,
        Weight::Normal,
        Align::Left,
        theme.muted,
    );
    let action = Rect {
        x: copy_x,
        y: rect.y + if narrow { 94.0 } else { 121.2 },
        w: ACTION_WIDTH,
        h: ACTION_HEIGHT,
    };
    renderer.draw_rect(
        action.x,
        action.y,
        action.w,
        action.h,
        RADIUS_CONTROL,
        theme.accent,
    );
    border(renderer, action, RADIUS_CONTROL, theme.glass_highlight_soft);
    let caption_w = renderer.measure_text_width("Reproducir", 13.0, Weight::SemiBold, FontFace::Ui);
    let content_w = 14.0 + 6.0 + caption_w;
    let content_x = action.x + (action.w - content_w).max(0.0) * 0.5;
    icon(
        renderer,
        icons::PLAY,
        Rect {
            x: content_x,
            y: action.y + (action.h - 14.0) * 0.5,
            w: 14.0,
            h: 14.0,
        },
        theme.accent_text,
    );
    text_centered(
        renderer,
        "Reproducir",
        Rect {
            x: content_x + 20.0,
            y: action.y,
            w: caption_w.max(1.0),
            h: action.h,
        },
        13.0,
        Weight::SemiBold,
        Align::Left,
        theme.accent_text,
    );
}

fn draw_track_row(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    index: usize,
    rect: Rect,
    order: usize,
) {
    let Some(row) = model.library.tracks.get(index) else {
        return;
    };
    let theme = model.theme;
    let hovered = model.hover == Some(ControlId::ContentTrack(index));
    let current = model.player.track_id == Some(row.track.id);
    if current || hovered {
        renderer.draw_rect(
            rect.x,
            rect.y + 1.0,
            rect.w,
            rect.h - 2.0,
            RADIUS_ROW,
            if current {
                theme.accent_soft
            } else {
                theme.hover
            },
        );
    }

    let marker = Rect {
        x: rect.x + 10.0,
        y: rect.y + (rect.h - 20.0) * 0.5,
        w: 22.0,
        h: 20.0,
    };
    if current {
        let levels = [
            model.progress.level_low,
            model.progress.level_mid,
            model.progress.level_high,
        ];
        for (bar, level) in levels.into_iter().enumerate() {
            let height = if model.player.playing && theme.motion {
                (level.clamp(0.22, 1.0) * 14.0).max(4.0)
            } else {
                [7.0, 12.0, 9.0][bar]
            };
            renderer.draw_rect(
                marker.x + 6.0 + bar as f32 * 4.0,
                marker.bottom() - height,
                2.5,
                height,
                1.2,
                theme.accent,
            );
        }
    } else if hovered {
        icon(renderer, icons::PLAY, marker.inset(3.0), theme.text);
    } else {
        text_centered(
            renderer,
            &order.to_string(),
            marker,
            11.0,
            Weight::Normal,
            Align::Center,
            theme.muted,
        );
    }

    let cover = Rect {
        x: rect.x + 40.0,
        y: rect.y + 9.0,
        w: 42.0,
        h: 42.0,
    };
    draw_cover(
        renderer,
        model,
        covers,
        row.artwork_path.as_deref(),
        cover,
        icons::ALBUM,
        RADIUS_ROW_COVER,
    );

    let duration = Rect {
        x: rect.right() - 68.0,
        y: rect.y + 19.0,
        w: 52.0,
        h: 22.0,
    };
    let show_album = rect.w >= 760.0;
    let album = Rect {
        x: rect.right() - 274.0,
        y: rect.y + 19.0,
        w: 190.0,
        h: 22.0,
    };
    let text_x = cover.right() + 12.0;
    let text_right = if show_album {
        album.x - 12.0
    } else {
        duration.x - 12.0
    };
    let text_width = (text_right - text_x).max(60.0);
    let title_color = if current { theme.accent } else { theme.text };
    text_centered(
        renderer,
        &ellipsis(&row.track.title, 54),
        Rect {
            x: text_x,
            y: rect.y + 9.0,
            w: text_width,
            h: 21.0,
        },
        14.0,
        Weight::SemiBold,
        Align::Left,
        title_color,
    );
    let artist = normalized_artist(&row.artist_label);
    text_centered(
        renderer,
        &ellipsis(&artist, 44),
        Rect {
            x: text_x,
            y: rect.y + 30.0,
            w: text_width,
            h: 19.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    if show_album {
        text_centered(
            renderer,
            &ellipsis(&row.track.album_title, 30),
            album,
            13.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
    text_face_centered(
        renderer,
        &format_duration(row.track.duration_ms),
        duration,
        12.0,
        Weight::Normal,
        FontFace::Mono,
        Align::Right,
        theme.muted,
    );
    renderer.draw_rect(rect.x, rect.bottom() - 1.0, rect.w, 1.0, 0.0, theme.border);
}

#[cfg(test)]
mod tests {
    use crate::layout::Rect;

    use super::{control_for_row, match_score, shortcut_columns, tab_rects, tab_width, SearchRow};
    use crate::views::ControlId;

    #[test]
    fn ranking_prefers_title_and_prefix_matches() {
        let needle = "pista 001";
        let exact = match_score("Pista 001", "Artista 1", "Álbum 1", needle);
        let prefix = match_score("Pista 001 en vivo", "Artista 1", "Álbum 1", needle);
        let album_only = match_score("Otra pista", "Artista 1", "Pista 001", needle);
        assert!(exact > prefix);
        assert!(prefix >= album_only);
    }

    #[test]
    fn shortcut_grid_uses_one_column_when_narrow() {
        assert_eq!(shortcut_columns(836.0), 2);
        assert_eq!(shortcut_columns(480.0), 1);
    }

    #[test]
    fn local_tab_widths_match_qt_font_advances() {
        for (label, expected) in [
            ("Todos", 53.8),
            ("Canciones", 78.8),
            ("Álbumes", 68.3),
            ("Artistas", 62.4),
            ("Listas", 51.2),
        ] {
            assert!(
                (tab_width(label) - expected).abs() < 0.05,
                "{label}: expected {expected}, got {}",
                tab_width(label)
            );
        }
    }

    #[test]
    fn local_tabs_fit_and_playlists_are_not_fake_controls() {
        let tabs = tab_rects(Rect {
            x: 20.0,
            y: 40.0,
            w: 320.0,
            h: 36.0,
        });
        assert_eq!(tabs.len(), 5);
        assert!(tabs.iter().all(|(_, rect)| rect.right() <= 340.0));
        assert_eq!(control_for_row(SearchRow::Playlist(0)), None);
        assert_eq!(
            control_for_row(SearchRow::Track(7, 1)),
            Some(ControlId::ContentTrack(7))
        );
    }
}
