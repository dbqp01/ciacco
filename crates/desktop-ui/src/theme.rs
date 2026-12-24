//! Visual tokens ported from `desktop/qml/Theme.qml`.
//!
//! Colours use linear storage in `0..=1` per channel, matching the renderer's
//! colour type. The contrast helpers work with sRGB components exactly like
//! the QML singleton.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self::from_rgba_f32(0.0, 0.0, 0.0, 0.0);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }

    /// Builds a colour from floating-point sRGB channels in `0..=1`.
    pub const fn from_rgba_f32(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Replaces alpha while clamping it to the valid `0..=1` range.
    pub fn with_alpha(self, alpha: f32) -> Self {
        let alpha = if alpha.is_finite() {
            alpha.clamp(0.0, 1.0)
        } else {
            self.a
        };
        Self { a: alpha, ..self }
    }

    /// Linearly interpolates every channel, clamping `t` to `0..=1`.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    /// Converts to rounded, clamped sRGB bytes in RGBA order.
    pub fn to_rgba8(self) -> [u8; 4] {
        [
            channel_to_u8(self.r),
            channel_to_u8(self.g),
            channel_to_u8(self.b),
            channel_to_u8(self.a),
        ]
    }
}

fn channel_to_u8(value: f32) -> u8 {
    if value.is_finite() {
        (value.clamp(0.0, 1.0) * 255.0).round() as u8
    } else {
        0
    }
}

const fn fraction(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::from_rgba_f32(r, g, b, a)
}

pub const TITLEBAR_HEIGHT: f32 = 34.0;
pub const SIDEBAR_WIDTH: f32 = 216.0;
pub const FOOTER_HEIGHT: f32 = 88.0;
pub const RADIUS_SM: f32 = 8.0;
pub const RADIUS_MD: f32 = 12.0;
pub const RADIUS_LG: f32 = 16.0;
pub const RADIUS_XL: f32 = 20.0;
pub const COVER_RADIUS: f32 = 12.0;
pub const PAGE_PADDING: f32 = 30.0;

/// Default motion timing from `Theme.qml`, in milliseconds.
pub const DURATION_PRESS_MS: u16 = 90;
pub const DURATION_FAST_MS: u16 = 150;
pub const DURATION_MED_MS: u16 = 220;
pub const DURATION_SLOW_MS: u16 = 300;

pub const FONT_FAMILY: &str = "Segoe UI Variable Text";
pub const DISPLAY_FAMILY: &str = "Segoe UI Variable Display";
pub const MONO_FAMILY: &str = "Cascadia Mono";
pub const EDITORIAL_FAMILY: &str = "Georgia";

pub const TYPE_CAPTION: f32 = 12.0;
pub const TYPE_BODY: f32 = 14.0;
pub const TYPE_TITLE: f32 = 21.0;
pub const TYPE_DISPLAY: f32 = 34.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    pub caption: f32,
    pub body: f32,
    pub title: f32,
    pub display: f32,
}

pub const TYPE_SCALE: TypeScale = TypeScale {
    caption: TYPE_CAPTION,
    body: TYPE_BODY,
    title: TYPE_TITLE,
    display: TYPE_DISPLAY,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub light: bool,
    pub motion: bool,

    pub default_accent: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub accent_soft: Color,
    pub accent_glow: Color,
    pub accent_ring: Color,
    pub accent_ink: Color,
    pub focus_ring: Color,

    pub bg: Color,
    pub side: Color,
    pub elevated: Color,
    pub hero: Color,
    pub hero_top: Color,
    pub hero_bottom: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub muted: Color,
    pub faint: Color,

    pub glass_rail_top: Color,
    pub glass_rail_bottom: Color,
    pub glass_bar: Color,
    pub glass_drawer: Color,
    pub glass_panel: Color,
    pub glass_card: Color,
    pub glass_card_hover: Color,
    pub glass_input: Color,
    pub glass_border: Color,
    pub glass_border_strong: Color,
    pub glass_highlight: Color,
    pub glass_highlight_soft: Color,
    pub glass_pane_top: Color,
    pub glass_pane_bottom: Color,
    pub glass_inset: Color,
    pub glass_inset_border: Color,

    pub card_bg: Color,
    pub card_top: Color,
    pub card_bottom: Color,
    pub cover_bg: Color,
    pub border: Color,
    pub border_strong: Color,
    pub hover: Color,
    pub active: Color,
    pub nav_active: Color,
    pub nav_active_border: Color,
    pub nav_pill: Color,
    pub nav_pill_border: Color,

    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub love: Color,
    pub scrim: Color,
    pub np_scrim_center: Color,
    pub np_scrim_edge: Color,
    pub np_scrim_top: Color,
    pub np_scrim_mid: Color,
    pub np_scrim_bot: Color,

    pub bloom_low: Color,
    pub bloom_mid: Color,
    pub bloom_high: Color,
    pub ambient: Color,
    pub ambient2: Color,

    pub shadow: Color,
    pub shadow_soft: Color,
    pub shadow_glow: Color,
    pub sheen_top: Color,
    pub sheen_tint: Color,
    pub bar_shadow: Color,

    pub dur_press_ms: u16,
    pub dur_fast_ms: u16,
    pub dur_med_ms: u16,
    pub dur_slow_ms: u16,
    pub type_scale: TypeScale,
}

