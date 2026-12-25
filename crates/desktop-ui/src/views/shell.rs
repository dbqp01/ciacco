use crate::layout::{Rect, ShellLayout};
use crate::state::Route;

use super::common::icon;
use super::{icons, ControlId, ViewModel};
use crate::gfx::Renderer;

const ACTION_WIDTH: f32 = 46.0;

pub fn show_back(model: &ViewModel<'_>) -> bool {
    model.ui.now_playing_open
        || (!model.ui.queue_open
            && (model.ui.search_open
                || model.ui.route == Route::Settings
                || (model.ui.route == Route::Playlists
                    && model.ui.selected_playlist_path.is_some())
                || (model.ui.route == Route::Artists && model.ui.selected_artist.is_some())
                || (model.ui.route == Route::Albums
                    && model.ui.previous_route == Route::Artists
                    && model.ui.selected_artist.is_some())))
}

pub fn back_rect(layout: ShellLayout) -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        w: ACTION_WIDTH,
        h: layout.height.min(44.0),
    }
}

pub fn action_rect(layout: ShellLayout, index: usize) -> Rect {
    let width = ACTION_WIDTH;
    let height = layout.height.min(44.0);
    Rect {
        x: layout.width - width * (3 - index) as f32,
        y: 0.0,
        w: width,
        h: height,
    }
}

pub fn hit_test(layout: ShellLayout, x: f32, y: f32) -> Option<ControlId> {
    if y < 0.0 || y >= layout.height.min(44.0) {
        return None;
    }
    if action_rect(layout, 0).contains(x, y) {
        return Some(ControlId::WindowMinimize);
    }
    if action_rect(layout, 1).contains(x, y) {
        return Some(ControlId::WindowMaximize);
    }
    if action_rect(layout, 2).contains(x, y) {
        return Some(ControlId::WindowClose);
    }
    None
}

pub fn hit_test_model(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    if let Some(control) = hit_test(model.layout, x, y) {
        return Some(control);
    }
    if show_back(model) && back_rect(model.layout).contains(x, y) {
        return Some(ControlId::WindowBack);
    }
    None
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let theme = model.theme;
    let layout = model.layout;
    if show_back(model) {
        let rect = back_rect(layout);
        let hovered = model.hover == Some(ControlId::WindowBack);
        if hovered {
            renderer.draw_rect(
                rect.x + 4.0,
                rect.y + 4.0,
                rect.w - 8.0,
                rect.h - 8.0,
                7.0,
                theme.hover,
            );
        }
        icon(
            renderer,
            icons::BACK,
            Rect {
                x: rect.x + 15.0,
                y: rect.y + 14.0,
                w: 16.0,
                h: 16.0,
            },
            if hovered {
                theme.text
            } else {
                theme.text_secondary
            },
        );
    }

    let actions = [
        (ControlId::WindowMinimize, icons::MINIMIZE, "Minimizar"),
        (
            ControlId::WindowMaximize,
            if renderer.is_maximized() {
                icons::RESTORE
            } else {
                icons::MAXIMIZE
            },
            "Maximizar o restaurar",
        ),
        (ControlId::WindowClose, icons::CLOSE, "Cerrar"),
    ];
    for (index, (control, glyph, _label)) in actions.into_iter().enumerate() {
        let rect = action_rect(layout, index);
        let hovered = model.hover == Some(control);
        let closing = control == ControlId::WindowClose;
        if hovered {
            renderer.draw_rect(
                rect.x + 4.0,
                rect.y + 4.0,
                rect.w - 8.0,
                rect.h - 8.0,
                7.0,
                theme.hover,
            );
        }
        let color = if closing && hovered {
            if theme.light {
                crate::theme::Color::rgb(0xc4, 0x2b, 0x1c)
            } else {
                crate::theme::Color::rgb(0xff, 0x6b, 0x6b)
            }
        } else if hovered {
            theme.text
        } else {
            theme.text_secondary
        };
        icon(
            renderer,
            glyph,
            Rect {
                x: rect.x + (rect.w - 14.0) * 0.5,
                y: rect.y + (rect.h - 14.0) * 0.5,
                w: 14.0,
                h: 14.0,
            },
            color,
        );
    }
}
