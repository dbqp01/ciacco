use crate::gfx::{Align, Color, Renderer, Weight};
use crate::layout::{Rect, ShellLayout, DOCK_COMPACT_BREAKPOINT};
use crate::state::LibraryData;
use crate::theme::vivid_accent;

use super::common::{border, ellipsis, format_duration, icon, text};
use super::{icons, ControlId, CoverLookup, ViewModel};

const DOCK_COVER_RADIUS: f32 = 5.0;

#[derive(Clone, Copy)]
pub struct DockGeometry {
    pub heart: Rect,
    pub shuffle: Rect,
    pub previous: Rect,
    pub play: Rect,
    pub next: Rect,
    pub repeat: Rect,
    pub sleep: Rect,
    pub equalizer: Rect,
    pub queue: Rect,
    pub ambient: Rect,
    pub volume_icon: Rect,
    pub seek: Rect,
    pub volume_slider: Rect,
}

impl DockGeometry {
    pub fn for_layout(layout: ShellLayout) -> Self {
        let transport = layout.dock_transport;
        let center = transport.x + transport.w * 0.5;
        let center_y = transport.y + transport.h * 0.5;
        let button = |x: f32, size: f32| Rect {
            x,
            y: center_y - size * 0.5,
            w: size,
            h: size,
        };
        let actions = layout.dock_actions;
        let (action_width, action_gap) = action_metrics(layout.width, actions);
        let action_rect = |index: usize| Rect {
            x: actions.x + index as f32 * (action_width + action_gap),
            y: actions.y,
            w: action_width,
            h: actions.h,
        };
        let heart = heart_rect(layout, 0.0);
        let volume_slider = layout.dock_volume_slider();
        let volume_icon = Rect {
            x: layout.dock_volume.x,
            y: layout.dock_volume.y + (layout.dock_volume.h - 36.0) * 0.5,
            w: 36.0,
            h: 36.0,
        };
        Self {
            heart,
            shuffle: button(center - 120.0, 36.0),
            previous: button(center - 70.0, 36.0),
            play: button(center - 20.0, 40.0),
            next: button(center + 34.0, 36.0),
            repeat: button(center + 84.0, 36.0),
            sleep: action_rect(0),
            equalizer: action_rect(1),
            queue: action_rect(2),
            ambient: action_rect(3),
            volume_icon,
            seek: layout.dock_seek_slider(),
            volume_slider,
        }
    }
}

fn action_metrics(width: f32, actions: Rect) -> (f32, f32) {
    if width <= DOCK_COMPACT_BREAKPOINT || actions.w >= 162.0 {
        return (36.0, 6.0);
    }
    for button_width in (24..=36).rev() {
        let remaining = actions.w - button_width as f32 * 4.0;
        if remaining < -0.01 {
            continue;
        }
        let spacing = remaining / 3.0;
        if (-0.01..=6.01).contains(&spacing) && (spacing - spacing.round()).abs() <= 0.02 {
            return (button_width as f32, spacing.clamp(0.0, 6.0));
        }
    }
    (24.0, ((actions.w - 96.0) / 3.0).clamp(0.0, 6.0))
}

fn dock_zone_gap(layout: ShellLayout) -> f32 {
    if layout.width <= DOCK_COMPACT_BREAKPOINT {
        14.0
    } else {
        20.0
    }
}

fn active_cover_rect(layout: ShellLayout) -> Rect {
    let inset = if layout.width <= DOCK_COMPACT_BREAKPOINT {
        2.0
    } else {
        4.0
    };
    Rect {
        x: layout.dock_cover.x - inset,
        ..layout.dock_cover
    }
}

fn heart_rect(layout: ShellLayout, meta_span: f32) -> Rect {
    let cover = active_cover_rect(layout);
    let left_right = layout.dock_seek.x - dock_zone_gap(layout);
    let max_x = (left_right - 36.0).max(cover.x);
    let x = (cover.right() + 24.0 + meta_span).min(max_x);
    Rect {
        x,
        y: layout.footer.y + layout.footer.h * 0.5 - 18.0,
        w: 36.0,
        h: 36.0,
    }
}