impl Theme {
    pub fn dark() -> Self {
        Self::for_mode(false)
    }

    pub fn light() -> Self {
        Self::for_mode(true)
    }

    pub fn for_mode(light: bool) -> Self {
        let dark = !light;
        let default_accent = if light {
            Color::rgb(0x18, 0x18, 0x1b)
        } else {
            Color::rgb(0xf2, 0xf2, 0xf2)
        };
        let accent = default_accent;
        let bg = if light {
            Color::rgb(0xf6, 0xf7, 0xfb)
        } else {
            Color::BLACK
        };
        let side = if light {
            Color::rgb(0xf1, 0xf3, 0xf8)
        } else {
            Color::rgb(0x05, 0x05, 0x06)
        };
        let elevated = if light {
            Color::rgb(0xff, 0xff, 0xff)
        } else {
            Color::rgb(0x14, 0x14, 0x16)
        };
        let hero = if light {
            Color::rgb(0xff, 0xff, 0xff)
        } else {
            Color::rgb(0x0c, 0x0c, 0x0e)
        };
        let text = if light {
            Color::rgb(0x14, 0x15, 0x1a)
        } else {
            Color::rgb(0xf5, 0xf5, 0xf7)
        };
        let text_secondary = if light {
            Color::rgb(0x4b, 0x4c, 0x56)
        } else {
            Color::rgb(0xb8, 0xb9, 0xc2)
        };
        let muted = if light {
            Color::rgb(0x5e, 0x5f, 0x6a)
        } else {
            Color::rgb(0xa3, 0xa4, 0xad)
        };
        let accent_text = readable_ink(accent);

        let (surface_low, surface_high) = unite_surfaces(bg, bg, elevated, elevated);
        let accent_ink = foreground_on(accent, surface_low, surface_high, 4.6, text);

        let glass_rail_top = if dark {
            fraction(0.035, 0.035, 0.04, 0.86)
        } else {
            fraction(0.98, 0.98, 0.99, 0.88)
        };
        let glass_rail_bottom = if dark {
            fraction(0.02, 0.02, 0.025, 0.92)
        } else {
            fraction(0.95, 0.96, 0.98, 0.86)
        };
        let glass_bar = if dark {
            fraction(0.025, 0.025, 0.03, 0.90)
        } else {
            fraction(0.98, 0.98, 0.99, 0.92)
        };
        let glass_drawer = if dark {
            fraction(0.05, 0.05, 0.06, 0.95)
        } else {
            fraction(0.99, 0.99, 1.0, 0.96)
        };
        let glass_panel = if dark {
            fraction(0.07, 0.07, 0.08, 0.92)
        } else {
            fraction(0.99, 0.99, 1.0, 0.94)
        };
        let glass_card = if dark {
            fraction(0.055, 0.055, 0.065, 0.82)
        } else {
            fraction(1.0, 1.0, 1.0, 0.82)
        };
        let glass_card_hover = if dark {
            fraction(1.0, 1.0, 1.0, 0.065)
        } else {
            fraction(1.0, 1.0, 1.0, 0.94)
        };
        let glass_input = if dark {
            fraction(1.0, 1.0, 1.0, 0.05)
        } else {
            fraction(1.0, 1.0, 1.0, 0.86)
        };
        let glass_border = if dark {
            fraction(1.0, 1.0, 1.0, 0.08)
        } else {
            fraction(0.0, 0.0, 0.0, 0.08)
        };
        let glass_border_strong = if dark {
            fraction(1.0, 1.0, 1.0, 0.15)
        } else {
            fraction(0.0, 0.0, 0.0, 0.15)
        };
        let glass_highlight = if dark {
            fraction(1.0, 1.0, 1.0, 0.13)
        } else {
            fraction(1.0, 1.0, 1.0, 0.92)
        };
        let glass_highlight_soft = if dark {
            fraction(1.0, 1.0, 1.0, 0.06)
        } else {
            fraction(1.0, 1.0, 1.0, 0.65)
        };
        let nav_pill = if dark {
            accent.with_alpha(0.16)
        } else {
            Color::rgb(0xfd, 0xfd, 0xfe)
        };
        let border = if dark {
            fraction(1.0, 1.0, 1.0, 0.075)
        } else {
            fraction(0.0, 0.0, 0.0, 0.08)
        };
        let border_strong = if dark {
            fraction(1.0, 1.0, 1.0, 0.14)
        } else {
            fraction(0.0, 0.0, 0.0, 0.15)
        };
        let nav_active = accent.with_alpha(if dark { 0.14 } else { 0.10 });
        let nav_active_border = accent.with_alpha(if dark { 0.24 } else { 0.18 });

        Self {
            dark,
            light,
            motion: true,
            default_accent,
            accent,
            accent_text,
            accent_soft: accent.with_alpha(if dark { 0.14 } else { 0.10 }),
            accent_glow: accent.with_alpha(if dark { 0.24 } else { 0.18 }),
            accent_ring: accent.with_alpha(if dark { 0.48 } else { 0.40 }),
            accent_ink,
            focus_ring: if dark {
                Color::rgb(0xf5, 0xf5, 0xf7)
            } else {
                Color::rgb(0x20, 0x22, 0x2b)
            },
            bg,
            side,
            elevated,
            hero,
            hero_top: if dark {
                Color::rgb(0x18, 0x18, 0x1b)
            } else {
                Color::rgb(0xff, 0xff, 0xff)
            },
            hero_bottom: if dark {
                Color::rgb(0x0a, 0x0a, 0x0c)
            } else {
                Color::rgb(0xf0, 0xf2, 0xf8)
            },
            text,
            text_secondary,
            muted,
            faint: muted,
            glass_rail_top,
            glass_rail_bottom,
            glass_bar,
            glass_drawer,
            glass_panel,
            glass_card,
            glass_card_hover,
            glass_input,
            glass_border,
            glass_border_strong,
            glass_highlight,
            glass_highlight_soft,
            glass_pane_top: if dark {
                fraction(0.085, 0.085, 0.10, 0.62)
            } else {
                fraction(1.0, 1.0, 1.0, 0.66)
            },
            glass_pane_bottom: if dark {
                fraction(0.045, 0.045, 0.056, 0.54)
            } else {
                fraction(0.97, 0.98, 1.0, 0.56)
            },
            glass_inset: if dark {
                fraction(0.02, 0.02, 0.026, 0.44)
            } else {
                fraction(1.0, 1.0, 1.0, 0.52)
            },
            glass_inset_border: if dark {
                fraction(1.0, 1.0, 1.0, 0.07)
            } else {
                fraction(0.0, 0.0, 0.0, 0.06)
            },
            card_bg: glass_card,
            card_top: if dark {
                fraction(1.0, 1.0, 1.0, 0.055)
            } else {
                fraction(1.0, 1.0, 1.0, 0.92)
            },
            card_bottom: if dark {
                fraction(1.0, 1.0, 1.0, 0.025)
            } else {
                fraction(0.97, 0.98, 1.0, 0.86)
            },
            cover_bg: if dark {
                Color::rgb(0x14, 0x14, 0x16)
            } else {
                Color::rgb(0xe5, 0xe7, 0xef)
            },
            border,
            border_strong,
            hover: if dark {
                fraction(1.0, 1.0, 1.0, 0.055)
            } else {
                fraction(0.0, 0.0, 0.0, 0.045)
            },
            active: if dark {
                fraction(1.0, 1.0, 1.0, 0.10)
            } else {
                fraction(0.0, 0.0, 0.0, 0.085)
            },
            nav_active,
            nav_active_border,
            nav_pill,
            nav_pill_border: if dark {
                nav_active_border
            } else {
                glass_border_strong
            },
            success: if dark {
                Color::rgb(0x34, 0xd3, 0x99)
            } else {
                Color::rgb(0x04, 0x78, 0x57)
            },
            warning: if dark {
                Color::rgb(0xfb, 0xbf, 0x24)
            } else {
                Color::rgb(0x85, 0x4d, 0x0e)
            },
            danger: if dark {
                Color::rgb(0xf8, 0x71, 0x71)
            } else {
                Color::rgb(0xb9, 0x1c, 0x1c)
            },
            love: if dark {
                Color::rgb(0xfb, 0x71, 0x85)
            } else {
                Color::rgb(0xbe, 0x12, 0x3c)
            },
            scrim: fraction(0.0, 0.0, 0.0, if dark { 0.68 } else { 0.28 }),
            np_scrim_center: if dark {
                fraction(0.055, 0.055, 0.063, 0.44)
            } else {
                fraction(0.973, 0.976, 0.988, 0.68)
            },
            np_scrim_edge: if dark {
                fraction(0.039, 0.039, 0.047, 0.84)
            } else {
                fraction(0.957, 0.965, 0.980, 0.92)
            },
            np_scrim_top: if dark {
                fraction(0.031, 0.031, 0.039, 0.56)
            } else {
                fraction(0.980, 0.984, 0.992, 0.76)
            },
            np_scrim_mid: if dark {
                fraction(0.031, 0.031, 0.039, 0.30)
            } else {
                fraction(0.973, 0.976, 0.988, 0.50)
            },
            np_scrim_bot: if dark {
                fraction(0.031, 0.031, 0.039, 0.78)
            } else {
                fraction(0.961, 0.969, 0.984, 0.90)
            },
            bloom_low: if light {
                Color::rgb(0x8f, 0x9b, 0xb0)
            } else {
                Color::rgb(0x52, 0x52, 0x5b)
            },
            bloom_mid: if light {
                Color::rgb(0xa6, 0xb2, 0xc6)
            } else {
                Color::rgb(0x71, 0x71, 0x7a)
            },
            bloom_high: if light {
                Color::rgb(0xc7, 0xd1, 0xe0)
            } else {
                Color::rgb(0xa1, 0xa1, 0xaa)
            },
            ambient: if light {
                Color::rgb(0xe6, 0xe6, 0xeb)
            } else {
                Color::rgb(0x18, 0x18, 0x1b)
            },
            ambient2: if light {
                Color::rgb(0xee, 0xf1, 0xf7)
            } else {
                Color::rgb(0x1e, 0x1e, 0x22)
            },
            shadow: if dark {
                fraction(0.0, 0.0, 0.0, 0.58)
            } else {
                fraction(0.07, 0.08, 0.13, 0.16)
            },
            shadow_soft: if dark {
                fraction(0.0, 0.0, 0.0, 0.42)
            } else {
                fraction(0.07, 0.08, 0.13, 0.11)
            },
            shadow_glow: accent.with_alpha(if dark { 0.26 } else { 0.18 }),
            sheen_top: if dark {
                fraction(1.0, 1.0, 1.0, 0.12)
            } else {
                fraction(1.0, 1.0, 1.0, 0.92)
            },
            sheen_tint: if dark {
                fraction(1.0, 1.0, 1.0, 0.045)
            } else {
                fraction(1.0, 1.0, 1.0, 0.55)
            },
            bar_shadow: if dark {
                fraction(0.0, 0.0, 0.0, 0.46)
            } else {
                fraction(0.07, 0.08, 0.13, 0.12)
            },
            dur_press_ms: DURATION_PRESS_MS,
            dur_fast_ms: DURATION_FAST_MS,
            dur_med_ms: DURATION_MED_MS,
            dur_slow_ms: DURATION_SLOW_MS,
            type_scale: TYPE_SCALE,
        }
    }

