use crate::gfx::{Align, Color, Renderer, Weight};
use crate::layout::{Rect, ShellLayout};
use crate::state::{Route, SIDEBAR_ROUTES};
use crate::theme::{
    accent_wash, composite_on, foreground_on, unite_surfaces, vivid_accent, Theme, RADIUS_SM,
};

use super::common::{border, icon, text_centered, text_centered_tracked};
use super::{icons, shell, ControlId, ViewModel};

#[derive(Clone, Copy)]
struct RailTone {
    wash_top: Color,
    wash_bottom: Color,
    pill: Color,
    glow: Color,
    shadow_fill: Color,
    active_ink: Color,
    glyph: Color,
    hovered_glyph: Color,
    title: Color,
    muted_title: Color,
}

fn rail_tone(theme: &Theme) -> RailTone {
    let base = if theme.dark {
        theme.elevated
    } else {
        theme.side
    };
    let wash_top = accent_wash(
        base,
        theme.accent,
        if theme.dark { 0.18 } else { 0.12 },
        if theme.dark { 0.76 } else { 0.87 },
    );
    let wash_bottom = theme.glass_rail_bottom;
    let rail = unite_surfaces(
        composite_on(wash_top, Color::BLACK),
        composite_on(wash_top, Color::WHITE),
        composite_on(wash_bottom, Color::BLACK),
        composite_on(wash_bottom, Color::WHITE),
    );
    let pill = if theme.dark {
        accent_wash(theme.side, theme.accent, 0.35, theme.nav_pill.a)
    } else {
        theme.active
    };
    let glow = accent_wash(
        theme.side,
        theme.accent,
        0.46,
        if theme.dark { 0.22 } else { 0.14 },
    );
    let glare = unite_surfaces(
        composite_on(glow, rail.0),
        composite_on(glow, rail.1),
        theme.side,
        theme.side,
    );
    let shadow = unite_surfaces(rail.0, rail.1, glare.0, glare.1);
    let traveling = unite_surfaces(
        shadow.0,
        shadow.1,
        composite_on(pill, shadow.0),
        composite_on(pill, shadow.1),
    );
    let surface = unite_surfaces(
        traveling.0,
        traveling.1,
        composite_on(theme.hover, traveling.0),
        composite_on(theme.hover, traveling.1),
    );
    let selected = foreground_on(theme.accent, traveling.0, traveling.1, 3.16, theme.text);
    RailTone {
        wash_top,
        wash_bottom,
        pill,
        glow,
        shadow_fill: theme.side,
        active_ink: selected,
        glyph: foreground_on(theme.text_secondary, surface.0, surface.1, 3.16, theme.text),
        hovered_glyph: foreground_on(theme.text, surface.0, surface.1, 3.16, theme.text),
        title: foreground_on(theme.text, surface.0, surface.1, 4.68, theme.text),
        muted_title: foreground_on(theme.text_secondary, surface.0, surface.1, 4.68, theme.text),
    }
}

pub fn route_rows(layout: ShellLayout, scroll: f32) -> Vec<(Route, Rect)> {
    SIDEBAR_ROUTES
        .into_iter()
        .enumerate()
        .filter_map(|(index, route)| {
            let rect = layout.nav_row(index)?;
            let scrolled = Rect {
                y: rect.y - scroll,
                ..rect
            };
            Some((route, scrolled))
        })
        .collect()
}

pub fn pinned_rows(layout: ShellLayout) -> [(Route, Rect); 2] {
    let rows = layout.pinned_nav_rows();
    [(Route::Plugins, rows[0]), (Route::Settings, rows[1])]
}

pub fn sidebar_scroll_max(layout: ShellLayout) -> f32 {
    let rows = route_rows(layout, 0.0);
    let bottom = rows
        .iter()
        .map(|(_, rect)| rect.bottom())
        .fold(layout.nav.y, f32::max);
    (bottom - layout.nav.bottom()).max(0.0)
}

