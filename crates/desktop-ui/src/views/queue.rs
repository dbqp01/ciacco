use crate::gfx::{Align, FontFace, Renderer, Weight};
use crate::layout::Rect;
use crate::theme::{raster_pixels, readable_ink, vivid_accent, Color};

use super::common::{
    ellipsis, format_duration, icon, icon_stroked, text_centered, text_face_centered,
};
use super::{icons, ControlId, CoverLookup, ViewModel};

const SAFE_TOP: f32 = 40.0;
const HEADER_HEIGHT: f32 = 97.0;
const INFINITE_BAR_HEIGHT: f32 = 32.0;
const LIST_VIEW_TOP: f32 = HEADER_HEIGHT + INFINITE_BAR_HEIGHT;
const SAVE_FORM_GAP: f32 = 6.0;
const SAVE_FORM_HEIGHT: f32 = 40.0;
const SAVE_SUBMIT_WIDTH: f32 = 66.0;
// QML TextAction implicitWidth is 13 (glyph) + 4 (spacing) + measured
// advance + 10 (row breathing room). Segoe UI Variable Text at 12 DIP
// measures Guardar 42.64 and Vaciar 32.29.
const SAVE_ACTION_WIDTH: f32 = 70.0;
const CLEAR_ACTION_WIDTH: f32 = 59.0;
const LIST_TOP_GAP: f32 = 8.0;
const ROW_HEIGHT: f32 = 48.0;
const ROW_PITCH: f32 = 50.0;
const ROW_LEFT: f32 = 9.0;
const ROW_RIGHT: f32 = 8.0;
const COVER_SIZE: f32 = 36.0;
const ACTION_GUTTER: f32 = 96.0;
const ROW_ACTION_SIZE: f32 = 24.0;
const ROW_ACTION_GAP: f32 = 4.0;

fn save_form_visible(model: &ViewModel<'_>) -> bool {
    model.ui.queue_save_open && !model.queue.is_empty()
}

fn visible_list_rect(rect: Rect, save_open: bool) -> Rect {
    let top = LIST_VIEW_TOP
        + if save_open {
            SAVE_FORM_GAP + SAVE_FORM_HEIGHT
        } else {
            0.0
        };
    Rect {
        x: rect.x,
        y: rect.y + top,
        w: rect.w,
        h: (rect.h - top).max(0.0),
    }
}

pub fn scroll_max(model: &ViewModel<'_>) -> f32 {
    let Some(rect) = model.layout.queue_open else {
        return 0.0;
    };
    let viewport = visible_list_rect(rect, save_form_visible(model));
    (model.queue.len() as f32 * ROW_PITCH - (viewport.h - LIST_TOP_GAP).max(0.0)).max(0.0)
}

fn close_rect(rect: Rect) -> Rect {
    Rect {
        x: rect.right() - 42.0,
        y: rect.y + 47.0,
        w: 28.0,
        h: 28.0,
    }
}

fn clear_action_rect(rect: Rect) -> Rect {
    let close = close_rect(rect);
    Rect {
        x: close.x - 4.0 - CLEAR_ACTION_WIDTH,
        y: rect.y + 48.0,
        w: CLEAR_ACTION_WIDTH,
        h: 26.0,
    }
}

fn save_action_rect(rect: Rect) -> Rect {
    let clear = clear_action_rect(rect);
    Rect {
        x: clear.x - 4.0 - SAVE_ACTION_WIDTH,
        y: rect.y + 48.0,
        w: SAVE_ACTION_WIDTH,
        h: 26.0,
    }
}

fn save_form_rect(rect: Rect) -> Rect {
    Rect {
        x: rect.x + 13.0,
        y: rect.y + LIST_VIEW_TOP + SAVE_FORM_GAP,
        w: (rect.w - 25.0).max(0.0),
        h: SAVE_FORM_HEIGHT,
    }
}

fn save_submit_rect(rect: Rect) -> Rect {
    let form = save_form_rect(rect);
    Rect {
        x: form.right() - SAVE_SUBMIT_WIDTH,
        y: form.y + 5.0,
        w: SAVE_SUBMIT_WIDTH,
        h: 30.0,
    }
}

fn save_field_rect(rect: Rect) -> Rect {
    let form = save_form_rect(rect);
    let submit = save_submit_rect(rect);
    Rect {
        x: form.x,
        y: form.y + 5.0,
        w: (submit.x - 6.0 - form.x).max(0.0),
        h: 30.0,
    }
}