    /// Applies a cover-derived or configured accent to the existing palette.
    ///
    /// Neutral inputs restore the default neutral bloom, matching
    /// `Store.applyTheme()` in the QML shell. Solid controls keep a contrasting
    /// ink and the rail receives only a restrained wash of the accent.
    pub fn apply_accent(&mut self, accent: Color) {
        let (hue, saturation, _) = rgb_to_hsl(accent);
        let colorful = saturation >= 0.08;

        self.accent = accent;
        self.accent_text = readable_ink(accent);
        self.accent_soft = accent.with_alpha(if self.dark { 0.14 } else { 0.10 });
        self.accent_glow = accent.with_alpha(if self.dark { 0.24 } else { 0.18 });
        self.accent_ring = accent.with_alpha(if self.dark { 0.48 } else { 0.40 });
        self.accent_ink = foreground_on(accent, self.bg, self.elevated, 4.6, self.text);
        self.shadow_glow = accent.with_alpha(if self.dark { 0.26 } else { 0.18 });
        self.nav_active = accent.with_alpha(if self.dark { 0.14 } else { 0.10 });
        self.nav_active_border = accent.with_alpha(if self.dark { 0.24 } else { 0.18 });
        self.nav_pill = if self.dark {
            accent.with_alpha(0.16)
        } else {
            Color::rgb(0xfd, 0xfd, 0xfe)
        };
        self.nav_pill_border = if self.dark {
            self.nav_active_border
        } else {
            self.glass_border_strong
        };

        let rail_base = if self.dark { self.elevated } else { self.side };
        self.glass_rail_top = accent_wash(
            rail_base,
            accent,
            if self.dark { 0.18 } else { 0.12 },
            if self.dark { 0.76 } else { 0.87 },
        );

        if !colorful {
            self.ambient = if self.light {
                Color::rgb(0xe6, 0xe6, 0xeb)
            } else {
                Color::rgb(0x18, 0x18, 0x1b)
            };
            self.ambient2 = if self.light {
                Color::rgb(0xee, 0xf1, 0xf7)
            } else {
                Color::rgb(0x1e, 0x1e, 0x22)
            };
            self.bloom_low = if self.light {
                Color::rgb(0x8f, 0x9b, 0xb0)
            } else {
                Color::rgb(0x52, 0x52, 0x5b)
            };
            self.bloom_mid = if self.light {
                Color::rgb(0xa6, 0xb2, 0xc6)
            } else {
                Color::rgb(0x71, 0x71, 0x7a)
            };
            self.bloom_high = if self.light {
                Color::rgb(0xc7, 0xd1, 0xe0)
            } else {
                Color::rgb(0xa1, 0xa1, 0xaa)
            };
            return;
        }

        let hue = if hue < 0.0 { 0.0 } else { hue };
        let bloom_sat = if self.light {
            (saturation * 0.65).clamp(0.18, 0.42)
        } else {
            (saturation * 0.92).clamp(0.28, 0.72)
        };
        let base_lightness = if self.light { 0.72 } else { 0.44 };
        self.ambient = accent;
        self.ambient2 = hsl_to_rgb(
            (hue + 40.0 / 360.0).rem_euclid(1.0),
            bloom_sat * 0.55,
            if self.light { 0.94 } else { 0.14 },
        );
        self.bloom_low = hsl_to_rgb(hue, bloom_sat, base_lightness);
        self.bloom_mid = hsl_to_rgb(
            (hue + 38.0 / 360.0).rem_euclid(1.0),
            bloom_sat * 0.92,
            base_lightness + if self.light { 0.04 } else { 0.05 },
        );
        self.bloom_high = hsl_to_rgb(
            (hue - 36.0 / 360.0).rem_euclid(1.0),
            bloom_sat * 0.88,
            base_lightness + if self.light { 0.07 } else { 0.08 },
        );
    }