fn search_clear_rect(rect: Rect) -> Rect {
    Rect {
        x: rect.right() - 30.0,
        y: rect.y + (rect.h - 24.0) * 0.5,
        w: 24.0,
        h: 24.0,
    }
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    let layout = model.layout;
    if layout.search.contains(x, y) {
        if !layout.compact
            && !model.ui.search_query.is_empty()
            && search_clear_rect(layout.search).contains(x, y)
        {
            return Some(ControlId::SearchClear);
        }
        return Some(ControlId::SearchField);
    }
    if layout.nav.contains(x, y) {
        for (route, rect) in route_rows(layout, model.scroll.sidebar) {
            if rect.contains(x, y) {
                return Some(ControlId::SidebarRoute(route));
            }
        }
    }
    for (route, rect) in pinned_rows(layout) {
        if rect.contains(x, y) {
            return Some(ControlId::SidebarPinned(route));
        }
    }
    None
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let theme = model.theme;
    let layout = model.layout;
    let rail = layout.sidebar;
    if rail.w <= 0.0 || rail.h <= 0.0 {
        return;
    }
    let tone = rail_tone(theme);
    let corner_back = shell::show_back(model);

    renderer.draw_gradient_v(
        rail.x,
        rail.y,
        rail.w,
        rail.h,
        0.0,
        tone.wash_top,
        tone.wash_bottom,
    );
    renderer.draw_rect(
        rail.right() - 1.0,
        rail.y,
        1.0,
        rail.h,
        0.0,
        theme.glass_border,
    );
    renderer.draw_rect(
        rail.x,
        rail.y,
        rail.w - 1.0,
        1.0,
        0.0,
        theme.glass_highlight_soft,
    );

    draw_brand(renderer, model, tone, corner_back);
    draw_search(renderer, model);

    renderer.push_clip(layout.nav.x, layout.nav.y, layout.nav.w, layout.nav.h);
    for (index, label) in ["Explorar", "Tu música"].into_iter().enumerate() {
        if let Some(rect) = layout.nav_heading(index) {
            text_centered(
                renderer,
                label,
                rect,
                12.0,
                Weight::SemiBold,
                Align::Left,
                theme.text_secondary,
            );
        }
    }
    for (route, rect) in route_rows(layout, model.scroll.sidebar) {
        let active = route == model.ui.route && !model.ui.search_open;
        let hovered = model.hover == Some(ControlId::SidebarRoute(route));
        draw_route(renderer, model, tone, route, rect, active, hovered);
    }
    renderer.pop_clip();
    draw_scrollbar(renderer, model);

    let footer = layout.sidebar_footer;
    let pinned = pinned_rows(layout);
    let first = pinned[0].1;
    renderer.draw_rect(
        first.x + 4.0,
        footer.y,
        (first.w - 8.0).max(0.0),
        1.0,
        0.0,
        theme.glass_border,
    );
    for (route, rect) in pinned {
        let active = route == model.ui.route && !model.ui.search_open;
        let hovered = model.hover == Some(ControlId::SidebarPinned(route));
        draw_route(renderer, model, tone, route, rect, active, hovered);
    }
}

fn draw_brand(renderer: &mut Renderer, model: &ViewModel<'_>, tone: RailTone, corner_back: bool) {
    let layout = model.layout;
    let brand = layout.brand;
    if layout.compact {
        if corner_back {
            return;
        }
        let size = 30.0;
        let x = brand.x + (brand.w - size - 1.0) * 0.5;
        let y = brand.y + 16.0;
        draw_mark(renderer, model, x, y, size);
        return;
    }
    let size = 30.0;
    let x = brand.x + if corner_back { 48.0 } else { 24.0 };
    let y = brand.y + 18.0;
    draw_mark(renderer, model, x, y, size);
    let text_x = brand.x + if corner_back { 76.0 } else { 52.0 };
    text_centered_tracked(
        renderer,
        "iacco",
        Rect {
            x: text_x,
            y: brand.y + 2.0,
            w: (brand.right() - text_x - 8.0).max(0.0),
            h: brand.h,
        },
        21.0,
        Weight::Numeric(800),
        Align::Left,
        tone.title,
        -0.63,
    );
}