fn infinite_toggle_rect(rect: Rect) -> Rect {
    Rect {
        x: rect.right() - 58.0,
        y: rect.y + HEADER_HEIGHT + (INFINITE_BAR_HEIGHT - 22.0) * 0.5,
        w: 44.0,
        h: 22.0,
    }
}

fn row_rect(rect: Rect, list_top: f32, index: usize) -> Rect {
    Rect {
        x: rect.x + ROW_LEFT,
        y: list_top + index as f32 * ROW_PITCH,
        w: (rect.w - ROW_LEFT - ROW_RIGHT).max(0.0),
        h: ROW_HEIGHT,
    }
}

fn row_remove_rect(row: Rect) -> Rect {
    Rect {
        x: row.right() - ROW_RIGHT - ROW_ACTION_SIZE,
        y: row.y + (row.h - ROW_ACTION_SIZE) * 0.5,
        w: ROW_ACTION_SIZE,
        h: ROW_ACTION_SIZE,
    }
}

fn row_move_down_rect(row: Rect) -> Rect {
    let remove = row_remove_rect(row);
    Rect {
        x: remove.x - ROW_ACTION_GAP - ROW_ACTION_SIZE,
        w: ROW_ACTION_SIZE,
        ..remove
    }
}

fn row_move_up_rect(row: Rect) -> Rect {
    let down = row_move_down_rect(row);
    Rect {
        x: down.x - ROW_ACTION_GAP - ROW_ACTION_SIZE,
        w: ROW_ACTION_SIZE,
        ..down
    }
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    let rect = model.layout.queue_open?;
    if close_rect(rect).contains(x, y) {
        return Some(ControlId::QueueClose);
    }
    if !model.queue.is_empty() && save_action_rect(rect).contains(x, y) {
        return Some(ControlId::QueueSave);
    }
    if model.queue.len() > 1 && clear_action_rect(rect).contains(x, y) {
        return Some(ControlId::QueueClear);
    }
    if save_form_visible(model) {
        if save_submit_rect(rect).contains(x, y) {
            return Some(ControlId::QueueSaveSubmit);
        }
        if save_field_rect(rect).contains(x, y) {
            return None;
        }
    }
    if infinite_toggle_rect(rect).contains(x, y) {
        return Some(ControlId::SettingsToggle(3));
    }
    let viewport = visible_list_rect(rect, save_form_visible(model));
    if !viewport.contains(x, y) || model.queue.is_empty() {
        return None;
    }
    let scroll = model.scroll.queue.clamp(0.0, scroll_max(model));
    let list_top = viewport.y + LIST_TOP_GAP - scroll;
    let first = ((viewport.y - list_top) / ROW_PITCH).floor().max(0.0) as usize;
    let visible = (viewport.h / ROW_PITCH).ceil() as usize + 2;
    let last = (first + visible).min(model.queue.len());
    (first..last).find_map(|index| {
        let row = row_rect(rect, list_top, index);
        if !row.contains(x, y) {
            return None;
        }
        if row_remove_rect(row).contains(x, y) {
            return Some(ControlId::QueueRemove(index));
        }
        if row_move_up_rect(row).contains(x, y) {
            return (index > 0).then_some(ControlId::QueueMoveUp(index));
        }
        if row_move_down_rect(row).contains(x, y) {
            return (index + 1 < model.queue.len()).then_some(ControlId::QueueMoveDown(index));
        }
        Some(ControlId::QueueRow(index))
    })
}

fn draw_row_action(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    control: ControlId,
    enabled: bool,
) {
    let theme = model.theme;
    let hovered = enabled && model.hover == Some(control);
    if hovered {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 6.0, theme.hover);
    }
    let color = if !enabled {
        theme.muted.with_alpha(0.32)
    } else if hovered {
        theme.text
    } else {
        theme.text_secondary
    };
    match control {
        ControlId::QueueRemove(_) => {
            icon_stroked(renderer, icons::DELETE, rect.inset(5.5), 1.65, color);
        }
        ControlId::QueueMoveUp(_) => {
            text_centered(
                renderer,
                "↑",
                rect,
                14.0,
                Weight::SemiBold,
                Align::Center,
                color,
            );
        }
        ControlId::QueueMoveDown(_) => {
            text_centered(
                renderer,
                "↓",
                rect,
                14.0,
                Weight::SemiBold,
                Align::Center,
                color,
            );
        }
        _ => {}
    }
}

fn display_title<'a>(title: &'a str, path: &'a str) -> &'a str {
    if !title.trim().is_empty() {
        return title;
    }
    path.rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or("Pista desconocida")
}

