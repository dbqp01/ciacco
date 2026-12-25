use crate::gfx::{Align, Color, FontFace, Renderer, Weight};
use crate::layout::Rect;
use crate::theme::{
    hsl_color, raster_pixels, readable_ink, vivid_accent, Theme, COVER_RADIUS, RADIUS_LG,
    RADIUS_MD, RADIUS_SM,
};

use super::common::{
    border, ellipsis, format_duration, icon, text, text_centered, text_face_centered,
    text_face_tracked,
};
use super::{icons, ControlId, CoverLookup, ViewModel};

const TOP_PADDING: f32 = 16.0;
const BOTTOM_PADDING: f32 = 24.0;
const BACK_HEIGHT: f32 = 32.0;
const BACK_ICON_SIZE: f32 = 14.0;
const HERO_GAP: f32 = 12.0;
const ACTION_GAP: f32 = 10.0;
const ACTION_MIN_PLAY: f32 = 122.0;
const ACTION_MIN_SHUFFLE: f32 = 108.0;
const SECTION_GAP: f32 = 22.0;
const SECTION_GAP_COMPACT: f32 = 18.0;
const SECTION_HEADING_HEIGHT: f32 = 26.0;
const SECTION_HEADING_HEIGHT_COMPACT: f32 = 24.0;
const SECTION_HEADING_GAP: f32 = 10.0;
const ALBUM_GAP: f32 = 18.0;
const ALBUM_MIN_CARD: f32 = 140.0;
const ALBUM_MAX_CARD: f32 = 164.0;
const ALBUM_META_HEIGHT: f32 = 50.0;
const ALBUM_ROW_GAP: f32 = 20.0;
const TABLE_HEADER_HEIGHT: f32 = 34.0;
const TABLE_ROWS_GAP: f32 = 6.0;
const TRACK_ROW_HEIGHT: f32 = 50.0;
const TRACK_ROW_GAP: f32 = 2.0;

#[derive(Clone, Copy, Debug)]
struct ArtistAlbumCard {
    library_index: usize,
    rect: Rect,
    cover: Rect,
}

#[derive(Clone, Copy, Debug)]
struct TrackColumns {
    show_album: bool,
    number_x: f32,
    number_width: f32,
    title_x: f32,
    title_width: f32,
    album_x: f32,
    album_width: f32,
    duration_x: f32,
    duration_width: f32,
}