    /// Colours for the two C arcs and centre dot of `BrandMark.qml`.
    pub fn mark_colors(&self) -> (Color, Color, Color) {
        let (hue, saturation, _) = rgb_to_hsl(self.ambient);
        if saturation < 0.08 {
            return (
                self.text,
                self.text_secondary,
                vivid_accent(self.accent, self.dark),
            );
        }
        let outer = hsl_to_rgb(
            (hue + 0.16).rem_euclid(1.0),
            0.42,
            if self.dark { 0.72 } else { 0.42 },
        );
        let inner = hsl_to_rgb(
            (hue + 0.96).rem_euclid(1.0),
            0.72,
            if self.dark { 0.72 } else { 0.48 },
        );
        (outer, inner, vivid_accent(self.accent, self.dark))
    }
}

/// Parses `#rrggbb` or `#rgb` theme colours.
pub fn parse_hex_color(value: &str) -> Option<Color> {
    let hex = value.trim().strip_prefix('#')?;
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |pair: &str| u8::from_str_radix(pair, 16).ok();
    match hex.len() {
        3 => {
            let mut expand = [0u8; 3];
            for (index, byte) in hex.bytes().enumerate() {
                let digit = (byte as char).to_digit(16)? as u8;
                expand[index] = digit * 17;
            }
            Some(Color::rgb(expand[0], expand[1], expand[2]))
        }
        6 => Some(Color::rgb(
            channel(&hex[0..2])?,
            channel(&hex[2..4])?,
            channel(&hex[4..6])?,
        )),
        _ => None,
    }
}

