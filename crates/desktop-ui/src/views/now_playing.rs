use ciacco_core::contracts::{LoopMode, SleepTimerMode};

use crate::gfx::{Align, Color, FontFace, Renderer, Weight};
use crate::layout::{Rect, ShellLayout};
use crate::theme::{hsl_color, raster_pixels, readable_ink, vivid_accent, RADIUS_MD, RADIUS_SM};

use super::common::{
    border, format_duration, icon, icon_stroked, text, text_centered, text_centered_tracked,
    text_face, text_face_centered, text_face_tracked,
};
use super::{icons, ControlId, CoverLookup, ViewModel};

pub const TABS: [&str; 3] = ["Letra", "Cola", "Artista"];
const TAB_WIDTHS: [f32; 3] = [50.0, 48.0, 58.0];
const TAB_GAP: f32 = 2.0;
const TAB_HEIGHT: f32 = 34.0;
const META_HEIGHT: f32 = 89.0;
const CONTROLS_HEIGHT: f32 = 135.0;
const QUEUE_ROW_HEIGHT: f32 = 50.0;
const QUEUE_ROW_SPACING: f32 = 2.0;
const QUEUE_ROW_PITCH: f32 = QUEUE_ROW_HEIGHT + QUEUE_ROW_SPACING;
const REACTION_BUTTON: f32 = 36.0;
const REACTION_WIDTH: f32 = 80.0;
const REACTION_HEIGHT: f32 = 40.0;
const REACTION_INSET: f32 = 4.0;
const ICON_BUTTON_STROKE: f32 = 2.15;
const NP_COVER_RADIUS: f32 = 14.0;
const QUEUE_COVER_RADIUS: f32 = 8.0;
const PLAY_SIZE: f32 = 64.0;
const TRANSPORT_BUTTON: f32 = 44.0;
const SHUFFLE_OFFSET: f32 = 126.0;
const STEP_OFFSET: f32 = 68.0;
const ACTION_BUTTON: f32 = 36.0;
const ACTION_ROW_WIDTH: f32 = 254.0;
const ACTION_ICON_SIZE: f32 = 17.0;
const LYRICS_INSET: f32 = 24.0;
const LYRICS_TOP_OFFSET: f32 = 46.0;
const LYRICS_WEIGHT: Weight = Weight::Numeric(650);
const LYRICS_TRACKING: f32 = -0.55;
// QML places the focused delegate at `focusBand - height * .13`. DirectWrite
// paints the first baseline a few DIPs below that box, so compensate the ink
// only at draw time and keep lens distances anchored to the QML layout.
const LYRICS_DRAW_OFFSET: f32 = 4.6;
// QML's `lineHeight: 1.3` only shapes the unbroken fallback. Wrapped rows take
// the font's natural line box (~1.35 em), which also drives the row pitch.
const LYRICS_LINE_FACTOR: f32 = 1.35;
// QML stacks the 35 dp title line, a 6 dp gap, the 20 dp artist row and its
// 6 dp gap before the album row. DirectWrite paints the smaller ink higher in
// its boxes, so the visible rows need these measured offsets to line up.
const ARTIST_ROW_OFFSET: f32 = 45.4;
const ALBUM_ROW_OFFSET: f32 = 70.6;

pub struct NowGeometry {
    pub body: Rect,
    pub hero: Rect,
    pub pane: Rect,
    pub cover: Rect,
    pub rest_gain: f32,
    pub meta: Rect,
    pub title: Rect,
    pub shuffle: Rect,
    pub previous: Rect,
    pub play: Rect,
    pub next: Rect,
    pub repeat: Rect,
    pub seek: Rect,
    pub settings_button: Rect,
    pub volume_slider: Rect,
    pub volume_icon: Rect,
    pub controls: Rect,
    pub sleep_button: Rect,
    pub ambient_button: Rect,
    pub tabs: Rect,
    pub queue_button: Rect,
    pub tab_rects: [Rect; 3],
    pub panel: Rect,
    pub lyrics: Rect,
    pub queue_list: Rect,
    pub empty_back: Rect,
}

fn centered_rect(center_x: f32, center_y: f32, size: f32) -> Rect {
    Rect {
        x: center_x - size * 0.5,
        y: center_y - size * 0.5,
        w: size,
        h: size,
    }
}

pub fn geometry(layout: ShellLayout) -> NowGeometry {
    let width = layout.width;
    let height = layout.height;
    let body_top = layout.titlebar.h.max(46.0) + 4.0;
    let body_bottom = (height - 28.0).max(body_top + 200.0);
    let gutter = (width * 0.04).clamp(28.0, 72.0);
    let gap = gutter.max(32.0);
    let inset = (width * 0.025).clamp(20.0, 40.0);
    let body = Rect {
        x: gutter,
        y: body_top,
        w: (width - gutter * 2.0).max(520.0),
        h: (body_bottom - body_top).max(200.0),
    };
    let hero_width = ((body.w - gap) / 2.1).max(260.0);
    let hero = Rect {
        x: body.x,
        y: body.y,
        w: hero_width,
        h: body.h,
    };
    let pane_x = hero.right() + gap + inset + 1.0;
    let pane = Rect {
        x: pane_x,
        y: body.y,
        w: (body.right() - pane_x).max(180.0),
        h: body.h,
    };

    let cover_size = (492.0_f32)
        .min(hero.w - 28.0)
        .min(body.h - 304.0)
        .min(height * 0.47)
        .max(128.0)
        .floor();
    let rest_gain = (hero.w - 28.0 - cover_size)
        .min(cover_size * 0.18)
        .clamp(0.0, 68.0);
    let inner_width = cover_size.max(288.0).min(hero.w);
    let content_height = cover_size + 12.0 + 14.0 + META_HEIGHT + 14.0 + CONTROLS_HEIGHT;
    let cover_y = hero.y + (hero.h - content_height).max(8.0).max(0.0) * 0.5;
    let cover = Rect {
        x: hero.x + (hero.w - cover_size) * 0.5,
        y: cover_y,
        w: cover_size,
        h: cover_size,
    };
    let meta = Rect {
        x: cover.x,
        y: cover.bottom() + 26.0,
        w: cover.w,
        h: META_HEIGHT,
    };
    let title = Rect {
        x: meta.x,
        y: meta.y,
        w: (meta.w - REACTION_WIDTH - 16.0).max(80.0),
        h: 38.0,
    };
    let controls_y = meta.bottom() + 14.0;
    let controls_width = inner_width.min(360.0);
    let controls = Rect {
        x: meta.x + (meta.w - controls_width) * 0.5,
        y: controls_y,
        w: controls_width,
        h: CONTROLS_HEIGHT,
    };
    let control_center_x = controls.x + controls.w * 0.5;
    let transport_y = controls_y + PLAY_SIZE * 0.5;
    let play = centered_rect(control_center_x, transport_y, PLAY_SIZE);
    let shuffle = centered_rect(
        control_center_x - SHUFFLE_OFFSET,
        transport_y,
        TRANSPORT_BUTTON,
    );
    let previous = centered_rect(
        control_center_x - STEP_OFFSET,
        transport_y,
        TRANSPORT_BUTTON,
    );
    let next = centered_rect(
        control_center_x + STEP_OFFSET,
        transport_y,
        TRANSPORT_BUTTON,
    );
    let repeat = centered_rect(
        control_center_x + SHUFFLE_OFFSET,
        transport_y,
        TRANSPORT_BUTTON,
    );
    let seek = Rect {
        x: controls.x + 50.0,
        y: controls_y + 66.0,
        w: (controls.w - 100.0).max(80.0),
        h: 20.0,
    };
    let action_row_x = controls.x + (controls.w - ACTION_ROW_WIDTH) * 0.5;
    let action_y = controls_y + 99.0;
    let sleep_button = Rect {
        x: action_row_x,
        y: action_y,
        w: ACTION_BUTTON,
        h: ACTION_BUTTON,
    };
    let settings_button = Rect {
        x: action_row_x + ACTION_BUTTON + 6.0,
        y: action_y,
        w: ACTION_BUTTON,
        h: ACTION_BUTTON,
    };
    let ambient_button = Rect {
        x: settings_button.right() + 6.0,
        y: action_y,
        w: ACTION_BUTTON,
        h: ACTION_BUTTON,
    };
    let volume_group_x = ambient_button.right() + 6.0;
    let volume_icon = Rect {
        x: volume_group_x,
        y: action_y,
        w: ACTION_BUTTON,
        h: ACTION_BUTTON,
    };
    let volume_slider = Rect {
        x: volume_icon.right() + 8.0,
        y: action_y + 8.0,
        w: 84.0,
        h: 20.0,
    };

    let tabs = Rect {
        x: pane.x + 13.0,
        y: pane.y,
        w: 0.0,
        h: TAB_HEIGHT,
    };
    let mut cursor = tabs.x;
    let mut tab_rects = [Rect::EMPTY; 3];
    for (index, width) in TAB_WIDTHS.into_iter().enumerate() {
        tab_rects[index] = Rect {
            x: cursor,
            y: tabs.y,
            w: width,
            h: TAB_HEIGHT,
        };
        cursor += width + TAB_GAP;
    }
    let tabs = Rect {
        w: (cursor - TAB_GAP - tabs.x).max(0.0),
        ..tabs
    };
    let queue_button = Rect {
        x: pane.right() - 15.0 - 30.0,
        y: pane.y + (TAB_HEIGHT - 30.0) * 0.5,
        w: 30.0,
        h: 30.0,
    };
    let panel = Rect {
        x: pane.x,
        y: tabs.bottom(),
        w: pane.w,
        h: (pane.bottom() - tabs.bottom()).max(0.0),
    };
    let lyrics = Rect {
        x: pane.x,
        y: panel.y + LYRICS_TOP_OFFSET,
        w: pane.w,
        h: (panel.h - LYRICS_TOP_OFFSET).max(60.0),
    };
    let queue_list = Rect {
        x: pane.x,
        y: panel.y + 12.0,
        w: pane.w.max(80.0),
        h: (panel.h - 12.0).max(60.0),
    };
    let empty_back = Rect {
        x: width * 0.5 - 66.0,
        y: height * 0.5 + 34.0,
        w: 132.0,
        h: 40.0,
    };

    NowGeometry {
        body,
        hero,
        pane,
        cover,
        rest_gain,
        meta,
        title,
        shuffle,
        previous,
        play,
        next,
        repeat,
        seek,
        settings_button,
        volume_slider,
        volume_icon,
        controls,
        sleep_button,
        ambient_button,
        tabs,
        queue_button,
        tab_rects,
        panel,
        lyrics,
        queue_list,
        empty_back,
    }
}