#[derive(Clone, Debug)]
pub struct ArtistDetailGeometry {
    stage: Rect,
    back_button: Rect,
    portrait: Rect,
    portrait_artwork: Option<String>,
    artist_name: String,
    title: Rect,
    title_size: f32,
    summary: Rect,
    summary_text: String,
    play_button: Rect,
    shuffle_button: Rect,
    divider: Rect,
    albums_heading: Option<Rect>,
    album_total: usize,
    album_cards: Vec<ArtistAlbumCard>,
    songs_heading: Option<Rect>,
    track_total: usize,
    table_header: Option<Rect>,
    track_columns: TrackColumns,
    track_rows: Vec<(usize, usize, Rect)>,
    total_height: f32,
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

fn action_button_width(label: &str, minimum: f32, available: f32) -> f32 {
    (approx_text_width(label, 12.5) + 46.0)
        .max(minimum)
        .min(available.max(0.0))
}

fn count_label(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}

fn track_columns(width: f32) -> TrackColumns {
    let number_x = 12.0;
    let number_width = 32.0;
    let title_x = number_x + number_width + 10.0;
    let duration_width = 56.0;
    let duration_x = (width - 14.0 - duration_width).max(title_x + 40.0);
    let album_x = width * 0.55;
    let album_width = (duration_x - 16.0 - album_x).max(0.0);
    let show_album = width >= 600.0 && album_width >= 140.0;
    let title_width = if show_album {
        (album_x - 14.0 - title_x).max(0.0)
    } else {
        (duration_x - 14.0 - title_x).max(0.0)
    };
    TrackColumns {
        show_album,
        number_x,
        number_width,
        title_x,
        title_width,
        album_x,
        album_width,
        duration_x,
        duration_width,
    }
}

fn visible_row_range(
    grid_top: f32,
    row_pitch: f32,
    row_height: f32,
    total_rows: usize,
    view_top: f32,
    view_bottom: f32,
) -> (usize, usize) {
    if total_rows == 0 || row_height <= 0.0 || row_pitch <= 0.0 || view_bottom <= view_top {
        return (0, 0);
    }
    let first = if view_top <= grid_top {
        0
    } else {
        (((view_top - grid_top) / row_pitch).floor() as usize).min(total_rows)
    };
    let mut last = if view_bottom <= grid_top {
        0
    } else {
        (((view_bottom - grid_top) / row_pitch).floor() as usize + 1).min(total_rows)
    };
    if last < first {
        last = first;
    }
    (first, last)
}

pub fn geometry(model: &ViewModel<'_>) -> Option<ArtistDetailGeometry> {
    let selected = model.ui.selected_artist.as_deref()?;
    let detail = model.library.artist_detail(selected)?;
    let stage = model.layout.stage;
    let scroll = if model.scroll.stage.is_finite() {
        model.scroll.stage.max(0.0)
    } else {
        0.0
    };
    let compact = model.layout.compact || stage.w <= 760.0;
    let side = if stage.w <= 640.0 {
        18.0
    } else if compact {
        24.0
    } else {
        30.0
    };
    let left = stage.x + side;
    let width = (stage.w - side * 2.0).max(0.0);
    let right = left + width;

    let album_indices: Vec<usize> = detail
        .album_keys
        .iter()
        .filter_map(|key| {
            model
                .library
                .albums
                .iter()
                .position(|album| album.key == *key)
        })
        .collect();
    let album_total = album_indices.len();
    let track_total = detail.tracks.indices.len();

    let base_top = stage.y + TOP_PADDING;
    let back_width = (approx_text_width("Todos los artistas", 12.0) + 58.0)
        .max(138.0)
        .min(width.max(0.0));
    let back_button = Rect {
        x: left,
        y: base_top - scroll,
        w: back_width,
        h: BACK_HEIGHT,
    };

    let hero_top = base_top + BACK_HEIGHT + HERO_GAP;
    let portrait_size: f32 = if stage.w <= 640.0 {
        88.0
    } else if compact {
        104.0
    } else {
        124.0
    };
    let portrait_size = portrait_size.min((width * 0.35).max(64.0));
    let portrait = Rect {
        x: left,
        y: hero_top - scroll,
        w: portrait_size,
        h: portrait_size,
    };
    let title_size = if stage.w <= 640.0 {
        24.0
    } else if compact {
        26.0
    } else {
        30.0
    };
    let info_x = portrait.right() + if compact { 18.0 } else { 22.0 };
    let info_w = (right - info_x).max(0.0);
    let title = Rect {
        x: info_x,
        y: hero_top + 2.0 - scroll,
        w: info_w,
        h: title_size + 10.0,
    };
    let summary = Rect {
        x: info_x,
        y: title.bottom() + 2.0,
        w: info_w,
        h: 20.0,
    };
    let summary_text = format!(
        "{}  ·  {}",
        count_label(detail.album_count, "álbum", "álbumes"),
        count_label(track_total, "canción", "canciones")
    );
    let action_height = if compact { 34.0 } else { 36.0 };
    let action_y = hero_top + portrait_size - action_height - scroll;
    let play_width = action_button_width("Reproducir", ACTION_MIN_PLAY, info_w);
    let shuffle_available = (info_w - play_width - ACTION_GAP).max(0.0);
    let shuffle_width = action_button_width("Aleatorio", ACTION_MIN_SHUFFLE, shuffle_available);
    let play_button = Rect {
        x: info_x,
        y: action_y,
        w: play_width,
        h: action_height,
    };
    let shuffle_button = Rect {
        x: play_button.right() + ACTION_GAP,
        y: action_y,
        w: shuffle_width,
        h: action_height,
    };
    let first_album_artwork = album_indices
        .first()
        .and_then(|index| model.library.albums.get(*index))
        .and_then(|album| album.artwork_path.clone());
    let portrait_artwork = detail.artwork_path.clone().or(first_album_artwork);

    let divider_base_y = hero_top + portrait_size + 16.0;
    let divider = Rect {
        x: left,
        y: divider_base_y - scroll,
        w: width,
        h: 1.0,
    };
    let section_gap = if compact {
        SECTION_GAP_COMPACT
    } else {
        SECTION_GAP
    };
    let heading_height = if compact {
        SECTION_HEADING_HEIGHT_COMPACT
    } else {
        SECTION_HEADING_HEIGHT
    };
    let view_top = stage.y + scroll;
    let view_bottom = stage.bottom() + scroll;

    let mut albums_heading = None;
    let mut album_cards = Vec::new();
    let mut albums_bottom = divider_base_y + 1.0;
    if !album_indices.is_empty() {
        let heading_base_y = divider_base_y + 1.0 + section_gap;
        albums_heading = Some(Rect {
            x: left,
            y: heading_base_y - scroll,
            w: width,
            h: heading_height,
        });
        let grid_top = heading_base_y + heading_height + SECTION_HEADING_GAP;
        let fit_columns =
            (((width + ALBUM_GAP) / (ALBUM_MIN_CARD + ALBUM_GAP)).floor() as usize).max(1);
        let columns = fit_columns.min(album_total).clamp(1, 6);
        let card_w = ((width - ALBUM_GAP * columns.saturating_sub(1) as f32) / columns as f32)
            .clamp(1.0, ALBUM_MAX_CARD);
        let card_h = card_w + ALBUM_META_HEIGHT;
        let row_pitch = card_h + ALBUM_ROW_GAP;
        let total_rows = album_total.div_ceil(columns);
        albums_bottom = grid_top + total_rows as f32 * row_pitch - ALBUM_ROW_GAP;
        let (first_row, last_row) = visible_row_range(
            grid_top,
            row_pitch,
            card_h,
            total_rows,
            view_top,
            view_bottom,
        );
        for row in first_row..last_row {
            let row_top = grid_top + row as f32 * row_pitch;
            if row_top + card_h <= view_top || row_top >= view_bottom {
                continue;
            }
            for column in 0..columns {
                let position = row * columns + column;
                if position >= album_total {
                    break;
                }
                let library_index = album_indices[position];
                let rect = Rect {
                    x: left + column as f32 * (card_w + ALBUM_GAP),
                    y: row_top - scroll,
                    w: card_w,
                    h: card_h,
                };
                album_cards.push(ArtistAlbumCard {
                    library_index,
                    rect,
                    cover: Rect {
                        x: rect.x,
                        y: rect.y,
                        w: card_w,
                        h: card_w,
                    },
                });
            }
        }
    }

    let songs_top = if albums_heading.is_some() {
        albums_bottom + section_gap
    } else {
        divider_base_y + 1.0 + section_gap
    };
    let songs_heading = Some(Rect {
        x: left,
        y: songs_top - scroll,
        w: width,
        h: heading_height,
    });
    let table_header_base_y = songs_top + heading_height + SECTION_HEADING_GAP;
    let table_header = Rect {
        x: left,
        y: table_header_base_y - scroll,
        w: width,
        h: TABLE_HEADER_HEIGHT,
    };
    let columns = track_columns(width);
    let rows_top = table_header_base_y + TABLE_HEADER_HEIGHT + TABLE_ROWS_GAP;
    let row_pitch = TRACK_ROW_HEIGHT + TRACK_ROW_GAP;
    let mut track_rows = Vec::new();
    let (first_row, last_row) = visible_row_range(
        rows_top,
        row_pitch,
        TRACK_ROW_HEIGHT,
        track_total,
        view_top,
        view_bottom,
    );
    for row in first_row..last_row {
        let row_top = rows_top + row as f32 * row_pitch;
        if row_top + TRACK_ROW_HEIGHT <= view_top || row_top >= view_bottom {
            continue;
        }
        let Some(track_index) = detail.tracks.indices.get(row).copied() else {
            continue;
        };
        if track_index >= model.library.tracks.len() {
            continue;
        }
        track_rows.push((
            row + 1,
            track_index,
            Rect {
                x: left,
                y: row_top - scroll,
                w: width,
                h: TRACK_ROW_HEIGHT,
            },
        ));
    }
    let rows_bottom = if track_total > 0 {
        rows_top + track_total as f32 * row_pitch - TRACK_ROW_GAP
    } else {
        table_header_base_y + TABLE_HEADER_HEIGHT
    };
    let content_bottom = rows_bottom.max(divider_base_y + 1.0);
    let total_height = (content_bottom + BOTTOM_PADDING - stage.y).max(0.0);

    Some(ArtistDetailGeometry {
        stage,
        back_button,
        portrait,
        portrait_artwork,
        artist_name: detail.name,
        title,
        title_size,
        summary,
        summary_text,
        play_button,
        shuffle_button,
        divider,
        albums_heading,
        album_total,
        album_cards,
        songs_heading,
        track_total,
        table_header: Some(table_header),
        track_columns: columns,
        track_rows,
        total_height,
    })
}

pub fn content_height(model: &ViewModel<'_>) -> f32 {
    geometry(model).map_or(0.0, |geometry| geometry.total_height)
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    if !model.layout.stage.contains(x, y) {
        return None;
    }
    let geometry = geometry(model)?;
    if geometry.back_button.contains(x, y) {
        return Some(ControlId::ArtistBack);
    }
    if geometry.play_button.contains(x, y) {
        return Some(ControlId::ArtistPlay(false));
    }
    if geometry.shuffle_button.contains(x, y) {
        return Some(ControlId::ArtistPlay(true));
    }
    for card in &geometry.album_cards {
        if card.rect.contains(x, y) {
            return Some(ControlId::ArtistAlbum(card.library_index));
        }
    }
    for (_, track_index, rect) in &geometry.track_rows {
        if rect.contains(x, y) {
            return Some(ControlId::ContentTrack(*track_index));
        }
    }
    None
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let Some(geometry) = geometry(model) else {
        return;
    };
    let stage = geometry.stage;
    renderer.push_clip(stage.x, stage.y, stage.w, stage.h);
    draw_header(renderer, model, &geometry, covers);
    if geometry.albums_heading.is_some() {
        draw_albums(renderer, model, &geometry, covers);
    }
    if geometry.songs_heading.is_some() {
        draw_songs(renderer, model, &geometry);
    }
    renderer.pop_clip();
}

fn draw_header(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &ArtistDetailGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let back = geometry.back_button;
    let back_hovered = model.hover == Some(ControlId::ArtistBack);
    renderer.draw_rect(
        back.x,
        back.y,
        back.w,
        back.h,
        back.h * 0.5,
        if back_hovered {
            theme.glass_card_hover
        } else {
            theme.glass_card
        },
    );
    border(
        renderer,
        back,
        back.h * 0.5,
        if back_hovered {
            theme.glass_border_strong
        } else {
            theme.glass_border
        },
    );
    icon(
        renderer,
        icons::BACK,
        Rect {
            x: back.x + 12.0,
            y: back.y + (back.h - BACK_ICON_SIZE) * 0.5,
            w: BACK_ICON_SIZE,
            h: BACK_ICON_SIZE,
        },
        if back_hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    text_centered(
        renderer,
        "Todos los artistas",
        Rect {
            x: back.x + 32.0,
            y: back.y,
            w: (back.w - 42.0).max(0.0),
            h: back.h,
        },
        12.0,
        Weight::Medium,
        Align::Left,
        if back_hovered {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    draw_artist_portrait(
        renderer,
        model,
        covers,
        &geometry.artist_name,
        geometry.portrait_artwork.as_deref(),
        geometry.portrait,
    );
    let name_chars =
        ((geometry.title.w / (geometry.title_size * 0.56)).floor() as usize).clamp(10, 54);
    text_face_tracked(
        renderer,
        &ellipsis(&geometry.artist_name, name_chars),
        geometry.title,
        geometry.title_size,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.5,
    );
    text_centered(
        renderer,
        &geometry.summary_text,
        geometry.summary,
        12.5,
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
        model.hover == Some(ControlId::ArtistPlay(false)),
    );
    draw_action_button(
        renderer,
        theme,
        geometry.shuffle_button,
        "Aleatorio",
        icons::SHUFFLE,
        false,
        model.hover == Some(ControlId::ArtistPlay(true)),
    );
    renderer.draw_rect(
        geometry.divider.x,
        geometry.divider.y,
        geometry.divider.w,
        geometry.divider.h,
        0.0,
        theme.border,
    );
}

fn draw_action_button(
    renderer: &mut Renderer,
    theme: &Theme,
    rect: Rect,
    label: &str,
    glyph: &str,
    primary: bool,
    hovered: bool,
) {
    let accent = vivid_accent(theme.accent, theme.dark);
    let fill = if primary {
        if hovered {
            accent.lerp(Color::WHITE, 0.07)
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
    let icon_size = 13.0;
    let caption_size = 12.5;
    let caption_width =
        renderer.measure_text_width(label, caption_size, Weight::SemiBold, FontFace::Ui);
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
        Weight::SemiBold,
        Align::Left,
        ink,
    );
}

fn draw_albums(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &ArtistDetailGeometry,
    covers: CoverLookup<'_>,
) {
    let Some(heading) = geometry.albums_heading else {
        return;
    };
    let theme = model.theme;
    text_face_tracked(
        renderer,
        "Álbumes",
        Rect {
            x: heading.x,
            y: heading.y,
            w: (heading.w - 120.0).max(0.0),
            h: heading.h,
        },
        20.0,
        Weight::Numeric(670),
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.35,
    );
    let count = count_label(geometry.album_total, "álbum", "álbumes");
    text_centered(
        renderer,
        &count,
        Rect {
            x: heading.x + (heading.w - 120.0).max(0.0),
            y: heading.y,
            w: 120.0_f32.min(heading.w),
            h: heading.h,
        },
        12.0,
        Weight::Normal,
        Align::Right,
        theme.muted,
    );
    for card in &geometry.album_cards {
        let Some(album) = model.library.albums.get(card.library_index) else {
            continue;
        };
        let hovered = model.hover == Some(ControlId::ArtistAlbum(card.library_index));
        if hovered {
            let outer = card.rect.inset(-6.0);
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
        draw_cover(
            renderer,
            model,
            covers,
            album.artwork_path.as_deref(),
            card.cover,
            COVER_RADIUS,
        );
        let title_y = card.cover.bottom() + 10.0;
        let title_chars = ((card.rect.w / (14.0 * 0.56)).floor() as usize).clamp(10, 36);
        text(
            renderer,
            &ellipsis(&album.title, title_chars),
            Rect {
                x: card.rect.x,
                y: title_y,
                w: card.rect.w,
                h: 20.0,
            },
            14.0,
            Weight::Numeric(650),
            Align::Left,
            theme.text,
        );
        let year = if album.year > 0 {
            album.year.to_string()
        } else {
            "—".to_owned()
        };
        text_face_centered(
            renderer,
            &year,
            Rect {
                x: card.rect.x,
                y: title_y + 22.0,
                w: card.rect.w,
                h: 16.0,
            },
            11.5,
            Weight::Normal,
            FontFace::Mono,
            Align::Left,
            theme.muted,
        );
    }
}

fn draw_songs(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &ArtistDetailGeometry) {
    let Some(heading) = geometry.songs_heading else {
        return;
    };
    let Some(table) = geometry.table_header else {
        return;
    };
    let theme = model.theme;
    text_face_tracked(
        renderer,
        "Canciones",
        Rect {
            x: heading.x,
            y: heading.y,
            w: (heading.w - 120.0).max(0.0),
            h: heading.h,
        },
        20.0,
        Weight::Numeric(670),
        FontFace::Display,
        Align::Left,
        theme.text,
        -0.35,
    );
    let count = count_label(geometry.track_total, "canción", "canciones");
    text_centered(
        renderer,
        &count,
        Rect {
            x: heading.x + (heading.w - 120.0).max(0.0),
            y: heading.y,
            w: 120.0_f32.min(heading.w),
            h: heading.h,
        },
        12.0,
        Weight::Normal,
        Align::Right,
        theme.muted,
    );
    renderer.draw_rect(
        table.x,
        table.y,
        table.w,
        table.h,
        RADIUS_MD,
        theme.glass_card,
    );
    border(renderer, table, RADIUS_MD, theme.glass_border);
    let columns = geometry.track_columns;
    text_face_centered(
        renderer,
        "#",
        Rect {
            x: table.x + columns.number_x,
            y: table.y,
            w: columns.number_width,
            h: table.h,
        },
        11.0,
        Weight::Normal,
        FontFace::Mono,
        Align::Right,
        theme.muted,
    );
    text_centered(
        renderer,
        "Título",
        Rect {
            x: table.x + columns.title_x,
            y: table.y,
            w: columns.title_width,
            h: table.h,
        },
        11.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    if columns.show_album {
        text_centered(
            renderer,
            "Álbum",
            Rect {
                x: table.x + columns.album_x,
                y: table.y,
                w: columns.album_width,
                h: table.h,
            },
            11.0,
            Weight::SemiBold,
            Align::Left,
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
            h: table.h,
        },
        11.0,
        Weight::SemiBold,
        Align::Right,
        theme.muted,
    );
    for (row_number, track_index, rect) in &geometry.track_rows {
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
        let number = Rect {
            x: rect.x + columns.number_x,
            y: rect.y,
            w: columns.number_width,
            h: rect.h,
        };
        if current {
            draw_equalizer_bars(
                renderer,
                model,
                Rect {
                    x: number.x + (number.w - 12.0) * 0.5,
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
                number,
                13.0,
                Weight::Normal,
                FontFace::Editorial,
                Align::Right,
                theme.muted,
            );
        }
        let title_chars = ((columns.title_width / (14.0 * 0.56)).floor() as usize).clamp(12, 72);
        text_centered(
            renderer,
            &ellipsis(&row.track.title, title_chars),
            Rect {
                x: rect.x + columns.title_x,
                y: rect.y,
                w: columns.title_width,
                h: rect.h,
            },
            14.0,
            Weight::SemiBold,
            Align::Left,
            if current {
                theme.accent_ink
            } else {
                theme.text
            },
        );
        if columns.show_album {
            let album_text = if row.track.album_title.trim().is_empty() {
                "—"
            } else {
                row.track.album_title.as_str()
            };
            let album_chars =
                ((columns.album_width / (13.0 * 0.56)).floor() as usize).clamp(10, 60);
            text_centered(
                renderer,
                &ellipsis(album_text, album_chars),
                Rect {
                    x: rect.x + columns.album_x,
                    y: rect.y,
                    w: columns.album_width,
                    h: rect.h,
                },
                13.0,
                Weight::Normal,
                Align::Left,
                theme.text_secondary,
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
}

fn draw_equalizer_bars(renderer: &mut Renderer, model: &ViewModel<'_>, bounds: Rect, color: Color) {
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

fn draw_artist_portrait(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    name: &str,
    path: Option<&str>,
    rect: Rect,
) {
    let theme = model.theme;
    let outline = if theme.dark {
        Color::WHITE.with_alpha(0.10)
    } else {
        Color::BLACK.with_alpha(0.08)
    };
    if let Some(id) = draw_cover_texture(model, covers, path, rect) {
        renderer.draw_rounded_texture(id, rect.x, rect.y, rect.w, rect.h, rect.w * 0.5);
        border(renderer, rect, rect.w * 0.5, outline);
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
    border(renderer, rect, rect.w * 0.5, outline);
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
    use crate::state::{LibraryData, TrackRow, UiState};
    use crate::theme::Theme;
    use crate::views::{ScrollState, ViewModel};
    use ciacco_core::contracts::{PlayerSnapshot, QueueItem};
    use ciacco_core::models::{AppSettings, PlaybackProgress, Track};

    struct Fixture {
        theme: Theme,
        player: PlayerSnapshot,
        queue: Vec<QueueItem>,
        progress: PlaybackProgress,
        settings: AppSettings,
        scroll: ScrollState,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                theme: Theme::dark(),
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

        fn view<'a>(
            &'a self,
            layout: ShellLayout,
            ui: &'a UiState,
            library: &'a LibraryData,
        ) -> ViewModel<'a> {
            ViewModel {
                palettes: None,
                theme: &self.theme,
                layout,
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
                dpr: 1.25,
                managed_playlist: None,
                local_align_status: None,
                bundled_plugins: &[],
                plugin_catalogue: &[],
            }
        }
    }

    fn track(id: i64, title: &str, artist: &str, album: &str, album_key: &str, year: u32) -> Track {
        Track {
            id,
            path: format!("C:/Music/{artist}/{album}/{title}_{id}.flac"),
            file_name: format!("{title}.flac"),
            title: title.into(),
            artists: vec![artist.into()],
            album_title: album.into(),
            album_key: album_key.into(),
            duration_ms: 180_000,
            year,
            ..Track::default()
        }
    }

    fn homonym_library() -> LibraryData {
        let rows = vec![
            TrackRow::new(track(1, "Primera", "Ana", "Uno", "ana|uno", 2020), None),
            TrackRow::new(track(2, "Ajena", "Beto", "Ajeno", "beto|ajeno", 2022), None),
            TrackRow::new(track(3, "Segunda", "ANA", "Dos", "ana|dos", 2021), None),
            TrackRow::new(track(4, "Tercera", "ana", "Uno", "ana|uno", 2020), None),
        ];
        LibraryData::from_library(rows, Vec::new())
    }

    fn long_library() -> LibraryData {
        let mut rows = Vec::new();
        for album in 0..20 {
            for song in 0..2 {
                let id = (album * 2 + song + 1) as i64;
                rows.push(TrackRow::new(
                    track(
                        id,
                        &format!("Pista {album:02}-{song}"),
                        "Ana",
                        &format!("Álbum {album:02}"),
                        &format!("ana|album-{album:02}"),
                        2000 + album,
                    ),
                    None,
                ));
            }
        }
        LibraryData::from_library(rows, Vec::new())
    }

    fn center(rect: Rect) -> (f32, f32) {
        (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
    }

    #[test]
    fn homonymous_artists_keep_both_occurrences_and_real_track_indices() {
        let library = homonym_library();
        let detail = library.artist_detail_by_key("ana").expect("artista");
        assert_eq!(detail.tracks.indices, vec![0, 2, 3]);
        assert_eq!(detail.album_keys, vec!["ana|dos", "ana|uno"]);

        let mut fixture = Fixture::new();
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let ui = UiState {
            selected_artist: Some("ana".into()),
            ..UiState::default()
        };
        let max_scroll = {
            let model = fixture.view(layout, &ui, &library);
            (content_height(&model) - layout.stage.h).max(0.0)
        };
        fixture.scroll.stage = max_scroll;
        let model = fixture.view(layout, &ui, &library);
        let geometry = geometry(&model).expect("detalle");

        assert_eq!(geometry.track_total, 3);
        let second = geometry
            .track_rows
            .iter()
            .find(|(_, index, _)| *index == 2)
            .expect("segunda ocurrencia visible");
        let (x, y) = center(second.2);
        assert_eq!(hit_test(&model, x, y), Some(ControlId::ContentTrack(2)));
        assert!(geometry.track_rows.iter().any(|(_, index, _)| *index == 3));
    }

    #[test]
    fn missing_selection_has_no_geometry_or_height() {
        let library = homonym_library();
        let fixture = Fixture::new();
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);

        let missing = UiState {
            selected_artist: Some("no-existe".into()),
            ..UiState::default()
        };
        let model = fixture.view(layout, &missing, &library);
        assert!(geometry(&model).is_none());
        assert_eq!(content_height(&model), 0.0);
        let (x, y) = center(layout.stage);
        assert_eq!(hit_test(&model, x, y), None);

        let unselected = UiState::default();
        let model = fixture.view(layout, &unselected, &library);
        assert!(geometry(&model).is_none());
        assert_eq!(content_height(&model), 0.0);
    }

    #[test]
    fn hit_test_routes_back_actions_album_and_track_controls() {
        let library = homonym_library();
        let fixture = Fixture::new();
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let ui = UiState {
            selected_artist: Some("ana".into()),
            ..UiState::default()
        };
        let model = fixture.view(layout, &ui, &library);
        let geometry = geometry(&model).expect("detalle");

        let (x, y) = center(geometry.back_button);
        assert_eq!(hit_test(&model, x, y), Some(ControlId::ArtistBack));
        let (x, y) = center(geometry.play_button);
        assert_eq!(hit_test(&model, x, y), Some(ControlId::ArtistPlay(false)));
        let (x, y) = center(geometry.shuffle_button);
        assert_eq!(hit_test(&model, x, y), Some(ControlId::ArtistPlay(true)));

        let card = geometry.album_cards.first().expect("tarjeta visible");
        let (x, y) = center(card.rect);
        assert_eq!(
            hit_test(&model, x, y),
            Some(ControlId::ArtistAlbum(card.library_index))
        );
        let row = geometry.track_rows.first().expect("fila visible");
        let (x, y) = center(row.2);
        assert_eq!(hit_test(&model, x, y), Some(ControlId::ContentTrack(row.1)));

        assert_eq!(
            hit_test(&model, layout.stage.x + 4.0, layout.stage.y + 4.0),
            None
        );
        assert_eq!(
            hit_test(&model, layout.stage.x - 2.0, layout.stage.y + 40.0),
            None
        );
    }

    #[test]
    fn compact_detail_clips_visible_rows_and_tracks_scroll_extent() {
        let library = long_library();
        let mut fixture = Fixture::new();
        let layout = ShellLayout::compute(960.0, 620.0, false, false);
        let ui = UiState {
            selected_artist: Some("ana".into()),
            ..UiState::default()
        };
        let stage = layout.stage;
        let (total, initial_geometry) = {
            let model = fixture.view(layout, &ui, &library);
            (content_height(&model), geometry(&model).expect("detalle"))
        };
        assert!(total > stage.h);
        assert_eq!(initial_geometry.stage, stage);
        assert!(initial_geometry.back_button.is_within(stage));
        assert!(initial_geometry.portrait.is_within(stage));
        assert!(initial_geometry.play_button.is_within(stage));
        assert!(initial_geometry.shuffle_button.is_within(stage));
        assert!(initial_geometry.divider.x >= stage.x);
        assert!(initial_geometry.divider.right() <= stage.right());
        assert!(initial_geometry.album_cards.len() < initial_geometry.album_total);
        for card in &initial_geometry.album_cards {
            assert!(card.rect.x >= stage.x);
            assert!(card.rect.right() <= stage.right());
            assert!(card.rect.bottom() > stage.y);
            assert!(card.rect.y < stage.bottom());
        }
        assert!(initial_geometry.track_rows.is_empty());

        fixture.scroll.stage = (total - stage.h).max(0.0);
        let model = fixture.view(layout, &ui, &library);
        let scrolled = geometry(&model).expect("detalle desplazado");
        assert_eq!(content_height(&model), total);
        assert!(scrolled.back_button.y < initial_geometry.back_button.y);
        assert!(!scrolled.track_rows.is_empty());
        assert!(scrolled.track_rows.len() < scrolled.track_total);
        for (_, _, rect) in &scrolled.track_rows {
            assert!(rect.x >= stage.x);
            assert!(rect.right() <= stage.right());
            assert!(rect.bottom() > stage.y);
            assert!(rect.y < stage.bottom());
        }
        let last = scrolled.track_rows.last().expect("última fila visible");
        assert_eq!(last.1, library.tracks.len() - 1);
        let (x, y) = center(last.2);
        assert_eq!(
            hit_test(&model, x, y),
            Some(ControlId::ContentTrack(library.tracks.len() - 1))
        );
    }

    #[test]
    fn track_order_follows_detail_track_indices() {
        let library = homonym_library();
        let detail = library.artist_detail_by_key("ana").expect("artista");
        let mut fixture = Fixture::new();
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let ui = UiState {
            selected_artist: Some("Ana".into()),
            ..UiState::default()
        };
        let max_scroll = {
            let model = fixture.view(layout, &ui, &library);
            (content_height(&model) - layout.stage.h).max(0.0)
        };
        fixture.scroll.stage = max_scroll;
        let model = fixture.view(layout, &ui, &library);
        let geometry = geometry(&model).expect("detalle");

        let visible_indices: Vec<usize> = geometry
            .track_rows
            .iter()
            .map(|(_, index, _)| *index)
            .collect();
        assert_eq!(visible_indices, detail.tracks.indices);
        let row_numbers: Vec<usize> = geometry
            .track_rows
            .iter()
            .map(|(row_number, _, _)| *row_number)
            .collect();
        assert_eq!(row_numbers, vec![1, 2, 3]);
    }
}