fn draw_mark(renderer: &mut Renderer, model: &ViewModel<'_>, x: f32, y: f32, size: f32) {
    let theme = model.theme;
    let playing = model.player.playing && !model.progress.is_paused;
    let energy = if playing {
        (model.progress.meters.level.clamp(0.0, 1.0) * 2.4).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (outer, inner, dot) = theme.mark_colors();
    let center_x = x + size * 0.5;
    let center_y = y + size * 0.5;
    let rotation = if playing {
        (model.progress.position_ms as f64 * 0.12).to_radians() as f32
    } else {
        0.0
    };
    renderer.draw_brand_mark(
        center_x, center_y, size, rotation, outer, inner, dot, energy, playing,
    );
}

fn draw_search(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let theme = model.theme;
    let rect = model.layout.search;
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let focused = model.ui.search_open;
    let hovered = model.hover == Some(ControlId::SearchField);
    if model.layout.compact {
        if hovered {
            renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 4.0, theme.hover);
        }
        let icon_size = 17.0;
        let ink = if hovered { theme.text } else { theme.muted };
        icon(
            renderer,
            icons::SEARCH,
            Rect {
                x: rect.x + (rect.w - icon_size) * 0.5,
                y: rect.y + 3.0,
                w: icon_size,
                h: icon_size,
            },
            ink,
        );
        text_centered(
            renderer,
            "Buscar",
            Rect {
                x: rect.x,
                y: rect.y + 22.0,
                w: rect.w,
                h: 15.0,
            },
            11.0,
            Weight::Normal,
            Align::Center,
            ink,
        );
        return;
    }
    let background = if focused || hovered {
        theme.glass_card_hover
    } else {
        theme.glass_input
    };
    let stroke = if focused {
        theme.accent_ring
    } else {
        theme.glass_border
    };
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_SM, background);
    border(renderer, rect, RADIUS_SM, stroke);
    let icon_scale = if focused {
        1.14
    } else if hovered {
        1.06
    } else {
        1.0
    };
    let icon_size = 14.0 * icon_scale;
    let icon_center_x = rect.x + 13.0 + 7.0;
    let icon_center_y = rect.y + rect.h * 0.5;
    icon(
        renderer,
        icons::SEARCH,
        Rect {
            x: icon_center_x - icon_size * 0.5,
            y: icon_center_y - icon_size * 0.5,
            w: icon_size,
            h: icon_size,
        },
        if focused {
            vivid_accent(theme.accent, theme.dark)
        } else {
            theme.text_secondary
        },
    );
    let query = if focused {
        model.ui.search_query.as_str()
    } else {
        ""
    };
    let empty = query.is_empty();
    let right_reserve = if empty { 53.0 } else { 34.0 };
    text_centered(
        renderer,
        if empty { "Buscar" } else { query },
        Rect {
            x: rect.x + 35.0,
            y: rect.y,
            w: (rect.w - 35.0 - right_reserve).max(0.0),
            h: rect.h,
        },
        14.0,
        Weight::Normal,
        Align::Left,
        if !empty {
            theme.text
        } else {
            theme.text_secondary
        },
    );
    if empty {
        let key = Rect {
            x: rect.right() - 52.0,
            y: rect.y + (rect.h - 20.0) * 0.5,
            w: 42.0,
            h: 20.0,
        };
        renderer.draw_rect(key.x, key.y, key.w, key.h, 5.0, theme.hover);
        border(renderer, key, 5.0, theme.border);
        text_centered(
            renderer,
            "Ctrl K",
            key,
            11.0,
            Weight::Medium,
            Align::Center,
            theme.text_secondary,
        );
    } else {
        let clear = search_clear_rect(rect);
        let clear_hovered = model.hover == Some(ControlId::SearchClear);
        if clear_hovered {
            renderer.draw_rect(clear.x, clear.y, clear.w, clear.h, 6.0, theme.hover);
        }
        icon(
            renderer,
            icons::CLOSE,
            clear.inset(6.0),
            if clear_hovered {
                theme.text
            } else {
                theme.text_secondary
            },
        );
    }
}

fn draw_scrollbar(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let layout = model.layout;
    let max_scroll = sidebar_scroll_max(layout);
    if max_scroll <= 0.0 || layout.nav.h <= 8.0 {
        return;
    }
    let theme = model.theme;
    let track_y = layout.nav.y + 4.0;
    let track_h = (layout.nav.h - 8.0).max(0.0);
    let content_h = layout.nav.h + max_scroll;
    let thumb_h = (track_h * (layout.nav.h / content_h).clamp(0.0, 1.0))
        .max(track_h * 0.08)
        .min(track_h);
    let progress = (model.scroll.sidebar / max_scroll).clamp(0.0, 1.0);
    let thumb_y = track_y + (track_h - thumb_h) * progress;
    renderer.draw_rect(
        layout.sidebar.right() - 5.0,
        thumb_y,
        2.0,
        thumb_h,
        1.0,
        theme.text_secondary.with_alpha(0.33),
    );
}

