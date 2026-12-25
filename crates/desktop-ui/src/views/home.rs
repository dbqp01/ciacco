use crate::gfx::{Align, Color, FontFace, Renderer, Weight};
use crate::layout::Rect;
use crate::state::Route;
use crate::theme::{
    hsl_color, raster_pixels, readable_ink, vivid_accent, COVER_RADIUS, RADIUS_LG, RADIUS_MD,
    RADIUS_SM,
};

use super::common::{
    border, ellipsis, icon, text, text_centered, text_face_centered, text_face_centered_tracked,
    text_face_tracked,
};
use super::{icons, ControlId, CoverLookup, ViewModel};

const DESKTOP_GUTTER: f32 = 36.0;
const COMPACT_GUTTER: f32 = 18.0;
const MAX_CONTENT_WIDTH: f32 = 1260.0;
const RECENT_HEIGHT: f32 = 76.0;
const RECENT_GAP: f32 = 14.0;
const RECENT_ROW_GAP: f32 = 12.0;
const RECENT_LIMIT: usize = 6;
const ALBUM_CARD_WIDTH: f32 = 160.0;
const ALBUM_CARD_HEIGHT: f32 = 218.0;
const ALBUM_GAP: f32 = 18.0;
const ALBUM_CAROUSEL_HEIGHT: f32 = 234.0;
const ALBUM_LIMIT: usize = 10;
const ALBUM_TITLE_Y: f32 = 170.0;
const ALBUM_CREDIT_Y: f32 = 192.0;
const RECENT_COVER_RADIUS: f32 = RADIUS_SM;
const ACTION_WIDTH: f32 = 70.0;
const ACTION_HEIGHT: f32 = 28.0;
const LIBRARY_TILES: [(Route, &str, &str); 4] = [
    (Route::Albums, "Álbumes", "album"),
    (Route::Artists, "Artistas", "artists"),
    (Route::Songs, "Canciones", "music"),
    (Route::Playlists, "Listas", "list"),
];

struct HomeGeometry {
    masthead: Rect,
    settings: Option<Rect>,
    shuffle: Option<Rect>,
    recent_heading: Rect,
    recent_more: Option<Rect>,
    recent_items: Vec<(usize, Rect)>,
    albums_heading: Rect,
    albums_more: Option<Rect>,
    album_step_prev: Option<Rect>,
    album_step_next: Option<Rect>,
    albums_viewport: Rect,
    albums: Vec<(usize, Rect)>,
    artists_heading: Rect,
    artists_more: Option<Rect>,
    artists_card: Rect,
    artists: Vec<(usize, Rect)>,
    artist_faces: Vec<Rect>,
    library_rule: Rect,
    library_heading: Rect,
    library_tiles: Vec<(Route, Rect)>,
    content_height: f32,
}

fn top_artists(model: &ViewModel<'_>, limit: usize) -> Vec<usize> {
    model
        .library
        .home_artist_indices
        .iter()
        .copied()
        .take(limit)
        .collect()
}

fn content_bounds(model: &ViewModel<'_>) -> (f32, f32) {
    let stage = model.layout.stage;
    let gutter = if model.layout.compact {
        COMPACT_GUTTER
    } else {
        DESKTOP_GUTTER
    };
    let width = (stage.w - gutter * 2.0).clamp(0.0, MAX_CONTENT_WIDTH);
    let left = stage.x + (stage.w - width) * 0.5;
    (left, width)
}

pub fn last_album_start(model: &ViewModel<'_>) -> usize {
    let album_count = model.library.albums.len().min(ALBUM_LIMIT);
    if album_count == 0 {
        return 0;
    }
    let (_, viewport_width) = content_bounds(model);
    let row_width =
        album_count as f32 * ALBUM_CARD_WIDTH + album_count.saturating_sub(1) as f32 * ALBUM_GAP;
    let content_width = row_width + 16.0;
    let max_offset = (content_width - viewport_width).max(0.0);
    ((max_offset / (ALBUM_CARD_WIDTH + ALBUM_GAP)).ceil() as usize).min(album_count - 1)
}

fn recent_preview_indices(model: &ViewModel<'_>) -> Vec<usize> {
    let shelf = &model.library.recent_indices;
    if shelf.is_empty() {
        return Vec::new();
    }
    let limit = shelf.len().min(RECENT_LIMIT);
    let mut selected_positions = Vec::with_capacity(limit);
    let mut used = vec![false; shelf.len()];
    if shelf.len() > RECENT_LIMIT {
        let mut seen_albums: Vec<&str> = Vec::with_capacity(RECENT_LIMIT);
        for (position, library_index) in shelf.iter().copied().enumerate() {
            let Some(row) = model.library.tracks.get(library_index) else {
                continue;
            };
            let album = if !row.track.album_key.is_empty() {
                row.track.album_key.as_str()
            } else {
                row.track.album_title.as_str()
            };
            if !album.is_empty() {
                if seen_albums.contains(&album) {
                    continue;
                }
                seen_albums.push(album);
            }
            selected_positions.push(position);
            used[position] = true;
            if selected_positions.len() == RECENT_LIMIT {
                break;
            }
        }
    }
    if selected_positions.len() < RECENT_LIMIT {
        for (position, &taken) in used.iter().enumerate() {
            if taken {
                continue;
            }
            selected_positions.push(position);
            if selected_positions.len() == RECENT_LIMIT {
                break;
            }
        }
    }
    selected_positions
        .into_iter()
        .filter_map(|position| shelf.get(position).copied())
        .collect()
}

fn recent_columns(width: f32, item_count: usize) -> usize {
    let by_width = ((width + RECENT_GAP) / 280.0).floor().max(1.0) as usize;
    item_count.clamp(1, 3).min(by_width).max(1)
}