fn estimated_text_width(value: &str, size: f32, weight_factor: f32) -> f32 {
    let units: f32 = value
        .chars()
        .map(|ch| match ch {
            'i' | 'I' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' => 0.25,
            'f' | 'j' | 'r' | 't' | '(' | ')' | '[' | ']' => 0.36,
            'm' | 'M' | 'w' | 'W' => 0.82,
            '0' => 0.54,
            '1' => 0.46,
            '2'..='9' => 0.54,
            ' ' => 0.26,
            'A'..='Z' => 0.60,
            _ if ch.is_uppercase() => 0.60,
            _ if ch.is_whitespace() => 0.26,
            _ => 0.49,
        })
        .sum();
    units * size * weight_factor
}

fn meta_span(model: &ViewModel<'_>) -> f32 {
    if model.player.track_id.is_none() {
        return 0.0;
    }
    let title_width = if model.player.title.is_empty() {
        0.0
    } else {
        estimated_text_width(&model.player.title, 15.0, 1.03)
    };
    let artist_width = estimated_text_width(&model.player.artist, 13.0, 1.0);
    title_width.max(artist_width)
}

fn geometry_for_model(model: &ViewModel<'_>) -> DockGeometry {
    let mut geometry = DockGeometry::for_layout(model.layout);
    geometry.heart = heart_rect(model.layout, meta_span(model));
    geometry
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    hit_test_geometry(
        model.layout,
        model.player.track_id.is_some(),
        !model.settings.ambient_mode,
        geometry_for_model(model),
        x,
        y,
    )
}

#[cfg(test)]
fn hit_test_layout(layout: ShellLayout, has_track: bool, x: f32, y: f32) -> Option<ControlId> {
    hit_test_geometry(
        layout,
        has_track,
        true,
        DockGeometry::for_layout(layout),
        x,
        y,
    )
}

fn hit_test_geometry(
    layout: ShellLayout,
    has_track: bool,
    volume_enabled: bool,
    geometry: DockGeometry,
    x: f32,
    y: f32,
) -> Option<ControlId> {
    if has_track {
        if active_cover_rect(layout).contains(x, y) {
            return Some(ControlId::DockCover);
        }
        if geometry.seek.contains(x, y) {
            return Some(ControlId::DockSeek);
        }
        if geometry.heart.contains(x, y) {
            return Some(ControlId::DockHeart);
        }
    }
    let controls = [
        (geometry.shuffle, ControlId::DockShuffle),
        (geometry.previous, ControlId::DockPrevious),
        (geometry.play, ControlId::DockPlayPause),
        (geometry.next, ControlId::DockNext),
        (geometry.repeat, ControlId::DockRepeat),
        (geometry.sleep, ControlId::DockSleep),
        (geometry.equalizer, ControlId::DockEqualizer),
        (geometry.queue, ControlId::DockQueue),
        (geometry.ambient, ControlId::DockAmbient),
    ];
    if let Some(control) = controls
        .into_iter()
        .find_map(|(rect, control)| rect.contains(x, y).then_some(control))
    {
        return Some(control);
    }
    if volume_enabled {
        for (rect, control) in [
            (geometry.volume_icon, ControlId::DockMute),
            (geometry.volume_slider, ControlId::DockVolume),
        ] {
            if rect.contains(x, y) {
                return Some(control);
            }
        }
    }
    None
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let theme = model.theme;
    let layout = model.layout;
    let footer = layout.footer;
    if footer.h <= 0.0 {
        return;
    }
    let geometry = geometry_for_model(model);
    let dock_accent = vivid_accent(theme.accent, theme.dark);

    renderer.draw_gradient_v(
        footer.x,
        footer.y - 26.0,
        footer.w,
        26.0,
        0.0,
        Color::TRANSPARENT,
        theme.bar_shadow,
    );
    renderer.draw_rect(footer.x, footer.y, footer.w, footer.h, 0.0, theme.glass_bar);
    draw_faded_rule(
        renderer,
        footer.x,
        footer.y,
        footer.w,
        theme.glass_border_strong,
    );
    draw_faded_rule(
        renderer,
        footer.x,
        footer.y + 1.0,
        footer.w,
        theme.glass_highlight_soft,
    );
    draw_dock_bloom(renderer, model);

    draw_now_playing_meta(renderer, model, covers, geometry.heart);
    draw_transport(renderer, model, geometry, dock_accent);
    draw_seek(renderer, model, geometry.seek, dock_accent);
    draw_actions(renderer, model, geometry, dock_accent);
    draw_volume(renderer, model, geometry, dock_accent);
}