fn draw_active_pill(renderer: &mut Renderer, theme: &Theme, tone: RailTone, rect: Rect) {
    let halo = if theme.dark {
        tone.glow
    } else {
        Color::WHITE.with_alpha(0.90)
    };
    renderer.draw_rect(
        rect.x - 2.0,
        rect.y + 0.5,
        rect.w + 4.0,
        rect.h + 4.0,
        10.0,
        halo.with_alpha(halo.a * 0.20),
    );
    renderer.draw_rect(
        rect.x - 1.0,
        rect.y + 1.0,
        rect.w + 2.0,
        rect.h + 2.5,
        9.0,
        halo.with_alpha(halo.a * 0.48),
    );
    renderer.draw_rect(
        rect.x,
        rect.y + 1.0,
        rect.w,
        rect.h + 1.5,
        8.0,
        halo.with_alpha(halo.a * 0.35),
    );
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 8.0, tone.shadow_fill);
    renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 8.0, tone.pill);
    border(renderer, rect, 8.0, theme.nav_pill_border);
}

fn draw_route(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    tone: RailTone,
    route: Route,
    rect: Rect,
    active: bool,
    hovered: bool,
) {
    let theme = model.theme;
    let compact = model.layout.compact;
    if active {
        draw_active_pill(renderer, theme, tone, rect);
        renderer.draw_rect(
            rect.x + 4.0,
            rect.y + 9.0,
            2.5,
            rect.h - 18.0,
            1.25,
            tone.active_ink,
        );
    } else if hovered {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 8.0, theme.hover);
    }

    let ink = if active {
        tone.active_ink
    } else if hovered {
        tone.hovered_glyph
    } else {
        tone.glyph
    };
    let glyph = icons::for_name(route.icon_name());
    let icon_size = 18.0;
    icon(
        renderer,
        glyph,
        Rect {
            x: if compact {
                rect.x + (rect.w - icon_size) * 0.5
            } else {
                rect.x + 12.0
            },
            y: if compact {
                rect.y + 4.0
            } else {
                rect.y + (rect.h - icon_size) * 0.5
            },
            w: icon_size,
            h: icon_size,
        },
        ink,
    );
    let label_ink = if active || hovered {
        tone.title
    } else {
        tone.muted_title
    };
    if compact {
        text_centered(
            renderer,
            route.label(),
            Rect {
                x: rect.x + 1.0,
                y: rect.y + 23.0,
                w: (rect.w - 2.0).max(0.0),
                h: 15.0,
            },
            11.0,
            if active {
                Weight::SemiBold
            } else {
                Weight::Normal
            },
            Align::Center,
            label_ink,
        );
        return;
    }
    text_centered(
        renderer,
        route.label(),
        Rect {
            x: rect.x + 42.0,
            y: rect.y + 1.2,
            w: (rect.w - 58.0).max(0.0),
            h: rect.h,
        },
        14.0,
        if active {
            Weight::Bold
        } else {
            Weight::SemiBold
        },
        Align::Left,
        label_ink,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_clear_target_stays_inside_the_sidebar_field() {
        for rect in [
            Rect {
                x: 15.0,
                y: 50.0,
                w: 190.0,
                h: 40.0,
            },
            Rect {
                x: 10.0,
                y: 70.0,
                w: 170.0,
                h: 36.0,
            },
        ] {
            let clear = search_clear_rect(rect);
            assert!((clear.w - 24.0).abs() < 0.001);
            assert!((clear.h - 24.0).abs() < 0.001);
            assert!(clear.x >= rect.x && clear.right() <= rect.right());
            assert!(clear.y >= rect.y && clear.bottom() <= rect.bottom());
            assert!((clear.y + clear.h * 0.5 - (rect.y + rect.h * 0.5)).abs() < 0.001);
        }
    }
}
