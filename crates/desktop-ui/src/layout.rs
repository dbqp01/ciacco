//! Shell geometry shared by drawing and hit testing.
//!
//! Coordinates are logical window pixels with the origin at the top-left.
//! Rectangles are half-open: `x` and `y` are included, `right()` and
//! `bottom()` are excluded.

use crate::theme::{FOOTER_HEIGHT, SIDEBAR_WIDTH, TITLEBAR_HEIGHT};

pub const INITIAL_WIDTH: f32 = 1280.0;
pub const INITIAL_HEIGHT: f32 = 800.0;
pub const MIN_WIDTH: f32 = 960.0;
pub const MIN_HEIGHT: f32 = 620.0;
pub const MAX_WIDTH: f32 = 16_384.0;
pub const MAX_HEIGHT: f32 = 16_384.0;
pub const COMPACT_BREAKPOINT: f32 = 1000.0;
pub const COMPACT_SIDEBAR_WIDTH: f32 = 64.0;
pub const DOCK_COMPACT_BREAKPOINT: f32 = 1080.0;
pub const QUEUE_WIDTH: f32 = 326.0;

const SIDEBAR_BRAND_HEIGHT: f32 = 62.0;
const SIDEBAR_SEARCH_TOP: f32 = 4.0;
const NAV_ROW_HEIGHT: f32 = 38.0;
const NAV_ROW_HEIGHT_COMPACT: f32 = 44.0;
const NAV_SPACING: f32 = 2.0;
const NAV_SPACING_COMPACT: f32 = 1.0;
const NAV_HEADING_HEIGHT: f32 = 22.0;
const NAV_GROUP_GAP: f32 = 14.0;
const SIDEBAR_FOOTER_HEIGHT: f32 = 92.0;
const SIDEBAR_FOOTER_HEIGHT_COMPACT: f32 = 103.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const EMPTY: Self = Self {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };

    /// Creates a finite, non-negative rectangle.
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Option<Self> {
        let rect = Self { x, y, w, h };
        rect.is_valid().then_some(rect)
    }

    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.w.is_finite()
            && self.h.is_finite()
            && self.w >= 0.0
            && self.h >= 0.0
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    /// Half-open hit test: left/top are inside, right/bottom are outside.
    pub fn contains(self, x: f32, y: f32) -> bool {
        self.is_valid()
            && x.is_finite()
            && y.is_finite()
            && x >= self.x
            && x < self.right()
            && y >= self.y
            && y < self.bottom()
    }

    /// Shrinks by `amount` on every side; negative values expand. If the
    /// rectangle collapses, it stays centred on its original midpoint.
    pub fn inset(self, amount: f32) -> Self {
        if !self.is_valid() || !amount.is_finite() {
            return Self::EMPTY;
        }
        let inset_w = self.w - amount * 2.0;
        let inset_h = self.h - amount * 2.0;
        let (x, w) = if inset_w >= 0.0 {
            (self.x + amount, inset_w)
        } else {
            (self.x + self.w * 0.5, 0.0)
        };
        let (y, h) = if inset_h >= 0.0 {
            (self.y + amount, inset_h)
        } else {
            (self.y + self.h * 0.5, 0.0)
        };
        let result = Self { x, y, w, h };
        if result.is_valid() {
            result
        } else {
            Self::EMPTY
        }
    }

    /// Returns the overlapping area, or `EMPTY` when the rectangles do not
    /// overlap (including edge-only contact).
    pub fn intersect(self, other: Self) -> Self {
        if !self.is_valid() || !other.is_valid() {
            return Self::EMPTY;
        }
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            return Self::EMPTY;
        }
        Self {
            x: left,
            y: top,
            w: right - left,
            h: bottom - top,
        }
    }

    pub fn is_within(self, outer: Self) -> bool {
        self.is_valid()
            && outer.is_valid()
            && self.x >= outer.x
            && self.y >= outer.y
            && self.right() <= outer.right()
            && self.bottom() <= outer.bottom()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellLayout {
    pub width: f32,
    pub height: f32,
    pub compact: bool,

    pub titlebar: Rect,
    pub sidebar: Rect,
    pub stage: Rect,
    pub footer: Rect,
    pub queue_open: Option<Rect>,
    pub now_playing: bool,
    pub queue_width: f32,

    pub brand: Rect,
    pub search: Rect,
    pub nav: Rect,
    pub sidebar_footer: Rect,

    pub dock_cover: Rect,
    pub dock_meta: Rect,
    pub dock_transport: Rect,
    pub dock_seek: Rect,
    pub dock_actions: Rect,
    pub dock_volume: Rect,
}

impl ShellLayout {
    pub fn compute(width: f32, height: f32, queue_open: bool, now_playing: bool) -> Self {
        let width = clamp_dimension(width, MIN_WIDTH, MAX_WIDTH);
        let height = clamp_dimension(height, MIN_HEIGHT, MAX_HEIGHT);
        let compact = width <= COMPACT_BREAKPOINT;

        let titlebar = Rect {
            x: 0.0,
            y: 0.0,
            w: width,
            h: TITLEBAR_HEIGHT,
        };

        let footer_height = if now_playing { 0.0 } else { FOOTER_HEIGHT };
        let content_bottom = (height - footer_height).max(TITLEBAR_HEIGHT);
        let content_height = (content_bottom - TITLEBAR_HEIGHT).max(0.0);

        let sidebar_width = if compact {
            COMPACT_SIDEBAR_WIDTH
        } else {
            SIDEBAR_WIDTH
        };
        let sidebar = Rect {
            x: 0.0,
            y: 0.0,
            w: sidebar_width,
            h: content_bottom,
        };

        let available_width = (width - sidebar.right()).max(0.0);
        let stage_width = available_width.min(1600.0);
        let stage = Rect {
            x: sidebar.right() + (available_width - stage_width) * 0.5,
            y: TITLEBAR_HEIGHT,
            w: stage_width,
            h: content_height,
        };

        let footer = Rect {
            x: 0.0,
            y: content_bottom,
            w: width,
            h: footer_height,
        };

        let queue_width = QUEUE_WIDTH.min(stage.w);
        let queue_open = queue_open.then(|| Rect {
            x: (width - queue_width).max(0.0),
            y: 0.0,
            w: queue_width,
            h: content_bottom,
        });

        let brand = Rect {
            x: sidebar.x,
            y: sidebar.y,
            w: sidebar.w,
            h: SIDEBAR_BRAND_HEIGHT.min(sidebar.h),
        };
        let nav_width = if compact {
            (sidebar.w - 4.0).max(0.0)
        } else {
            (sidebar.w - 25.0).max(0.0)
        };
        let nav_inset = if compact {
            ((sidebar.w - nav_width - 1.0) * 0.5).max(0.0)
        } else {
            12.0
        };
        let search = if compact {
            Rect {
                x: sidebar.x + nav_inset,
                y: brand.bottom() + SIDEBAR_SEARCH_TOP,
                w: nav_width,
                h: 40.0_f32
                    .min(sidebar.bottom() - (brand.bottom() + SIDEBAR_SEARCH_TOP))
                    .max(0.0),
            }
        } else {
            Rect {
                x: sidebar.x + 12.0,
                y: brand.bottom() + SIDEBAR_SEARCH_TOP,
                w: nav_width,
                h: 36.0_f32
                    .min(sidebar.bottom() - (brand.bottom() + SIDEBAR_SEARCH_TOP))
                    .max(0.0),
            }
        };

        let sidebar_footer_height = if compact {
            SIDEBAR_FOOTER_HEIGHT_COMPACT
        } else {
            SIDEBAR_FOOTER_HEIGHT
        }
        .min(sidebar.h);
        let sidebar_footer = Rect {
            x: sidebar.x,
            y: sidebar.bottom() - sidebar_footer_height,
            w: sidebar.w,
            h: sidebar_footer_height,
        };
        let nav_y = if compact {
            search.bottom() + 4.0
        } else {
            search.bottom() + 16.0
        };
        let nav = Rect {
            x: sidebar.x,
            y: nav_y.min(sidebar_footer.y),
            w: sidebar.w,
            h: (sidebar_footer.y - nav_y).max(0.0),
        };

        let empty_dock = Rect {
            x: 0.0,
            y: height,
            w: 0.0,
            h: 0.0,
        };
        let dock = if now_playing {
            DockRects {
                cover: empty_dock,
                meta: empty_dock,
                transport: empty_dock,
                seek: empty_dock,
                actions: empty_dock,
                volume: empty_dock,
            }
        } else {
            compute_dock(width, footer)
        };

        Self {
            width,
            height,
            compact,
            titlebar,
            sidebar,
            stage,
            footer,
            queue_open,
            now_playing,
            queue_width,
            brand,
            search,
            nav,
            sidebar_footer,
            dock_cover: dock.cover,
            dock_meta: dock.meta,
            dock_transport: dock.transport,
            dock_seek: dock.seek,
            dock_actions: dock.actions,
            dock_volume: dock.volume,
        }
    }

    pub fn window(&self) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            w: self.width,
            h: self.height,
        }
    }

    pub fn nav_row(&self, index: usize) -> Option<Rect> {
        if !self.nav.is_valid() || self.nav.h <= 0.0 || self.nav.w <= 0.0 {
            return None;
        }
        let (row_h, spacing, inset, width) = self.nav_metrics();
        let y = if self.compact {
            self.nav.y as f64 + 2.0 + index as f64 * f64::from(row_h + spacing)
        } else if index == 0 {
            self.nav.y as f64 + 2.0 + f64::from(NAV_HEADING_HEIGHT) + f64::from(spacing)
        } else {
            let first_row_bottom = self.nav.y + 2.0 + NAV_HEADING_HEIGHT + spacing + row_h;
            let group_two_top = first_row_bottom + NAV_GROUP_GAP + NAV_HEADING_HEIGHT + spacing;
            group_two_top as f64 + (index - 1) as f64 * f64::from(row_h + spacing)
        };
        if !y.is_finite() || y > f32::MAX as f64 {
            return None;
        }
        Rect::new(self.nav.x + inset, y as f32, width, row_h)
    }

    /// Group headings in the scrolling rail. Compact mode hides them.
    pub fn nav_heading(&self, index: usize) -> Option<Rect> {
        if self.compact || self.nav.w <= 0.0 || self.nav.h <= 0.0 || index > 1 {
            return None;
        }
        let y = if index == 0 {
            self.nav.y + 2.0
        } else {
            let first_row = self.nav_row(0)?;
            first_row.bottom() + NAV_GROUP_GAP
        };
        Rect::new(
            self.nav.x + 24.0,
            y,
            (self.nav.w - 36.0).max(0.0),
            NAV_HEADING_HEIGHT,
        )
    }

    /// Destinations in the scrolling rail, in visual order. Rows may extend
    /// below `nav` when the list scrolls; callers clip against `nav`.
    pub fn nav_rows(&self, count: usize) -> Vec<Rect> {
        let mut rows = Vec::with_capacity(count.min(256));
        for index in 0..count {
            let Some(row) = self.nav_row(index) else {
                break;
            };
            rows.push(row);
        }
        rows
    }

    /// Plugin and Settings rows pinned to the bottom of the rail.
    pub fn pinned_nav_rows(&self) -> [Rect; 2] {
        let (row_h, spacing, inset, width) = self.nav_metrics();
        let first_y = self.sidebar_footer.y + 6.0;
        [
            Rect {
                x: self.sidebar.x + inset,
                y: first_y,
                w: width,
                h: row_h,
            },
            Rect {
                x: self.sidebar.x + inset,
                y: first_y + row_h + spacing,
                w: width,
                h: row_h,
            },
        ]
    }

    /// Drag/click rectangle of the central seek slider, excluding time labels.
    pub fn dock_seek_slider(&self) -> Rect {
        if self.now_playing || self.dock_seek.w <= 100.0 {
            return Rect::EMPTY;
        }
        Rect {
            x: self.dock_seek.x + 50.0,
            y: self.dock_seek.y - 1.0,
            w: self.dock_seek.w - 100.0,
            h: 20.0,
        }
    }

    /// Slider portion of the right-hand volume cluster, excluding its mute button.
    pub fn dock_volume_slider(&self) -> Rect {
        if self.now_playing || self.dock_volume.w <= 42.0 {
            return Rect::EMPTY;
        }
        Rect {
            x: self.dock_volume.x + 42.0,
            y: self.dock_volume.y + 8.0,
            w: self.dock_volume.w - 42.0,
            h: 20.0,
        }
    }

    fn nav_metrics(&self) -> (f32, f32, f32, f32) {
        if self.compact {
            (
                NAV_ROW_HEIGHT_COMPACT,
                NAV_SPACING_COMPACT,
                1.5,
                (self.sidebar.w - 4.0).max(0.0),
            )
        } else {
            (
                NAV_ROW_HEIGHT,
                NAV_SPACING,
                12.0,
                (self.sidebar.w - 25.0).max(0.0),
            )
        }
    }
}