/// Converts an sRGB channel in `0..=1` to linear light.
pub fn linear_channel(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance of an sRGB colour. Alpha is ignored, as in QML.
pub fn luminance(color: Color) -> f32 {
    0.2126 * linear_channel(color.r)
        + 0.7152 * linear_channel(color.g)
        + 0.0722 * linear_channel(color.b)
}

/// Chooses black or white for the stronger contrast against an opaque surface.
pub fn readable_ink(surface: Color) -> Color {
    let lightness = luminance(surface);
    if 1.05 / (lightness + 0.05) >= (lightness + 0.05) / 0.05 {
        Color::WHITE
    } else {
        Color::BLACK
    }
}

/// Saturates and normalises an artwork accent for use in the dark/light shells.
pub fn vivid_accent(color: Color, dark_mode: bool) -> Color {
    let (hue, saturation, lightness) = rgb_to_hsl(color);
    if saturation < 0.08 {
        return if dark_mode {
            Color::rgb(0xf5, 0xf5, 0xf7)
        } else {
            Color::rgb(0x18, 0x18, 0x1b)
        };
    }
    let hue = if hue < 0.0 { 0.0 } else { hue };
    let saturation = (if dark_mode {
        saturation.max(0.56)
    } else {
        saturation.max(0.58)
    })
    .min(0.88);
    let lightness = if dark_mode {
        (lightness + 0.24).clamp(0.56, 0.76)
    } else {
        lightness.clamp(0.26, 0.42)
    };
    hsl_to_rgb(hue, saturation, lightness)
}

/// Porter-Duff source-over for colours understood as effective sRGB values.
pub fn composite_on(source: Color, destination: Color) -> Color {
    let opacity = source.a + destination.a * (1.0 - source.a);
    if opacity == 0.0 {
        return Color::TRANSPARENT;
    }
    let back = destination.a * (1.0 - source.a);
    Color::from_rgba_f32(
        (source.r * source.a + destination.r * back) / opacity,
        (source.g * source.a + destination.g * back) / opacity,
        (source.b * source.a + destination.b * back) / opacity,
        opacity,
    )
}

/// Conservative low/high colour envelope across two opaque surface ranges.
pub fn unite_surfaces(a_low: Color, a_high: Color, b_low: Color, b_high: Color) -> (Color, Color) {
    let low = Color::from_rgba_f32(
        a_low.r.min(b_low.r),
        a_low.g.min(b_low.g),
        a_low.b.min(b_low.b),
        1.0,
    );
    let high = Color::from_rgba_f32(
        a_high.r.max(b_high.r),
        a_high.g.max(b_high.g),
        a_high.b.max(b_high.b),
        1.0,
    );
    (low, high)
}

/// Blends RGB toward `hue` by `pigment` and replaces alpha with `opacity`.
pub fn accent_wash(base: Color, hue: Color, pigment: f32, opacity: f32) -> Color {
    Color::from_rgba_f32(
        base.r + (hue.r - base.r) * pigment,
        base.g + (hue.g - base.g) * pigment,
        base.b + (hue.b - base.b) * pigment,
        opacity,
    )
}

/// Contrast ratio over a surface range that can vary from `surface_low` to
/// `surface_high`. A range straddling the ink conservatively returns `1.0`.
pub fn foreground_ratio(ink: Color, surface_low: Color, surface_high: Color) -> f32 {
    let bottom = luminance(surface_low);
    let top = luminance(surface_high);
    let f0 = if ink.a == 1.0 {
        luminance(ink)
    } else {
        luminance(composite_on(ink, surface_low))
    };
    let f1 = if ink.a == 1.0 {
        f0
    } else {
        luminance(composite_on(ink, surface_high))
    };
    if f0 >= top {
        return (f0 + 0.05) / (top + 0.05);
    }
    if f1 <= bottom {
        return (bottom + 0.05) / (f1 + 0.05);
    }
    1.0
}

/// Picks a foreground that meets `minimum` over a surface range, restoring as
/// much of `preferred` as contrast permits and falling back to `neutral`.
pub fn foreground_on(
    preferred: Color,
    surface_low: Color,
    surface_high: Color,
    minimum: f32,
    neutral: Color,
) -> Color {
    if foreground_ratio(preferred, surface_low, surface_high) >= minimum {
        return preferred;
    }
    let mut safe = neutral;
    if foreground_ratio(safe, surface_low, surface_high) < minimum {
        safe = if foreground_ratio(Color::WHITE, surface_low, surface_high)
            >= foreground_ratio(Color::BLACK, surface_low, surface_high)
        {
            Color::WHITE
        } else {
            Color::BLACK
        };
        if foreground_ratio(safe, surface_low, surface_high) < minimum {
            return safe;
        }
    }
    for pigment in [0.65, 0.46, 0.28, 0.12] {
        let softened = accent_wash(safe, preferred, pigment, 1.0);
        if foreground_ratio(softened, surface_low, surface_high) >= minimum {
            return softened;
        }
    }
    safe
}

/// Quantises a logical image request to a cache-friendly physical pixel size.
///
/// The result is rounded up to 16, 32, 64 or 128 pixel buckets, matching
/// `Theme.rasterPixels`. Invalid DPR values fall back to 1.
pub fn raster_pixels(logical: f32, dpr: f32, overscan: f32) -> u32 {
    let logical = if logical.is_finite() {
        logical.max(0.0)
    } else {
        0.0
    };
    let dpr = if dpr.is_finite() && dpr > 1.0 {
        dpr
    } else {
        1.0
    };
    let overscan = if overscan.is_finite() { overscan } else { 1.0 };
    let target = (logical * dpr * overscan).ceil().max(1.0);
    if !target.is_finite() {
        return u32::MAX;
    }
    let target = target.min(u32::MAX as f32) as u32;
    let bucket = if target <= 128 {
        16
    } else if target <= 256 {
        32
    } else if target <= 512 {
        64
    } else {
        128
    };
    target.saturating_add(bucket - 1) / bucket * bucket
}

fn rgb_to_hsl(color: Color) -> (f32, f32, f32) {
    let max = color.r.max(color.g).max(color.b);
    let min = color.r.min(color.g).min(color.b);
    let delta = max - min;
    let lightness = (max + min) * 0.5;
    if delta <= f32::EPSILON {
        return (0.0, 0.0, lightness);
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if max == color.r {
        ((color.g - color.b) / delta + if color.g < color.b { 6.0 } else { 0.0 }) / 6.0
    } else if max == color.g {
        ((color.b - color.r) / delta + 2.0) / 6.0
    } else {
        ((color.r - color.g) / delta + 4.0) / 6.0
    };
    (hue, saturation.clamp(0.0, 1.0), lightness)
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> Color {
    let hue = hue.rem_euclid(1.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue * 6.0;
    let x = chroma * (1.0 - ((sector % 2.0) - 1.0).abs());
    let (r, g, b) = match sector.floor() as i32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = lightness - chroma * 0.5;
    Color::from_rgba_f32(
        (r + m).clamp(0.0, 1.0),
        (g + m).clamp(0.0, 1.0),
        (b + m).clamp(0.0, 1.0),
        1.0,
    )
}

/// Builds an opaque sRGB colour from hue (0..1), saturation and lightness.
pub fn hsl_color(hue: f32, saturation: f32, lightness: f32) -> Color {
    hsl_to_rgb(
        if hue.is_finite() { hue } else { 0.0 },
        saturation.clamp(0.0, 1.0),
        lightness.clamp(0.0, 1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.0005,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn color_round_trips_and_clamps() {
        let color = Color::rgba(10, 20, 30, 128);
        assert_eq!(color.to_rgba8(), [10, 20, 30, 128]);
        assert_eq!(
            Color::from_rgba_f32(-1.0, 0.5, 2.0, 1.0).to_rgba8(),
            [0, 128, 255, 255]
        );
        close(Color::rgb(0, 0, 0).with_alpha(2.0).a, 1.0);
        close(Color::rgb(0, 0, 0).with_alpha(-2.0).a, 0.0);
        let mid = Color::rgb(0, 0, 0).lerp(Color::rgb(255, 255, 255), 0.5);
        close(mid.r, 0.5);
    }

    #[test]
    fn luminance_and_readable_ink_match_reference_values() {
        close(luminance(Color::WHITE), 1.0);
        close(luminance(Color::BLACK), 0.0);
        close(luminance(Color::rgb(128, 128, 128)), 0.2158605);
        assert_eq!(readable_ink(Color::rgb(20, 20, 24)), Color::WHITE);
        assert_eq!(readable_ink(Color::rgb(245, 245, 247)), Color::BLACK);
        close(linear_channel(0.04045), 0.04045 / 12.92);
        close(linear_channel(1.0), 1.0);
    }

    #[test]
    fn composite_and_foreground_helpers_follow_qml_rules() {
        let base = Color::rgb(0, 0, 0);
        let white_half = Color::WHITE.with_alpha(0.5);
        let composited = composite_on(white_half, base);
        close(composited.r, 0.5);
        close(composited.a, 1.0);
        let translucent_destination = Color::BLACK.with_alpha(0.5);
        close(composite_on(white_half, translucent_destination).a, 0.75);

        let low = Color::rgb(0, 0, 0);
        let high = Color::rgb(255, 255, 255);
        close(foreground_ratio(Color::WHITE, low, low), 21.0);
        close(foreground_ratio(Color::BLACK, low, low), 1.0);
        close(foreground_ratio(Color::WHITE, low, high), 1.0);

        let chosen = foreground_on(
            Color::rgb(120, 120, 120),
            Color::rgb(0, 0, 0),
            Color::rgb(0, 0, 0),
            4.5,
            Color::rgb(200, 200, 200),
        );
        assert!(foreground_ratio(chosen, low, low) >= 4.5);
    }

    #[test]
    fn vivid_accent_normalises_dark_and_light_modes() {
        let grey_dark = vivid_accent(Color::rgb(100, 100, 100), true);
        let grey_light = vivid_accent(Color::rgb(100, 100, 100), false);
        assert_eq!(grey_dark, Color::rgb(0xf5, 0xf5, 0xf7));
        assert_eq!(grey_light, Color::rgb(0x18, 0x18, 0x1b));

        let accent = vivid_accent(Color::rgb(40, 80, 150), true);
        let (_, saturation, lightness) = rgb_to_hsl(accent);
        assert!(saturation >= 0.56 - 0.001);
        assert!(saturation <= 0.88 + 0.001);
        assert!(lightness >= 0.56 - 0.001);
        assert!(lightness <= 0.76 + 0.001);
    }

    #[test]
    fn raster_pixels_uses_reference_buckets() {
        assert_eq!(raster_pixels(0.0, 1.0, 1.0), 16);
        assert_eq!(raster_pixels(100.0, 1.25, 1.0), 128);
        assert_eq!(raster_pixels(130.0, 1.0, 1.0), 160);
        assert_eq!(raster_pixels(300.0, 1.0, 1.0), 320);
        assert_eq!(raster_pixels(400.0, 1.5, 1.25), 768);
        assert_eq!(raster_pixels(f32::NAN, 2.0, 1.0), 16);
        assert_eq!(raster_pixels(100.0, 0.0, 1.0), 112);
    }

    #[test]
    fn themes_match_qml_dark_and_light_tokens() {
        let dark = Theme::dark();
        assert!(dark.dark && !dark.light);
        assert_eq!(dark.bg, Color::rgb(0, 0, 0));
        assert_eq!(dark.accent, Color::rgb(0xf2, 0xf2, 0xf2));
        assert_eq!(dark.cover_bg, Color::rgb(0x14, 0x14, 0x16));
        assert_eq!(dark.love, Color::rgb(0xfb, 0x71, 0x85));
        close(dark.glass_bar.a, 0.90);
        assert_eq!(dark.dur_fast_ms, 150);
        assert_eq!(dark.type_scale, TYPE_SCALE);

        let light = Theme::light();
        assert!(light.light && !light.dark);
        assert_eq!(light.bg, Color::rgb(0xf6, 0xf7, 0xfb));
        assert_eq!(light.accent, Color::rgb(0x18, 0x18, 0x1b));
        assert_eq!(light.cover_bg, Color::rgb(0xe5, 0xe7, 0xef));
        assert_eq!(light.success, Color::rgb(0x04, 0x78, 0x57));
        close(light.nav_pill.a, 1.0);
        assert!(foreground_ratio(dark.accent_ink, dark.bg, dark.elevated) >= 4.6);
        assert!(foreground_ratio(light.accent_ink, light.bg, light.elevated) >= 4.6);
    }

    #[test]
    fn public_layout_constants_match_theme() {
        assert_eq!(TITLEBAR_HEIGHT, 34.0);
        assert_eq!(SIDEBAR_WIDTH, 216.0);
        assert_eq!(FOOTER_HEIGHT, 88.0);
        assert_eq!(RADIUS_SM, 8.0);
        assert_eq!(RADIUS_MD, 12.0);
        assert_eq!(RADIUS_LG, 16.0);
        assert_eq!(RADIUS_XL, 20.0);
        assert_eq!(COVER_RADIUS, 12.0);
        assert_eq!(PAGE_PADDING, 30.0);
        assert_eq!(FONT_FAMILY, "Segoe UI Variable Text");
    }

    #[test]
    fn parses_hex_and_applies_cover_accents_with_neutral_fallback() {
        assert_eq!(parse_hex_color("#abc"), Some(Color::rgb(0xaa, 0xbb, 0xcc)));
        assert_eq!(parse_hex_color(" #0a141e "), Some(Color::rgb(10, 20, 30)));
        assert_eq!(parse_hex_color("#12"), None);
        assert_eq!(parse_hex_color("red"), None);

        let mut theme = Theme::dark();
        let accent = Color::rgb(0xc9, 0x5a, 0x32);
        theme.apply_accent(accent);
        assert_eq!(theme.accent, accent);
        assert!(theme.ambient != Theme::dark().ambient);
        assert!(foreground_ratio(theme.accent_ink, theme.bg, theme.elevated) >= 4.6);
        let (outer, inner, dot) = theme.mark_colors();
        assert_ne!(outer, inner);
        assert_eq!(dot, vivid_accent(accent, true));

        theme.apply_accent(Color::rgb(128, 128, 128));
        assert_eq!(theme.ambient, Theme::dark().ambient);
        assert_eq!(theme.bloom_low, Theme::dark().bloom_low);
    }
}
