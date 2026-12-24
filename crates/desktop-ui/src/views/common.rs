use crate::gfx::{Align, Color, FontFace, Renderer, Weight};
use crate::layout::Rect;

pub fn format_duration(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn text(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rect,
    size: f32,
    weight: Weight,
    align: Align,
    color: Color,
) {
    renderer.draw_text(
        value, bounds.x, bounds.y, bounds.w, bounds.h, size, weight, align, color,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn text_tracked(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rect,
    size: f32,
    weight: Weight,
    align: Align,
    color: Color,
    tracking: f32,
) {
    renderer.draw_text_face_tracked(
        value,
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        size,
        weight,
        FontFace::Ui,
        align,
        color,
        tracking,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn text_face(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rect,
    size: f32,
    weight: Weight,
    face: FontFace,
    align: Align,
    color: Color,
) {
    renderer.draw_text_face(
        value, bounds.x, bounds.y, bounds.w, bounds.h, size, weight, face, align, color,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn text_face_tracked(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rect,
    size: f32,
    weight: Weight,
    face: FontFace,
    align: Align,
    color: Color,
    tracking: f32,
) {
    renderer.draw_text_face_tracked(
        value, bounds.x, bounds.y, bounds.w, bounds.h, size, weight, face, align, color, tracking,
    );
}

pub fn text_centered(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rect,
    size: f32,
    weight: Weight,
    align: Align,
    color: Color,
) {
    renderer.draw_text_vcenter(
        value,
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        size,
        weight,
        FontFace::Ui,
        align,
        color,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn text_centered_tracked(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rect,
    size: f32,
    weight: Weight,
    align: Align,
    color: Color,
    tracking: f32,
) {
    renderer.draw_text_vcenter_tracked(
        value,
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        size,
        weight,
        FontFace::Ui,
        align,
        color,
        tracking,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn text_face_centered(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rect,
    size: f32,
    weight: Weight,
    face: FontFace,
    align: Align,
    color: Color,
) {
    renderer.draw_text_vcenter(
        value, bounds.x, bounds.y, bounds.w, bounds.h, size, weight, face, align, color,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn text_face_centered_tracked(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rect,
    size: f32,
    weight: Weight,
    face: FontFace,
    align: Align,
    color: Color,
    tracking: f32,
) {
    renderer.draw_text_vcenter_tracked(
        value, bounds.x, bounds.y, bounds.w, bounds.h, size, weight, face, align, color, tracking,
    );
}

pub fn icon(renderer: &mut Renderer, glyph: &str, bounds: Rect, color: Color) {
    let size = bounds.w.min(bounds.h);
    use super::icons;
    let x = bounds.x + (bounds.w - size) * 0.5;
    let y = bounds.y + (bounds.h - size) * 0.5;
    let filled = matches!(
        glyph,
        icons::PLAY | icons::PAUSE | icons::NEXT | icons::PREVIOUS | icons::HEART_FILLED
    );
    if !renderer.draw_glyph(icons::path_name(glyph), x, y, size, filled, color) {
        renderer.draw_icon(glyph, bounds.x, bounds.y, bounds.w, bounds.h, size, color);
    }
}

pub fn icon_stroked(
    renderer: &mut Renderer,
    glyph: &str,
    bounds: Rect,
    stroke_width: f32,
    color: Color,
) {
    let size = bounds.w.min(bounds.h);
    use super::icons;
    let x = bounds.x + (bounds.w - size) * 0.5;
    let y = bounds.y + (bounds.h - size) * 0.5;
    let filled = matches!(
        glyph,
        icons::PLAY | icons::PAUSE | icons::NEXT | icons::PREVIOUS | icons::HEART_FILLED
    );
    if !renderer.draw_glyph_stroked(
        icons::path_name(glyph),
        x,
        y,
        size,
        filled,
        stroke_width,
        color,
    ) {
        renderer.draw_icon(glyph, bounds.x, bounds.y, bounds.w, bounds.h, size, color);
    }
}

pub fn icon_flipped(renderer: &mut Renderer, glyph: &str, bounds: Rect, color: Color) {
    let size = bounds.w.min(bounds.h);
    use super::icons;
    let x = bounds.x + (bounds.w - size) * 0.5;
    let y = bounds.y + (bounds.h - size) * 0.5;
    let filled = matches!(
        glyph,
        icons::PLAY | icons::PAUSE | icons::NEXT | icons::PREVIOUS | icons::HEART_FILLED
    );
    if !renderer.draw_glyph_stroked_flipped(icons::path_name(glyph), x, y, size, filled, 1.8, color)
    {
        renderer.draw_icon(glyph, bounds.x, bounds.y, bounds.w, bounds.h, size, color);
    }
}

pub fn panel(renderer: &mut Renderer, bounds: Rect, radius: f32, top: Color, bottom: Color) {
    renderer.draw_gradient_v(bounds.x, bounds.y, bounds.w, bounds.h, radius, top, bottom);
}

pub fn border(renderer: &mut Renderer, bounds: Rect, radius: f32, color: Color) {
    renderer.stroke_rect(bounds.x, bounds.y, bounds.w, bounds.h, radius, color);
}

pub fn ellipsis(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }
    let mut out: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