fn draw_faded_rule(renderer: &mut Renderer, x: f32, y: f32, width: f32, color: Color) {
    for (start, ratio, alpha) in [
        (0.0, 0.10, 0.35),
        (0.10, 0.10, 0.70),
        (0.20, 0.60, 1.0),
        (0.80, 0.10, 0.70),
        (0.90, 0.10, 0.35),
    ] {
        renderer.draw_rect(
            x + width * start,
            y,
            width * ratio,
            1.0,
            0.0,
            color.with_alpha(color.a * alpha),
        );
    }
}

fn draw_dock_bloom(renderer: &mut Renderer, model: &ViewModel<'_>) {
    if model.player.track_id.is_none() || model.settings.lite_mode {
        return;
    }
    let theme = model.theme;
    let footer = model.layout.footer;
    let live = model.player.playing && theme.motion;
    let play_energy = if live {
        (model.progress.meters.level.max(0.0) * 2.6).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let opacity = if !theme.motion {
        if theme.dark {
            0.42
        } else {
            0.20
        }
    } else if theme.dark {
        0.34 + play_energy * 0.28
    } else {
        0.10 + play_energy * 0.11
    };
    let mut glow = |cx: f32, cy: f32, rx: f32, ry: f32, color: Color, alpha: f32| {
        renderer.draw_radial_glow(
            footer.x,
            footer.y,
            footer.w,
            footer.h,
            footer.x + footer.w * cx,
            footer.y + footer.h * cy,
            footer.w * rx,
            footer.h * ry,
            color.with_alpha((opacity * alpha).clamp(0.0, 1.0)),
            color.with_alpha(0.0),
        );
    };
    glow(0.14, 0.55, 0.36, 1.80, theme.bloom_low, 0.72);
    glow(0.50, 0.45, 0.34, 1.70, theme.bloom_mid, 0.62);
    glow(0.86, 0.60, 0.36, 1.80, theme.bloom_high, 0.65);
    glow(0.32, 0.50, 0.50, 1.50, theme.ambient2, 0.58);
}

fn idle_geometry(layout: ShellLayout) -> (Rect, Rect) {
    let compact = layout.width <= DOCK_COMPACT_BREAKPOINT;
    let cover = Rect {
        y: layout.dock_cover.y + 4.0,
        w: 52.0,
        h: 52.0,
        ..layout.dock_cover
    };
    let x = cover.right() + if compact { 8.0 } else { 12.0 };
    // The idle label also occupies the space reserved for the heart during playback.
    let right = layout.dock_seek.x - if compact { 16.0 } else { 24.0 };
    (
        cover,
        Rect {
            x,
            w: (right - x).max(0.0),
            ..layout.dock_meta
        },
    )
}

fn draw_now_playing_meta(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    covers: CoverLookup<'_>,
    heart_rect: Rect,
) {
    let theme = model.theme;
    let has_track = model.player.track_id.is_some();
    if !has_track {
        draw_idle_meta(renderer, model);
        return;
    }

    let cover_rect = active_cover_rect(model.layout);
    if cover_rect.w <= 0.0 || cover_rect.h <= 0.0 {
        return;
    }
    let hovered = model.hover == Some(ControlId::DockCover);
    let scale = if hovered { 1.09 } else { 1.0 };
    let draw_size = cover_rect.w * scale;
    let center_x = cover_rect.x + cover_rect.w * 0.5;
    let center_y = cover_rect.y + cover_rect.h * 0.5 - if hovered { 2.5 } else { 0.0 };
    let drawn = Rect {
        x: center_x - draw_size * 0.5,
        y: center_y - draw_size * 0.5,
        w: draw_size,
        h: draw_size,
    };
    let radius = DOCK_COVER_RADIUS * scale;
    let pixels = (draw_size * 2.0).round().clamp(64.0, 256.0) as u32;
    let texture = model
        .current_cover_path
        .and_then(|path| covers(Some(path), pixels));
    if let Some(id) = texture {
        renderer.draw_rounded_texture(id, drawn.x, drawn.y, drawn.w, drawn.h, radius);
    } else {
        renderer.draw_rect(drawn.x, drawn.y, drawn.w, drawn.h, radius, theme.cover_bg);
        let glyph = draw_size * 0.44;
        icon(
            renderer,
            icons::ALBUM,
            Rect {
                x: drawn.x + (drawn.w - glyph) * 0.5,
                y: drawn.y + (drawn.h - glyph) * 0.5,
                w: glyph,
                h: glyph,
            },
            theme.muted,
        );
    }
    border(renderer, drawn, radius, theme.border);

    let meta_x = cover_rect.right() + 12.0;
    let meta_width = (heart_rect.x - 12.0 - meta_x).max(0.0);
    if meta_width <= 0.0 {
        return;
    }
    let title_value = if model.player.title.trim().is_empty() {
        "Sin título"
    } else {
        model.player.title.as_str()
    };
    let artist_value = if model.player.artist.trim().is_empty() {
        "Artista desconocido"
    } else {
        model.player.artist.as_str()
    };
    text(
        renderer,
        &ellipsis(title_value, 36),
        Rect {
            x: meta_x,
            y: cover_rect.y + 8.0,
            w: meta_width,
            h: 22.0,
        },
        15.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    text(
        renderer,
        &ellipsis(artist_value, 42),
        Rect {
            x: meta_x,
            y: cover_rect.y + 32.0,
            w: meta_width,
            h: 18.0,
        },
        13.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );

    let loved =
        current_track(model.library, model.player.track_id).is_some_and(|row| row.track.love > 0);
    let heart_hovered = model.hover == Some(ControlId::DockHeart);
    if heart_hovered {
        renderer.draw_rect(
            heart_rect.x,
            heart_rect.y,
            heart_rect.w,
            heart_rect.h,
            18.0,
            button_hover(theme),
        );
    }
    icon(
        renderer,
        if loved {
            icons::HEART_FILLED
        } else {
            icons::HEART
        },
        Rect {
            x: heart_rect.x + 9.0,
            y: heart_rect.y + 9.0,
            w: 18.0,
            h: 18.0,
        },
        if loved {
            theme.love
        } else if heart_hovered {
            theme.text
        } else if theme.dark {
            Color::WHITE.with_alpha(0.72)
        } else {
            theme.text_secondary
        },
    );
}

fn draw_idle_meta(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let theme = model.theme;
    let (cover_rect, meta) = idle_geometry(model.layout);
    if cover_rect.w <= 0.0 || cover_rect.h <= 0.0 {
        return;
    }
    let opacity = 0.72;
    renderer.draw_rect(
        cover_rect.x,
        cover_rect.y,
        cover_rect.w,
        cover_rect.h,
        DOCK_COVER_RADIUS,
        theme.cover_bg.with_alpha(theme.cover_bg.a * opacity),
    );
    let glyph = cover_rect.w * 0.42;
    icon(
        renderer,
        icons::ALBUM,
        Rect {
            x: cover_rect.x + (cover_rect.w - glyph) * 0.5,
            y: cover_rect.y + (cover_rect.h - glyph) * 0.5,
            w: glyph,
            h: glyph,
        },
        theme.muted.with_alpha(theme.muted.a * opacity),
    );
    if meta.w <= 0.0 {
        return;
    }
    let compact = model.layout.width <= DOCK_COMPACT_BREAKPOINT;
    let title_size = if compact { 13.0 } else { 15.0 };
    let title_height = if compact { 17.0 } else { 20.0 };
    let subtitle_height = 17.0;
    let total_height = title_height + 2.0 + subtitle_height;
    let top = meta.y + (meta.h - total_height) * 0.5;
    let ink = theme
        .text_secondary
        .with_alpha(theme.text_secondary.a * opacity);
    text(
        renderer,
        "Nada en reproducción",
        Rect {
            x: meta.x,
            y: top,
            w: meta.w,
            h: title_height,
        },
        title_size,
        Weight::Normal,
        Align::Left,
        ink,
    );
    text(
        renderer,
        "Elige una canción",
        Rect {
            x: meta.x,
            y: top + title_height + 2.0,
            w: meta.w,
            h: subtitle_height,
        },
        13.0,
        Weight::Normal,
        Align::Left,
        ink,
    );
}

fn button_hover(theme: &crate::theme::Theme) -> Color {
    if theme.dark {
        Color::rgb(173, 173, 173).with_alpha(0.065)
    } else {
        Color::rgb(92, 92, 92).with_alpha(0.065)
    }
}

fn draw_transport(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: DockGeometry,
    dock_accent: Color,
) {
    let theme = model.theme;
    let has_track = model.player.track_id.is_some();
    let base = transport_base(theme);
    draw_round_button(
        renderer,
        model,
        geometry.shuffle,
        ControlId::DockShuffle,
        icons::SHUFFLE,
        base,
        dock_accent,
        model.player.shuffle,
        true,
        16.0,
        true,
    );
    draw_round_button(
        renderer,
        model,
        geometry.previous,
        ControlId::DockPrevious,
        icons::PREVIOUS,
        theme.text,
        theme.text,
        false,
        has_track,
        18.0,
        false,
    );
    draw_round_button(
        renderer,
        model,
        geometry.next,
        ControlId::DockNext,
        icons::NEXT,
        theme.text,
        theme.text,
        false,
        has_track,
        18.0,
        false,
    );
    let repeat_active = model.player.loop_mode != ciacco_core::contracts::LoopMode::Off;
    let repeat_glyph = if model.player.loop_mode == ciacco_core::contracts::LoopMode::One {
        icons::REPEAT_ONE
    } else {
        icons::REPEAT
    };
    draw_round_button(
        renderer,
        model,
        geometry.repeat,
        ControlId::DockRepeat,
        repeat_glyph,
        base,
        dock_accent,
        repeat_active,
        true,
        16.0,
        true,
    );

    let play_hovered = has_track && model.hover == Some(ControlId::DockPlayPause);
    let play = geometry.play;
    let live = model.player.playing && theme.motion && !model.settings.lite_mode;
    if has_track {
        let bass = if live {
            (model.progress.meters.level_low.max(0.0) * 2.4).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let play_energy = if live {
            (model.progress.meters.level.max(0.0) * 2.6).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let halo_energy = bass * 0.65 + play_energy * 0.35;
        let halo_alpha = if theme.dark { 0.24 } else { 0.14 }
            + halo_energy * if theme.dark { 0.32 } else { 0.20 };
        let halo_diameter = 58.0 * (0.88 + halo_energy * 0.30);
        let halo_extent = halo_diameter * 1.35;
        let center_x = play.x + play.w * 0.5;
        let center_y = play.y + play.h * 0.5;
        renderer.draw_radial_glow(
            center_x - halo_extent * 0.5,
            center_y - halo_extent * 0.5,
            halo_extent,
            halo_extent,
            center_x,
            center_y,
            halo_extent * 0.5,
            halo_extent * 0.5,
            theme.accent.with_alpha(halo_alpha),
            theme.accent.with_alpha(0.0),
        );
    }
    let scale = if play_hovered { 1.06 } else { 1.0 };
    let draw_w = play.w * scale;
    let draw_x = play.x + (play.w - draw_w) * 0.5;
    let draw_y = play.y + (play.h - draw_w) * 0.5;
    let opacity = 1.0;
    let top = if play_hovered {
        theme.accent.lerp(Color::WHITE, 0.10)
    } else {
        theme.accent.lerp(Color::WHITE, 0.04)
    };
    let bottom = if play_hovered {
        theme.accent
    } else {
        theme.accent.lerp(Color::BLACK, 0.06)
    };
    renderer.draw_gradient_v(
        draw_x,
        draw_y,
        draw_w,
        draw_w,
        draw_w * 0.5,
        top.with_alpha(top.a * opacity),
        bottom.with_alpha(bottom.a * opacity),
    );
    border(
        renderer,
        Rect {
            x: draw_x,
            y: draw_y,
            w: draw_w,
            h: draw_w,
        },
        draw_w * 0.5,
        Color::WHITE.with_alpha(0.20 * opacity),
    );
    icon(
        renderer,
        if model.player.playing {
            icons::PAUSE
        } else {
            icons::PLAY
        },
        Rect {
            x: draw_x + (draw_w - 20.0) * 0.5,
            y: draw_y + (draw_w - 20.0) * 0.5,
            w: 20.0,
            h: 20.0,
        },
        theme.accent_text.with_alpha(theme.accent_text.a * opacity),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_round_button(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    control: ControlId,
    glyph: &str,
    base_color: Color,
    active_color: Color,
    active: bool,
    enabled: bool,
    icon_size: f32,
    underline: bool,
) {
    let theme = model.theme;
    let hovered = enabled && model.hover == Some(control);
    if hovered {
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            rect.w * 0.5,
            button_hover(theme),
        );
    }
    if underline && active {
        let live = model.player.playing && theme.motion && !model.settings.lite_mode;
        let meter = match control {
            ControlId::DockShuffle => model.progress.meters.level_high,
            ControlId::DockRepeat => model.progress.meters.level_mid,
            _ => 0.0,
        };
        let pulse = if live {
            (meter.max(0.0) * 2.4).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let width = 12.0 * (1.0 + pulse * 0.22);
        renderer.draw_rect(
            rect.x + (rect.w - width) * 0.5,
            rect.bottom() - 4.0,
            width,
            2.0,
            1.0,
            active_color.with_alpha(0.85 + pulse * 0.15),
        );
    }
    let color = if !enabled {
        base_color.with_alpha(base_color.a * 0.38)
    } else if active {
        active_color
    } else if hovered {
        theme.text
    } else {
        base_color
    };
    icon(
        renderer,
        glyph,
        Rect {
            x: rect.x + (rect.w - icon_size) * 0.5,
            y: rect.y + (rect.h - icon_size) * 0.5,
            w: icon_size,
            h: icon_size,
        },
        color,
    );
}

fn transport_base(theme: &crate::theme::Theme) -> Color {
    if theme.dark {
        Color::WHITE.with_alpha(0.72)
    } else {
        theme.text_secondary
    }
}

fn draw_seek(renderer: &mut Renderer, model: &ViewModel<'_>, slider: Rect, accent: Color) {
    let theme = model.theme;
    let row = model.layout.dock_seek;
    let has_track = model.player.track_id.is_some();
    let duration = model.player.duration_ms.max(model.progress.duration_ms);
    let position = if has_track {
        model.progress.position_ms
    } else {
        0
    };
    let ratio = if duration > 0 {
        (position as f32 / duration as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hovered = has_track && model.hover == Some(ControlId::DockSeek);
    text(
        renderer,
        &format_duration(position),
        Rect {
            x: row.x,
            y: row.y,
            w: 40.0,
            h: row.h,
        },
        12.0,
        if hovered {
            Weight::SemiBold
        } else {
            Weight::Normal
        },
        Align::Right,
        if hovered {
            accent
        } else {
            theme.text_secondary
        },
    );
    text(
        renderer,
        &format_duration(duration),
        Rect {
            x: row.right() - 40.0,
            y: row.y,
            w: 40.0,
            h: row.h,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.muted,
    );
    if slider.w <= 0.0 {
        return;
    }
    let mid = slider.y + slider.h * 0.5;
    let line_width: f32 = if hovered { 3.2 } else { 2.2 };
    let pad: f32 = ((line_width + 1.2) * 0.5).ceil().max(2.0);
    let run = (slider.w - 2.0 * pad).max(0.0);
    let start = slider.x + pad - line_width * 0.5;
    let track_width = run + line_width;
    renderer.draw_rect(
        start,
        mid - line_width * 0.5,
        track_width,
        line_width,
        line_width * 0.5,
        theme.active,
    );
    let live = model.player.playing
        && theme.motion
        && !model.settings.lite_mode
        && model.progress.meters.level > 0.001;
    let span = run * ratio;
    let wave = has_track && live && span > 0.0;
    if ratio > 0.0 && !wave {
        renderer.draw_rect(
            start,
            mid - line_width * 0.5,
            run * ratio + line_width,
            line_width,
            line_width * 0.5,
            accent,
        );
    }
    if wave {
        let level = (model.progress.meters.level * 2.2).clamp(0.0, 1.0);
        let amplitude = 1.5 + level * 3.2;
        let stride = (span / 28.0).max(3.0);
        let count = (span / stride).floor() as usize;
        let phase = (model.progress.position_ms as f32 * 0.0046).rem_euclid(std::f32::consts::TAU);
        let stroke = line_width + 0.4;
        for index in 0..=count {
            let distance = (index as f32 * stride).min(span);
            let taper = (distance.min(span - distance) / 14.0).clamp(0.0, 1.0);
            let ripple =
                1.0 + 0.20 * level * (distance / 52.8 * std::f32::consts::TAU - phase * 1.55).sin();
            let offset = (distance / 24.0 * std::f32::consts::TAU - phase).sin()
                * amplitude
                * taper
                * ripple;
            renderer.draw_rect(
                start + distance - stride.min(stroke) * 0.5,
                mid + offset - stroke * 0.5,
                stride.clamp(1.5, 4.0),
                stroke,
                stroke * 0.5,
                accent,
            );
        }
    }
    let thumb_radius = if hovered { 4.4 } else { 3.2 };
    let thumb_x = (slider.x + pad + run * ratio).clamp(
        slider.x + thumb_radius + 1.0,
        slider.right() - thumb_radius - 1.0,
    );
    if hovered {
        let halo = thumb_radius * 2.0 + 6.0;
        renderer.draw_rect(
            thumb_x - halo * 0.5,
            mid - halo * 0.5,
            halo,
            halo,
            halo * 0.5,
            accent.with_alpha(0.24),
        );
    }
    if has_track && (hovered || ratio > 0.0) {
        let diameter = thumb_radius * 2.0;
        renderer.draw_rect(
            thumb_x - thumb_radius,
            mid - thumb_radius,
            diameter,
            diameter,
            thumb_radius,
            accent,
        );
    }
}

fn draw_actions(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: DockGeometry,
    accent: Color,
) {
    let theme = model.theme;
    let base = transport_base(theme);
    let sleep_active = model.player.sleep_timer_mode != ciacco_core::contracts::SleepTimerMode::Off;
    let eq_active =
        model.ui.route == crate::state::Route::Settings && model.ui.settings_section == 3;
    let items = [
        (geometry.sleep, ControlId::DockSleep, "timer", sleep_active),
        (
            geometry.equalizer,
            ControlId::DockEqualizer,
            "eq",
            eq_active,
        ),
        (
            geometry.queue,
            ControlId::DockQueue,
            "queue",
            model.ui.queue_open,
        ),
        (
            geometry.ambient,
            ControlId::DockAmbient,
            "moon",
            model.settings.ambient_mode,
        ),
    ];
    for (rect, control, glyph, active) in items {
        let hovered = model.hover == Some(control);
        if hovered {
            renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 8.0, button_hover(theme));
        }
        let size = 17.0;
        icon(
            renderer,
            glyph,
            Rect {
                x: rect.x + (rect.w - size) * 0.5,
                y: rect.y + (rect.h - size) * 0.5,
                w: size,
                h: size,
            },
            if active {
                accent
            } else if hovered {
                theme.text
            } else {
                base
            },
        );
    }
}

fn draw_volume(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: DockGeometry,
    accent: Color,
) {
    let theme = model.theme;
    let volume = model.player.volume.clamp(0.0, 1.0);
    let enabled = !model.settings.ambient_mode;
    let icon_rect = geometry.volume_icon;
    let hovered = enabled && model.hover == Some(ControlId::DockMute);
    if hovered {
        renderer.draw_rect(
            icon_rect.x,
            icon_rect.y,
            icon_rect.w,
            icon_rect.h,
            8.0,
            button_hover(theme),
        );
    }
    let base = transport_base(theme);
    let glyph = if volume <= 0.001 {
        icons::MUTE
    } else if volume < 0.5 {
        "volume-low"
    } else {
        icons::VOLUME
    };
    let icon_color = if !enabled {
        base.with_alpha(base.a * 0.38)
    } else if hovered {
        theme.text
    } else {
        base
    };
    let glyph_size = 17.0;
    icon(
        renderer,
        glyph,
        Rect {
            x: icon_rect.x + (icon_rect.w - glyph_size) * 0.5,
            y: icon_rect.y + (icon_rect.h - glyph_size) * 0.5,
            w: glyph_size,
            h: glyph_size,
        },
        icon_color,
    );

    let slider = geometry.volume_slider;
    if slider.w <= 0.0 {
        return;
    }
    let slider_hovered = enabled && model.hover == Some(ControlId::DockVolume);
    let line_width: f32 = if slider_hovered { 5.0 } else { 4.0 };
    let pad: f32 = ((line_width + 1.2) * 0.5).ceil().max(2.0);
    let run = (slider.w - 2.0 * pad).max(0.0);
    let start = slider.x + pad - line_width * 0.5;
    let mid = slider.y + slider.h * 0.5;
    renderer.draw_rect(
        start,
        mid - line_width * 0.5,
        run + line_width,
        line_width,
        line_width * 0.5,
        theme.active,
    );
    if volume > 0.0 {
        renderer.draw_rect(
            start,
            mid - line_width * 0.5,
            run * volume + line_width,
            line_width,
            line_width * 0.5,
            if enabled { accent } else { theme.faint },
        );
    }
    if enabled && slider_hovered {
        let thumb_radius = 4.4;
        let thumb_x = (slider.x + pad + run * volume).clamp(
            slider.x + thumb_radius + 1.0,
            (slider.right() - thumb_radius - 1.0).max(slider.x + thumb_radius + 1.0),
        );
        let halo = thumb_radius * 2.0 + 6.0;
        renderer.draw_rect(
            thumb_x - halo * 0.5,
            mid - halo * 0.5,
            halo,
            halo,
            halo * 0.5,
            accent.with_alpha(0.24),
        );
        renderer.draw_rect(
            thumb_x - thumb_radius,
            mid - thumb_radius,
            thumb_radius * 2.0,
            thumb_radius * 2.0,
            thumb_radius,
            accent,
        );
    }
}

fn current_track(library: &LibraryData, track_id: Option<i64>) -> Option<&crate::state::TrackRow> {
    let track_id = track_id?;
    library.tracks.iter().find(|row| row.track.id == track_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_metadata_uses_free_heart_space_without_overlapping_seek() {
        for width in [960.0, 1080.0, 1081.0, 1280.0] {
            let layout = ShellLayout::compute(width, 620.0, false, false);
            let (cover, meta) = idle_geometry(layout);
            assert_eq!(cover.w, 52.0);
            assert!(cover.right() + 8.0 <= meta.x);
            assert!(meta.w >= 138.0 && meta.right() < layout.dock_seek.x);
        }
    }

    #[test]
    fn dock_track_targets_follow_layout_and_exclude_time_labels() {
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            let layout = ShellLayout::compute(width, height, false, false);
            let dock = DockGeometry::for_layout(layout);
            for (rect, action) in [
                (layout.dock_cover, ControlId::DockCover),
                (dock.seek, ControlId::DockSeek),
                (dock.heart, ControlId::DockHeart),
            ] {
                let x = rect.x + rect.w * 0.5;
                let y = rect.y + rect.h * 0.5;
                assert_eq!(hit_test_layout(layout, true, x, y), Some(action));
                assert_eq!(hit_test_layout(layout, false, x, y), None);
            }
            for x in [dock.seek.x - 10.0, dock.seek.right() + 10.0] {
                assert_eq!(hit_test_layout(layout, true, x, dock.seek.y + 10.0), None);
            }
            for (rect, action) in [
                (dock.sleep, ControlId::DockSleep),
                (dock.equalizer, ControlId::DockEqualizer),
                (dock.queue, ControlId::DockQueue),
                (dock.ambient, ControlId::DockAmbient),
                (dock.volume_icon, ControlId::DockMute),
                (dock.volume_slider, ControlId::DockVolume),
            ] {
                assert_eq!(
                    hit_test_layout(layout, true, rect.x + rect.w / 2.0, rect.y + rect.h / 2.0),
                    Some(action)
                );
            }
        }
    }

    #[test]
    fn ambient_mode_blocks_volume_targets_but_keeps_actions() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let dock = DockGeometry::for_layout(layout);
        for (rect, expected) in [
            (dock.volume_icon, None),
            (dock.volume_slider, None),
            (dock.ambient, Some(ControlId::DockAmbient)),
        ] {
            assert_eq!(
                hit_test_geometry(
                    layout,
                    true,
                    false,
                    dock,
                    rect.x + rect.w / 2.0,
                    rect.y + rect.h / 2.0,
                ),
                expected
            );
        }
    }
}