fn quiet_cover(geometry: &NowGeometry, quiet: f32) -> Rect {
    let quiet = quiet.clamp(0.0, 1.0);
    let gain = geometry.rest_gain * quiet;
    Rect {
        x: geometry.cover.x - gain * 0.5,
        y: geometry.cover.y + quiet * 3.0,
        w: geometry.cover.w + gain,
        h: geometry.cover.h + gain,
    }
}

fn quiet_meta(geometry: &NowGeometry, quiet: f32) -> Rect {
    Rect {
        y: geometry.meta.y + quiet.clamp(0.0, 1.0) * (geometry.rest_gain + 3.0),
        ..geometry.meta
    }
}

fn control_opacity(quiet: f32) -> f32 {
    (1.0 - 1.75 * quiet.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

fn lyric_line_height(font_size: f32) -> f32 {
    font_size * LYRICS_LINE_FACTOR
}

fn display_title<'a>(model: &'a ViewModel<'_>) -> &'a str {
    let title = model.player.title.trim();
    if title.is_empty() {
        "Sin título"
    } else {
        title
    }
}

fn estimated_text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|ch| lyric_char_width(ch, size) * 0.95)
        .sum()
}

fn fit_text(text: &str, size: f32, max_width: f32) -> String {
    if max_width <= 0.0 || estimated_text_width(text, size) <= max_width {
        return text.to_owned();
    }
    let ellipsis = '…';
    let mut remaining = max_width - lyric_char_width(ellipsis, size) * 0.95;
    let mut fitted = String::new();
    for ch in text.chars() {
        let advance = lyric_char_width(ch, size) * 0.95;
        if advance > remaining {
            break;
        }
        fitted.push(ch);
        remaining -= advance;
    }
    while fitted.ends_with(' ') {
        fitted.pop();
    }
    fitted.push(ellipsis);
    fitted
}

/// Segoe UI Variable advance estimate for the title line. Drawing replaces it
/// with DirectWrite's measured advance; hit testing uses this tighter estimate
/// so the reaction capsule is reachable without a renderer reference.
fn estimated_title_width(text: &str) -> f32 {
    let width: f32 = text
        .chars()
        .map(|ch| match ch {
            ' ' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' => 0.28,
            'i' | 'l' | 'I' | 'j' => 0.24,
            'f' | 't' | 'r' => 0.35,
            'm' | 'w' | 'M' | 'W' => 0.84,
            '0'..='9' => 0.57,
            'A'..='Z' => 0.64,
            _ => 0.52,
        })
        .sum();
    (width * 29.0 - text.chars().count() as f32 * 0.12).max(0.0)
}

/// Qt lays the local reaction capsule out after the measured title advance:
/// 36 dp heart + 36 dp exclusion + 8 dp gutter inside one 80 × 40 glass pill.
fn reaction_geometry(meta: Rect, title_width: f32) -> (Rect, Rect, Rect) {
    let width = REACTION_WIDTH.min(meta.w).max(0.0);
    let x = (meta.x + title_width.ceil() + 14.0)
        .min((meta.right() - width).max(meta.x))
        .max(meta.x);
    let capsule = Rect {
        x,
        y: meta.y,
        w: width,
        h: REACTION_HEIGHT,
    };
    let button_y = capsule.y + (capsule.h - REACTION_BUTTON) * 0.5;
    let heart = Rect {
        x: capsule.x + REACTION_INSET,
        y: button_y,
        w: REACTION_BUTTON,
        h: REACTION_BUTTON,
    };
    let dislike = Rect {
        x: capsule.right() - REACTION_INSET - REACTION_BUTTON,
        y: button_y,
        w: REACTION_BUTTON,
        h: REACTION_BUTTON,
    };
    (capsule, heart, dislike)
}

fn rgb_hue_saturation(color: Color) -> Option<(f32, f32, f32)> {
    let max = color.r.max(color.g).max(color.b);
    let min = color.r.min(color.g).min(color.b);
    let delta = max - min;
    if !delta.is_finite() || delta < 0.025 {
        return None;
    }
    let lightness = (max + min) * 0.5;
    let denominator = 1.0 - (2.0 * lightness - 1.0).abs();
    if denominator <= 0.001 {
        return None;
    }
    let saturation = (delta / denominator).clamp(0.0, 1.0);
    let sector = if (max - color.r).abs() < f32::EPSILON {
        ((color.g - color.b) / delta).rem_euclid(6.0)
    } else if (max - color.g).abs() < f32::EPSILON {
        (color.b - color.r) / delta + 2.0
    } else {
        (color.r - color.g) / delta + 4.0
    };
    Some(((sector / 6.0).rem_euclid(1.0), saturation, lightness))
}

fn backdrop_field_colors(theme: &crate::theme::Theme) -> Option<(Color, Color)> {
    let (hue, saturation, lightness) = rgb_hue_saturation(theme.accent)?;
    if theme.dark {
        Some((
            hsl_color(
                (hue + 0.0038).rem_euclid(1.0),
                (saturation * 1.924).clamp(0.58, 0.92),
                (lightness * 0.70 + 0.0225).clamp(0.22, 0.38),
            ),
            hsl_color(
                (hue + 0.0053).rem_euclid(1.0),
                (saturation * 1.779).clamp(0.52, 0.90),
                (lightness + 0.0215).clamp(0.24, 0.46),
            ),
        ))
    } else {
        Some((
            hsl_color(
                (hue - 0.023).rem_euclid(1.0),
                (saturation * 1.967).clamp(0.62, 0.94),
                (lightness * 0.70 + 0.075).clamp(0.24, 0.42),
            ),
            hsl_color(
                (hue - 0.028).rem_euclid(1.0),
                (saturation * 1.595).clamp(0.42, 0.76),
                (lightness + 0.0135).clamp(0.24, 0.42),
            ),
        ))
    }
}

fn backdrop_bloom_color(theme: &crate::theme::Theme) -> Option<Color> {
    let (hue, saturation, _) = rgb_hue_saturation(theme.accent)?;
    if theme.dark {
        Some(hsl_color(
            (hue - 0.021).rem_euclid(1.0),
            (saturation * 1.585).clamp(0.52, 0.82),
            0.451,
        ))
    } else {
        Some(hsl_color(
            (hue + 0.0177).rem_euclid(1.0),
            (saturation * 1.14).clamp(0.36, 0.68),
            0.504,
        ))
    }
}

fn secondary_ink(theme: &crate::theme::Theme) -> Color {
    if theme.dark {
        Color::WHITE.with_alpha(0.72)
    } else {
        theme.text_secondary
    }
}

fn detail_ink(theme: &crate::theme::Theme) -> Color {
    if theme.dark {
        Color::WHITE.with_alpha(0.58)
    } else {
        theme.text_secondary
    }
}

fn queue_remaining(model: &ViewModel<'_>) -> usize {
    model
        .queue
        .len()
        .saturating_sub(model.player.queue_index.saturating_add(1))
}

pub fn queue_scroll_max(model: &ViewModel<'_>) -> f32 {
    let geometry = geometry(model.layout);
    let remaining = queue_remaining(model);
    let content_height = if remaining == 0 {
        0.0
    } else {
        remaining as f32 * QUEUE_ROW_PITCH - QUEUE_ROW_SPACING
    };
    let list_height = (content_height - geometry.queue_list.h).max(0.0);
    if model.layout.now_playing && model.now_tab == 1 {
        list_height
    } else {
        0.0
    }
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    let geometry = geometry(model.layout);
    let quiet = model.now_quiet.clamp(0.0, 1.0);
    let cover = quiet_cover(&geometry, quiet);
    let meta = quiet_meta(&geometry, quiet);
    let controls_live = control_opacity(quiet) > 0.18;
    if model.player.track_id.is_none() {
        return geometry
            .empty_back
            .contains(x, y)
            .then_some(ControlId::NowBack);
    }
    for (index, rect) in geometry.tab_rects.into_iter().enumerate() {
        if rect.contains(x, y) {
            return Some(ControlId::NowTab(index));
        }
    }
    if model.now_tab == 1 && geometry.queue_button.contains(x, y) {
        return Some(ControlId::NowQueue);
    }
    if model.player.track_id.is_some() {
        let (_, heart, dislike) =
            reaction_geometry(meta, estimated_title_width(display_title(model)));
        if heart.contains(x, y) {
            return Some(ControlId::NowHeart);
        }
        if dislike.contains(x, y) {
            return Some(ControlId::NowDislike);
        }
    }
    if cover.contains(x, y) {
        return Some(ControlId::NowPlayPause);
    }
    if controls_live {
        if geometry.settings_button.contains(x, y) {
            return Some(ControlId::DockEqualizer);
        }
        if geometry.sleep_button.contains(x, y) {
            return Some(ControlId::DockSleep);
        }
        if geometry.ambient_button.contains(x, y) {
            return Some(ControlId::DockAmbient);
        }
        for (rect, control) in [
            (geometry.play, ControlId::NowPlayPause),
            (geometry.shuffle, ControlId::NowShuffle),
            (geometry.previous, ControlId::NowPrevious),
            (geometry.next, ControlId::NowNext),
            (geometry.repeat, ControlId::NowRepeat),
            (geometry.seek, ControlId::NowSeek),
            (geometry.volume_slider, ControlId::NowVolume),
            (geometry.volume_icon, ControlId::NowMute),
        ] {
            if rect.contains(x, y) {
                return Some(control);
            }
        }
    }
    if model.now_tab == 1 {
        let list = geometry.queue_list;
        if list.contains(x, y) {
            let local_y = y - list.y + model.scroll.queue;
            let visible_index = (local_y / QUEUE_ROW_PITCH).floor().max(0.0) as usize;
            let row_offset = local_y - visible_index as f32 * QUEUE_ROW_PITCH;
            let queue_index = model.player.queue_index.saturating_add(1 + visible_index);
            if queue_index < model.queue.len() && row_offset < QUEUE_ROW_HEIGHT {
                return Some(ControlId::QueueRow(queue_index));
            }
        }
    }
    None
}

