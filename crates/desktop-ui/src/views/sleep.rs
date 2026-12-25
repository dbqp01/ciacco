use super::common::{border, icon, text_centered};
use super::{ControlId, ViewModel};
use crate::gfx::{Align, Renderer, Weight};
use crate::layout::{Rect, ShellLayout};
use ciacco_core::contracts::SleepTimerMode::{self, EndOfTrack, Minutes, Off};

pub const OPTIONS: [(SleepTimerMode, &str); 6] = [
    (Off, "Desactivado"),
    (EndOfTrack, "Al terminar la pista"),
    (Minutes(15), "15 minutos"),
    (Minutes(30), "30 minutos"),
    (Minutes(45), "45 minutos"),
    (Minutes(60), "60 minutos"),
];
const ROW: f32 = 40.0;

fn bounds(layout: ShellLayout, (x, y): (i32, i32)) -> Rect {
    let w = 200.0;
    let h = ROW * OPTIONS.len() as f32 + 12.0;
    Rect {
        x: (x as f32 - 18.0).clamp(4.0, (layout.width - w - 4.0).max(4.0)),
        y: (y as f32 - h - 24.0).clamp(4.0, (layout.height - h - 4.0).max(4.0)),
        w,
        h,
    }
}

fn row(area: Rect, i: usize) -> Rect {
    Rect {
        x: area.x + 1.0,
        y: area.y + ROW * i as f32 + if i < 2 { 1.0 } else { 11.0 },
        w: area.w - 2.0,
        h: ROW,
    }
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    let area = bounds(model.layout, model.ui.sleep_anchor?);
    Some(
        (0..OPTIONS.len())
            .find(|&i| row(area, i).contains(x, y))
            .map_or(ControlId::SleepDismiss, ControlId::SleepChoice),
    )
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let Some(anchor) = model.ui.sleep_anchor else {
        return;
    };
    let area = bounds(model.layout, anchor);
    let theme = model.theme;
    renderer.draw_rect(area.x, area.y, area.w, area.h, 0.0, theme.bg);
    border(renderer, area, 0.0, theme.text_secondary);
    renderer.draw_rect(
        area.x + 1.0,
        area.y + 85.0,
        area.w - 2.0,
        1.0,
        0.0,
        theme.border_strong,
    );
    for (i, &(mode, label)) in OPTIONS.iter().enumerate() {
        let r = row(area, i);
        let focused = model.ui.sleep_index.min(OPTIONS.len() - 1) == i;
        if focused || model.hover == Some(ControlId::SleepChoice(i)) {
            renderer.draw_rect(r.x, r.y, r.w, r.h, 0.0, theme.hover);
        }
        if focused {
            border(renderer, r, 0.0, theme.accent);
        }
        if model.player.sleep_timer_mode == mode {
            icon(
                renderer,
                "check",
                Rect {
                    x: r.x + 10.0,
                    y: r.y + 11.0,
                    w: 18.0,
                    h: 18.0,
                },
                theme.text_secondary,
            );
        }
        text_centered(
            renderer,
            label,
            Rect {
                x: r.x + 38.0,
                w: r.w - 40.0,
                ..r
            },
            12.0,
            Weight::Normal,
            Align::Left,
            theme.text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timer_stays_inside_both_player_layouts() {
        for immersive in [false, true] {
            let layout = ShellLayout::compute(960.0, 620.0, false, immersive);
            for pos in [(959, 600), (0, 0), (130, 540)] {
                let menu = bounds(layout, pos);
                assert!(menu.is_within(layout.window()));
                for i in 0..OPTIONS.len() {
                    assert!(row(menu, i).is_within(menu));
                }
            }
        }
    }
}