fn geometry(model: &ViewModel<'_>) -> HomeGeometry {
    let stage = model.layout.stage;
    let compact = model.layout.compact;
    let (left, width) = content_bounds(model);
    let scroll = model.scroll.stage;
    let base_top = stage.y + if compact { 18.0 } else { 24.0 };
    let top = base_top - scroll;
    let greeting_size = ((model.layout.width * 0.028).round()).clamp(26.0, 36.0);
    let greeting_line = greeting_size * 1.08;
    let heading_height = greeting_line + 5.0 + 18.0;
    let masthead = Rect {
        x: left,
        y: top,
        w: width,
        h: heading_height.max(ACTION_HEIGHT) + 8.0,
    };
    let settings = (model.layout.width <= 1000.0).then_some(Rect {
        x: left + width - 40.0,
        y: top + (heading_height - 40.0) * 0.5,
        w: 40.0,
        h: 40.0,
    });
    let shuffle = (!model.library.tracks.is_empty()).then_some(Rect {
        x: left + width - 138.0 - if settings.is_some() { 48.0 } else { 0.0 },
        y: top
            + (heading_height
                - if settings.is_some() {
                    40.0
                } else {
                    ACTION_HEIGHT
                })
                * 0.5,
        w: 138.0,
        h: ACTION_HEIGHT,
    });

    let mut cursor = masthead.bottom() + 28.0;
    let mut home_bottom = masthead.bottom();

    let preview = recent_preview_indices(model);
    let mut recent_heading = Rect::EMPTY;
    let mut recent_more = None;
    let mut recent_items = Vec::new();
    if !preview.is_empty() {
        recent_heading = Rect {
            x: left,
            y: cursor,
            w: width,
            h: 40.0,
        };
        if model.library.recent_indices.len() > preview.len() {
            recent_more = Some(Rect {
                x: left + width - ACTION_WIDTH,
                y: recent_heading.y + 6.0,
                w: ACTION_WIDTH,
                h: ACTION_HEIGHT,
            });
        }
        let columns = recent_columns(width, preview.len());
        let card_width = ((width - RECENT_GAP * (columns - 1) as f32) / columns as f32).max(120.0);
        let grid_top = recent_heading.bottom() + RECENT_GAP;
        for (position, library_index) in preview.into_iter().enumerate() {
            let column = position % columns;
            let row = position / columns;
            recent_items.push((
                library_index,
                Rect {
                    x: left + column as f32 * (card_width + RECENT_GAP),
                    y: grid_top + row as f32 * (RECENT_HEIGHT + RECENT_ROW_GAP),
                    w: card_width,
                    h: RECENT_HEIGHT,
                },
            ));
        }
        let rows = recent_items.len().div_ceil(columns);
        home_bottom =
            grid_top + rows as f32 * RECENT_HEIGHT + rows.saturating_sub(1) as f32 * RECENT_ROW_GAP;
        cursor = home_bottom + 28.0;
    }

    let mut albums_heading = Rect::EMPTY;
    let mut albums_more = None;
    let mut album_step_prev = None;
    let mut album_step_next = None;
    let mut albums_viewport = Rect::EMPTY;
    let mut albums = Vec::new();
    let album_count = model.library.albums.len().min(ALBUM_LIMIT);
    if album_count > 0 {
        let last_start = last_album_start(model);
        let start = model.scroll.home_album.min(last_start);
        albums_heading = Rect {
            x: left,
            y: cursor,
            w: width,
            h: 40.0,
        };
        albums_more = Some(Rect {
            x: left + width - ACTION_WIDTH,
            y: albums_heading.y + 6.0,
            w: ACTION_WIDTH,
            h: ACTION_HEIGHT,
        });
        if last_start > 0 {
            let arrow_y = albums_heading.y + 6.0;
            let next_x = left + width - ACTION_WIDTH - 8.0 - 28.0;
            album_step_prev = Some(Rect {
                x: next_x - 6.0 - 28.0,
                y: arrow_y,
                w: 28.0,
                h: 28.0,
            });
            album_step_next = Some(Rect {
                x: next_x,
                y: arrow_y,
                w: 28.0,
                h: 28.0,
            });
        }
        albums_viewport = Rect {
            x: left,
            y: albums_heading.bottom() + RECENT_GAP,
            w: width,
            h: ALBUM_CAROUSEL_HEIGHT,
        };
        let pitch = ALBUM_CARD_WIDTH + ALBUM_GAP;
        let max_offset = (album_count as f32 * pitch - ALBUM_GAP + 16.0 - width).max(0.0);
        let offset = (start as f32 * pitch).min(max_offset);
        let row_x = albums_viewport.x + 8.0 - offset;
        let row_y = albums_viewport.y + 8.0;
        for index in (offset / pitch).floor() as usize..album_count {
            let position = index;
            albums.push((
                index,
                Rect {
                    x: row_x + position as f32 * (ALBUM_CARD_WIDTH + ALBUM_GAP),
                    y: row_y,
                    w: ALBUM_CARD_WIDTH,
                    h: ALBUM_CARD_HEIGHT,
                },
            ));
        }
        home_bottom = albums_viewport.bottom();
        cursor = home_bottom + 28.0;
    }

    let artist_indices = top_artists(model, 4);
    let mut artists_heading = Rect::EMPTY;
    let mut artists_more = None;
    let mut artists_card = Rect::EMPTY;
    let mut artists = Vec::new();
    let mut artist_faces = Vec::new();
    if !artist_indices.is_empty() {
        artists_heading = Rect {
            x: left,
            y: cursor,
            w: width,
            h: 36.0,
        };
        artists_more = Some(Rect {
            x: left + width - ACTION_WIDTH,
            y: artists_heading.y + 4.0,
            w: ACTION_WIDTH,
            h: ACTION_HEIGHT,
        });
        let grid_width = (width - 24.0).max(0.0);
        let columns =
            (((grid_width + 10.0) / 106.0).floor() as usize).clamp(1, artist_indices.len());
        let tile_width = ((grid_width - 10.0 * (columns - 1) as f32) / columns as f32).max(1.0);
        let face_size = (tile_width - 14.0).clamp(1.0, 92.0);
        let tile_height = face_size + 56.0;
        artists_card = Rect {
            x: left,
            y: artists_heading.bottom() + 12.0,
            w: width,
            h: tile_height + 24.0,
        };
        for (position, library_index) in artist_indices.into_iter().enumerate() {
            let column = position % columns;
            let tile = Rect {
                x: left + 12.0 + column as f32 * (tile_width + 10.0),
                y: artists_card.y + 12.0,
                w: tile_width,
                h: tile_height,
            };
            let face = Rect {
                x: tile.x + (tile.w - face_size) * 0.5,
                y: tile.y + 6.0,
                w: face_size,
                h: face_size,
            };
            artists.push((library_index, tile));
            artist_faces.push(face);
        }
        home_bottom = artists_card.bottom();
        cursor = home_bottom;
    }

    let has_home_sections = !recent_items.is_empty() || !albums.is_empty() || !artists.is_empty();
    let overview_top = if has_home_sections {
        home_bottom + 16.0
    } else {
        cursor
    };
    let library_rule = Rect {
        x: left,
        y: overview_top,
        w: width,
        h: 1.0,
    };
    let library_heading = Rect {
        x: left,
        y: library_rule.bottom() + 12.0,
        w: width,
        h: 24.0,
    };
    let library_columns = if width >= 680.0 { 4 } else { 2 };
    let library_width =
        ((width - 12.0 * (library_columns - 1) as f32) / library_columns as f32).max(100.0);
    let library_top = library_heading.bottom() + 12.0;
    let library_tiles: Vec<(Route, Rect)> = LIBRARY_TILES
        .into_iter()
        .enumerate()
        .map(|(index, (route, _, _))| {
            let column = index % library_columns;
            let row = index / library_columns;
            (
                route,
                Rect {
                    x: left + column as f32 * (library_width + 12.0),
                    y: library_top + row as f32 * 80.0,
                    w: library_width,
                    h: 68.0,
                },
            )
        })
        .collect();
    let library_bottom = library_tiles
        .last()
        .map_or(library_heading.bottom(), |(_, rect)| rect.bottom());
    let content_height = if model.library.tracks.is_empty() {
        stage.h
    } else {
        (library_bottom + scroll - stage.y + 24.0).max(0.0)
    };

    HomeGeometry {
        masthead,
        settings,
        shuffle,
        recent_heading,
        recent_more,
        recent_items,
        albums_heading,
        albums_more,
        album_step_prev,
        album_step_next,
        albums_viewport,
        albums,
        artists_heading,
        artists_more,
        artists_card,
        artists,
        artist_faces,
        library_rule,
        library_heading,
        library_tiles,
        content_height,
    }
}