fn draw_backdrop(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let layout = model.layout;
    let theme = model.theme;
    let width = layout.width;
    let height = layout.height;
    renderer.draw_gradient_v(0.0, 0.0, width, height, 0.0, theme.bg, theme.bg);

    let has_color = model.player.track_id.is_some() && rgb_hue_saturation(theme.accent).is_some();
    let wash_a = if has_color {
        theme.accent
    } else {
        theme.ambient
    };
    let wash_b = theme.accent;
    let alpha_a = if has_color {
        if theme.dark {
            0.689
        } else {
            0.652
        }
    } else if theme.dark {
        0.24
    } else {
        0.35
    };
    let alpha_b = if has_color {
        if theme.dark {
            0.341
        } else {
            0.669
        }
    } else if theme.dark {
        0.12
    } else {
        0.10
    };
    renderer.draw_radial_glow(
        0.0,
        0.0,
        width,
        height,
        width * 0.20,
        height * 0.20,
        width * 0.75,
        height * 0.90,
        wash_a.with_alpha(alpha_a),
        wash_a.with_alpha(0.0),
    );
    renderer.draw_radial_glow(
        0.0,
        0.0,
        width,
        height,
        width * 0.86,
        height * 0.78,
        width * 0.64,
        height * 0.80,
        wash_b.with_alpha(alpha_b),
        wash_b.with_alpha(0.0),
    );
    if !theme.dark {
        let white = Color::WHITE;
        renderer.draw_radial_glow(
            0.0,
            0.0,
            width,
            height,
            width * 0.52,
            height * 0.42,
            width * 0.50,
            height * 0.50,
            white.with_alpha(if has_color { 0.366 } else { 0.70 }),
            white.with_alpha(0.0),
        );
    }
    if has_color {
        if let Some((top, bottom)) = backdrop_field_colors(theme) {
            let opacity = if theme.dark { 0.739 } else { 0.610 };
            renderer.draw_gradient_v(
                0.0,
                0.0,
                width,
                height,
                0.0,
                top.with_alpha(opacity),
                bottom.with_alpha(opacity),
            );
        }
    }

    // One four-stop brush keeps Qt's 42–62 % plateau seamless at every DPI.
    renderer.draw_gradient_v_stops(
        0.0,
        0.0,
        width,
        height,
        0.0,
        &[
            (0.0, theme.np_scrim_top),
            (0.42, theme.np_scrim_mid),
            (0.62, theme.np_scrim_mid),
            (1.0, theme.np_scrim_bot),
        ],
    );

    // Horizontal edge vignette: Qt spans 0–16 % on the left and 78–100 % on
    // the right, independently of height.
    let edge = theme.np_scrim_edge;
    let edge_clear = edge.with_alpha(0.0);
    renderer.draw_gradient_h(0.0, 0.0, width * 0.16, height, 0.0, edge, edge_clear);
    renderer.draw_gradient_h(
        width * 0.78,
        0.0,
        width * 0.22,
        height,
        0.0,
        edge_clear,
        edge,
    );
    if has_color {
        if let Some(bloom) = backdrop_bloom_color(theme) {
            let blooms: &[(f32, f32, f32, f32, f32, f32)] = if theme.dark {
                &[
                    (0.7721, 0.8087, 0.4673, 0.7821, 0.6683, 1.9973),
                    (0.1744, 1.0200, 0.2859, 0.9297, 0.1594, 0.7145),
                    (0.5177, 0.2896, 0.4387, 0.7841, 0.6187, 1.5062),
                ]
            } else {
                &[
                    (0.4105, 0.1761, 0.5190, 0.5797, 0.3213, 1.2658),
                    (0.6458, 0.7659, 0.9962, 0.7343, 0.0642, 0.6222),
                ]
            };
            for &(cx, cy, rx, ry, alpha, power) in blooms {
                renderer.draw_radial_bloom(
                    0.0,
                    0.0,
                    width,
                    height,
                    width * cx,
                    height * cy,
                    width * rx,
                    height * ry,
                    bloom.with_alpha(alpha),
                    power,
                );
            }
        }
    }
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let layout = model.layout;
    let geometry = geometry(layout);

    let started = std::time::Instant::now();
    let backdrop_key = backdrop_layer_key(model);
    if !renderer.draw_layer("np_backdrop", backdrop_key, 1.0) {
        draw_backdrop(renderer, model);
    }
    crate::profile::add(crate::profile::BACKDROP, started.elapsed());
    if let Some(effect) = model.effect {
        let started = std::time::Instant::now();
        renderer.draw_effect(
            effect.kind,
            effect.rect.x,
            effect.rect.y,
            effect.rect.w,
            effect.rect.h,
            1.0,
        );
        crate::profile::add(crate::profile::EFFECT_DRAW, started.elapsed());
    }

    if model.player.track_id.is_none() {
        draw_empty(renderer, model, &geometry);
        return;
    }
    let started = std::time::Instant::now();
    draw_left(renderer, model, &geometry, covers);
    crate::profile::add(crate::profile::LEFT, started.elapsed());
    let started = std::time::Instant::now();
    draw_tabs(renderer, model, &geometry);
    crate::profile::add(crate::profile::TABS, started.elapsed());
    let started = std::time::Instant::now();
    match model.now_tab {
        1 => draw_queue_tab(renderer, model, &geometry, covers),
        2 => draw_artist_tab(renderer, model, &geometry, covers),
        _ => draw_lyrics(renderer, model, &geometry),
    }
    let tag = match model.now_tab {
        1 => crate::profile::QUEUE_TAB,
        2 => crate::profile::ARTIST_TAB,
        _ => crate::profile::LYRICS,
    };
    crate::profile::add(tag, started.elapsed());
}