#[derive(Clone, Copy)]
struct DockRects {
    cover: Rect,
    meta: Rect,
    transport: Rect,
    seek: Rect,
    actions: Rect,
    volume: Rect,
}

fn compute_dock(width: f32, footer: Rect) -> DockRects {
    let compact_dock = width <= DOCK_COMPACT_BREAKPOINT;
    let zone_gap = if compact_dock { 14.0 } else { 20.0 };
    let volume_bar_width = if compact_dock { 72.0 } else { 96.0 };
    let volume_width = 36.0 + 6.0 + volume_bar_width;
    let center_y = footer.y + footer.h * 0.5;
    let center_top = center_y - 31.0;

    let (button_width, button_spacing, center_x, center_width) = if compact_dock {
        let button_width = 36.0;
        let button_spacing = 6.0;
        let right_width = button_width * 4.0 + button_spacing * 4.0 + volume_width;
        let right_x = width - 18.0 - right_width;
        let center_width = (right_x - 2.0 * zone_gap - 10.0 - 202.0).clamp(260.0, 420.0);
        let center_x = right_x - zone_gap - center_width;
        (button_width, button_spacing, center_x, center_width)
    } else {
        let center_width = 560.0;
        let center_x = (width - center_width - 8.0) * 0.5;
        let budget = (width - 18.0 - center_x - center_width - volume_width) / 4.0;
        let button_width = (budget.floor() - 6.0).clamp(24.0, 36.0);
        let button_spacing = (budget.floor() - button_width).clamp(0.0, 6.0);
        (button_width, button_spacing, center_x, center_width)
    };

    let left_x = 10.0;
    let left_width = (center_x - zone_gap - left_x).max(0.0);
    let left_right = left_x + left_width;
    let cover_x = left_x + if compact_dock { 2.0 } else { 4.0 };
    let cover = Rect {
        x: cover_x,
        y: center_y - 30.0,
        w: 60.0,
        h: 60.0,
    };
    let meta_x = cover.right() + 12.0;
    let meta = Rect {
        x: meta_x,
        y: center_y - 22.0,
        w: (left_right - 48.0 - meta_x).max(0.0),
        h: 44.0,
    };

    let transport_width = 240.0;
    let transport = Rect {
        x: center_x + (center_width - transport_width) * 0.5,
        y: center_top,
        w: transport_width,
        h: 40.0,
    };
    let seek = Rect {
        x: center_x,
        y: transport.bottom() + 4.0,
        w: center_width,
        h: 18.0,
    };

    let actions_width = button_width * 4.0 + button_spacing * 3.0;
    let right_width = actions_width + button_spacing + volume_width;
    let right_x = width - 18.0 - right_width;
    let actions = Rect {
        x: right_x,
        y: center_y - 18.0,
        w: actions_width,
        h: 36.0,
    };
    let volume = Rect {
        x: actions.right() + button_spacing,
        y: center_y - 18.0,
        w: volume_width,
        h: 36.0,
    };

    DockRects {
        cover,
        meta,
        transport,
        seek,
        actions,
        volume,
    }
}