pub fn content_height(model: &ViewModel<'_>) -> f32 {
    geometry(model).content_height
}

fn album_play_rect(card: Rect) -> Rect {
    Rect {
        x: card.right() - 46.0,
        y: card.y + card.w - 50.0,
        w: 36.0,
        h: 36.0,
    }
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    let geometry = geometry(model);
    if geometry.settings.is_some_and(|r| r.contains(x, y)) {
        return Some(ControlId::HomeLibraryRoute(Route::Settings));
    }
    if model.library.tracks.is_empty() {
        return None;
    }
    if geometry.shuffle.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::HomeShuffle);
    }
    if geometry.recent_more.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::HomeRecentMore);
    }
    for (index, rect) in &geometry.recent_items {
        if rect.contains(x, y) {
            return Some(ControlId::HomeRecentTrack(*index));
        }
    }
    if geometry.albums_more.is_some_and(|rect| rect.contains(x, y)) {
        return Some(ControlId::HomeLibraryRoute(Route::Albums));
    }
    let last_album_start = last_album_start(model);
    let album_start = model.scroll.home_album.min(last_album_start);
    if album_start > 0
        && geometry
            .album_step_prev
            .is_some_and(|rect| rect.contains(x, y))
    {
        return Some(ControlId::HomeAlbumStep(-1));
    }
    if album_start < last_album_start
        && geometry
            .album_step_next
            .is_some_and(|rect| rect.contains(x, y))
    {
        return Some(ControlId::HomeAlbumStep(1));
    }
    if geometry.albums_viewport.contains(x, y) {
        for (index, rect) in &geometry.albums {
            if rect.contains(x, y) {
                return Some(if album_play_rect(*rect).contains(x, y) {
                    ControlId::CollectionAlbum(*index)
                } else {
                    ControlId::HomeOpenAlbum(*index)
                });
            }
        }
    }
    if geometry
        .artists_more
        .is_some_and(|rect| rect.contains(x, y))
    {
        return Some(ControlId::HomeLibraryRoute(Route::Artists));
    }
    for (index, rect) in &geometry.artists {
        if rect.contains(x, y) {
            return Some(ControlId::HomeOpenArtist(*index));
        }
    }
    for (route, rect) in &geometry.library_tiles {
        if rect.contains(x, y) {
            return Some(ControlId::HomeLibraryRoute(*route));
        }
    }
    None
}

fn greeting() -> &'static str {
    #[cfg(target_os = "windows")]
    let hour = unsafe {
        // SAFETY: GetLocalTime writes to the provided value returned by value.
        windows::Win32::System::SystemInformation::GetLocalTime().wHour
    };
    #[cfg(not(target_os = "windows"))]
    let hour = 12u16;
    match hour {
        5..=11 => "Buenos días",
        12..=18 => "Buenas tardes",
        _ => "Buenas noches",
    }
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let stage = model.layout.stage;
    let geometry = geometry(model);
    renderer.push_clip(stage.x, stage.y, stage.w, stage.h);

    draw_masthead(renderer, model, &geometry);
    if model.library.tracks.is_empty() {
        draw_empty(renderer, model);
        renderer.pop_clip();
        return;
    }

    if !geometry.recent_items.is_empty() {
        draw_recents(renderer, model, &geometry, covers);
    }
    if !geometry.albums.is_empty() {
        draw_albums(renderer, model, &geometry, covers);
    }
    if !geometry.artists.is_empty() {
        draw_artists(renderer, model, &geometry, covers);
    }
    draw_library_overview(renderer, model, &geometry);
    renderer.pop_clip();
}