fn draw_empty(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    let theme = model.theme;
    let center_x = model.layout.width * 0.5;
    let center_y = model.layout.height * 0.5 - 40.0;
    icon(
        renderer,
        icons::ALBUM,
        centered_rect(center_x, center_y - 52.0, 58.0),
        theme.muted,
    );
    text(
        renderer,
        "No se está reproduciendo nada",
        Rect {
            x: center_x - 220.0,
            y: center_y + 8.0,
            w: 440.0,
            h: 34.0,
        },
        24.0,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
    let hovered = model.hover == Some(ControlId::NowBack);
    renderer.draw_rect(
        geometry.empty_back.x,
        geometry.empty_back.y,
        geometry.empty_back.w,
        geometry.empty_back.h,
        RADIUS_MD,
        if hovered {
            theme.glass_card_hover
        } else {
            theme.glass_card
        },
    );
    text_centered(
        renderer,
        "Volver",
        geometry.empty_back,
        14.0,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
}

fn current_track_row<'a>(model: &'a ViewModel<'_>) -> Option<&'a crate::state::TrackRow> {
    let track_id = model.player.track_id?;
    model
        .library
        .tracks
        .iter()
        .find(|row| row.track.id == track_id)
}

fn quality_label(model: &ViewModel<'_>) -> String {
    let Some(row) = current_track_row(model) else {
        return if model.player.lossless {
            "Audio sin pérdida".into()
        } else {
            "Audio local".into()
        };
    };
    let codec = match row.track.mime_type.to_ascii_lowercase().as_str() {
        "audio/flac" | "audio/x-flac" => "FLAC",
        "audio/wav" | "audio/x-wav" => "WAV",
        "audio/mpeg" => "MP3",
        "audio/ogg" | "audio/opus" => "OGG",
        "audio/mp4" | "audio/x-m4a" => "M4A",
        _ if row.track.lossless => "Sin pérdida",
        _ => "Audio",
    };
    let mut parts = vec![codec.to_owned()];
    if row.track.sample_rate > 0 {
        parts.push(format!("{:.1} kHz", row.track.sample_rate as f32 / 1000.0));
    }
    if row.track.bit_rate > 0 {
        parts.push(format!("{} kbps", row.track.bit_rate));
    }
    parts.join(" · ")
}

fn draw_cover_shadow(renderer: &mut Renderer, theme: &crate::theme::Theme, cover: Rect) {
    // Qt's SoftShadow offsets the silhouette by 22 dp and blurs it with a
    // roughly 4 dp Gaussian sigma. Nested alpha shells reproduce that normal
    // CDF edge without allocating or blurring a texture every frame.
    let shadow = theme.shadow;
    let shifted_y = cover.y + 22.0;
    let sigma = 5.2_f32;
    let expansions = [
        18.0, 15.0, 13.0, 11.0, 9.0, 7.5, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0, 0.0, -1.0, -1.8, -2.8,
        -4.0, -5.5, -7.0, -9.0, -12.0, -16.0, -22.0,
    ];
    let mut outside = 0.0_f32;
    for expand in expansions {
        let coverage = 1.0 / (1.0 + (expand * 1.702 / sigma).exp());
        let desired = shadow.a * coverage;
        let alpha = ((desired - outside) / (1.0 - outside).max(0.001)).clamp(0.0, 1.0);
        outside = 1.0 - (1.0 - outside) * (1.0 - alpha);
        if alpha <= 0.0005 {
            continue;
        }
        renderer.draw_rect(
            cover.x - expand,
            shifted_y - expand,
            cover.w + expand * 2.0,
            cover.h + expand * 2.0,
            (NP_COVER_RADIUS + expand).max(0.0),
            shadow.with_alpha(alpha),
        );
    }
}

fn fade(color: Color, opacity: f32) -> Color {
    color.with_alpha(color.a * opacity.clamp(0.0, 1.0))
}

fn draw_left(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let accent = theme.accent;
    let vivid = vivid_accent(theme.accent, theme.dark);
    let quiet = model.now_quiet.clamp(0.0, 1.0);
    let cover = quiet_cover(geometry, quiet);
    let meta = quiet_meta(geometry, quiet);
    let controls_alpha = control_opacity(quiet);
    let playing = model.player.playing && !model.progress.is_paused;

    draw_cover_shadow(renderer, theme, cover);
    renderer.draw_rect(
        cover.x,
        cover.y,
        cover.w,
        cover.h,
        NP_COVER_RADIUS,
        theme.cover_bg,
    );
    let pixels = raster_pixels(cover.w, model.dpr, 1.0);
    let cover_id = model
        .current_cover_path
        .and_then(|path| covers(Some(path), pixels));
    if let Some(id) = cover_id {
        renderer.draw_rounded_texture(id, cover.x, cover.y, cover.w, cover.h, NP_COVER_RADIUS);
    } else {
        icon(
            renderer,
            icons::ALBUM,
            cover.inset(cover.w * 0.28),
            theme.muted,
        );
    }
    renderer.draw_rect(
        cover.x + 18.0,
        cover.y + 0.8,
        (cover.w - 36.0).max(0.0),
        1.0,
        0.0,
        theme.sheen_top.with_alpha(theme.sheen_top.a * 0.75),
    );
    border(renderer, cover, NP_COVER_RADIUS, theme.border);
    if !playing {
        renderer.draw_rect(
            cover.x,
            cover.y,
            cover.w,
            cover.h,
            NP_COVER_RADIUS,
            Color::BLACK.with_alpha(0.56),
        );
        let play_button = centered_rect(cover.x + cover.w * 0.5, cover.y + cover.h * 0.5, 62.0);
        renderer.draw_ellipse(
            play_button.x,
            play_button.y,
            play_button.w,
            play_button.h,
            accent,
        );
        icon(
            renderer,
            icons::PLAY,
            play_button.inset(17.0),
            readable_ink(theme.accent),
        );
    }

    let title_value = display_title(model);
    let title_size = if geometry.hero.w < 385.0 { 23.0 } else { 29.0 };
    let title_text = fit_text(title_value, title_size, geometry.title.w);
    let title_rect = Rect {
        y: meta.y,
        ..geometry.title
    };
    text_face_tracked(
        renderer,
        &title_text,
        title_rect,
        title_size,
        Weight::SemiBold,
        FontFace::Ui,
        Align::Left,
        theme.text,
        -0.36,
    );

    let loved = current_track_row(model).is_some_and(|row| row.track.love > 0);
    if model.player.track_id.is_some() {
        let measured =
            renderer.measure_text_width(&title_text, title_size, Weight::SemiBold, FontFace::Ui);
        // QML's title uses `font.letterSpacing: -0.36`; subtract the tracking
        // from the advance used by the immediately adjacent reactions Flow.
        let title_width = (measured - title_text.chars().count() as f32 * 0.36).max(0.0);
        let (capsule, heart, dislike) = reaction_geometry(meta, title_width);
        renderer.draw_rect(
            capsule.x,
            capsule.y,
            capsule.w,
            capsule.h,
            capsule.h * 0.5,
            theme.glass_inset,
        );
        border(
            renderer,
            capsule,
            capsule.h * 0.5,
            theme.glass_border_strong,
        );
        let heart_hover = model.hover == Some(ControlId::NowHeart);
        if heart_hover {
            renderer.draw_ellipse(heart.x, heart.y, heart.w, heart.h, theme.hover);
        }
        icon_stroked(
            renderer,
            if loved {
                icons::HEART_FILLED
            } else {
                icons::HEART
            },
            heart.inset(7.0),
            ICON_BUTTON_STROKE,
            if loved {
                theme.love
            } else if heart_hover {
                theme.text
            } else {
                secondary_ink(theme)
            },
        );
        let dislike_hover = model.hover == Some(ControlId::NowDislike);
        if dislike_hover {
            renderer.draw_ellipse(dislike.x, dislike.y, dislike.w, dislike.h, theme.hover);
        }
        // `ReactionButton.qml` renders its exclusion path on a 24-unit grid
        // scaled to 0.81 with a 1.8-unit stroke.
        let dislike_icon = dislike.inset((REACTION_BUTTON - 24.0 * 0.81) * 0.5);
        icon_stroked(
            renderer,
            icons::DISLIKE,
            dislike_icon,
            1.8,
            if model.current_disliked {
                theme.accent_ink
            } else {
                secondary_ink(theme)
            },
        );
    }

    // QML bars keep their bottom anchored and scale from 27 % to 100 %.
    let artist_row_y = meta.y + ARTIST_ROW_OFFSET;
    let levels = [
        model.progress.meters.level_low,
        model.progress.meters.level_mid,
        model.progress.meters.level_high,
    ];
    let eq_live = playing && theme.motion && !model.settings.lite_mode;
    for (index, level) in levels.into_iter().enumerate() {
        let scale = if eq_live {
            (0.27 + level.clamp(0.0, 1.0) * 1.46).clamp(0.27, 1.0)
        } else {
            0.27
        };
        let h = 15.0 * scale;
        renderer.draw_rect(
            meta.x + index as f32 * 5.5,
            artist_row_y + 17.0 - h,
            3.0,
            h,
            1.5,
            vivid.with_alpha(if playing { 0.88 } else { 0.62 }),
        );
    }
    let artist_value = if model.player.artist.trim().is_empty() {
        "Artista desconocido"
    } else {
        model.player.artist.as_str()
    };
    let artist_width = (meta.w - 25.0).max(40.0);
    let artist_text = fit_text(artist_value, 15.0, artist_width);
    text(
        renderer,
        &artist_text,
        Rect {
            x: meta.x + 25.0,
            y: artist_row_y,
            w: artist_width,
            h: 20.0,
        },
        15.0,
        Weight::Normal,
        Align::Left,
        theme.text.with_alpha(0.82),
    );

    let album_value = if model.player.album.trim().is_empty() {
        "Álbum desconocido".to_owned()
    } else {
        model.player.album.clone()
    };
    let year_value = current_track_row(model)
        .map(|row| row.track.year)
        .filter(|year| *year > 0)
        .map(|year| year.to_string())
        .unwrap_or_default();
    let quality = quality_label(model);
    let secondary = secondary_ink(theme);
    let detail = detail_ink(theme);
    let mut row_x = meta.x;
    let row_y = meta.y + ALBUM_ROW_OFFSET;
    for (part, color) in [
        (album_value.as_str(), secondary),
        (year_value.as_str(), secondary),
        (quality.as_str(), detail),
    ] {
        if part.is_empty() {
            continue;
        }
        let remaining = meta.right() - row_x;
        if remaining < 12.0 {
            break;
        }
        let label = fit_text(part, 13.0, remaining);
        let width = estimated_text_width(&label, 13.0);
        text(
            renderer,
            &label,
            Rect {
                x: row_x,
                y: row_y,
                w: remaining,
                h: 18.0,
            },
            13.0,
            Weight::Normal,
            Align::Left,
            color,
        );
        row_x += width + 14.0;
    }

    if controls_alpha > 0.005 {
        draw_transport(renderer, model, geometry, accent, controls_alpha);
        draw_seek(renderer, model, geometry, accent, controls_alpha);
        draw_volume(renderer, model, geometry, accent, controls_alpha);
    }
}

fn draw_transport(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    accent: Color,
    opacity: f32,
) {
    let theme = model.theme;
    let items = [
        (
            geometry.shuffle,
            ControlId::NowShuffle,
            icons::SHUFFLE,
            model.player.shuffle,
            10.5,
        ),
        (
            geometry.previous,
            ControlId::NowPrevious,
            icons::PREVIOUS,
            false,
            7.0,
        ),
        (geometry.next, ControlId::NowNext, icons::NEXT, false, 7.0),
        (
            geometry.repeat,
            ControlId::NowRepeat,
            if model.player.loop_mode == LoopMode::One {
                icons::REPEAT_ONE
            } else {
                icons::REPEAT
            },
            model.player.loop_mode != LoopMode::Off,
            10.5,
        ),
    ];
    for (rect, control, glyph, active, inset) in items {
        let hovered = model.hover == Some(control);
        if hovered {
            renderer.draw_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                RADIUS_SM,
                fade(theme.hover, opacity),
            );
        }
        icon_stroked(
            renderer,
            glyph,
            rect.inset(inset),
            ICON_BUTTON_STROKE,
            fade(
                if active {
                    theme.accent_ink
                } else if hovered {
                    theme.text
                } else {
                    theme.text_secondary
                },
                opacity,
            ),
        );
    }
    let play = geometry.play;
    let hovered = model.hover == Some(ControlId::NowPlayPause);
    renderer.draw_ellipse(
        play.x,
        play.y,
        play.w,
        play.h,
        fade(
            if hovered {
                accent.lerp(Color::WHITE, 0.06)
            } else {
                accent
            },
            opacity,
        ),
    );
    icon_stroked(
        renderer,
        if model.player.playing && !model.progress.is_paused {
            icons::PAUSE
        } else {
            icons::PLAY
        },
        play.inset(16.0),
        ICON_BUTTON_STROKE,
        fade(theme.accent_text, opacity),
    );
}

fn draw_seek(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    accent: Color,
    opacity: f32,
) {
    let theme = model.theme;
    let seek = geometry.seek;
    let duration = model.player.duration_ms.max(model.progress.duration_ms);
    let position = model
        .progress
        .position_ms
        .min(duration.max(model.progress.position_ms));
    let ratio = if duration > 0 {
        (position as f32 / duration as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    text_face_centered(
        renderer,
        &format_duration(position),
        Rect {
            x: seek.x - 48.0,
            y: seek.y,
            w: 42.0,
            h: seek.h,
        },
        11.0,
        Weight::Normal,
        FontFace::Mono,
        Align::Right,
        fade(secondary_ink(theme), opacity),
    );
    text_face_centered(
        renderer,
        &format_duration(duration),
        Rect {
            x: seek.right() + 6.0,
            y: seek.y,
            w: 42.0,
            h: seek.h,
        },
        11.0,
        Weight::Normal,
        FontFace::Mono,
        Align::Left,
        fade(detail_ink(theme), opacity),
    );
    let middle = seek.y + seek.h * 0.5;
    renderer.draw_rect(
        seek.x,
        middle - 1.5,
        seek.w,
        3.0,
        1.5,
        fade(theme.active, opacity),
    );
    let filled = (seek.w * ratio).max(if duration > 0 { 3.0 } else { 0.0 });
    renderer.draw_rect(
        seek.x,
        middle - 1.5,
        filled,
        3.0,
        1.5,
        fade(accent, opacity),
    );
    let thumb = 7.0;
    renderer.draw_ellipse(
        (seek.x + seek.w * ratio - thumb * 0.5).clamp(seek.x, seek.right() - thumb),
        middle - thumb * 0.5,
        thumb,
        thumb,
        fade(accent, opacity),
    );
}

fn draw_volume(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    accent: Color,
    opacity: f32,
) {
    let theme = model.theme;
    let active_ink = theme.accent_ink;
    let buttons = [
        (
            geometry.sleep_button,
            ControlId::DockSleep,
            "timer",
            model.player.sleep_timer_mode != SleepTimerMode::Off,
        ),
        (
            geometry.settings_button,
            ControlId::DockEqualizer,
            "eq",
            model.settings.equalizer.enabled,
        ),
        (
            geometry.ambient_button,
            ControlId::DockAmbient,
            "moon",
            model.settings.ambient_mode,
        ),
    ];
    for (rect, control, glyph, active) in buttons {
        let hovered = model.hover == Some(control);
        if hovered {
            renderer.draw_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                RADIUS_SM,
                fade(theme.hover, opacity),
            );
        }
        icon_stroked(
            renderer,
            glyph,
            rect.inset((rect.w - ACTION_ICON_SIZE) * 0.5),
            ICON_BUTTON_STROKE,
            fade(
                if active {
                    active_ink
                } else if hovered {
                    theme.text
                } else {
                    secondary_ink(theme)
                },
                opacity,
            ),
        );
    }
    let volume = model.player.volume.clamp(0.0, 1.0);
    let volume_glyph = if volume <= 0.001 {
        "volume-mute"
    } else if volume < 0.5 {
        "volume-low"
    } else {
        "volume"
    };
    let mute_hovered = model.hover == Some(ControlId::NowMute);
    if mute_hovered {
        let rect = geometry.volume_icon;
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            RADIUS_SM,
            fade(theme.hover, opacity),
        );
    }
    icon_stroked(
        renderer,
        volume_glyph,
        geometry
            .volume_icon
            .inset((geometry.volume_icon.w - ACTION_ICON_SIZE) * 0.5),
        ICON_BUTTON_STROKE,
        fade(
            if mute_hovered {
                theme.text
            } else {
                secondary_ink(theme)
            },
            opacity,
        ),
    );
    let slider = geometry.volume_slider;
    let middle = slider.y + slider.h * 0.5;
    renderer.draw_rect(
        slider.x,
        middle - 2.0,
        slider.w,
        4.0,
        2.0,
        fade(theme.active, opacity),
    );
    renderer.draw_rect(
        slider.x,
        middle - 2.0,
        slider.w * volume,
        4.0,
        2.0,
        fade(accent, opacity),
    );
    if model.hover == Some(ControlId::NowVolume) {
        let thumb = 8.0;
        renderer.draw_ellipse(
            (slider.x + slider.w * volume - thumb * 0.5).clamp(slider.x, slider.right() - thumb),
            middle - thumb * 0.5,
            thumb,
            thumb,
            fade(accent, opacity),
        );
    }
}

fn draw_tabs(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    let theme = model.theme;
    let accent = vivid_accent(theme.accent, theme.dark);
    let active = model.now_tab.min(TABS.len() - 1);
    for (index, label) in TABS.into_iter().enumerate() {
        let rect = geometry.tab_rects[index];
        let hovered = model.hover == Some(ControlId::NowTab(index));
        if hovered && index != active {
            renderer.draw_rect(
                rect.x + 2.0,
                rect.y + 3.0,
                rect.w - 4.0,
                rect.h - 6.0,
                6.0,
                theme.hover,
            );
        }
        text_centered_tracked(
            renderer,
            label,
            rect,
            13.0,
            if index == active {
                Weight::Numeric(650)
            } else {
                Weight::Medium
            },
            Align::Center,
            if index == active || hovered {
                theme.text
            } else {
                theme.text_secondary
            },
            0.0,
        );
    }
    let active_rect = geometry.tab_rects[active];
    let width = (active_rect.w * 0.62).min(32.0);
    renderer.draw_rect(
        active_rect.x + (active_rect.w - width) * 0.5,
        active_rect.bottom() - 3.0,
        width,
        3.0,
        1.5,
        accent,
    );
    if model.now_tab == 1 {
        let button = geometry.queue_button;
        let hovered = model.hover == Some(ControlId::NowQueue);
        if hovered {
            renderer.draw_rect(
                button.x,
                button.y,
                button.w,
                button.h,
                RADIUS_SM,
                theme.hover,
            );
        }
        icon_stroked(
            renderer,
            icons::QUEUE,
            button.inset((button.w - ACTION_ICON_SIZE) * 0.5),
            ICON_BUTTON_STROKE,
            if hovered {
                theme.text
            } else {
                secondary_ink(theme)
            },
        );
    }
}

fn active_lyric_index(model: &ViewModel<'_>) -> Option<usize> {
    if model.lyrics.is_empty() {
        return None;
    }
    let position = model.progress.position_ms;
    let mut low = 0usize;
    let mut high = model.lyrics.len();
    while low < high {
        let middle = (low + high) / 2;
        if model.lyrics[middle].time_ms <= position {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low.checked_sub(1)
}

fn lyric_char_width(ch: char, size: f32) -> f32 {
    match ch {
        ' ' | '\t' => size * 0.28,
        'i' | 'l' | 'I' | '!' | '.' | ',' | ':' | ';' | '\'' | '|' => size * 0.28,
        'm' | 'w' | 'M' | 'W' => size * 0.82,
        'A'..='Z' => size * 0.62,
        '0'..='9' => size * 0.56,
        _ => size * 0.52,
    }
}

fn lyric_text_width(text: &str, size: f32, tracking: f32) -> f32 {
    let glyphs: f32 = text.chars().map(|ch| lyric_char_width(ch, size)).sum();
    glyphs + tracking * text.chars().count().saturating_sub(1) as f32
}

fn wrap_lyric(text: &str, max_width: f32, size: f32, tracking: f32) -> Vec<String> {
    let max_width = max_width.max(size * 2.0);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0.0f32;
    for word in text.split_whitespace() {
        let word_width = lyric_text_width(word, size, tracking);
        let space_width = if current.is_empty() {
            0.0
        } else {
            lyric_char_width(' ', size) + tracking * 2.0
        };
        if !current.is_empty() && current_width + space_width + word_width > max_width {
            lines.push(std::mem::take(&mut current));
            current_width = 0.0;
        }
        if word_width > max_width {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
                current_width = 0.0;
            }
            for ch in word.chars() {
                let base = lyric_char_width(ch, size);
                if !current.is_empty() && current_width + base + tracking > max_width {
                    lines.push(std::mem::take(&mut current));
                    current_width = 0.0;
                }
                current_width += base + if current.is_empty() { 0.0 } else { tracking };
                current.push(ch);
            }
        } else {
            if !current.is_empty() {
                current.push(' ');
                current_width += space_width;
            }
            current.push_str(word);
            current_width += word_width;
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

fn lyric_lens_distance(center_y: f32, area: Rect, focus_band: f32) -> f32 {
    let aperture = (focus_band + 14.0).min((area.h - 1.0).max(1.0));
    let delta = center_y - area.y - aperture;
    let span = if delta < 0.0 {
        aperture.max(1.0)
    } else {
        (area.h - aperture).max(1.0)
    };
    let depth = (delta.abs() / span).clamp(0.0, 1.0);
    0.18 + 0.82 * depth * (1.5 - depth * 0.5)
}

fn lyric_emphasis(lens_distance: f32) -> f32 {
    let depth = (1.0 - lens_distance).clamp(0.0, 1.0);
    (0.37 + 0.32 * depth).clamp(0.0, 1.0)
}

fn lyric_blur_radius(lens_distance: f32) -> f32 {
    let depth = ((lens_distance - 0.18) / 0.82).clamp(0.0, 1.0);
    let amount = 0.30 + 0.70 * depth.powf(0.78);
    let shaped = ((amount - 0.30) / 0.70).clamp(0.0, 1.0);
    let raw = 0.77 * shaped * (0.28 + 0.72 * shaped);
    let qml_span = (raw * 25.0).round() / 25.0 * 16.0;
    if qml_span <= 0.0 {
        return 0.0;
    }
    // The QML layer uses MultiEffect's kernel support; the separable tap sum
    // here maps the same blur multiplier to a Gaussian sigma in DIPs. A
    // square-root curve avoids over-sharpening adjacent rows and over-blurring
    // the distant rows.
    2.16 + 1.92 * qml_span.sqrt()
}

fn lyric_stage_mask(center_y: f32, area: Rect) -> f32 {
    let local = center_y - area.y;
    let guard = 7.0_f32.min(area.h * 0.036);
    let top_full = 56.0_f32.min(area.h * 0.24).max(guard + 1.0);
    let bottom_full = 68.0_f32.min(area.h * 0.27).max(guard + 1.0);
    let top = ((local - guard) / (top_full - guard)).clamp(0.0, 1.0);
    let bottom = (((area.h - local) - guard) / (bottom_full - guard)).clamp(0.0, 1.0);
    top.min(bottom)
}

fn active_word_index(model: &ViewModel<'_>, line_index: usize) -> Option<usize> {
    let line = model.lyrics.get(line_index)?;
    let tokens: Vec<&str> = line.text.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let next_start = model.lyrics.get(line_index + 1).map(|next| next.time_ms);
    let span = next_start
        .map(|next| next.saturating_sub(line.time_ms))
        .unwrap_or(4000)
        .min(10_000);
    if span == 0 || model.progress.position_ms < line.time_ms {
        return None;
    }
    let weights: Vec<usize> = tokens
        .iter()
        .map(|token| token.chars().count().max(1))
        .collect();
    let total: usize = weights.iter().sum();
    let mut passed = 0usize;
    let mut current = None;
    for (index, weight) in weights.iter().enumerate() {
        let word_time = line.time_ms + span * passed as u64 / total.max(1) as u64;
        if word_time <= model.progress.position_ms {
            current = Some(index);
        }
        passed += weight;
    }
    current
}

fn blur_tap_alpha(desired: f32, weight: f32, retained: f32) -> f32 {
    let desired = desired.clamp(0.0, 1.0);
    let fraction = (weight / retained.max(f32::EPSILON)).clamp(0.0, 1.0);
    1.0 - (1.0 - desired).powf(fraction)
}

struct LyricBlock {
    index: usize,
    lines: Vec<String>,
    is_active: bool,
    top: f32,
    height: f32,
}

struct LayerHash(u64);

impl LayerHash {
    fn new(tag: u64) -> Self {
        Self(0xcbf2_9ce4_8422_2325_u64 ^ tag)
    }

    fn mix(&mut self, value: u64) {
        self.0 ^= value;
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }

    fn mix_f32(&mut self, value: f32) {
        self.mix(u64::from(value.to_bits()));
    }

    fn mix_color(&mut self, color: Color) {
        self.mix_f32(color.r);
        self.mix_f32(color.g);
        self.mix_f32(color.b);
        self.mix_f32(color.a);
    }

    fn mix_text(&mut self, text: &str) {
        self.mix(text.len() as u64);
        for byte in text.bytes() {
            self.mix(u64::from(byte));
        }
    }

    fn finish(self) -> u64 {
        self.0
    }
}

fn backdrop_layer_key(model: &ViewModel<'_>) -> u64 {
    let theme = model.theme;
    let has_color = model.player.track_id.is_some() && rgb_hue_saturation(theme.accent).is_some();
    let mut hash = LayerHash::new(0x4e50_424b);
    hash.mix(theme.dark as u64);
    hash.mix(has_color as u64);
    hash.mix_color(theme.bg);
    hash.mix_color(theme.accent);
    hash.mix_color(theme.ambient);
    hash.mix_f32(model.layout.width);
    hash.mix_f32(model.layout.height);
    hash.mix_f32(model.dpr);
    hash.finish()
}

fn lyrics_layer_key(model: &ViewModel<'_>, area: Rect) -> u64 {
    let mut hash = LayerHash::new(0x4c59_5249);
    hash.mix(match active_lyric_index(model) {
        Some(index) => index as u64 + 1,
        None => 0,
    });
    hash.mix(model.theme.dark as u64);
    hash.mix_color(model.theme.text);
    hash.mix_f32(area.x);
    hash.mix_f32(area.y);
    hash.mix_f32(area.w);
    hash.mix_f32(area.h);
    hash.mix_f32(model.dpr);
    hash.mix(model.lyrics.len() as u64);
    for line in model.lyrics {
        hash.mix_text(&line.text);
    }
    hash.finish()
}

/// Builds and caches the static offscreen layers used while the immersive
/// player is open. Runs before `begin_frame` because Direct2D requires a
/// target switch outside an active frame.
pub fn prepare_layers(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let backdrop_key = backdrop_layer_key(model);
    renderer.ensure_layer(
        "np_backdrop",
        backdrop_key,
        0.0,
        0.0,
        model.layout.width,
        model.layout.height,
        0.5,
        |renderer| draw_backdrop(renderer, model),
    );
    prepare_lyrics_layer(renderer, model);
}

fn prepare_lyrics_layer(renderer: &mut Renderer, model: &ViewModel<'_>) {
    if model.now_tab != 0 || model.player.track_id.is_none() || model.lyrics.is_empty() {
        return;
    }
    let geometry = geometry(model.layout);
    let area = geometry.lyrics;
    let key = lyrics_layer_key(model, area);
    renderer.ensure_layer(
        "np_lyrics_static",
        key,
        area.x,
        area.y,
        area.w,
        area.h,
        1.0,
        |renderer| {
            let theme = model.theme;
            let (font_size, line_height, blocks, _anchor) = layout_lyrics(model, area);
            let focus_band = (area.h * 0.34).floor();
            renderer.push_clip(area.x, area.y, area.w, area.h);
            for block in &blocks {
                if block.is_active || block.top + block.height < area.y || block.top > area.bottom()
                {
                    continue;
                }
                let lens_distance =
                    lyric_lens_distance(block.top + block.height * 0.5, area, focus_band);
                let emphasis = lyric_emphasis(lens_distance);
                let blur = lyric_blur_radius(lens_distance);
                draw_lyric_block(
                    renderer,
                    theme,
                    font_size,
                    line_height,
                    area,
                    block,
                    emphasis,
                    blur,
                    None,
                );
            }
            renderer.pop_clip();
        },
    );
}

fn layout_lyrics(model: &ViewModel<'_>, area: Rect) -> (f32, f32, Vec<LyricBlock>, usize) {
    let active = active_lyric_index(model);
    let anchor = active.unwrap_or(0);
    let font_size = (area.w / 19.0).round().clamp(24.0, 38.0);
    let line_height = lyric_line_height(font_size);
    let entry_gap = 16.0;
    let row_extra = 8.0;
    let text_width = (area.w - LYRICS_INSET * 2.0).max(80.0);
    let first = anchor.saturating_sub(4);
    let last = (anchor + 6).min(model.lyrics.len().saturating_sub(1));
    let focus_band = (area.h * 0.34).floor();
    let mut blocks: Vec<LyricBlock> = (first..=last)
        .map(|index| {
            let lines = wrap_lyric(
                &model.lyrics[index].text,
                text_width,
                font_size,
                LYRICS_TRACKING,
            );
            let height = lines.len() as f32 * line_height + row_extra;
            LyricBlock {
                index,
                lines,
                is_active: active == Some(index),
                top: 0.0,
                height,
            }
        })
        .collect();
    let anchor_position = blocks
        .iter()
        .position(|block| block.index == anchor)
        .unwrap_or(0);
    let active_height = blocks
        .get(anchor_position)
        .map_or(line_height, |block| block.height);
    let active_top = area.y + focus_band - (active_height * 0.13).min(focus_band * 0.28);
    if let Some(block) = blocks.get_mut(anchor_position) {
        block.top = active_top;
    }
    for position in (0..anchor_position).rev() {
        let next_top = blocks[position + 1].top;
        let height = blocks[position].height;
        blocks[position].top = next_top - entry_gap - height;
    }
    for position in anchor_position + 1..blocks.len() {
        let previous_bottom = blocks[position - 1].top + blocks[position - 1].height;
        blocks[position].top = previous_bottom + entry_gap;
    }
    (font_size, line_height, blocks, anchor_position)
}

#[allow(clippy::too_many_arguments)]
fn draw_lyric_block(
    renderer: &mut Renderer,
    theme: &crate::theme::Theme,
    font_size: f32,
    line_height: f32,
    area: Rect,
    block: &LyricBlock,
    emphasis: f32,
    blur: f32,
    active_word: Option<usize>,
) {
    let text_inset = LYRICS_INSET;
    let text_width = (area.w - LYRICS_INSET * 2.0).max(80.0);
    let mut token_cursor = 0usize;
    for (row, value) in block.lines.iter().enumerate() {
        let y = block.top + row as f32 * line_height + LYRICS_DRAW_OFFSET;
        let stage = lyric_stage_mask(y + line_height * 0.5, area);
        let bounds = Rect {
            x: area.x + text_inset,
            y,
            w: text_width,
            h: line_height * 1.12,
        };
        if block.is_active {
            let words: Vec<&str> = value.split_whitespace().collect();
            if words.len() >= 2 {
                let dim = if theme.dark { 0.66 } else { 0.74 };
                text_face_tracked(
                    renderer,
                    value,
                    bounds,
                    font_size,
                    LYRICS_WEIGHT,
                    FontFace::Ui,
                    Align::Left,
                    theme.text.with_alpha(dim * stage),
                    LYRICS_TRACKING,
                );
                let bright_words = active_word
                    .map(|word| (word + 1).saturating_sub(token_cursor).min(words.len()))
                    .unwrap_or(0);
                if bright_words > 0 {
                    let prefix = words[..bright_words].join(" ");
                    text_face_tracked(
                        renderer,
                        &prefix,
                        bounds,
                        font_size,
                        LYRICS_WEIGHT,
                        FontFace::Ui,
                        Align::Left,
                        theme.text.with_alpha(stage),
                        LYRICS_TRACKING,
                    );
                }
            } else {
                text_face_tracked(
                    renderer,
                    value,
                    bounds,
                    font_size,
                    LYRICS_WEIGHT,
                    FontFace::Ui,
                    Align::Left,
                    theme.text.with_alpha(stage),
                    LYRICS_TRACKING,
                );
            }
        } else if blur < 0.35 {
            text_face_tracked(
                renderer,
                value,
                bounds,
                font_size,
                LYRICS_WEIGHT,
                FontFace::Ui,
                Align::Left,
                theme.text.with_alpha(emphasis * stage),
                LYRICS_TRACKING,
            );
        } else {
            // Separable seven-tap approximation of Qt's per-line MultiEffect
            // blur. DirectWrite composites each translucent pass with
            // source-over, so pre-compensate each tap with 1-(1-A)^w to
            // preserve the requested ink alpha after all passes overlap.
            const TAPS: [(f32, f32); 7] = [
                (-1.0, 0.0366),
                (-2.0 / 3.0, 0.1113),
                (-1.0 / 3.0, 0.2167),
                (0.0, 0.2707),
                (1.0 / 3.0, 0.2167),
                (2.0 / 3.0, 0.1113),
                (1.0, 0.0366),
            ];
            let mut retained = 0.0;
            for (_, wy) in TAPS {
                for (_, wx) in TAPS {
                    let weight = wx * wy;
                    if weight >= 0.006 {
                        retained += weight;
                    }
                }
            }
            for (oy, wy) in TAPS {
                for (ox, wx) in TAPS {
                    let weight = wx * wy;
                    if weight < 0.006 {
                        continue;
                    }
                    let offset = Rect {
                        x: bounds.x + ox * blur,
                        y: bounds.y + oy * blur,
                        ..bounds
                    };
                    let desired = (emphasis * stage).clamp(0.0, 1.0);
                    let tap_alpha = blur_tap_alpha(desired, weight, retained);
                    text_face_tracked(
                        renderer,
                        value,
                        offset,
                        font_size,
                        LYRICS_WEIGHT,
                        FontFace::Ui,
                        Align::Left,
                        theme.text.with_alpha(tap_alpha),
                        LYRICS_TRACKING,
                    );
                }
            }
        }
        token_cursor += value.split_whitespace().count();
    }
}

fn draw_lyrics(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    let theme = model.theme;
    let area = geometry.lyrics;
    if model.lyrics.is_empty() {
        icon(
            renderer,
            icons::LYRICS,
            centered_rect(area.x + area.w * 0.5, area.y + area.h * 0.40, 42.0),
            theme.muted,
        );
        text(
            renderer,
            "Sin letra sincronizada para esta pista",
            Rect {
                x: area.x,
                y: area.y + area.h * 0.40 + 34.0,
                w: area.w,
                h: 28.0,
            },
            15.0,
            Weight::SemiBold,
            Align::Center,
            theme.text_secondary,
        );
        text(
            renderer,
            "La letra aparecerá aquí cuando esté disponible.",
            Rect {
                x: area.x,
                y: area.y + area.h * 0.40 + 64.0,
                w: area.w,
                h: 22.0,
            },
            12.5,
            Weight::Normal,
            Align::Center,
            theme.muted,
        );
        return;
    }

    let active = active_lyric_index(model);
    let active_word = active.and_then(|index| active_word_index(model, index));
    let (font_size, line_height, blocks, anchor_position) = layout_lyrics(model, area);
    let focus_band = (area.h * 0.34).floor();

    renderer.push_clip(area.x, area.y, area.w, area.h);
    let layer_key = lyrics_layer_key(model, area);
    if renderer.draw_layer("np_lyrics_static", layer_key, 1.0) {
        if let Some(block) = blocks.get(anchor_position) {
            if block.is_active && block.top + block.height >= area.y && block.top <= area.bottom() {
                draw_lyric_block(
                    renderer,
                    theme,
                    font_size,
                    line_height,
                    area,
                    block,
                    1.0,
                    0.0,
                    active_word,
                );
            }
        }
    } else {
        for block in &blocks {
            if block.top + block.height < area.y || block.top > area.bottom() {
                continue;
            }
            let lens_distance =
                lyric_lens_distance(block.top + block.height * 0.5, area, focus_band);
            let emphasis = if block.is_active {
                1.0
            } else {
                lyric_emphasis(lens_distance)
            };
            let blur = if block.is_active {
                0.0
            } else {
                lyric_blur_radius(lens_distance)
            };
            draw_lyric_block(
                renderer,
                theme,
                font_size,
                line_height,
                area,
                block,
                emphasis,
                blur,
                if block.is_active { active_word } else { None },
            );
        }
    }
    renderer.pop_clip();
}

fn draw_queue_tab(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let list = geometry.queue_list;
    let start = model.player.queue_index.saturating_add(1);
    if start >= model.queue.len() {
        icon(
            renderer,
            icons::QUEUE,
            centered_rect(list.x + list.w * 0.5, list.y + list.h * 0.40, 38.0),
            theme.muted,
        );
        text(
            renderer,
            "No hay más canciones en la cola",
            Rect {
                x: list.x,
                y: list.y + list.h * 0.40 + 30.0,
                w: list.w,
                h: 26.0,
            },
            14.0,
            Weight::Normal,
            Align::Center,
            theme.text_secondary,
        );
        return;
    }
    let remaining = queue_remaining(model);
    let content_height = remaining as f32 * QUEUE_ROW_PITCH - QUEUE_ROW_SPACING;
    let max_scroll = (content_height - list.h).max(0.0);
    let scroll = model.scroll.queue.clamp(0.0, max_scroll);
    renderer.push_clip(list.x, list.y, list.w, list.h);
    for row in 0..remaining {
        let queue_index = start + row;
        let y = list.y + row as f32 * QUEUE_ROW_PITCH - scroll;
        if y + QUEUE_ROW_HEIGHT < list.y || y > list.bottom() {
            continue;
        }
        let Some(item) = model.queue.get(queue_index) else {
            continue;
        };
        let rect = Rect {
            x: list.x,
            y,
            w: list.w,
            h: QUEUE_ROW_HEIGHT,
        };
        let hovered = model.hover == Some(ControlId::QueueRow(queue_index));
        if hovered {
            renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_SM, theme.hover);
        }
        let cover = Rect {
            x: rect.x + 4.0,
            y: rect.y + (rect.h - 34.0) * 0.5,
            w: 34.0,
            h: 34.0,
        };
        let artwork = model
            .library
            .tracks
            .iter()
            .find(|track| track.track.id == item.track_id)
            .and_then(|track| track.artwork_path.as_deref());
        let pixels = raster_pixels(cover.w, model.dpr, 1.0);
        if let Some(id) = artwork.and_then(|path| covers(Some(path), pixels)) {
            renderer.draw_rounded_texture(
                id,
                cover.x,
                cover.y,
                cover.w,
                cover.h,
                QUEUE_COVER_RADIUS,
            );
        } else {
            renderer.draw_rect(
                cover.x,
                cover.y,
                cover.w,
                cover.h,
                QUEUE_COVER_RADIUS,
                theme.cover_bg,
            );
            icon(renderer, icons::MUSIC, cover.inset(9.0), theme.muted);
        }
        let title_x = rect.x + 50.0;
        let artist_w = 140.0f32.min(rect.w * 0.32);
        let title_w = (rect.w - 200.0).max(70.0);
        text_centered(
            renderer,
            &fit_text(&item.title, 13.0, title_w),
            Rect {
                x: title_x,
                y: rect.y,
                w: title_w,
                h: rect.h,
            },
            13.0,
            Weight::Normal,
            Align::Left,
            theme.text,
        );
        text_centered(
            renderer,
            &fit_text(&item.artist, 12.0, artist_w),
            Rect {
                x: rect.right() - 10.0 - artist_w,
                y: rect.y,
                w: artist_w,
                h: rect.h,
            },
            12.0,
            Weight::Normal,
            Align::Right,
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

fn draw_artist_tab(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let pane = geometry.panel;
    let profile = Rect {
        x: pane.x,
        y: pane.y + 12.0,
        w: (pane.w - 16.0).max(1.0),
        h: (pane.h - 12.0).max(1.0),
    };
    let compact = profile.w < 520.0;
    let tall = profile.w < 338.0;
    let artist = if model.player.artist.trim().is_empty() {
        "Artista desconocido"
    } else {
        model.player.artist.trim()
    };
    let hue = hue_for(artist);
    let face = if compact {
        98.0
    } else {
        (profile.w * 0.225).round().min(156.0)
    };
    let top = profile.y + if compact { 8.0 } else { 18.0 };
    let portrait = Rect {
        x: profile.x,
        y: top,
        w: face,
        h: face,
    };
    let identity_x = if tall {
        profile.x
    } else {
        portrait.right() + if compact { 14.0 } else { 23.0 }
    };
    let identity_w = (profile.right() - identity_x).max(1.0);

    let artwork = model.library.tracks.iter().find_map(|row| {
        row.track
            .artists
            .iter()
            .any(|value| value.eq_ignore_ascii_case(artist))
            .then_some(row.artwork_path.as_deref())
            .flatten()
            .filter(|path| !path.is_empty())
    });
    let pixels = raster_pixels(portrait.w, model.dpr, 1.0);
    if let Some(id) = artwork.and_then(|path| covers(Some(path), pixels)) {
        let corner = (portrait.w * 0.12).round();
        renderer.draw_rounded_texture(id, portrait.x, portrait.y, portrait.w, portrait.h, corner);
        border(renderer, portrait, corner, theme.glass_border);
    } else {
        let top_color = hsl_color(
            hue,
            if theme.dark { 0.44 } else { 0.38 },
            if theme.dark { 0.30 } else { 0.84 },
        );
        let bottom_color = hsl_color(
            (hue + 0.08).rem_euclid(1.0),
            if theme.dark { 0.36 } else { 0.30 },
            if theme.dark { 0.16 } else { 0.73 },
        );
        renderer.draw_gradient_v(
            portrait.x,
            portrait.y,
            portrait.w,
            portrait.h,
            portrait.w * 0.5,
            top_color,
            bottom_color,
        );
        let initial = artist
            .chars()
            .next()
            .map(|ch| ch.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "?".into());
        renderer.draw_text_vcenter(
            &initial,
            portrait.x,
            portrait.y,
            portrait.w,
            portrait.h,
            portrait.w * 0.34,
            Weight::Bold,
            FontFace::Display,
            Align::Center,
            theme.text,
        );
        border(
            renderer,
            portrait,
            portrait.w * 0.5,
            if theme.dark {
                Color::WHITE.with_alpha(0.10)
            } else {
                Color::BLACK.with_alpha(0.08)
            },
        );
    }

    let matching: Vec<_> = model
        .library
        .tracks
        .iter()
        .filter(|row| {
            row.track
                .artists
                .iter()
                .any(|value| value.eq_ignore_ascii_case(artist))
        })
        .collect();
    let album_keys: std::collections::BTreeSet<_> = matching
        .iter()
        .map(|row| row.track.album_key.as_str())
        .filter(|key| !key.is_empty())
        .collect();
    let summary = if matching.is_empty() {
        "Sin coincidencias en tu biblioteca".to_owned()
    } else {
        let albums = if album_keys.len() == 1 {
            "1 álbum".to_owned()
        } else {
            format!("{} álbumes", album_keys.len())
        };
        let songs = if matching.len() == 1 {
            "1 canción en tu biblioteca".to_owned()
        } else {
            format!("{} canciones en tu biblioteca", matching.len())
        };
        format!("{albums}   {songs}")
    };
    let mut genres: Vec<String> = matching
        .iter()
        .flat_map(|row| row.track.genres.iter().cloned())
        .collect();
    genres.sort();
    genres.dedup();

    let name_y = if tall {
        portrait.bottom() + 12.0
    } else {
        top + if face >= 120.0 { 23.0 } else { 16.0 }
    };
    let name_size = if compact { 25.0 } else { 35.0 };
    let name_h = name_size * 1.24;
    text_face(
        renderer,
        &fit_text(artist, name_size, identity_w),
        Rect {
            x: identity_x,
            y: name_y,
            w: identity_w,
            h: name_h,
        },
        name_size,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let meta_w = if tall { profile.w } else { identity_w };
    let meta_x = if tall { profile.x } else { identity_x };
    let summary_y = name_y + name_h + if compact { 5.0 } else { 9.0 };
    text(
        renderer,
        &fit_text(&summary, 14.0, meta_w),
        Rect {
            x: meta_x,
            y: summary_y,
            w: meta_w,
            h: 20.0,
        },
        14.0,
        Weight::Normal,
        Align::Left,
        secondary_ink(theme),
    );
    if !genres.is_empty() {
        text(
            renderer,
            &fit_text(&genres.join(" · "), 12.5, meta_w),
            Rect {
                x: meta_x,
                y: summary_y + 23.0,
                w: meta_w,
                h: 18.0,
            },
            12.5,
            Weight::Normal,
            Align::Left,
            detail_ink(theme),
        );
    }
    let content_top = if tall {
        summary_y + if genres.is_empty() { 36.0 } else { 57.0 }
    } else {
        top + face + 24.0
    };
    let albums: std::collections::BTreeSet<_> = matching
        .iter()
        .filter(|row| !row.track.album_key.is_empty())
        .map(|row| row.track.album_title.trim())
        .filter(|title| !title.is_empty())
        .collect();
    if !albums.is_empty() && content_top + 58.0 <= profile.bottom() {
        renderer.draw_rect(
            profile.x,
            content_top,
            profile.w,
            1.0,
            0.0,
            theme.glass_border,
        );
        let heading = if albums.len() == 1 {
            "1 álbum en tu biblioteca".to_owned()
        } else {
            format!("{} álbumes en tu biblioteca", albums.len())
        };
        text(
            renderer,
            &heading,
            Rect {
                x: profile.x,
                y: content_top + 16.0,
                w: profile.w,
                h: 26.0,
            },
            15.0,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        let names = albums
            .into_iter()
            .take(2)
            .collect::<Vec<_>>()
            .join("   ·   ");
        text(
            renderer,
            &fit_text(&names, 13.0, profile.w),
            Rect {
                x: profile.x,
                y: content_top + 44.0,
                w: profile.w,
                h: 20.0,
            },
            13.0,
            Weight::Normal,
            Align::Left,
            secondary_ink(theme),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ShellLayout;

    #[test]
    fn geometry_uses_two_bounded_columns_at_1280_by_800() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let geometry = geometry(layout);
        assert!((geometry.hero.w - 536.0).abs() < 2.0, "{}", geometry.hero.w);
        assert!((geometry.pane.w - 557.0).abs() < 2.0, "{}", geometry.pane.w);
        assert!(
            (geometry.cover.w - 376.0).abs() <= 1.0,
            "{}",
            geometry.cover.w
        );
        assert!(geometry.hero.x >= 50.9 && geometry.hero.x <= 51.3);
        assert!(geometry.hero.right() < geometry.pane.x);
        assert!(geometry.tabs.right() <= geometry.pane.right());
        assert!(geometry.lyrics.bottom() <= geometry.pane.bottom());
        assert!(geometry.play.y + geometry.play.h <= geometry.pane.bottom());
        assert!(geometry.volume_slider.right() <= geometry.meta.right());
        assert!(
            (geometry.cover.y - 91.0).abs() <= 1.0,
            "{}",
            geometry.cover.y
        );
        let play_center = geometry.play.y + geometry.play.h * 0.5;
        assert!((play_center - 628.0).abs() <= 1.0, "{play_center}");
    }

    #[test]
    fn geometry_fits_minimum_supported_window() {
        let layout = ShellLayout::compute(960.0, 620.0, false, true);
        let geometry = geometry(layout);
        assert!(geometry.cover.w >= 128.0);
        assert!(geometry.cover.w <= 238.0);
        assert!(geometry.hero.right() < geometry.pane.x);
        assert!(geometry.play.bottom() <= layout.height);
        assert!(geometry.lyrics.h > 100.0);
    }

    #[test]
    fn active_lyric_uses_last_line_not_after_position() {
        let lines: Vec<_> = (0..8)
            .map(|index| ciacco_core::models::LyricsLine {
                time_ms: (index + 1) * 1000,
                text: format!("Verso {}", index + 1),
                words: Vec::new(),
            })
            .collect();
        let mut ui = crate::state::UiState::default();
        ui.open_now_playing();
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let library = crate::state::LibraryData::default();
        let player = ciacco_core::contracts::PlayerSnapshot::default();
        let queue = Vec::new();
        let settings = ciacco_core::models::AppSettings::default();
        let theme = crate::theme::Theme::dark();
        let scroll = crate::views::ScrollState::default();
        for (position, expected) in [(3500, Some(2)), (8500, Some(7)), (500, None)] {
            let progress = ciacco_core::models::PlaybackProgress {
                is_playing: true,
                is_paused: false,
                track_id: Some(1),
                position_ms: position,
                duration_ms: 60_000,
                level: 0.0,
                level_low: 0.0,
                level_mid: 0.0,
                level_high: 0.0,
                stereo_pan: 0.0,
                kick_impulse: 0.0,
                meters: ciacco_core::models::AudioMeters::default(),
            };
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
                lyrics: &lines,
                current_cover_path: None,
                effect: None,
                single_click_play: true,
                dpr: 1.0,
            };
            assert_eq!(active_lyric_index(&model), expected);
        }
    }

    #[test]
    fn long_lyric_wraps_without_losing_words() {
        let text =
            "Una línea muchísimo más larga que necesita dos renglones en una ventana compacta";
        let lines = wrap_lyric(text, 300.0, 24.0, LYRICS_TRACKING);
        assert!(lines.len() >= 2, "{lines:?}");
        assert_eq!(lines.join(" "), text);
        assert!(lines.iter().all(|line| !line.is_empty()));
    }

    #[test]
    fn tracked_long_lyric_keeps_three_lines_at_compact_width() {
        let text = "Verso seis de madrugada, la ciudad respira lento y nos encuentra en otra parte";
        let lines = wrap_lyric(text, 369.5, 24.0, LYRICS_TRACKING);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines.join(" "), text);
        assert!(lines
            .iter()
            .all(|line| lyric_text_width(line, 24.0, LYRICS_TRACKING) <= 369.5 + 0.01));
    }

    #[test]
    fn lyric_rows_use_the_wrapped_line_box_and_match_reference_pitch() {
        let wide = lyric_line_height(29.0);
        let compact = lyric_line_height(24.0);
        assert!((wide - 39.15).abs() < 0.001, "{wide}");
        assert!((compact - 32.4).abs() < 0.001, "{compact}");
        let pitch_wide = wide + 8.0 + 16.0;
        let pitch_compact = compact + 8.0 + 16.0;
        // Physical 125 % rows: 39.15 + 8 + 16 = 63.15 DIP = 78.94 px.
        assert!((pitch_wide * 1.25 - 78.94).abs() < 0.05, "{pitch_wide}");
        assert!(
            (pitch_compact * 1.25 - 70.5).abs() < 0.05,
            "{pitch_compact}"
        );
        // DirectWrite starts the focused ink slightly lower than Qt's box.
        assert!((LYRICS_DRAW_OFFSET - 4.6).abs() < 0.001);
    }

    #[test]
    fn metadata_rows_clear_the_reaction_capsule_and_stay_inside_meta() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let geometry = geometry(layout);
        let artist_y = geometry.meta.y + ARTIST_ROW_OFFSET;
        let album_y = geometry.meta.y + ALBUM_ROW_OFFSET;
        assert!(artist_y >= geometry.meta.y + REACTION_HEIGHT + 5.0);
        assert!(album_y - artist_y >= 24.0);
        assert!(album_y + 18.0 <= geometry.meta.bottom() + 0.01);
        assert!((album_y - artist_y - 25.2).abs() < 0.001);
    }

    #[test]
    fn lyric_layer_revision_tracks_active_verse_and_text_only() {
        let mut lines: Vec<_> = (0..8)
            .map(|index| ciacco_core::models::LyricsLine {
                time_ms: (index + 1) * 1000,
                text: format!("Verso {}", index + 1),
                words: Vec::new(),
            })
            .collect();
        let mut ui = crate::state::UiState::default();
        ui.open_now_playing();
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let area = geometry(layout).lyrics;
        let library = crate::state::LibraryData::default();
        let player = ciacco_core::contracts::PlayerSnapshot::default();
        let queue = Vec::new();
        let settings = ciacco_core::models::AppSettings::default();
        let theme = crate::theme::Theme::dark();
        let scroll = crate::views::ScrollState::default();
        let key_at = |position_ms: u64, lines: &[ciacco_core::models::LyricsLine]| -> u64 {
            let progress = ciacco_core::models::PlaybackProgress {
                is_playing: true,
                is_paused: false,
                track_id: Some(1),
                position_ms,
                duration_ms: 60_000,
                level: 0.0,
                level_low: 0.0,
                level_mid: 0.0,
                level_high: 0.0,
                stereo_pan: 0.0,
                kick_impulse: 0.0,
                meters: ciacco_core::models::AudioMeters::default(),
            };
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
                lyrics: lines,
                current_cover_path: None,
                effect: None,
                single_click_play: true,
                dpr: 1.0,
            };
            lyrics_layer_key(&model, area)
        };
        // Time moving inside one verse reuses the layer; crossing the next
        // timestamp or editing a line invalidates it.
        let first = key_at(1_400, &lines);
        assert_eq!(first, key_at(1_900, &lines));
        let second = key_at(2_600, &lines);
        assert_ne!(first, second);
        assert_eq!(second, key_at(2_900, &lines));
        lines[4].text = "Texto nuevo".into();
        assert_ne!(second, key_at(2_600, &lines));
    }

    #[test]
    fn lyric_lens_spreads_and_softens_distant_verses() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let area = geometry(layout).lyrics;
        let focus_band = (area.h * 0.34).floor();
        let aperture = area.y + focus_band + 14.0;
        let centers = [
            aperture - 180.0,
            aperture - 110.0,
            aperture - 55.0,
            aperture,
            aperture + 55.0,
            aperture + 120.0,
            aperture + 220.0,
        ];
        let lens: Vec<f32> = centers
            .into_iter()
            .map(|center| lyric_lens_distance(center, area, focus_band))
            .collect();
        assert!(lens[..=3].windows(2).all(|pair| pair[0] > pair[1]));
        assert!(lens[3..].windows(2).all(|pair| pair[0] < pair[1]));
        let emphasis: Vec<f32> = lens.iter().map(|value| lyric_emphasis(*value)).collect();
        assert!(emphasis[..=3].windows(2).all(|pair| pair[0] < pair[1]));
        assert!(emphasis[3..].windows(2).all(|pair| pair[0] > pair[1]));
        assert!(emphasis.iter().all(|value| (0.37..=0.64).contains(value)));
        let blur: Vec<f32> = lens.iter().map(|value| lyric_blur_radius(*value)).collect();
        assert!(blur[..=3].windows(2).all(|pair| pair[0] >= pair[1]));
        assert!(blur[3..].windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(lyric_blur_radius(1.0) > 8.7);
        assert_eq!(lyric_stage_mask(area.y, area), 0.0);
        assert_eq!(lyric_stage_mask(area.bottom(), area), 0.0);
        assert_eq!(lyric_stage_mask(area.y + area.h * 0.5, area), 1.0);
    }

    #[test]
    fn local_reactions_follow_measured_title_and_form_one_capsule() {
        let meta = Rect {
            x: 131.0,
            y: 493.0,
            w: 376.0,
            h: 89.0,
        };
        let (capsule, heart, dislike) = reaction_geometry(meta, 117.0);
        assert!((capsule.x - 262.0).abs() < 0.001);
        assert!((capsule.y - meta.y).abs() < 0.001);
        assert!((capsule.w - 80.0).abs() < 0.001);
        assert!((capsule.h - 40.0).abs() < 0.001);
        assert!((heart.x - capsule.x - 4.0).abs() < 0.001);
        assert!((dislike.right() - capsule.right() + 4.0).abs() < 0.001);
        assert!((heart.y + heart.h * 0.5 - capsule.y - capsule.h * 0.5).abs() < 0.001);
        assert!((heart.w - 36.0).abs() < 0.001);
        // Long titles cannot push the capsule outside the metadata column.
        let (clamped, _, _) = reaction_geometry(meta, 900.0);
        assert!((clamped.right() - meta.right()).abs() < 0.001);
        // The same real-time estimate used by hit testing stays within the
        // Segoe UI advance of the synthetic title (DirectWrite measured
        // 115-117 logical px before QML's negative tracking).
        let estimate = estimated_title_width("Pista 001");
        assert!((estimate - 117.0).abs() < 7.0, "{estimate}");
    }

    #[test]
    fn overlap_compensated_blur_taps_preserve_requested_ink() {
        let desired = 0.72_f32;
        let first = blur_tap_alpha(desired, 0.3, 1.0);
        let second = blur_tap_alpha(desired, 0.7, 1.0);
        assert!(
            (first - (1.0 - 0.28_f32.powf(0.3))).abs() < 0.00001,
            "{first}"
        );
        assert!(
            (second - (1.0 - 0.28_f32.powf(0.7))).abs() < 0.00001,
            "{second}"
        );
        assert!(((1.0 - first) * (1.0 - second) - (1.0 - desired)).abs() < 0.0001);
        assert_eq!(blur_tap_alpha(0.0, 0.4, 1.0), 0.0);
    }
}