fn display_metadata(artist: &str, path: &str, show_origins: bool) -> String {
    let artist = if artist.trim().is_empty() {
        "Artista desconocido".to_owned()
    } else {
        artist.trim().to_owned()
    };
    if !show_origins {
        return artist;
    }
    let Some(rest) = path.strip_prefix("plugin://") else {
        return format!("En tu equipo · {artist}");
    };
    let provider = rest
        .split(['/', '?'])
        .next()
        .filter(|value| !value.is_empty())
        .unwrap_or("Plugin");
    format!("{provider} · {artist}")
}

fn draw_text_action(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
    glyph: &str,
    control: ControlId,
) {
    let theme = model.theme;
    if model.hover == Some(control) {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 4.0, theme.hover);
    }
    icon_stroked(
        renderer,
        glyph,
        Rect {
            x: rect.x + 5.0,
            y: rect.y + (rect.h - 13.0) * 0.5,
            w: 13.0,
            h: 13.0,
        },
        (29.0_f32 / 13.0).clamp(1.8, 2.35),
        theme.text_secondary,
    );
    text_centered(
        renderer,
        label,
        Rect {
            x: rect.x + 22.0,
            y: rect.y,
            w: (rect.w - 27.0).max(0.0),
            h: rect.h,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let Some(rect) = model.layout.queue_open else {
        return;
    };
    let theme = model.theme;
    let save_open = save_form_visible(model);
    renderer.draw_gradient_v(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        0.0,
        theme.glass_drawer.with_alpha(1.0),
        theme.glass_drawer.with_alpha(1.0),
    );
    renderer.draw_rect(rect.x, rect.y, 1.0, rect.h, 0.0, theme.glass_border);
    renderer.draw_rect(rect.x, rect.y, rect.w, 1.0, 0.0, theme.glass_highlight_soft);

    text_face_centered(
        renderer,
        "A continuación",
        Rect {
            x: rect.x + 15.0,
            y: rect.y + SAFE_TOP + 1.0,
            w: (rect.w - 72.0).max(60.0),
            h: 23.0,
        },
        16.0,
        Weight::Normal,
        FontFace::Ui,
        Align::Left,
        theme.text,
    );
    let count_label = if model.queue.len() == 1 {
        "1 canción".to_owned()
    } else {
        format!("{} canciones", model.queue.len())
    };
    text_centered(
        renderer,
        &count_label,
        Rect {
            x: rect.x + 15.0,
            y: rect.y + SAFE_TOP + 25.0,
            w: (rect.w - 72.0).max(60.0),
            h: 20.0,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );

    let close = close_rect(rect);
    let close_hover = model.hover == Some(ControlId::QueueClose);
    if close_hover {
        renderer.draw_rect(close.x, close.y, close.w, close.h, 7.0, theme.hover);
    }
    icon_stroked(
        renderer,
        icons::CLOSE,
        close.inset(7.0),
        2.15,
        if close_hover {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    if !model.queue.is_empty() {
        draw_text_action(
            renderer,
            model,
            save_action_rect(rect),
            "Guardar",
            icons::LIST,
            ControlId::QueueSave,
        );
    }
    if model.queue.len() > 1 {
        draw_text_action(
            renderer,
            model,
            clear_action_rect(rect),
            "Vaciar",
            icons::DELETE,
            ControlId::QueueClear,
        );
    }
    renderer.draw_rect(
        rect.x + 15.0,
        rect.y + HEADER_HEIGHT - 1.0,
        (rect.w - 29.0).max(0.0),
        1.0,
        0.0,
        theme.border,
    );

    let infinite_enabled = model.settings.infinite_queue;
    let infinite_hovered = model.hover == Some(ControlId::SettingsToggle(3));
    text_centered(
        renderer,
        "Cola infinita",
        Rect {
            x: rect.x + 15.0,
            y: rect.y + HEADER_HEIGHT,
            w: (rect.w - 84.0).max(60.0),
            h: INFINITE_BAR_HEIGHT,
        },
        12.0,
        Weight::SemiBold,
        Align::Left,
        theme.text_secondary,
    );
    let toggle = infinite_toggle_rect(rect);
    renderer.draw_rect(
        toggle.x,
        toggle.y,
        toggle.w,
        toggle.h,
        11.0,
        if infinite_enabled {
            theme.accent
        } else {
            theme.glass_card_hover
        },
    );
    super::common::border(
        renderer,
        toggle,
        11.0,
        if infinite_hovered {
            theme.focus_ring
        } else if infinite_enabled {
            theme.glass_highlight_soft
        } else {
            theme.glass_border_strong
        },
    );
    renderer.draw_rect(
        if infinite_enabled {
            toggle.right() - 19.0
        } else {
            toggle.x + 3.0
        },
        toggle.y + 3.0,
        16.0,
        16.0,
        8.0,
        if infinite_enabled {
            theme.bg
        } else {
            theme.text_secondary
        },
    );
    renderer.draw_rect(
        rect.x + 15.0,
        rect.y + LIST_VIEW_TOP - 1.0,
        (rect.w - 29.0).max(0.0),
        1.0,
        0.0,
        theme.border,
    );

    if save_open {
        // `QueuePanel.qml` places this form between the infinite-queue bar
        // and the list. Enter submits, Escape dismisses without closing the
        // drawer, and the user can leave the name empty (like Qt's default).
        let field = save_field_rect(rect);
        let submit = save_submit_rect(rect);
        renderer.draw_rect(field.x, field.y, field.w, field.h, 4.0, theme.bg);
        super::common::border(renderer, field, 4.0, theme.accent_ink);
        let empty = model.ui.queue_save_name.is_empty();
        let shown = if empty {
            "Nombre de la lista (opcional)…"
        } else {
            model.ui.queue_save_name.as_str()
        };
        text_centered(
            renderer,
            &ellipsis(shown, 42),
            Rect {
                x: field.x + 9.0,
                y: field.y,
                w: (field.w - 18.0).max(0.0),
                h: field.h,
            },
            12.0,
            Weight::Normal,
            Align::Left,
            if empty { theme.muted } else { theme.text },
        );
        let tint = vivid_accent(theme.accent, theme.dark);
        let submit_hovered = model.hover == Some(ControlId::QueueSaveSubmit);
        renderer.draw_rect(
            submit.x,
            submit.y,
            submit.w,
            submit.h,
            4.0,
            tint.with_alpha(if submit_hovered { 0.82 } else { 1.0 }),
        );
        text_centered(
            renderer,
            "Guardar",
            submit,
            12.0,
            Weight::SemiBold,
            Align::Center,
            readable_ink(tint),
        );
    }

    let viewport = visible_list_rect(rect, save_open);
    renderer.push_clip(viewport.x, viewport.y, viewport.w, viewport.h);
    if model.queue.is_empty() {
        draw_empty_state(renderer, model, viewport);
        renderer.pop_clip();
        return;
    }

    let max_scroll = scroll_max(model);
    let scroll = model.scroll.queue.clamp(0.0, max_scroll);
    let list_top = viewport.y + LIST_TOP_GAP - scroll;
    let first = ((viewport.y - list_top) / ROW_PITCH).floor().max(0.0) as usize;
    let visible = (viewport.h / ROW_PITCH).ceil() as usize + 2;
    let last = (first + visible).min(model.queue.len());
    let show_origins = model
        .queue
        .iter()
        .any(|item| item.path.starts_with("plugin://"));

    for index in first..last {
        let Some(item) = model.queue.get(index) else {
            continue;
        };
        let row = row_rect(rect, list_top, index);
        if row.bottom() < viewport.y || row.y > viewport.bottom() {
            continue;
        }
        let current = index == model.player.queue_index;
        let action_hovered = matches!(
            model.hover,
            Some(
                ControlId::QueueRemove(i)
                    | ControlId::QueueMoveUp(i)
                    | ControlId::QueueMoveDown(i)
            ) if i == index
        );
        let hovered = model.hover == Some(ControlId::QueueRow(index)) || action_hovered;
        if current {
            renderer.draw_rect(row.x, row.y, row.w, row.h, 4.0, theme.accent_soft);
        } else if hovered {
            renderer.draw_rect(row.x, row.y, row.w, row.h, 4.0, theme.hover);
        }

        let cover = Rect {
            x: row.x + 8.0,
            y: row.y + (row.h - COVER_SIZE) * 0.5,
            w: COVER_SIZE,
            h: COVER_SIZE,
        };
        let artwork_path = model
            .library
            .tracks
            .iter()
            .find(|track| track.track.id == item.track_id)
            .and_then(|track| track.artwork_path.as_deref());
        let pixels = raster_pixels(cover.w, model.dpr, 1.0);
        if let Some(id) = artwork_path.and_then(|path| covers(Some(path), pixels)) {
            renderer.draw_rounded_texture(id, cover.x, cover.y, cover.w, cover.h, 5.0);
        } else {
            renderer.draw_rect(cover.x, cover.y, cover.w, cover.h, 5.0, theme.cover_bg);
            icon(renderer, icons::ALBUM, cover.inset(10.0), theme.muted);
        }
        if current {
            renderer.draw_rect(cover.x, cover.y, cover.w, cover.h, 5.0, theme.scrim);
            let levels = if model.player.playing && theme.motion {
                [
                    model.progress.level_low,
                    model.progress.level_mid,
                    model.progress.level_high,
                ]
            } else {
                [0.34, 0.56, 0.42]
            };
            let bars_width = 13.0;
            let bar_left = cover.x + (cover.w - bars_width) * 0.5;
            let center_y = cover.y + cover.h * 0.5;
            for (bar, level) in levels.into_iter().enumerate() {
                let height = (level.clamp(0.24, 1.0) * 13.0).max(4.0);
                renderer.draw_rect(
                    bar_left + bar as f32 * 5.0,
                    center_y - height * 0.5,
                    3.0,
                    height,
                    1.5,
                    Color::WHITE.with_alpha(0.94),
                );
            }
        }

        let duration = Rect {
            x: row.right() - ACTION_GUTTER - 52.0,
            y: row.y + (row.h - 20.0) * 0.5,
            w: 52.0,
            h: 20.0,
        };
        let text_x = cover.right() + 10.0;
        let text_width = (duration.x - 10.0 - text_x).max(60.0);
        let title = display_title(&item.title, &item.path);
        let metadata = display_metadata(&item.artist, &item.path, show_origins);
        let title_color = if current {
            theme.accent_ink
        } else {
            theme.text
        };
        text_centered(
            renderer,
            &ellipsis(title, 36),
            Rect {
                x: text_x,
                y: row.y + 4.0,
                w: text_width,
                h: 20.0,
            },
            13.0,
            if current {
                Weight::Bold
            } else {
                Weight::SemiBold
            },
            Align::Left,
            title_color,
        );
        text_centered(
            renderer,
            &ellipsis(&metadata, 42),
            Rect {
                x: text_x,
                y: row.y + 23.0,
                w: text_width,
                h: 20.0,
            },
            13.0,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
        text_face_centered(
            renderer,
            &format_duration(item.duration_ms),
            duration,
            12.0,
            Weight::Normal,
            FontFace::Mono,
            Align::Right,
            theme.muted,
        );
        draw_row_action(
            renderer,
            model,
            row_move_up_rect(row),
            ControlId::QueueMoveUp(index),
            index > 0,
        );
        draw_row_action(
            renderer,
            model,
            row_move_down_rect(row),
            ControlId::QueueMoveDown(index),
            index + 1 < model.queue.len(),
        );
        draw_row_action(
            renderer,
            model,
            row_remove_rect(row),
            ControlId::QueueRemove(index),
            true,
        );
    }
    renderer.pop_clip();

    if max_scroll > 0.0 {
        let track_x = rect.right() - 5.0;
        let track_y = viewport.y + 8.0;
        let track_h = (viewport.h - 16.0).max(0.0);
        renderer.draw_rect(track_x, track_y, 4.0, track_h, 2.0, theme.glass_border);
        let thumb_h = (track_h * track_h / (model.queue.len() as f32 * ROW_PITCH))
            .clamp(28.0_f32.min(track_h), track_h);
        let thumb_y = track_y + (track_h - thumb_h) * (scroll / max_scroll).clamp(0.0, 1.0);
        renderer.draw_rect(track_x, thumb_y, 4.0, thumb_h, 2.0, theme.muted);
    }
}

fn draw_empty_state(renderer: &mut Renderer, model: &ViewModel<'_>, viewport: Rect) {
    let theme = model.theme;
    let (title, line_one, line_two) = if model.library.tracks.is_empty() && model.loading {
        (
            "Buscando canciones…",
            "Leyendo tus carpetas locales",
            "para empezar la cola.",
        )
    } else if model.library.tracks.is_empty() && !model.settings.internet_enabled {
        (
            "La cola está vacía",
            "Internet está desactivado.",
            "Añade música de tu equipo.",
        )
    } else if model.library.tracks.is_empty() {
        (
            "La cola está vacía",
            "Añade música de tu equipo",
            "para empezar la cola.",
        )
    } else {
        (
            "La cola está vacía",
            "Reproduce una canción",
            "para empezar la cola.",
        )
    };
    let center_x = viewport.x + viewport.w * 0.5;
    let top = viewport.y + ((viewport.h - 132.0) * 0.5).max(34.0);
    icon(
        renderer,
        icons::QUEUE,
        Rect {
            x: center_x - 16.0,
            y: top,
            w: 32.0,
            h: 32.0,
        },
        theme.faint,
    );
    text_centered(
        renderer,
        title,
        Rect {
            x: viewport.x + 16.0,
            y: top + 42.0,
            w: (viewport.w - 32.0).max(0.0),
            h: 24.0,
        },
        16.0,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
    text_centered(
        renderer,
        line_one,
        Rect {
            x: viewport.x + 16.0,
            y: top + 72.0,
            w: (viewport.w - 32.0).max(0.0),
            h: 19.0,
        },
        13.0,
        Weight::Normal,
        Align::Center,
        theme.text_secondary,
    );
    text_centered(
        renderer,
        line_two,
        Rect {
            x: viewport.x + 16.0,
            y: top + 93.0,
            w: (viewport.w - 32.0).max(0.0),
            h: 19.0,
        },
        13.0,
        Weight::Normal,
        Align::Center,
        theme.text_secondary,
    );
}

#[cfg(test)]
mod tests {
    use super::{
        clear_action_rect, close_rect, display_metadata, display_title, row_move_down_rect,
        row_move_up_rect, row_rect, row_remove_rect, save_action_rect, save_field_rect,
        save_form_rect, save_submit_rect, visible_list_rect,
    };
    use crate::layout::Rect;

    #[test]
    fn titles_fall_back_to_the_media_filename() {
        assert_eq!(display_title("Pista", r"C:\music\Pista.flac"), "Pista");
        assert_eq!(display_title("", r"C:\music\Otra.flac"), "Otra.flac");
    }

    #[test]
    fn metadata_keeps_origin_separate_from_artist() {
        assert_eq!(
            display_metadata("Artista 1", "local.mp3", false),
            "Artista 1"
        );
        assert_eq!(
            display_metadata("Artista 1", "local.mp3", true),
            "En tu equipo · Artista 1"
        );
        assert_eq!(
            display_metadata("", "plugin://yt-music/track/1", true),
            "yt-music · Artista desconocido"
        );
    }

    #[test]
    fn queue_header_actions_and_save_form_fit_the_drawer() {
        let drawer = Rect {
            x: 954.0,
            y: 0.0,
            w: 326.0,
            h: 712.0,
        };
        let close = close_rect(drawer);
        let clear = clear_action_rect(drawer);
        let save = save_action_rect(drawer);
        assert!((close.right() + 14.0 - drawer.right()).abs() < 0.001);
        assert!((close.y - 47.0).abs() < 0.001);
        assert!((clear.right() + 4.0 - close.x).abs() < 0.001);
        assert!((save.right() + 4.0 - clear.x).abs() < 0.001);
        assert!(save.x > drawer.x + 120.0);
        assert!(clear.w > 55.0 && save.w > 65.0);

        let form = save_form_rect(drawer);
        let field = save_field_rect(drawer);
        let submit = save_submit_rect(drawer);
        assert!((form.y - 135.0).abs() < 0.001);
        assert!((field.y - form.y - 5.0).abs() < 0.001);
        assert!((field.right() + 6.0 - submit.x).abs() < 0.001);
        assert!((submit.right() - form.right()).abs() < 0.001);
        assert!((submit.h - 30.0).abs() < 0.001);
        let closed = visible_list_rect(drawer, false);
        let open = visible_list_rect(drawer, true);
        assert!((open.y - closed.y - 46.0).abs() < 0.001);
        assert!((open.h - (closed.h - 46.0)).abs() < 0.001);
    }

    #[test]
    fn queue_row_actions_stay_inside_the_row_and_clear_duration() {
        let drawer = Rect {
            x: 954.0,
            y: 0.0,
            w: 326.0,
            h: 712.0,
        };
        let row = row_rect(drawer, 177.0, 0);
        let up = row_move_up_rect(row);
        let down = row_move_down_rect(row);
        let remove = row_remove_rect(row);
        let duration_right = row.right() - super::ACTION_GUTTER;
        assert!(row.contains(up.x, up.y) && up.right() <= row.right());
        assert!(up.right() < down.x);
        assert!(down.right() < remove.x);
        assert!(remove.right() <= row.right());
        assert!(up.x >= duration_right + 2.0);
        assert!(duration_right > row.x + 100.0);
    }
}