fn clamp_dimension(value: f32, minimum: f32, maximum: f32) -> f32 {
    if value.is_finite() {
        value.clamp(minimum, maximum)
    } else {
        minimum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.001,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_rect(rect: Rect, x: f32, y: f32, w: f32, h: f32) {
        assert_close(rect.x, x);
        assert_close(rect.y, y);
        assert_close(rect.w, w);
        assert_close(rect.h, h);
    }

    fn assert_within_shell(layout: &ShellLayout) {
        let window = layout.window();
        for rect in [
            layout.titlebar,
            layout.sidebar,
            layout.stage,
            layout.footer,
            layout.brand,
            layout.search,
            layout.nav,
            layout.sidebar_footer,
            layout.dock_cover,
            layout.dock_meta,
            layout.dock_transport,
            layout.dock_seek,
            layout.dock_actions,
            layout.dock_volume,
        ] {
            assert!(rect.is_valid(), "invalid rect: {rect:?}");
            assert!(rect.is_within(window), "outside shell: {rect:?}");
        }
        if let Some(queue) = layout.queue_open {
            assert!(queue.is_valid());
            assert!(queue.is_within(window));
        }
        for row in layout.nav_rows(8) {
            assert!(row.is_valid());
            assert!(row.x >= layout.sidebar.x);
            assert!(row.right() <= layout.sidebar.right());
        }
    }

    #[test]
    fn computes_initial_1280_by_800_layout() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        assert!(!layout.compact);
        assert_eq!(layout.width, 1280.0);
        assert_eq!(layout.height, 800.0);
        assert_rect(layout.titlebar, 0.0, 0.0, 1280.0, 34.0);
        assert_rect(layout.sidebar, 0.0, 0.0, 216.0, 712.0);
        assert_rect(layout.stage, 216.0, 34.0, 1064.0, 678.0);
        assert_rect(layout.footer, 0.0, 712.0, 1280.0, 88.0);
        assert_rect(layout.brand, 0.0, 0.0, 216.0, 62.0);
        assert_rect(layout.search, 12.0, 66.0, 191.0, 36.0);
        assert_rect(layout.sidebar_footer, 0.0, 620.0, 216.0, 92.0);
        assert_rect(layout.nav, 0.0, 118.0, 216.0, 502.0);
        assert_rect(layout.dock_cover, 14.0, 726.0, 60.0, 60.0);
        assert_rect(layout.dock_transport, 516.0, 725.0, 240.0, 40.0);
        assert_rect(layout.dock_seek, 356.0, 769.0, 560.0, 18.0);
        assert_rect(layout.dock_seek_slider(), 406.0, 768.0, 460.0, 20.0);
        assert_rect(layout.dock_actions, 956.0, 738.0, 162.0, 36.0);
        assert_rect(layout.dock_volume, 1124.0, 738.0, 138.0, 36.0);
        assert_rect(layout.dock_volume_slider(), 1166.0, 746.0, 96.0, 20.0);
        assert_within_shell(&layout);
    }

    #[test]
    fn computes_minimum_960_by_620_layout_in_compact_mode() {
        let layout = ShellLayout::compute(960.0, 620.0, false, false);
        assert!(layout.compact);
        assert_rect(layout.sidebar, 0.0, 0.0, 64.0, 532.0);
        assert_rect(layout.stage, 64.0, 34.0, 896.0, 498.0);
        assert_rect(layout.footer, 0.0, 532.0, 960.0, 88.0);
        assert_rect(layout.search, 1.5, 66.0, 60.0, 40.0);
        assert_rect(layout.sidebar_footer, 0.0, 429.0, 64.0, 103.0);
        assert_rect(layout.nav, 0.0, 110.0, 64.0, 319.0);
        assert_rect(layout.dock_cover, 12.0, 546.0, 60.0, 60.0);
        assert_rect(layout.dock_transport, 316.0, 545.0, 240.0, 40.0);
        assert_rect(layout.dock_seek, 226.0, 589.0, 420.0, 18.0);
        assert_rect(layout.dock_actions, 660.0, 558.0, 162.0, 36.0);
        assert_rect(layout.dock_volume, 828.0, 558.0, 114.0, 36.0);
        assert_within_shell(&layout);
    }

    #[test]
    fn breakpoint_is_compact_at_1000_and_full_at_1001() {
        let at_breakpoint = ShellLayout::compute(1000.0, 800.0, false, false);
        assert!(at_breakpoint.compact);
        assert_eq!(at_breakpoint.sidebar.w, 64.0);

        let above = ShellLayout::compute(1001.0, 800.0, false, false);
        assert!(!above.compact);
        assert_eq!(above.sidebar.w, 216.0);
        assert!(above.dock_transport.x > above.stage.x);
        assert!(above.dock_actions.x >= above.dock_transport.right());
    }

    #[test]
    fn queue_drawer_sits_right_of_stage_and_above_footer() {
        let layout = ShellLayout::compute(1280.0, 800.0, true, false);
        let queue = layout.queue_open.expect("queue should be open");
        assert_eq!(layout.queue_width, 326.0);
        assert_rect(queue, 954.0, 0.0, 326.0, 712.0);
        assert_eq!(queue.bottom(), layout.footer.y);
        assert!(queue.x >= layout.sidebar.right());
        assert_within_shell(&layout);
    }

    #[test]
    fn now_playing_hides_footer_and_extends_stage_to_bottom() {
        let layout = ShellLayout::compute(1280.0, 800.0, true, true);
        assert!(layout.now_playing);
        assert_eq!(layout.footer.h, 0.0);
        assert_eq!(layout.footer.y, 800.0);
        assert_rect(layout.stage, 216.0, 34.0, 1064.0, 766.0);
        assert_eq!(layout.stage.bottom(), layout.height);
        let queue = layout.queue_open.expect("queue should be open");
        assert_rect(queue, 954.0, 0.0, 326.0, 800.0);
        assert_eq!(layout.dock_cover.w, 0.0);
        assert_eq!(layout.dock_cover.h, 0.0);
        assert_eq!(layout.dock_cover.y, layout.height);
        assert_eq!(layout.dock_seek_slider(), Rect::EMPTY);
        assert_within_shell(&layout);
    }

    #[test]
    fn dock_breakpoint_changes_composition_at_1080_and_1081() {
        let compact = ShellLayout::compute(1080.0, 800.0, false, false);
        assert!(compact.dock_volume.w == 114.0);
        let normal = ShellLayout::compute(1081.0, 800.0, false, false);
        assert_close(normal.dock_transport.w, 240.0);
        assert_eq!(normal.dock_volume.w, 138.0);
        assert!(normal.dock_transport.right() <= normal.dock_actions.x);
    }

    #[test]
    fn rect_half_open_edges_and_operations_are_safe() {
        let rect = Rect::new(10.0, 20.0, 100.0, 50.0).unwrap();
        assert!(!rect.contains(f32::NAN, 30.0));
        assert!(rect.contains(10.0, 20.0));
        assert!(rect.contains(109.999, 69.999));
        assert!(!rect.contains(110.0, 20.0));
        assert!(!rect.contains(10.0, 70.0));
        assert_rect(rect.inset(5.0), 15.0, 25.0, 90.0, 40.0);
        assert_eq!(rect.inset(100.0), Rect::new(60.0, 45.0, 0.0, 0.0).unwrap());
        assert_eq!(Rect::new(f32::NAN, 0.0, 1.0, 1.0), None);
        assert_eq!(Rect::new(0.0, 0.0, -1.0, 1.0), None);

        let other = Rect::new(100.0, 60.0, 20.0, 20.0).unwrap();
        assert_rect(rect.intersect(other), 100.0, 60.0, 10.0, 10.0);
        let touching = Rect::new(110.0, 20.0, 10.0, 10.0).unwrap();
        assert_eq!(rect.intersect(touching), Rect::EMPTY);
    }

    #[test]
    fn zero_and_non_finite_dimensions_clamp_to_minimum() {
        for (width, height) in [
            (0.0, 0.0),
            (-10.0, -10.0),
            (f32::NAN, f32::INFINITY),
            (f32::NEG_INFINITY, f32::NAN),
        ] {
            let layout = ShellLayout::compute(width, height, false, false);
            assert_eq!(layout.width, MIN_WIDTH);
            assert_eq!(layout.height, MIN_HEIGHT);
            assert_within_shell(&layout);
        }
    }

    #[test]
    fn navigation_rows_match_rail_metrics() {
        let full = ShellLayout::compute(1280.0, 800.0, false, false);
        let rows = full.nav_rows(8);
        assert_eq!(rows.len(), 8);
        assert_rect(rows[0], 12.0, 144.0, 191.0, 38.0);
        assert_rect(rows[1], 12.0, 220.0, 191.0, 38.0);
        assert_rect(rows[7], 12.0, 460.0, 191.0, 38.0);
        assert_rect(full.nav_heading(0).unwrap(), 24.0, 120.0, 180.0, 22.0);
        assert_rect(full.nav_heading(1).unwrap(), 24.0, 196.0, 180.0, 22.0);
        assert_eq!(full.nav_heading(2), None);
        let pinned = full.pinned_nav_rows();
        assert_rect(pinned[0], 12.0, 626.0, 191.0, 38.0);
        assert_rect(pinned[1], 12.0, 666.0, 191.0, 38.0);

        let compact = ShellLayout::compute(960.0, 620.0, false, false);
        assert_eq!(compact.nav_heading(0), None);
        let rows = compact.nav_rows(2);
        assert_rect(rows[0], 1.5, 112.0, 60.0, 44.0);
        assert_rect(rows[1], 1.5, 157.0, 60.0, 44.0);
        let pinned = compact.pinned_nav_rows();
        assert_rect(pinned[0], 1.5, 435.0, 60.0, 44.0);
        assert_rect(pinned[1], 1.5, 480.0, 60.0, 44.0);
    }
}