fn draw_empty(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let stage = model.layout.stage;
    let theme = model.theme;
    if model.loading {
        text_centered(
            renderer,
            "Cargando biblioteca…",
            Rect {
                x: stage.x,
                y: stage.y + stage.h * 0.42,
                w: stage.w,
                h: 30.0,
            },
            15.0,
            Weight::Normal,
            Align::Center,
            theme.text_secondary,
        );
        return;
    }
    if model.ui.library_error.is_some() {
        text_centered(
            renderer,
            "No se pudo cargar la biblioteca.",
            Rect {
                x: stage.x,
                y: stage.y + stage.h * 0.42,
                w: stage.w,
                h: 30.0,
            },
            15.0,
            Weight::Normal,
            Align::Center,
            theme.text_secondary,
        );
        return;
    }
    icon(
        renderer,
        icons::ALBUM,
        Rect {
            x: stage.x + stage.w * 0.5 - 26.0,
            y: stage.y + stage.h * 0.34,
            w: 52.0,
            h: 52.0,
        },
        theme.muted,
    );
    text(
        renderer,
        "Tu biblioteca está vacía",
        Rect {
            x: stage.x,
            y: stage.y + stage.h * 0.34 + 64.0,
            w: stage.w,
            h: 30.0,
        },
        20.0,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
    text(
        renderer,
        "Añade música local para llenar Inicio.",
        Rect {
            x: stage.x,
            y: stage.y + stage.h * 0.34 + 96.0,
            w: stage.w,
            h: 22.0,
        },
        13.0,
        Weight::Normal,
        Align::Center,
        theme.text_secondary,
    );
}

fn draw_masthead(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &HomeGeometry) {
    let theme = model.theme;
    let greeting_size = ((model.layout.width * 0.028).round()).clamp(26.0, 36.0);
    let greeting_line = greeting_size * 1.08;
    let text_width = (geometry.masthead.w - 162.0).max(160.0);
    text_face_tracked(
        renderer,
        greeting(),
        Rect {
            x: geometry.masthead.x,
            y: geometry.masthead.y - greeting_size * 0.135,
            w: text_width,
            h: greeting_size + 8.0,
        },
        greeting_size,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.032 * greeting_size,
    );
    if !model.library.tracks.is_empty() {
        let mut parts = Vec::with_capacity(3);
        if model.library.track_count() > 0 {
            parts.push(count_label(
                model.library.track_count(),
                "canción",
                "canciones",
            ));
        }
        if model.library.album_count() > 0 {
            parts.push(count_label(model.library.album_count(), "álbum", "álbumes"));
        }
        if model.library.artist_count() > 0 {
            parts.push(count_label(
                model.library.artist_count(),
                "artista",
                "artistas",
            ));
        }
        let summary = parts.join(" · ");
        text(
            renderer,
            &summary,
            Rect {
                x: geometry.masthead.x,
                y: geometry.masthead.y + greeting_line + 5.0,
                w: text_width,
                h: 18.0,
            },
            13.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
    if let Some(rect) = geometry.settings {
        if model.hover == Some(ControlId::HomeLibraryRoute(Route::Settings)) {
            renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 20.0, theme.hover);
        }
        icon(
            renderer,
            icons::SETTINGS,
            rect.inset(10.5),
            theme.text_secondary,
        );
    }
    if let Some(rect) = geometry.shuffle {
        draw_shuffle(renderer, model, rect);
    }
}

fn count_label(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}

fn draw_shuffle(renderer: &mut Renderer, model: &ViewModel<'_>, rect: Rect) {
    let theme = model.theme;
    let hovered = model.hover == Some(ControlId::HomeShuffle);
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
    border(renderer, rect, RADIUS_SM, theme.glass_border_strong);
    renderer.draw_rect(
        rect.x + 6.0,
        rect.y + 1.0,
        (rect.w - 12.0).max(0.0),
        1.0,
        0.0,
        theme
            .glass_highlight_soft
            .with_alpha(theme.glass_highlight_soft.a * 0.32),
    );
    let caption_w =
        renderer.measure_text_width("Mezclar mi música", 12.0, Weight::SemiBold, FontFace::Ui);
    let content_w = 12.0 + 6.0 + caption_w;
    let content_x = rect.x + (rect.w - content_w).max(0.0) * 0.5;
    icon(
        renderer,
        icons::SHUFFLE,
        Rect {
            x: content_x,
            y: rect.y + (rect.h - 12.0) * 0.5,
            w: 12.0,
            h: 12.0,
        },
        theme.text,
    );
    text_centered(
        renderer,
        "Mezclar mi música",
        Rect {
            x: content_x + 18.0,
            y: rect.y,
            w: caption_w.max(1.0),
            h: rect.h,
        },
        12.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
}

fn section_rule(theme: &crate::theme::Theme) -> Color {
    theme.text.with_alpha(if theme.dark { 0.065 } else { 0.09 })
}

fn overview_rule(theme: &crate::theme::Theme) -> Color {
    theme.text.with_alpha(if theme.dark { 0.065 } else { 0.08 })
}

fn draw_action_button(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
    control: ControlId,
) {
    let theme = model.theme;
    let hovered = model.hover == Some(control);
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
    border(renderer, rect, RADIUS_SM, theme.glass_border_strong);
    renderer.draw_rect(
        rect.x + 6.0,
        rect.y + 1.0,
        (rect.w - 12.0).max(0.0),
        1.0,
        0.0,
        theme
            .glass_highlight_soft
            .with_alpha(theme.glass_highlight_soft.a * 0.32),
    );
    text_centered(
        renderer,
        label,
        rect,
        12.0,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
}

fn draw_section_heading(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    heading: Rect,
    more: Option<Rect>,
    title: &str,
    more_control: ControlId,
) {
    let theme = model.theme;
    let title_width = (heading.w - if more.is_some() { 84.0 } else { 0.0 }).max(100.0);
    text_face_centered_tracked(
        renderer,
        title,
        Rect {
            x: heading.x,
            y: heading.y,
            w: title_width,
            h: heading.h,
        },
        20.0,
        Weight::Numeric(670),
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.35,
    );
    if let Some(rect) = more {
        draw_action_button(renderer, model, rect, "Ver todos", more_control);
    }
    renderer.draw_rect(
        heading.x,
        heading.bottom() - 1.0,
        heading.w,
        1.0,
        0.0,
        section_rule(theme),
    );
}

fn draw_cover(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    path: Option<&str>,
    rect: Rect,
    radius: f32,
) {
    let theme = model.theme;
    let pixels = raster_pixels(rect.w, model.dpr, 1.0);
    if let Some(id) = path.and_then(|path| covers(Some(path), pixels)) {
        renderer.draw_rounded_texture(id, rect.x, rect.y, rect.w, rect.h, radius);
    } else {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, radius, theme.cover_bg);
        let inset = (rect.w * 0.28).clamp(8.0, 26.0);
        icon(renderer, icons::ALBUM, rect.inset(inset), theme.muted);
    }
    if radius > 0.0 {
        border(renderer, rect, radius, theme.glass_border);
    }
}

fn draw_recents(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &HomeGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    draw_section_heading(
        renderer,
        model,
        geometry.recent_heading,
        geometry.recent_more,
        if model.library.has_listening_history {
            "Sigue escuchando"
        } else {
            "Recién añadido"
        },
        ControlId::HomeRecentMore,
    );
    let shelf_accent = vivid_accent(theme.accent, theme.dark);
    for (library_index, rect) in &geometry.recent_items {
        let Some(row) = model.library.tracks.get(*library_index) else {
            continue;
        };
        let hovered = model.hover == Some(ControlId::HomeRecentTrack(*library_index));
        let current = model.player.track_id == Some(row.track.id);
        let fill = if current {
            theme.accent_soft
        } else if hovered {
            theme.glass_card_hover
        } else {
            theme.glass_card
        };
        let outline = if current {
            theme.accent_ring
        } else if hovered {
            theme.glass_border_strong
        } else {
            theme.glass_border
        };
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_MD, fill);
        border(renderer, *rect, RADIUS_MD, outline);

        let cover = Rect {
            x: rect.x + 10.0,
            y: rect.y + (rect.h - 56.0) * 0.5,
            w: 56.0,
            h: 56.0,
        };
        draw_cover(
            renderer,
            model,
            covers,
            row.artwork_path.as_deref(),
            cover,
            RECENT_COVER_RADIUS,
        );

        let badge = Rect {
            x: rect.right() - 12.0 - 32.0,
            y: rect.y + (rect.h - 32.0) * 0.5,
            w: 32.0,
            h: 32.0,
        };
        renderer.draw_ellipse(
            badge.x,
            badge.y,
            badge.w,
            badge.h,
            if hovered { shelf_accent } else { theme.hover },
        );
        icon(
            renderer,
            icons::PLAY,
            Rect {
                x: badge.x + 9.5,
                y: badge.y + 9.5,
                w: 13.0,
                h: 13.0,
            },
            if hovered {
                readable_ink(shelf_accent)
            } else {
                theme.text_secondary
            },
        );

        let text_x = cover.right() + 13.0;
        let text_width = (badge.x - 10.0 - text_x).max(40.0);
        text_centered(
            renderer,
            &ellipsis(&row.track.title, 42),
            Rect {
                x: text_x,
                y: rect.y + 16.0,
                w: text_width,
                h: 24.0,
            },
            15.0,
            Weight::Numeric(650),
            Align::Left,
            if current {
                theme.accent_ink
            } else {
                theme.text
            },
        );
        text_centered(
            renderer,
            &ellipsis(&row.artist_label, 44),
            Rect {
                x: text_x,
                y: rect.y + 38.0,
                w: text_width,
                h: 22.0,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
}

fn draw_album_arrows(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &HomeGeometry) {
    let last_start = last_album_start(model);
    if last_start == 0 {
        return;
    }
    let theme = model.theme;
    let current = model.scroll.home_album.min(last_start);
    let shelf_hovered = matches!(
        model.hover,
        Some(
            ControlId::HomeOpenAlbum(_)
                | ControlId::HomeAlbumStep(_)
                | ControlId::HomeLibraryRoute(Route::Albums)
        )
    );
    let arrows = [
        (geometry.album_step_prev, -1i8, "chevron-left", current > 0),
        (
            geometry.album_step_next,
            1i8,
            "chevron-right",
            current < last_start,
        ),
    ];
    for (rect, step, glyph, enabled) in arrows {
        let Some(rect) = rect else {
            continue;
        };
        let hovered = enabled && model.hover == Some(ControlId::HomeAlbumStep(step));
        if hovered {
            renderer.draw_ellipse(rect.x, rect.y, rect.w, rect.h, theme.hover);
        }
        let opacity = match (shelf_hovered, enabled) {
            (true, true) => 1.0,
            (true, false) => 0.38,
            (false, true) => 0.45,
            (false, false) => 0.45 * 0.38,
        };
        icon(
            renderer,
            glyph,
            rect.inset(7.0),
            theme.text_secondary.with_alpha(opacity),
        );
    }
}

fn draw_albums(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &HomeGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    draw_section_heading(
        renderer,
        model,
        geometry.albums_heading,
        geometry.albums_more,
        "Tus álbumes",
        ControlId::HomeLibraryRoute(Route::Albums),
    );
    draw_album_arrows(renderer, model, geometry);
    renderer.push_clip(
        geometry.albums_viewport.x,
        geometry.albums_viewport.y,
        geometry.albums_viewport.w,
        geometry.albums_viewport.h,
    );
    for (album_index, card) in &geometry.albums {
        let Some(album) = model.library.albums.get(*album_index) else {
            continue;
        };
        let play_hover = model.hover == Some(ControlId::CollectionAlbum(*album_index));
        let hovered = play_hover || model.hover == Some(ControlId::HomeOpenAlbum(*album_index));
        if hovered {
            let halo = Rect {
                x: card.x - 8.0,
                y: card.y - 8.0,
                w: card.w + 16.0,
                h: card.h + 16.0,
            };
            renderer.draw_rect(
                halo.x,
                halo.y,
                halo.w,
                halo.h,
                RADIUS_LG,
                theme.glass_card_hover,
            );
            border(renderer, halo, RADIUS_LG, theme.glass_border);
        }
        let cover = Rect {
            x: card.x,
            y: card.y - if hovered { 4.0 } else { 0.0 },
            w: card.w,
            h: card.w,
        };
        draw_cover(
            renderer,
            model,
            covers,
            album.artwork_path.as_deref(),
            cover,
            COVER_RADIUS,
        );
        if hovered {
            let play = album_play_rect(*card);
            let bg = if play_hover { theme.text } else { theme.accent };
            renderer.draw_ellipse(play.x, play.y, play.w, play.h, bg);
            icon(
                renderer,
                icons::PLAY,
                play.inset(7.0),
                crate::theme::foreground_on(theme.bg, bg, bg, 4.5, theme.text),
            );
        }
        text(
            renderer,
            &ellipsis(&album.title, 22),
            Rect {
                x: card.x,
                y: card.y + ALBUM_TITLE_Y,
                w: card.w,
                h: 19.0,
            },
            14.0,
            Weight::Numeric(650),
            Align::Left,
            theme.text,
        );
        text(
            renderer,
            &ellipsis(&album.artist, 24),
            Rect {
                x: card.x,
                y: card.y + ALBUM_CREDIT_Y,
                w: card.w,
                h: 17.0,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
    }
    renderer.pop_clip();
}

fn hue_for(text: &str) -> f32 {
    let mut hash: u32 = 0;
    for byte in text.to_lowercase().as_bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(u32::from(*byte)) % 360;
    }
    hash as f32 / 360.0
}

fn draw_artists(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &HomeGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    text_face_centered_tracked(
        renderer,
        "Tus artistas",
        Rect {
            x: geometry.artists_heading.x,
            y: geometry.artists_heading.y,
            w: (geometry.artists_heading.w - 80.0).max(100.0),
            h: geometry.artists_heading.h,
        },
        19.0,
        Weight::Numeric(670),
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.32,
    );
    if let Some(rect) = geometry.artists_more {
        draw_action_button(
            renderer,
            model,
            rect,
            "Ver todos",
            ControlId::HomeLibraryRoute(Route::Artists),
        );
    }
    renderer.draw_rect(
        geometry.artists_card.x,
        geometry.artists_card.y,
        geometry.artists_card.w,
        geometry.artists_card.h,
        RADIUS_LG,
        theme.glass_card,
    );
    border(
        renderer,
        geometry.artists_card,
        RADIUS_LG,
        theme.glass_border,
    );

    for ((artist_index, tile), face) in geometry.artists.iter().zip(&geometry.artist_faces) {
        let Some(artist) = model.library.artists.get(*artist_index) else {
            continue;
        };
        let hovered = model.hover == Some(ControlId::HomeOpenArtist(*artist_index));
        if hovered {
            renderer.draw_rect(tile.x, tile.y, tile.w, tile.h, RADIUS_MD, theme.hover);
        }
        let outline = if theme.dark {
            Color::WHITE.with_alpha(0.10)
        } else {
            Color::BLACK.with_alpha(0.08)
        };
        let pixels = raster_pixels(face.w, model.dpr, 1.0);
        if let Some(id) = artist
            .artwork_path
            .as_deref()
            .and_then(|path| covers(Some(path), pixels))
        {
            renderer.draw_rounded_texture(id, face.x, face.y, face.w, face.h, face.w * 0.5);
        } else {
            let hue = hue_for(&artist.name);
            let top = hsl_color(
                hue,
                if theme.dark { 0.44 } else { 0.38 },
                if theme.dark { 0.25 } else { 0.84 },
            );
            let bottom = hsl_color(
                (hue + 0.08).rem_euclid(1.0),
                if theme.dark { 0.36 } else { 0.30 },
                if theme.dark { 0.14 } else { 0.73 },
            );
            renderer.draw_gradient_v(face.x, face.y, face.w, face.h, face.w * 0.5, top, bottom);
            let initial = artist
                .name
                .trim()
                .chars()
                .next()
                .map(|ch| ch.to_uppercase().collect::<String>())
                .unwrap_or_else(|| "#".into());
            text_face_centered(
                renderer,
                &initial,
                *face,
                (face.w * 0.34).round().max(17.0),
                Weight::Bold,
                FontFace::Display,
                Align::Center,
                theme.text,
            );
        }
        border(renderer, *face, face.w * 0.5, outline);
        text_centered(
            renderer,
            &ellipsis(&artist.name, 28),
            Rect {
                x: tile.x + 4.0,
                y: face.bottom() + 8.0,
                w: (tile.w - 8.0).max(40.0),
                h: 19.0,
            },
            13.0,
            Weight::SemiBold,
            Align::Center,
            theme.text,
        );
        let count = artist.track_indices.len();
        text_centered(
            renderer,
            &count_label(count, "canción", "canciones"),
            Rect {
                x: tile.x + 4.0,
                y: face.bottom() + 29.0,
                w: (tile.w - 8.0).max(40.0),
                h: 17.0,
            },
            11.0,
            Weight::Normal,
            Align::Center,
            theme.text_secondary,
        );
    }
}

fn draw_library_overview(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &HomeGeometry) {
    let theme = model.theme;
    renderer.draw_rect(
        geometry.library_rule.x,
        geometry.library_rule.y,
        geometry.library_rule.w,
        1.0,
        0.0,
        overview_rule(theme),
    );
    text_face_centered_tracked(
        renderer,
        "Tu biblioteca",
        geometry.library_heading,
        20.0,
        Weight::Numeric(670),
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.35,
    );
    for (tile_index, (route, rect)) in geometry.library_tiles.iter().enumerate() {
        let (_, label, icon_name) = LIBRARY_TILES[tile_index];
        let hovered = model.hover == Some(ControlId::HomeLibraryRoute(*route));
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            RADIUS_MD,
            if hovered {
                theme.hover
            } else {
                theme.glass_card
            },
        );
        border(renderer, *rect, RADIUS_MD, theme.glass_border);
        let icon_box = Rect {
            x: rect.x + 14.0,
            y: rect.y + (rect.h - 34.0) * 0.5,
            w: 34.0,
            h: 34.0,
        };
        renderer.draw_rect(
            icon_box.x,
            icon_box.y,
            icon_box.w,
            icon_box.h,
            9.0,
            theme.accent_soft,
        );
        border(renderer, icon_box, 9.0, theme.accent_ring);
        icon(
            renderer,
            icons::for_name(icon_name),
            icon_box.inset(9.0),
            theme.accent_ink,
        );
        let text_x = icon_box.right() + 12.0;
        let text_width = (rect.right() - text_x - 14.0).max(40.0);
        text_centered(
            renderer,
            label,
            Rect {
                x: text_x,
                y: rect.y + 14.0,
                w: text_width,
                h: 20.0,
            },
            14.0,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        let count = match route {
            Route::Albums => model.library.album_count(),
            Route::Artists => model.library.artist_count(),
            Route::Songs => model.library.track_count(),
            Route::Playlists => model.library.playlists.len(),
            _ => 0,
        };
        text_face_centered(
            renderer,
            &count.to_string(),
            Rect {
                x: text_x,
                y: rect.y + 34.0,
                w: text_width,
                h: 17.0,
            },
            12.0,
            Weight::Normal,
            FontFace::Mono,
            Align::Left,
            theme.text_secondary,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ShellLayout;
    use crate::state::{LibraryData, TrackRow, UiState};
    use crate::theme::Theme;
    use crate::views::{ScrollState, ViewModel};
    use ciacco_core::contracts::{PlayerSnapshot, QueueItem};
    use ciacco_core::models::{AppSettings, LyricsLine, PlaybackProgress, Track};

    struct Fixture {
        theme: Theme,
        ui: UiState,
        library: LibraryData,
        player: PlayerSnapshot,
        queue: Vec<QueueItem>,
        progress: PlaybackProgress,
        settings: AppSettings,
        scroll: ScrollState,
        lyrics: Vec<LyricsLine>,
    }

    impl Fixture {
        fn new(library: LibraryData) -> Self {
            Self {
                theme: Theme::dark(),
                ui: UiState::default(),
                library,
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
                    meters: ciacco_core::models::AudioMeters::default(),
                },
                settings: AppSettings::default(),
                scroll: ScrollState::default(),
                lyrics: Vec::new(),
            }
        }

        fn view(&self, layout: ShellLayout) -> ViewModel<'_> {
            ViewModel {
                palettes: None,
                theme: &self.theme,
                layout,
                ui: &self.ui,
                library: &self.library,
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
                lyrics: &self.lyrics,
                lyrics_resolution: None,
                current_cover_path: None,
                effect: None,
                single_click_play: true,
                dpr: 1.25,
                managed_playlist: None,
                local_align_status: None,
                bundled_plugins: &[],
                plugin_catalogue: &[],
            }
        }
    }

    fn library_with_tracks(count: usize) -> LibraryData {
        let mut tracks = Vec::with_capacity(count);
        for index in 0..count {
            let track = Track {
                id: index as i64 + 1,
                title: format!("Pista {:03}", index + 1),
                artists: vec![format!("Artista {}", index % 4 + 1)],
                album_key: format!("album-{index}"),
                album_title: format!("Álbum {}", index + 1),
                ..Track::default()
            };
            tracks.push(TrackRow::new(track, None));
        }
        LibraryData::from_library(tracks, Vec::new())
    }

    #[test]
    fn home_matches_reference_sections_and_scrollable_extent() {
        let fixture = Fixture::new(library_with_tracks(12));
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let model = fixture.view(layout);
        let geometry = geometry(&model);

        assert_eq!(geometry.recent_items.len(), 6);
        assert_eq!(geometry.recent_items[0].1.y, geometry.recent_items[2].1.y);
        assert!(geometry.recent_items[3].1.y > geometry.recent_items[0].1.y);
        assert!(geometry.recent_more.is_some());
        assert_eq!(geometry.albums.len(), 10);
        assert_eq!(geometry.artists.len(), 4);
        assert_eq!(geometry.library_tiles.len(), 4);
        assert!(geometry.shuffle.is_some());
        assert!(geometry.albums_heading.y > geometry.recent_items[3].1.bottom());
        assert!(geometry.artists_card.y > geometry.albums_viewport.bottom());
        assert!(geometry.library_rule.y > geometry.artists_card.bottom());
        assert!(geometry.content_height > layout.stage.h);

        let recent = geometry.recent_items[0];
        assert_eq!(
            hit_test(
                &model,
                recent.1.x + recent.1.w * 0.5,
                recent.1.y + recent.1.h * 0.5
            ),
            Some(ControlId::HomeRecentTrack(recent.0))
        );
        let albums_more = geometry.albums_more.expect("albums link is visible");
        assert_eq!(
            hit_test(
                &model,
                albums_more.x + albums_more.w * 0.5,
                albums_more.y + albums_more.h * 0.5
            ),
            Some(ControlId::HomeLibraryRoute(Route::Albums))
        );
        let album = geometry.albums[1];
        assert_eq!(
            hit_test(
                &model,
                album.1.x + album.1.w * 0.5,
                album.1.y + album.1.h * 0.5
            ),
            Some(ControlId::HomeOpenAlbum(album.0))
        );
        let clipped = geometry.albums[6];
        assert_eq!(
            hit_test(
                &model,
                clipped.1.x + clipped.1.w * 0.5,
                clipped.1.y + clipped.1.h * 0.5
            ),
            None
        );
        let artist = geometry.artists[0];
        assert_eq!(
            hit_test(
                &model,
                artist.1.x + artist.1.w * 0.5,
                artist.1.y + artist.1.h * 0.5
            ),
            Some(ControlId::HomeOpenArtist(artist.0))
        );
    }

    #[test]
    fn album_carousel_steps_respect_width_and_clamp_to_last_start() {
        let mut fixture = Fixture::new(library_with_tracks(12));
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        {
            let model = fixture.view(layout);
            assert_eq!(last_album_start(&model), 5);
            let geometry = geometry(&model);
            let next = geometry.album_step_next.expect("next arrow is visible");
            let prev = geometry.album_step_prev.expect("previous arrow is visible");
            assert_eq!(
                hit_test(&model, next.x + next.w * 0.5, next.y + next.h * 0.5),
                Some(ControlId::HomeAlbumStep(1))
            );
            assert_eq!(
                hit_test(&model, prev.x + prev.w * 0.5, prev.y + prev.h * 0.5),
                None
            );
        }

        fixture.scroll.home_album = 2;
        {
            let model = fixture.view(layout);
            let geometry = geometry(&model);
            assert_eq!(geometry.albums[0].0, 2);
            let prev = geometry.album_step_prev.expect("previous arrow is visible");
            let next = geometry.album_step_next.expect("next arrow is visible");
            assert_eq!(
                hit_test(&model, prev.x + prev.w * 0.5, prev.y + prev.h * 0.5),
                Some(ControlId::HomeAlbumStep(-1))
            );
            assert_eq!(
                hit_test(&model, next.x + next.w * 0.5, next.y + next.h * 0.5),
                Some(ControlId::HomeAlbumStep(1))
            );
        }

        fixture.scroll.home_album = 99;
        let model = fixture.view(layout);
        let g = geometry(&model);
        let (index, card) = g.albums.last().unwrap();
        assert_eq!(card.right(), g.albums_viewport.right() - 8.0);
        let button = album_play_rect(*card);
        assert_eq!(
            hit_test(&model, button.x + 18.0, button.y + 18.0),
            Some(ControlId::CollectionAlbum(*index))
        );
    }

    #[test]
    fn recent_preview_deduplicates_albums_before_filling_to_six() {
        let mut library = library_with_tracks(8);
        for (index, row) in library.tracks.iter_mut().enumerate() {
            row.track.album_key = match index {
                0..=5 => "album-a".into(),
                6 => "album-b".into(),
                _ => "album-c".into(),
            };
        }
        library.recent_indices = (0..8).collect();
        let fixture = Fixture::new(library);
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let model = fixture.view(layout);
        let indices: Vec<usize> = geometry(&model)
            .recent_items
            .into_iter()
            .map(|(index, _)| index)
            .collect();
        assert_eq!(indices, vec![0, 6, 7, 1, 2, 3]);
    }

    #[test]
    fn compact_home_uses_tighter_gutter_and_keeps_cards_inside_stage() {
        let fixture = Fixture::new(library_with_tracks(12));
        let layout = ShellLayout::compute(960.0, 620.0, false, false);
        let model = fixture.view(layout);
        let geometry = geometry(&model);

        let settings = geometry.settings.expect("settings on compact home");
        assert!(geometry.shuffle.unwrap().right() < settings.x);
        assert_eq!(
            hit_test(&model, settings.x + 20.0, settings.y + 20.0),
            Some(ControlId::HomeLibraryRoute(Route::Settings))
        );
        assert_eq!(geometry.masthead.x, layout.sidebar.right() + COMPACT_GUTTER);
        assert_eq!(geometry.recent_items.len(), 6);
        assert_eq!(geometry.recent_items[0].1.y, geometry.recent_items[2].1.y);
        assert!(geometry.recent_items[3].1.y > geometry.recent_items[0].1.y);
        assert_eq!(last_album_start(&model), 6);
        let shuffle = geometry.shuffle.expect("populated home has shuffle");
        assert!(shuffle.right() <= layout.stage.right());
        let last_tile = geometry.library_tiles[3].1;
        assert!(last_tile.right() <= layout.stage.right());
        assert!(geometry.content_height > layout.stage.h);
    }

    #[test]
    fn home_cards_keep_qt_radii_and_album_credit_spacing() {
        assert_eq!(RECENT_COVER_RADIUS, RADIUS_SM);
        assert_eq!(ALBUM_CREDIT_Y - ALBUM_TITLE_Y, 22.0);
    }

    #[test]
    fn empty_home_exposes_no_fake_controls() {
        let fixture = Fixture::new(LibraryData::default());
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let model = fixture.view(layout);
        let geometry = geometry(&model);
        assert!(geometry.shuffle.is_none());
        assert!(geometry.recent_items.is_empty());
        assert_eq!(geometry.content_height, layout.stage.h);
        assert_eq!(
            hit_test(
                &model,
                layout.stage.x + layout.stage.w - 40.0,
                layout.stage.y + 30.0
            ),
            None
        );
    }
}
