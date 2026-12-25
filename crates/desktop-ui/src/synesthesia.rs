//! Pure-Rust port of `desktop/qml/effects/Synesthesia.js`.
//!
//! The module owns the per-surface score, bokeh orbs, aurora colours and the
//! analytic Lava/Rorschach lenses. It performs no rendering and uses fixed-size
//! storage so `step` does not allocate.

const MAX_ORBS: usize = 28;
const LENS_COUNT: usize = 6;
const INK_POSE_COUNT: usize = 10;
const MAX_PALETTE_COLORS: usize = 6;
const MAX_PALETTE_BUCKETS: usize = 24;

#[allow(clippy::approx_constant)]
const INK_POSES: [[[f32; 4]; LENS_COUNT]; INK_POSE_COUNT] = [
    [
        [0.019, 0.49, 0.06, 0.22],
        [0.16, 0.42, 0.11, 0.16],
        [0.115, 0.57, 0.1, 0.13],
        [0.032, 0.71, 0.043, 0.08],
        [0.25, 0.32, 0.07, 0.08],
        [0.16, 0.62, 0.053, 0.07],
    ],
    [
        [0.09, 0.64, 0.055, 0.1],
        [0.208, 0.47, 0.108, 0.17],
        [0.16, 0.66, 0.077, 0.08],
        [0.065, 0.76, 0.06, 0.066],
        [0.204, 0.296, 0.063, 0.085],
        [0.26, 0.37, 0.052, 0.065],
    ],
    [
        [0.02, 0.57, 0.053, 0.057],
        [0.117, 0.51, 0.056, 0.125],
        [0.19, 0.6, 0.084, 0.067],
        [0.129, 0.72, 0.059, 0.069],
        [0.191, 0.302, 0.047, 0.07],
        [0.238, 0.408, 0.065, 0.078],
    ],
    [
        [0.018, 0.515, 0.103, 0.24],
        [0.12, 0.374, 0.108, 0.115],
        [0.144, 0.608, 0.097, 0.168],
        [0.223, 0.786, 0.103, 0.072],
        [0.048, 0.238, 0.051, 0.082],
        [0.17, 0.406, 0.067, 0.115],
    ],
    [
        [0.012, 0.51, 0.062, 0.178],
        [0.168, 0.513, 0.14, 0.097],
        [0.318, 0.513, 0.104, 0.063],
        [0.091, 0.682, 0.046, 0.056],
        [0.049, 0.335, 0.045, 0.104],
        [0.384, 0.468, 0.05, 0.051],
    ],
    [
        [0.011, 0.55, 0.115, 0.276],
        [0.093, 0.522, 0.085, 0.173],
        [0.145, 0.715, 0.096, 0.133],
        [0.05, 0.799, 0.062, 0.066],
        [0.017, 0.229, 0.025, 0.121],
        [0.137, 0.373, 0.038, 0.076],
    ],
    [
        [0.023, 0.735, 0.082, 0.066],
        [0.116, 0.569, 0.093, 0.073],
        [0.185, 0.449, 0.101, 0.067],
        [0.12, 0.697, 0.074, 0.055],
        [0.15, 0.327, 0.082, 0.064],
        [0.232, 0.382, 0.04, 0.049],
    ],
    [
        [0.026, 0.448, 0.053, 0.192],
        [0.108, 0.475, 0.067, 0.088],
        [0.284, 0.503, 0.09, 0.089],
        [0.071, 0.696, 0.089, 0.062],
        [0.065, 0.297, 0.051, 0.076],
        [0.214, 0.555, 0.077, 0.056],
    ],
    [
        [0.02, 0.648, 0.082, 0.16],
        [0.105, 0.448, 0.092, 0.118],
        [0.105, 0.58, 0.074, 0.103],
        [0.079, 0.754, 0.102, 0.074],
        [0.154, 0.269, 0.069, 0.076],
        [0.211, 0.372, 0.072, 0.068],
    ],
    [
        [0.023, 0.401, 0.043, 0.112],
        [0.149, 0.254, 0.055, 0.081],
        [0.264, 0.516, 0.062, 0.101],
        [0.06, 0.733, 0.045, 0.064],
        [0.077, 0.266, 0.032, 0.06],
        [0.148, 0.625, 0.054, 0.056],
    ],
];

const INK_SLITS: [[f32; 4]; INK_POSE_COUNT] = [
    [0.099, 0.404, 0.035, 0.046],
    [0.018, 0.495, 0.038, 0.127],
    [0.031, 0.383, 0.037, 0.095],
    [0.091, 0.464, 0.02, 0.043],
    [0.053, 0.483, 0.009, 0.028],
    [0.069, 0.35, 0.016, 0.033],
    [0.035, 0.48, 0.043, 0.139],
    [0.114, 0.591, 0.021, 0.05],
    [0.049, 0.308, 0.03, 0.056],
    [0.02, 0.625, 0.025, 0.064],
];

const INK_AFFINITIES: [[f32; 2]; INK_POSE_COUNT] = [
    [0.28, 0.36],
    [0.46, 0.32],
    [0.61, 0.58],
    [0.15, 0.71],
    [0.92, 0.24],
    [0.06, 0.21],
    [0.43, 0.78],
    [0.69, 0.65],
    [0.36, 0.9],
    [0.91, 0.95],
];

const DEFAULT_LENS: Lens = Lens {
    x: 0.0,
    y: 0.0,
    rx: 0.0,
    ry: 0.0,
};

const DEFAULT_COLOR: [f32; 3] = [0.0, 0.0, 0.0];
const EMPTY_ORBS: [Option<Orb>; MAX_ORBS] = [None; MAX_ORBS];

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn signed_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn follow(current: f32, target: f32, dt: f32, attack: f32, release: f32) -> f32 {
    let tau = if target > current { attack } else { release };
    target + (current - target) * (-dt / tau).exp()
}

fn smoothstep(value: f32) -> f32 {
    let x = unit(value);
    x * x * (3.0 - 2.0 * x)
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> [f32; 3] {
    let r = unit(r);
    let g = unit(g);
    let b = unit(b);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if max == min {
        return [0.0, 0.0, l];
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    [h * 360.0, s, l]
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

fn hsl_to_rgb01(h: f32, s: f32, l: f32) -> [f32; 3] {
    let h = if h.is_finite() {
        h.rem_euclid(360.0) / 360.0
    } else {
        0.0
    };
    let s = unit(s);
    let l = unit(l);
    if s == 0.0 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    [
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0),
    ]
}

/// One pigment in the cover/instrument palette, in HSL with a selection weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaletteColor {
    pub h: f32,
    pub s: f32,
    pub l: f32,
    pub w: f32,
}

impl PaletteColor {
    pub fn new(h: f32, s: f32, l: f32, w: f32) -> Self {
        Self {
            h: if h.is_finite() {
                h.rem_euclid(360.0)
            } else {
                0.0
            },
            s: unit(s),
            l: unit(l),
            w: if w.is_finite() {
                w.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    }

    pub fn from_rgb(rgb: [f32; 3], weight: f32) -> Self {
        let hsl = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
        Self::new(hsl[0], hsl[1], hsl[2], weight)
    }
}

impl Default for PaletteColor {
    fn default() -> Self {
        Self::new(220.0, 0.4, 0.45, 1.0)
    }
}

/// A bounded palette copied once into the scene. It never allocates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    colors: [PaletteColor; MAX_PALETTE_COLORS],
    len: usize,
}

impl Palette {
    pub fn new(colors: &[PaletteColor]) -> Self {
        let mut out = Self {
            colors: [PaletteColor::default(); MAX_PALETTE_COLORS],
            len: colors.len().min(MAX_PALETTE_COLORS),
        };
        for (dst, source) in out.colors.iter_mut().zip(colors.iter().take(out.len)) {
            *dst = PaletteColor::new(source.h, source.s, source.l, source.w);
        }
        out
    }

    /// Matches `themePalette(low, mid, high)` from the QML module.
    /// Inputs are sRGB channels in the 0..1 range.
    pub fn theme(low: [f32; 3], mid: [f32; 3], high: [f32; 3]) -> Self {
        let values = [low, mid, high];
        let weights = [0.48, 0.32, 0.2];
        let minima = [0.38, 0.4, 0.42];
        let maxima = [0.58, 0.6, 0.64];
        let mut colors = [PaletteColor::default(); 3];
        for index in 0..3 {
            let hsl = rgb_to_hsl(values[index][0], values[index][1], values[index][2]);
            colors[index] = PaletteColor::new(
                hsl[0],
                hsl[1],
                hsl[2].clamp(minima[index], maxima[index]),
                weights[index],
            );
        }
        Self::new(&colors)
    }

    pub fn neutral(light: bool) -> Self {
        let stops = if light {
            [0.4, 0.48, 0.56]
        } else {
            [0.55, 0.62, 0.68]
        };
        let weights = [0.48, 0.32, 0.2];
        let colors = [
            PaletteColor::new(0.0, 0.0, stops[0], weights[0]),
            PaletteColor::new(0.0, 0.0, stops[1], weights[1]),
            PaletteColor::new(0.0, 0.0, stops[2], weights[2]),
        ];
        Self::new(&colors)
    }

    /// Samples an RGBA image into the same 24 hue buckets as `coverPalette`.
    pub fn from_cover_rgba(data: &[u8], light: bool) -> Self {
        #[derive(Clone, Copy, Default)]
        struct Bucket {
            score: f32,
            h_sin: f32,
            h_cos: f32,
            s_sum: f32,
            l_sum: f32,
        }

        #[derive(Clone, Copy, Default)]
        struct Candidate {
            color: PaletteColor,
            score: f32,
        }

        let mut buckets = [Bucket::default(); MAX_PALETTE_BUCKETS];
        let mut colorful_pixels: u64 = 0;
        let mut opaque_pixels: u64 = 0;
        let mut dark_pixels: u64 = 0;

        for pixel in data.as_chunks::<4>().0 {
            if pixel[3] < 128 {
                continue;
            }
            opaque_pixels += 1;
            let r = pixel[0] as f32 / 255.0;
            let g = pixel[1] as f32 / 255.0;
            let b = pixel[2] as f32 / 255.0;
            let hsl = rgb_to_hsl(r, g, b);
            let h = hsl[0];
            let s = hsl[1];
            let l = hsl[2];
            if l < 0.14 {
                dark_pixels += 1;
            }
            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            let spread = max - min;
            if l < 0.06 || l > 0.94 || spread < 0.15 {
                continue;
            }
            colorful_pixels += 1;
            let idx = ((h / 15.0).floor() as usize) % MAX_PALETTE_BUCKETS;
            let weight = (0.35 + s * 1.45) * (1.0 - (l - 0.5).abs() * 0.85);
            let bucket = &mut buckets[idx];
            let rad = h.to_radians();
            bucket.score += weight;
            bucket.h_sin += rad.sin() * weight;
            bucket.h_cos += rad.cos() * weight;
            bucket.s_sum += s * weight;
            bucket.l_sum += l * weight;
        }

        let minimum = if dark_pixels as f32 > opaque_pixels as f32 * 0.65 {
            2
        } else {
            6
        };
        if colorful_pixels < 20
            || colorful_pixels.saturating_mul(100) < opaque_pixels.saturating_mul(minimum)
        {
            return Self::neutral(light);
        }

        let mut candidates = [Candidate::default(); MAX_PALETTE_BUCKETS];
        let mut count = 0;
        for bucket in &buckets {
            if bucket.score <= 0.5 {
                continue;
            }
            let mut hue = bucket.h_sin.atan2(bucket.h_cos).to_degrees();
            if hue < 0.0 {
                hue += 360.0;
            }
            let saturation = (bucket.s_sum / bucket.score).clamp(0.3, 0.94);
            let lightness = (bucket.l_sum / bucket.score).clamp(0.4, 0.6);
            candidates[count] = Candidate {
                color: PaletteColor::new(hue, saturation, lightness, 1.0),
                score: bucket.score,
            };
            count += 1;
        }

        for i in 1..count {
            let mut cursor = i;
            while cursor > 0 && candidates[cursor].score > candidates[cursor - 1].score {
                candidates.swap(cursor, cursor - 1);
                cursor -= 1;
            }
        }

        let mut picked = [PaletteColor::default(); MAX_PALETTE_COLORS];
        let mut picked_scores = [0.0_f32; MAX_PALETTE_COLORS];
        let mut picked_len = 0;
        for candidate in candidates.iter().take(count) {
            let too_close = picked
                .iter()
                .take(picked_len)
                .any(|existing| hue_distance(existing.h, candidate.color.h) < 22.0);
            if !too_close {
                picked[picked_len] = candidate.color;
                picked_scores[picked_len] = candidate.score;
                picked_len += 1;
                if picked_len >= MAX_PALETTE_COLORS {
                    break;
                }
            }
        }
        if picked_len == 0 {
            return Self::neutral(light);
        }
        let total: f32 = picked_scores.iter().take(picked_len).sum();
        for index in 0..picked_len {
            picked[index].w = if total > 0.0 {
                picked_scores[index] / total
            } else {
                0.0
            };
        }
        Self::new(&picked[..picked_len])
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn as_slice(&self) -> &[PaletteColor] {
        &self.colors[..self.len]
    }

    pub fn get(&self, index: usize) -> Option<&PaletteColor> {
        self.as_slice().get(index)
    }

    fn color_or(&self, index: usize, fallback: PaletteColor) -> PaletteColor {
        self.get(index).copied().unwrap_or(fallback)
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::new(&[PaletteColor::default()])
    }
}

fn hue_distance(a: f32, b: f32) -> f32 {
    let diff = (a - b).abs().rem_euclid(360.0);
    diff.min(360.0 - diff)
}

fn ink_print_roles(pal: &Palette) -> Option<[PaletteColor; 3]> {
    fn strongest(pal: &Palette, low: f32, high: f32) -> Option<PaletteColor> {
        let mut best: Option<PaletteColor> = None;
        for color in pal.as_slice() {
            if color.h >= low
                && color.h < high
                && color.s >= 0.68
                && color.w >= 0.115
                && best.map(|current| color.w > current.w).unwrap_or(true)
            {
                best = Some(*color);
            }
        }
        best
    }

    let cyan = strongest(pal, 172.0, 218.0)?;
    let pink = strongest(pal, 273.0, 340.0)?;
    let amber = strongest(pal, 32.0, 79.0)?;
    if cyan.w + pink.w + amber.w < 0.54 {
        return None;
    }
    Some([cyan, pink, amber])
}

fn default_aurora_palette() -> [PaletteColor; 4] {
    let p0 = PaletteColor::new(220.0, 0.4, 0.45, 1.0);
    let chromatic = p0.s >= 0.02;
    [
        p0,
        PaletteColor::new(
            if chromatic { p0.h + 28.0 } else { p0.h },
            if chromatic {
                (p0.s * 1.08).min(0.95)
            } else {
                0.0
            },
            p0.l,
            0.3,
        ),
        PaletteColor::new(
            if chromatic { p0.h + 58.0 } else { p0.h },
            if chromatic {
                (p0.s * 0.95).clamp(0.42, 0.92)
            } else {
                0.0
            },
            p0.l,
            0.2,
        ),
        PaletteColor::new(
            if chromatic { p0.h - 34.0 } else { p0.h },
            if chromatic {
                (p0.s * 1.1).min(0.96)
            } else {
                0.0
            },
            p0.l,
            0.15,
        ),
    ]
}

fn aurora_palette(pal: &Palette) -> [PaletteColor; 4] {
    if pal.is_empty() {
        return default_aurora_palette();
    }
    let fallback = default_aurora_palette();
    let p0 = pal.color_or(0, fallback[0]);
    let chromatic = p0.s >= 0.02;
    let p1 = pal.color_or(1, fallback[1]);
    let p2 = pal.color_or(2, fallback[2]);
    let p3 = pal.color_or(3, fallback[3]);
    [
        p0,
        if pal.len() > 1 {
            p1
        } else {
            PaletteColor::new(
                if chromatic { p0.h + 28.0 } else { p0.h },
                if chromatic {
                    (p0.s * 1.08).min(0.95)
                } else {
                    0.0
                },
                p0.l,
                0.3,
            )
        },
        if pal.len() > 2 {
            p2
        } else {
            PaletteColor::new(
                if chromatic { p0.h + 58.0 } else { p0.h },
                if chromatic {
                    (p0.s * 0.95).clamp(0.42, 0.92)
                } else {
                    0.0
                },
                p0.l,
                0.2,
            )
        },
        if pal.len() > 3 {
            p3
        } else {
            PaletteColor::new(
                if chromatic { p0.h - 34.0 } else { p0.h },
                if chromatic {
                    (p0.s * 1.1).min(0.96)
                } else {
                    0.0
                },
                p0.l,
                0.15,
            )
        },
    ]
}

/// Port of `buildAuroraColors`: four pigments with light/dark treatment.
pub fn build_aurora_colors(pal: &Palette, light: bool) -> [[f32; 3]; 4] {
    let colors = aurora_palette(pal);
    let chromatic = colors[0].s >= 0.02;
    let saturation = |s: f32, boost: f32| {
        if chromatic {
            (s * boost).clamp(0.38, 0.96)
        } else {
            0.0
        }
    };
    if light {
        [
            hsl_to_rgb01(
                colors[0].h,
                saturation(colors[0].s, 0.9),
                (colors[0].l + 0.06).clamp(0.46, 0.62),
            ),
            hsl_to_rgb01(
                colors[1].h,
                saturation(colors[1].s, 1.05),
                (colors[1].l + 0.08).clamp(0.48, 0.66),
            ),
            hsl_to_rgb01(
                colors[2].h,
                saturation(colors[2].s, 1.0),
                (colors[2].l + 0.1).clamp(0.5, 0.68),
            ),
            hsl_to_rgb01(
                colors[3].h,
                saturation(colors[3].s, 1.1),
                (colors[3].l + 0.16).clamp(0.58, 0.76),
            ),
        ]
    } else {
        [
            hsl_to_rgb01(
                colors[0].h,
                saturation(colors[0].s, 1.05),
                (colors[0].l * 0.58).clamp(0.2, 0.34),
            ),
            hsl_to_rgb01(
                colors[1].h,
                saturation(colors[1].s, 1.12),
                (colors[1].l * 1.02).clamp(0.38, 0.56),
            ),
            hsl_to_rgb01(
                colors[2].h,
                saturation(colors[2].s, 1.08),
                (colors[2].l * 1.06).clamp(0.4, 0.58),
            ),
            hsl_to_rgb01(
                colors[3].h,
                saturation(colors[3].s, 1.14),
                (colors[3].l * 1.28).clamp(0.54, 0.72),
            ),
        ]
    }
}

/// Port of `inkAtmosphere`: preserves print inks and tames violet/red clashes.
pub fn ink_atmosphere(pal: &Palette, light: bool) -> [[f32; 3]; 4] {
    if let Some(print) = ink_print_roles(pal) {
        return [
            hsl_to_rgb01(print[0].h, 0.83, if light { 0.4 } else { 0.34 }),
            hsl_to_rgb01(print[1].h, 0.81, if light { 0.51 } else { 0.43 }),
            hsl_to_rgb01(print[2].h, 0.76, if light { 0.53 } else { 0.44 }),
            hsl_to_rgb01(print[1].h, 0.86, if light { 0.57 } else { 0.51 }),
        ];
    }

    let mut chosen = [PaletteColor::default(); MAX_PALETTE_COLORS];
    let mut chosen_len = 0;
    for color in pal.as_slice() {
        if color.s > 0.17 {
            chosen[chosen_len] = *color;
            chosen_len += 1;
        }
    }

    let mut violet: Option<PaletteColor> = None;
    let mut violet_rank = f32::INFINITY;
    let mut has_warm_gold = false;
    let mut has_red = false;
    for color in chosen.iter().take(chosen_len) {
        if (228.0..=325.0).contains(&color.h) {
            let rank = color.l + 0.18 * (1.0 - color.w);
            if rank < violet_rank {
                violet_rank = rank;
                violet = Some(*color);
            }
        }
        if (36.0..83.0).contains(&color.h) {
            has_warm_gold = true;
        }
        if color.h < 28.0 || color.h > 345.0 {
            has_red = true;
        }
    }
    let first_is_warm = chosen_len > 0 && {
        let h = chosen[0].h;
        h < 83.0 || h > 345.0
    };
    let clash = violet.is_some() && has_warm_gold && has_red;
    if !clash && !(violet.is_some() && first_is_warm) {
        let mut colors = build_aurora_colors(pal, light);
        let base = pal.color_or(0, PaletteColor::default());
        let edge_index = pal.len().saturating_sub(1).min(2);
        let edge = pal.color_or(edge_index, base);
        colors[0] = hsl_to_rgb01(base.h, base.s, base.l);
        colors[3] = if edge.s < 0.06 {
            hsl_to_rgb01(edge.h, edge.s, edge.l)
        } else {
            hsl_to_rgb01(
                edge.h + 24.0,
                (edge.s * 1.18).clamp(0.42, 0.92),
                (edge.l * 1.14).clamp(0.36, 0.64),
            )
        };
        return colors;
    }

    let hue = violet
        .map(|color| color.h.clamp(250.0, 303.0))
        .unwrap_or(250.0);
    let body = [
        [hue, 0.37, 0.285],
        [hue + 12.0, 0.49, 0.43],
        [hue - 19.0, 0.34, 0.46],
        [hue + 25.0, 0.43, 0.52],
    ];
    let mut out = [[0.0_f32; 3]; 4];
    for (index, color) in body.iter().enumerate() {
        let rgb = hsl_to_rgb01(color[0], color[1], color[2]);
        out[index] = if index == 3 {
            let accent = hsl_to_rgb01(23.0, 0.46, 0.54);
            [
                0.83 * rgb[0] + 0.17 * accent[0],
                0.83 * rgb[1] + 0.17 * accent[1],
                0.83 * rgb[2] + 0.17 * accent[2],
            ]
        } else {
            rgb
        };
    }
    out
}

/// Audio descriptors supplied by `ciacco-core::models::PlaybackProgress`.
///
/// All bands, levels, transient and centroid are unit-normalised. `pan` is
/// signed from -1 (left) to +1 (right).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeterInput {
    /// Low-band level (`level_low`).
    pub low: f32,
    /// Mid-band level (`level_mid`).
    pub mid: f32,
    /// High-band level (`level_high`).
    pub high: f32,
    /// Bass onset impulse (`kick_impulse`).
    pub kick: f32,
    /// Stereo balance (`stereo_pan`), clamped to -1..1.
    pub pan: f32,
    /// Mid/side middle RMS (`meters.mid_level`).
    pub mid_level: f32,
    /// Mid/side side RMS (`meters.side_level`).
    pub side_level: f32,
    /// Broadband transient strength (`meters.transient_strength`).
    pub transient: f32,
    /// Normalised spectral centroid (`meters.spectral_centroid`).
    pub centroid: f32,
}

impl MeterInput {
    /// Builds a packet from the nine primitives consumed by the effect score.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        low: f32,
        mid: f32,
        high: f32,
        kick: f32,
        pan: f32,
        mid_level: f32,
        side_level: f32,
        transient: f32,
        centroid: f32,
    ) -> Self {
        Self {
            low,
            mid,
            high,
            kick,
            pan,
            mid_level,
            side_level,
            transient,
            centroid,
        }
    }

    pub fn audible(&self) -> bool {
        unit(self.low)
            .max(unit(self.mid))
            .max(unit(self.high))
            .max(unit(self.side_level))
            .max(unit(self.kick))
            > 0.0008
    }

    fn sanitized(&self) -> Self {
        Self {
            low: unit(self.low),
            mid: unit(self.mid),
            high: unit(self.high),
            kick: unit(self.kick),
            pan: signed_unit(self.pan),
            mid_level: unit(self.mid_level),
            side_level: unit(self.side_level),
            transient: unit(self.transient),
            centroid: unit(self.centroid),
        }
    }
}

/// Silent three-and-a-half second phrase used by settings previews, ported
/// from `Synesthesia.js::demoMeters`. It never touches the player's meters.
pub fn demo_meters(part: f32) -> MeterInput {
    let t = if part.is_finite() {
        part.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fade = (48.0 * t).min(16.0 * (1.0 - t)).min(1.0);
    let beat = t * 6.0;
    let offset = beat % 1.0;
    let pulse = (-offset * 7.5).exp();
    let opening = ((t - 0.29) * 12.0).clamp(0.0, 1.0);
    let spread = ((t - 0.61) * 8.0).clamp(0.0, 1.0);
    let low =
        fade * (0.012 + 0.128 * (-offset * 3.6).exp()) * (1.0 - 0.85 * opening + 0.54 * spread);
    let mid = fade * (0.009 + opening * (0.065 + 0.022 * (beat * std::f32::consts::TAU).sin()));
    let high = fade * (0.002 + spread * (0.013 + 0.051 * (-((beat * 2.0) % 1.0) * 5.0).exp()));
    let kick = fade * pulse * (0.81 - 0.72 * opening + 0.44 * spread);
    let pan = spread * ((t - 0.62) * 21.0).sin() * 0.74;
    let mid_level = (low * low + mid * mid + high * high).sqrt();
    let side_level = spread * mid * 0.96;
    let transient = fade * (0.48 * pulse).max(spread * 0.78 * (-((beat * 2.0) % 1.0) * 8.0).exp());
    let centroid = (0.08 * low + 0.50 * mid + high) / (low + mid + high).max(0.0001);
    MeterInput::new(
        low, mid, high, kick, pan, mid_level, side_level, transient, centroid,
    )
}

/// Visual mode matching Ciacco's three sinesthesia styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectMode {
    #[default]
    Bokeh,
    Lava,
    Rorschach,
}

/// Surface switches that are separate from the selected effect mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisualConfig {
    pub light: bool,
    pub subtle: bool,
    pub immersive: bool,
    pub reduced: bool,
    pub use_gpu: bool,
}

impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            light: false,
            subtle: false,
            immersive: true,
            reduced: false,
            use_gpu: true,
        }
    }
}

/// Mirrors the QML tuning object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub kick_boost: f32,
    pub flow_speed: f32,
    pub vibrance: f32,
    pub separation: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            kick_boost: 1.0,
            flow_speed: 1.0,
            vibrance: 1.0,
            separation: 0.85,
        }
    }
}

impl Tuning {
    fn sanitized(self) -> Self {
        Self {
            kick_boost: if self.kick_boost.is_finite() {
                self.kick_boost.clamp(0.0, 4.0)
            } else {
                1.0
            },
            flow_speed: if self.flow_speed.is_finite() {
                self.flow_speed.clamp(0.0, 8.0)
            } else {
                1.0
            },
            vibrance: if self.vibrance.is_finite() {
                self.vibrance.clamp(0.0, 2.0)
            } else {
                1.0
            },
            separation: if self.separation.is_finite() {
                self.separation.clamp(0.0, 2.0)
            } else {
                0.85
            },
        }
    }
}

/// Analytic lens primitive. Coordinates are normalised 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lens {
    pub x: f32,
    pub y: f32,
    pub rx: f32,
    pub ry: f32,
}

impl Lens {
    pub fn new(x: f32, y: f32, rx: f32, ry: f32) -> Self {
        Self { x, y, rx, ry }
    }

    pub fn from_array(values: [f32; 4]) -> Self {
        Self::new(values[0], values[1], values[2], values[3])
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.x, self.y, self.rx, self.ry]
    }
}

/// Role of an orb in the bounded compositor list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbKind {
    Ambient,
    Kick,
    Spark,
    Sustained,
    BassBed,
    Echo,
    Reflection,
    Trail,
    Glint,
}

impl OrbKind {
    fn protected_from_eviction(self) -> bool {
        matches!(
            self,
            Self::Ambient | Self::Sustained | Self::BassBed | Self::Echo
        )
    }
}

/// One drawable bokeh orb. Coordinates are normalised 0..1 with y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orb {
    pub kind: OrbKind,
    pub x: f32,
    pub y: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r_start: f32,
    pub r_end: f32,
    pub radius: f32,
    pub softness: f32,
    pub color: [f32; 3],
    pub peak_alpha: f32,
    pub alpha: f32,
    pub band: u8,
    pub age: f32,
    pub life: f32,
    pub silent_time: f32,
    pub seed: f32,
    pub focus_z: f32,
    pub side: i8,
}

impl Orb {
    fn new(kind: OrbKind, x: f32, y: f32, band: u8, color: [f32; 3]) -> Self {
        Self {
            kind,
            x,
            y,
            target_x: x,
            target_y: y,
            vx: 0.0,
            vy: 0.0,
            r_start: 0.1,
            r_end: 0.1,
            radius: 0.1,
            softness: 1.7,
            color,
            peak_alpha: 0.5,
            alpha: 0.0,
            band,
            age: 0.0,
            life: 1.0,
            silent_time: 0.0,
            seed: 0.5,
            focus_z: 0.5,
            side: 0,
        }
    }
}

/// Exponential follower values exposed for direct shader/renderer use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Score {
    pub pulse: f32,
    pub lift: f32,
    pub phrase: f32,
    pub air: f32,
    pub width: f32,
    pub tone: f32,
    pub pan: f32,
    pub energy: f32,
    pub phase: f32,
    pub form_x: f32,
    pub form_y: f32,
}

impl Default for Score {
    fn default() -> Self {
        Self {
            pulse: 0.0,
            lift: 0.0,
            phrase: 0.0,
            air: 0.0,
            width: 0.0,
            tone: 0.45,
            pan: 0.0,
            energy: 0.0,
            phase: 0.0,
            form_x: 0.0,
            form_y: 0.0,
        }
    }
}

/// Current and interpolated Rorschach pose identities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkCue {
    pub from: usize,
    pub to: usize,
    pub progress: f32,
}

impl Default for InkCue {
    fn default() -> Self {
        Self {
            from: 0,
            to: 0,
            progress: 1.0,
        }
    }
}

/// Shape-memory dynamics for Rorschach.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InkMotion {
    pub breadth: f32,
    pub weight: f32,
    pub phase: f32,
    pub grain: f32,
}

/// Short seeded gesture layered over Rorschach's pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkAccent {
    pub kind: i8,
    pub amount: f32,
    pub direction: i8,
}

impl Default for InkAccent {
    fn default() -> Self {
        Self {
            kind: -1,
            amount: 0.0,
            direction: 1,
        }
    }
}

/// Immutable snapshot of the scene parameters consumed by a renderer.
#[derive(Clone, Copy, Debug)]
pub struct EffectFrame {
    pub mode: EffectMode,
    pub orbs: [Option<Orb>; MAX_ORBS],
    pub lenses: [Lens; LENS_COUNT],
    pub ink_slit: Lens,
    pub score: Score,
    pub lava_motion: Score,
    pub ink_cue: InkCue,
    pub ink_motion: InkMotion,
    pub ink_accent: InkAccent,
    pub aurora_cur: [[f32; 3]; 4],
    pub base: [f32; 3],
    pub light: bool,
    pub full: bool,
    pub lava: bool,
    pub rorschach: bool,
    pub bass_duck: f32,
    pub time: f32,
    pub ambient_gain: f32,
    pub kick: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    pub pan: f32,
    pub vibrance: f32,
    pub separation: f32,
    pub opacity_scale: f32,
    pub ceiling: f32,
    pub aurora_opacity: f32,
    pub organic: f32,
    pub timbre: f32,
    pub power: f32,
    pub opt_blur: f32,
    pub settled: bool,
}

impl EffectFrame {
    pub fn orbs(&self) -> impl Iterator<Item = &Orb> {
        self.orbs.iter().filter_map(Option::as_ref)
    }

    pub fn orb_count(&self) -> usize {
        self.orbs.iter().filter(|orb| orb.is_some()).count()
    }
}

struct Conductor {
    score: Score,
    velocity: f32,
    floor: f32,
    refractory: f32,
    previous_kick: f32,
    previous_low: f32,
}

impl Conductor {
    fn new() -> Self {
        Self {
            score: Score::default(),
            velocity: 0.0,
            floor: 0.0,
            refractory: 0.0,
            previous_kick: 0.0,
            previous_low: 0.0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    fn step(&mut self, dt: f32, packet: &MeterInput, bands: [f32; 3], speed: f32) -> f32 {
        let low = bands[0];
        let mid = bands[1];
        let high = bands[2];
        let kick = unit(packet.kick);
        let middle = unit(packet.mid_level);
        let side = unit(packet.side_level);
        let side_share = side / middle.max(0.012).max(middle + side);
        let centroid = unit(packet.centroid);
        let tilt = if centroid > 0.0 {
            centroid
        } else {
            unit(0.46 + 0.4 * (high - low))
        };
        let pan = signed_unit(packet.pan);
        let strength = unit(low.max(mid).max(high).max(side * 8.0));
        self.score.energy = follow(self.score.energy, strength, dt, 0.035, 0.18);
        self.score.width = follow(
            self.score.width,
            unit((side_share - 0.035) * 2.02),
            dt,
            0.078,
            0.19,
        );
        self.score.pan = follow(self.score.pan, pan, dt, 0.075, 0.075);
        self.score.tone = follow(
            self.score.tone,
            if strength > 0.018 { tilt } else { 0.45 },
            dt,
            0.095,
            0.13,
        );
        self.score.phrase = follow(
            self.score.phrase,
            mid * (1.0 - side_share * 0.35),
            dt,
            0.118,
            0.265,
        );
        self.score.air = follow(
            self.score.air,
            unit(high * (0.82 + 0.7 * unit(packet.transient))),
            dt,
            0.022,
            0.14,
        );

        self.refractory = (self.refractory - dt).max(0.0);
        let attack = kick > 0.14 && kick - self.previous_kick > 0.048;
        let onset = if attack && self.refractory == 0.0 {
            unit(kick.max(low * 0.79))
        } else {
            0.0
        };
        if onset > 0.0 {
            self.refractory = 0.11;
        }
        self.score.pulse = onset.max(self.score.pulse * (-dt / 0.115).exp());
        self.previous_kick = kick;
        self.previous_low = low;

        self.floor = follow(self.floor, low, dt, 0.5, 0.34);
        let pressure = unit(0.47 * low + 0.3 * self.floor + 0.34 * self.score.pulse);
        self.velocity += 2.45 * onset;
        self.velocity += ((pressure - self.score.lift) * 82.0 - self.velocity * 13.0) * dt;
        self.score.lift = unit(self.score.lift + self.velocity * dt);
        if self.score.lift == 0.0 || self.score.lift == 1.0 {
            self.velocity = 0.0;
        }
        self.score.form_x = follow(
            self.score.form_x,
            unit(0.94 * self.score.width + 0.76 * self.score.air),
            dt,
            0.87,
            1.13,
        );
        self.score.form_y = follow(
            self.score.form_y,
            unit(0.68 * self.score.phrase + 0.85 * self.score.air),
            dt,
            0.91,
            1.18,
        );
        self.score.phase += dt
            * speed
            * (0.48 * self.score.energy + 0.51 * self.score.phrase + 0.56 * self.score.pulse);
        onset
    }
}

struct InkCycle {
    cue: InkCue,
    heard: u16,
    elapsed: f32,
    evidence: f32,
    profile: [f32; 7],
    home: [f32; 7],
    has_profile: bool,
    has_home: bool,
    learned: [[f32; 7]; INK_POSE_COUNT],
    learned_valid: [bool; INK_POSE_COUNT],
    attack: f32,
}

impl InkCycle {
    fn new() -> Self {
        let mut cycle = Self {
            cue: InkCue::default(),
            heard: 0,
            elapsed: 0.0,
            evidence: 0.0,
            profile: [0.0; 7],
            home: [0.0; 7],
            has_profile: false,
            has_home: false,
            learned: [[0.0; 7]; INK_POSE_COUNT],
            learned_valid: [false; INK_POSE_COUNT],
            attack: 0.0,
        };
        cycle.reset();
        cycle
    }

    fn reset(&mut self) {
        self.cue = InkCue::default();
        self.elapsed = 0.0;
        self.evidence = 0.0;
        self.attack = 0.0;
        self.heard = 1;
        self.profile = [0.0; 7];
        self.home = [0.0; 7];
        self.has_profile = false;
        self.has_home = false;
        self.learned = [[0.0; 7]; INK_POSE_COUNT];
        self.learned_valid = [false; INK_POSE_COUNT];
    }

    fn gap(a: &[f32; 7], b: &[f32; 7]) -> f32 {
        const WEIGHTS: [f32; 7] = [0.25, 0.20, 0.15, 0.15, 0.12, 0.08, 0.05];
        let mut distance = 0.0;
        for index in 0..7 {
            distance += WEIGHTS[index] * (a[index] - b[index]).abs();
        }
        distance
    }

    fn step(&mut self, dt: f32, score: &Score) {
        if score.energy < 0.035 {
            self.evidence = (self.evidence - dt * 0.84).max(0.0);
            return;
        }
        self.elapsed += dt;
        self.attack = follow(self.attack, unit(score.pulse), dt, 0.29, 1.17);
        let observed = [
            unit(score.width),
            unit(score.tone),
            unit(score.phrase),
            unit(score.lift),
            unit(score.air),
            unit(score.energy),
            self.attack,
        ];
        if !self.has_profile {
            self.profile = observed;
            self.has_profile = true;
        }
        for (index, value) in observed.iter().enumerate() {
            self.profile[index] = follow(self.profile[index], *value, dt, 0.64, 0.86);
        }
        if !self.has_home {
            self.home = self.profile;
            self.has_home = true;
        }
        if self.cue.progress < 1.0 {
            self.cue.progress = unit(self.cue.progress + dt * (0.68 + 0.23 * score.energy));
            return;
        }
        let distance = Self::gap(&self.profile, &self.home);
        if self.elapsed < 2.05 || distance < 0.098 {
            if distance < 0.115 || self.elapsed < 1.32 {
                for index in 0..7 {
                    self.home[index] =
                        follow(self.home[index], self.profile[index], dt, 0.73, 0.73);
                }
            }
            self.evidence = (self.evidence - dt * 1.65).max(0.0);
            return;
        }
        let entry = 0.146 + (0.39 - score.energy).max(0.0) * 0.065;
        if distance >= entry {
            self.evidence += dt;
        } else if distance < 0.121 {
            self.evidence = (self.evidence - dt * 1.25).max(0.0);
        }
        if self.evidence < 1.16 {
            return;
        }

        self.learned[self.cue.to] = self.home;
        self.learned_valid[self.cue.to] = true;
        let mut best: Option<usize> = None;
        let mut similar = 0.100_f32;
        for index in 0..INK_POSE_COUNT {
            if index == self.cue.to || !self.learned_valid[index] {
                continue;
            }
            let delta = Self::gap(&self.profile, &self.learned[index]);
            if delta < similar {
                similar = delta;
                best = Some(index);
            }
        }
        if best.is_none() {
            if self.heard == 1023 {
                self.heard = 1_u16 << self.cue.to;
            }
            let x = unit(0.86 * self.profile[0] + 0.48 * self.profile[4]);
            let y = unit(
                0.64 * self.profile[2] + 0.62 * self.profile[4] + 0.37 * self.profile[1]
                    - 0.25 * self.profile[3],
            );
            let mut best_fit = f32::NEG_INFINITY;
            for (index, affinity) in INK_AFFINITIES.iter().enumerate() {
                if self.heard & (1_u16 << index) != 0 {
                    continue;
                }
                let previous = INK_AFFINITIES[self.cue.to];
                let jump = (affinity[0] - previous[0]).abs() + (affinity[1] - previous[1]).abs();
                let fit = 0.25 * jump - (affinity[0] - x).abs() - (affinity[1] - y).abs();
                if fit > best_fit {
                    best_fit = fit;
                    best = Some(index);
                }
            }
        }
        let next = best.unwrap_or(self.cue.to);
        self.cue.from = self.cue.to;
        self.cue.to = next;
        self.cue.progress = 0.0;
        self.heard |= 1_u16 << next;
        self.home = self.profile;
        self.elapsed = 0.0;
        self.evidence = 0.0;
    }
}

struct InkDynamics {
    motion: InkMotion,
    floor: f32,
    air_floor: f32,
    fast: f32,
    heard: f32,
}

impl InkDynamics {
    fn new() -> Self {
        Self {
            motion: InkMotion::default(),
            floor: 0.0,
            air_floor: 0.0,
            fast: 0.0,
            heard: 0.0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    fn step(&mut self, dt: f32, packet: &MeterInput, score: &Score, speed: f32) {
        let mid = unit(packet.mid);
        let treble = unit(packet.high);
        let side = unit(packet.side_level);
        let transient = unit(packet.transient);
        if packet.audible() {
            self.motion.phase += dt
                * speed
                * (0.75 + 0.65 * unit(packet.low) + 0.45 * mid + 1.4 * unit(score.pulse));
        }
        if mid + treble + side < 0.009 && unit(packet.low) < 0.009 {
            self.motion.breadth = follow(self.motion.breadth, 0.0, dt, 0.3, 0.95);
            return;
        }
        let ensemble = 0.49 * mid
            + 0.22 * treble
            + 0.38 * side
            + 0.027 * transient * (1.0_f32).min((mid + treble) * 4.0);
        if self.floor == 0.0 && ensemble > 0.004 {
            self.floor = ensemble;
        }
        self.heard += dt;
        self.fast = follow(self.fast, ensemble, dt, 0.38, 0.70);
        let relative = (self.fast + 0.018) / (self.floor + 0.018);
        let support = unit((mid + side + treble - 0.024) * 8.0);
        let opening = unit((relative - 1.045) * 3.7) * support * unit((self.heard - 1.1) / 1.6);
        self.floor = follow(
            self.floor,
            self.fast,
            dt,
            if self.heard < 2.6 { 0.65 } else { 12.0 },
            6.5,
        );
        self.motion.breadth = follow(self.motion.breadth, opening, dt, 0.68, 1.50);
        self.motion.weight = follow(self.motion.weight, unit(packet.low).sqrt(), dt, 1.4, 2.6);
        self.air_floor = follow(self.air_floor, treble, dt, 1.30, 0.75);
        let air = unit((treble - self.air_floor) * 7.5 + 0.27 * score.air);
        self.motion.grain = follow(self.motion.grain, air * support, dt, 0.075, 0.40);
    }
}

struct InkAccents {
    accent: InkAccent,
    age: f32,
    span: f32,
    strength: f32,
    cooldown: f32,
    last_transient: f32,
}

impl InkAccents {
    fn new() -> Self {
        let mut accents = Self {
            accent: InkAccent::default(),
            age: 0.0,
            span: 0.0,
            strength: 0.0,
            cooldown: 0.65,
            last_transient: 0.0,
        };
        accents.reset();
        accents
    }

    fn reset(&mut self) {
        self.accent = InkAccent::default();
        self.age = 0.0;
        self.span = 0.0;
        self.strength = 0.0;
        self.last_transient = 0.0;
        self.cooldown = 0.65;
    }

    fn step(&mut self, dt: f32, packet: &MeterInput, score: &Score, onset: f32, rng: &mut Rng) {
        self.age += dt;
        self.cooldown = (self.cooldown - dt).max(0.0);
        let transient = unit(packet.transient);
        let spectral_edge = transient > 0.39
            && transient - self.last_transient > 0.11
            && unit(packet.mid).max(unit(packet.high)) > 0.032;
        self.last_transient = transient;
        if self.cooldown == 0.0 && score.energy > 0.085 && (onset > 0.34 || spectral_edge) {
            self.accent.kind = if self.accent.kind < 0 {
                (rng.next_unit() * 3.0).floor().min(2.0) as i8
            } else {
                (self.accent.kind + 1 + (rng.next_unit() * 2.0).floor().min(1.0) as i8) % 3
            };
            self.accent.direction = if rng.next_unit() < 0.5 { -1 } else { 1 };
            self.span = 0.80 + 0.48 * rng.next_unit();
            self.strength = 0.78 + 0.22 * unit(onset.max(transient));
            self.cooldown = 3.2 + 3.2 * rng.next_unit();
            self.age = 0.0;
        }
        let attack = smoothstep(unit(self.age / 0.15));
        let release = smoothstep(unit((self.age - 0.15) / (self.span - 0.15).max(0.1)));
        self.accent.amount = self.strength * attack * (1.0 - release);
    }
}

fn apply_ink_accent(lens: &mut Lens, accent: InkAccent, rank: i32) {
    let a = accent.amount * accent.direction as f32;
    if a == 0.0 {
        return;
    }
    let y = lens.y - 0.5;
    if accent.kind == 0 {
        lens.x *= 1.0 + a * 0.88 * y;
        lens.y += a * (lens.x - 0.15) * 0.46;
        lens.rx *= 1.0 + a * 0.24 * y;
    } else if accent.kind == 1 {
        let wing = 0.55 + 0.45 * (1.0_f32).min(lens.x * 4.0);
        lens.x *= 1.0 + a * 0.39 * wing;
        lens.y = 0.5 + y * (1.0 - a * 0.27);
        lens.rx *= 1.0 + a * 0.19 * wing;
        lens.ry *= 1.0 - a * 0.14;
    } else {
        let ripple = (rank as f32 * 1.65 + y * 4.1).sin() * a;
        lens.x *= 1.0 + 0.27 * ripple;
        lens.y += 0.052 * ripple;
        lens.rx *= 1.0 + 0.33 * ripple;
        lens.ry *= 1.0 - 0.23 * ripple;
    }
}

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    fn next_unit(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        let value = x.wrapping_mul(0x2545_f491_4f6c_dd1d);
        ((value >> 40) as u32) as f32 * (1.0 / 16_777_216.0)
    }
}

/// Stateful scene simulator. All buffers are fixed-size and reused every frame.
pub struct Synesthesia {
    config: VisualConfig,
    applied_config: VisualConfig,
    tuning: Tuning,
    mode: EffectMode,
    applied_mode: EffectMode,
    frame: EffectFrame,
    conductor: Conductor,
    ink_cycle: InkCycle,
    ink_dynamics: InkDynamics,
    ink_accents: InkAccents,
    rng: Rng,
    palette: Palette,
    ink_print: Option<[PaletteColor; 3]>,
    palette_version: u64,
    seen_palette_version: u64,
    last_reduced_palette_version: i64,
    has_begun: bool,
    aurora_cur: [[f32; 3]; 4],
    aurora_target: [[f32; 3]; 4],
    fluid_ink: bool,
    is_playing: bool,
    is_light: bool,
    full: bool,
    user_subtle: bool,
    frame_interval: f64,
    last_ts_ms: f64,
    band_ceiling: [f32; 3],
    band_floors: [f32; 3],
    band_contrast: [f32; 3],
    band_release: [f32; 3],
    live_norm: [f32; 3],
    fast_base: [f32; 3],
    cooldown: [f32; 3],
    kick_env: f32,
    bass_duck_env: f32,
    ambient_gain: f32,
    low_floor: f32,
    tone_base: f32,
    smooth_tone: f32,
    previous_tone: f32,
    bright_sustain: f32,
    low_sustain: f32,
    recent_energy: f32,
    cut_gate: f32,
    reentry_boost: f32,
    trail_timer: f32,
    lava_motion: Score,
    phrase_slot: Option<usize>,
    reflection_slot: Option<usize>,
    glint_cooldown: f32,
    last_glint_high: f32,
    bass_bed_slots: [Option<usize>; 2],
    echo_slots: [Option<usize>; 2],
}

impl Synesthesia {
    pub fn new() -> Self {
        Self::with_seed(0x4349_4143_434f_7635)
    }

    /// Deterministic constructor useful for replaying renderer traces.
    pub fn with_seed(seed: u64) -> Self {
        let palette = Palette::default();
        let aurora = build_aurora_colors(&palette, false);
        let lava_motion = Score {
            phase: 0.82,
            ..Score::default()
        };
        let config = VisualConfig::default();
        Self {
            config,
            applied_config: config,
            tuning: Tuning::default(),
            mode: EffectMode::Bokeh,
            applied_mode: EffectMode::Bokeh,
            frame: EffectFrame {
                mode: EffectMode::Bokeh,
                orbs: EMPTY_ORBS,
                lenses: [DEFAULT_LENS; LENS_COUNT],
                ink_slit: DEFAULT_LENS,
                score: Score::default(),
                lava_motion,
                ink_cue: InkCue::default(),
                ink_motion: InkMotion::default(),
                ink_accent: InkAccent::default(),
                aurora_cur: aurora,
                base: DEFAULT_COLOR,
                light: false,
                full: true,
                lava: false,
                rorschach: false,
                bass_duck: 0.0,
                time: 0.0,
                ambient_gain: 1.0,
                kick: 0.0,
                low: 0.0,
                mid: 0.0,
                high: 0.0,
                pan: 0.0,
                vibrance: 1.0,
                separation: 0.85,
                opacity_scale: 1.0,
                ceiling: 0.92,
                aurora_opacity: 0.0,
                organic: 0.42,
                timbre: 0.2,
                power: 1.05,
                opt_blur: 1.9,
                settled: true,
            },
            conductor: Conductor::new(),
            ink_cycle: InkCycle::new(),
            ink_dynamics: InkDynamics::new(),
            ink_accents: InkAccents::new(),
            rng: Rng::new(seed),
            palette,
            ink_print: ink_print_roles(&palette),
            palette_version: 0,
            seen_palette_version: 0,
            last_reduced_palette_version: -1,
            has_begun: false,
            aurora_cur: aurora,
            aurora_target: aurora,
            fluid_ink: false,
            is_playing: false,
            is_light: false,
            full: true,
            user_subtle: false,
            frame_interval: 0.0,
            last_ts_ms: 0.0,
            band_ceiling: [0.1, 0.09, 0.06],
            band_floors: [0.08, 0.07, 0.05],
            band_contrast: [1.35, 1.25, 1.4],
            band_release: [0.1, 0.13, 0.065],
            live_norm: [0.0; 3],
            fast_base: [0.0; 3],
            cooldown: [0.0; 3],
            kick_env: 0.0,
            bass_duck_env: 0.0,
            ambient_gain: 1.0,
            low_floor: 0.0,
            tone_base: 0.45,
            smooth_tone: 0.5,
            previous_tone: 0.5,
            bright_sustain: 0.0,
            low_sustain: 0.0,
            recent_energy: 0.0,
            cut_gate: 1.0,
            reentry_boost: 0.0,
            trail_timer: 0.0,
            lava_motion,
            phrase_slot: None,
            reflection_slot: None,
            glint_cooldown: 0.0,
            last_glint_high: 0.0,
            bass_bed_slots: [None; 2],
            echo_slots: [None; 2],
        }
    }

    pub fn set_palette(&mut self, palette: Palette) {
        if self.palette == palette {
            return;
        }
        self.palette = palette;
        self.ink_print = ink_print_roles(&self.palette);
        self.palette_version = self.palette_version.wrapping_add(1);
        if !self.has_begun {
            let aurora = build_aurora_colors(&self.palette, false);
            self.aurora_cur = aurora;
            self.aurora_target = aurora;
        }
    }

    /// Returns the palette currently owned by the scene.
    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    /// Changes light/subtle/immersive/reduced/GPU switches. The next `begin`
    /// or `step` applies them without allocating.
    pub fn set_config(&mut self, config: VisualConfig) {
        self.config = config;
    }

    /// Changes motion tuning using the same defaults and ranges as the QML
    /// `tuning` object. Non-finite values fall back to safe defaults.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning.sanitized();
    }

    /// Returns the sanitised tuning currently in use.
    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// Returns the mode selected by `set_mode` or the latest `step`.
    pub fn mode(&self) -> EffectMode {
        self.mode
    }

    /// Selects the mode used by the next `begin` or `step`.
    pub fn set_mode(&mut self, mode: EffectMode) {
        self.mode = mode;
    }

    /// Returns the immutable scene snapshot consumed by the renderer.
    pub fn frame(&self) -> &EffectFrame {
        &self.frame
    }

    /// Number of live orbs, always at most 28.
    pub fn orb_count(&self) -> usize {
        self.frame.orb_count()
    }

    /// Iterates over live orbs in their deterministic draw order.
    pub fn active_orbs(&self) -> impl Iterator<Item = &Orb> {
        self.frame.orbs()
    }

    /// Resets track-local headroom and transients while preserving pose memory.
    pub fn reset_entry(&mut self) {
        self.frame.orbs = EMPTY_ORBS;
        self.phrase_slot = None;
        self.reflection_slot = None;
        self.bass_bed_slots = [None; 2];
        self.echo_slots = [None; 2];
        self.clear_expression();
        self.ink_dynamics.reset();
        self.ink_accents.reset();
        self.band_ceiling = [0.1, 0.09, 0.06];
        self.last_reduced_palette_version = -1;
        self.sync_frame_controls();
    }

    /// Begins playback on the current mode/config and arms the first tick.
    /// `now_ms` must be a monotonic millisecond clock shared with `step`.
    pub fn begin(&mut self, now_ms: f64, playing: bool) {
        let mode = self.mode;
        self.begin_internal(now_ms, playing, mode);
    }

    /// Freezes the scene on its ambient bed, preserving a palette-safe frame.
    /// This mirrors the QML `begin(...); still(...)` pause sequence.
    pub fn still(&mut self, mode: EffectMode) {
        let playing = self.is_playing;
        if mode != self.applied_mode || self.config != self.applied_config {
            self.begin_internal(0.0, playing, mode);
        }
        for slot in (0..MAX_ORBS).rev() {
            if let Some(orb) = self.frame.orbs[slot] {
                if orb.kind != OrbKind::Ambient {
                    self.remove_orb(slot);
                }
            }
        }
        self.clear_expression();
        self.seed_ambient_orbs();
        if self.last_reduced_palette_version != self.palette_version as i64 {
            self.last_reduced_palette_version = self.palette_version as i64;
            for slot in 0..MAX_ORBS {
                if let Some(mut orb) = self.frame.orbs[slot] {
                    orb.color = self.pick_synesthetic_color(orb.band, 0.0);
                    self.frame.orbs[slot] = Some(orb);
                }
            }
        }
        self.aurora_cur = if mode == EffectMode::Rorschach {
            ink_atmosphere(&self.palette, self.is_light)
        } else {
            build_aurora_colors(&self.palette, self.is_light)
        };
        let ambient = if self.is_playing {
            0.85
        } else if self.full {
            0.82
        } else {
            0.78
        };
        let vibrance = self.tuning.vibrance;
        let separation = self.tuning.separation;
        self.draw_scene(
            0.0, 0.0, ambient, 0.0, 0.0, 0.0, 0.0, 0.0, vibrance, separation,
        );
        self.frame.settled = true;
    }

    /// Advances the scene. `now_ms` is a monotonic clock in milliseconds.
    ///
    /// Returns `true` only when the frame interval was crossed and state was
    /// mutated. Once a paused scene settles, the call returns `false` without
    /// work until `begin` or a mode/config change wakes it.
    pub fn step(
        &mut self,
        now_ms: f64,
        packet: Option<&MeterInput>,
        playing: bool,
        mode: EffectMode,
    ) -> bool {
        let now_ms = if now_ms.is_finite() {
            now_ms.max(0.0)
        } else {
            self.last_ts_ms
        };
        let config_changed = self.config != self.applied_config;
        if mode != self.applied_mode || config_changed || (playing && !self.is_playing) {
            self.begin_internal(now_ms, playing, mode);
        } else {
            self.is_playing = playing;
        }
        if self.frame.settled {
            return false;
        }
        let elapsed_ms = now_ms - self.last_ts_ms;
        if elapsed_ms < self.frame_interval {
            return false;
        }
        self.last_ts_ms = now_ms;
        let dt = ((elapsed_ms.clamp(4.0, 64.0)) * 0.001) as f32;
        let time_sec = (now_ms * 0.001) as f32;
        let tuning = self.tuning;

        if self.seen_palette_version != self.palette_version {
            self.seen_palette_version = self.palette_version;
            self.aurora_target = if self.mode == EffectMode::Rorschach {
                ink_atmosphere(&self.palette, self.is_light)
            } else {
                build_aurora_colors(&self.palette, self.is_light)
            };
            self.tint_orbs();
        }

        let sanitized;
        let packet_ref = if self.is_playing {
            sanitized = packet.copied().unwrap_or_default().sanitized();
            &sanitized
        } else {
            sanitized = MeterInput::default();
            &sanitized
        };
        let raw_kick = unit(packet_ref.kick);
        self.update_bands(dt, packet_ref, raw_kick);
        let bands = self.live_norm;
        let onset = self
            .conductor
            .step(dt, packet_ref, bands, tuning.flow_speed);
        let score = self.conductor.score;
        self.frame.score = score;
        self.frame.ink_cue = self.ink_cycle.cue;
        self.frame.ink_motion = self.ink_dynamics.motion;
        self.frame.ink_accent = self.ink_accents.accent;

        if self.mode == EffectMode::Lava {
            self.lava_motion.pulse = follow(self.lava_motion.pulse, score.pulse, dt, 0.085, 0.30);
            self.lava_motion.lift = follow(self.lava_motion.lift, score.lift, dt, 0.26, 0.48);
            self.lava_motion.air = follow(self.lava_motion.air, score.air, dt, 0.20, 0.42);
            self.lava_motion.pan = follow(self.lava_motion.pan, score.pan, dt, 0.24, 0.32);
            self.lava_motion.phrase = follow(self.lava_motion.phrase, score.phrase, dt, 0.22, 0.38);
            self.lava_motion.energy = follow(self.lava_motion.energy, score.energy, dt, 0.18, 0.38);
            self.lava_motion.width = score.width;
            self.lava_motion.tone = score.tone;
            self.lava_motion.phase += dt
                * tuning.flow_speed
                * (0.62
                    + 0.72 * self.lava_motion.energy
                    + 0.36 * self.lava_motion.phrase
                    + 0.24 * self.lava_motion.pulse);
        }

        if self.mode == EffectMode::Rorschach && self.is_playing {
            self.ink_cycle.step(dt, &score);
            self.ink_dynamics
                .step(dt, packet_ref, &score, tuning.flow_speed);
            self.ink_accents
                .step(dt, packet_ref, &score, onset, &mut self.rng);
            self.frame.ink_cue = self.ink_cycle.cue;
            self.frame.ink_motion = self.ink_dynamics.motion;
            self.frame.ink_accent = self.ink_accents.accent;
        }

        let pan = score.pan;
        let target_ambient = if !self.is_playing {
            if self.full {
                0.82
            } else {
                0.78
            }
        } else if self.fluid_ink {
            0.24
        } else if self.full {
            0.0
        } else {
            0.68
        };
        self.ambient_gain += (target_ambient - self.ambient_gain) * (1.0 - (-dt / 0.45_f32).exp());

        let mut aurora_color_delta = 0.0_f32;
        if self.mode != EffectMode::Bokeh {
            let boosted_kick = (score.pulse * tuning.kick_boost).min(1.8);
            let color_lerp = 1.0 - (-dt * 2.8).exp();
            for color in 0..4 {
                for channel in 0..3 {
                    let diff = self.aurora_target[color][channel] - self.aurora_cur[color][channel];
                    self.aurora_cur[color][channel] += diff * color_lerp;
                    aurora_color_delta = aurora_color_delta.max(diff.abs());
                }
            }
            if self.fluid_ink {
                self.react(dt, onset, pan, packet_ref, time_sec);
                self.move_orbs(dt, tuning.flow_speed);
            }
            self.draw_scene(
                boosted_kick,
                time_sec,
                self.ambient_gain,
                boosted_kick,
                self.live_norm[0],
                self.live_norm[1],
                self.live_norm[2],
                pan,
                tuning.vibrance,
                tuning.separation,
            );
            self.frame.settled = !self.is_playing
                && self.kick_env < 0.005
                && self.live_norm[0] < 0.005
                && self.live_norm[1] < 0.005
                && self.live_norm[2] < 0.005
                && aurora_color_delta < 0.004;
            return true;
        }

        self.react(dt, onset, pan, packet_ref, time_sec);
        let active_transients = self.move_orbs(dt, tuning.flow_speed);
        self.draw_scene(
            self.bass_duck_env,
            time_sec,
            self.ambient_gain,
            self.kick_env,
            self.live_norm[0],
            self.live_norm[1],
            self.live_norm[2],
            pan,
            tuning.vibrance,
            tuning.separation,
        );
        self.frame.settled = !self.is_playing
            && active_transients == 0
            && self.kick_env < 0.005
            && self.live_norm[0] < 0.005
            && self.live_norm[1] < 0.005
            && self.live_norm[2] < 0.005
            && (self.ambient_gain - target_ambient).abs() < 0.01;
        true
    }

    fn begin_internal(&mut self, now_ms: f64, playing: bool, mode: EffectMode) {
        let next_fluid_ink = mode == EffectMode::Rorschach && self.config.use_gpu;
        if mode != self.applied_mode || next_fluid_ink != self.fluid_ink {
            self.reset_entry();
            self.ink_cycle.reset();
        }
        self.mode = mode;
        self.applied_mode = mode;
        self.has_begun = true;
        self.applied_config = self.config;
        self.fluid_ink = next_fluid_ink;
        self.is_light = self.config.light;
        self.user_subtle = self.config.subtle;
        self.is_playing = playing;
        self.full = self.config.immersive && !self.user_subtle;
        self.aurora_target = if self.mode == EffectMode::Rorschach {
            ink_atmosphere(&self.palette, self.is_light)
        } else {
            build_aurora_colors(&self.palette, self.is_light)
        };
        if self.seen_palette_version != self.palette_version && !self.config.reduced {
            self.tint_orbs();
        }
        if self.orb_count() == 0 || !self.is_playing || !self.full {
            self.seed_ambient_orbs();
        }
        self.seen_palette_version = self.palette_version;
        self.live_norm = [0.0; 3];
        self.fast_base = [0.0; 3];
        self.cooldown = [0.0; 3];
        self.kick_env = 0.0;
        self.bass_duck_env = 0.0;
        if !self.is_playing {
            self.reflection_slot = None;
            self.last_glint_high = 0.0;
            self.glint_cooldown = 0.0;
        }
        self.ambient_gain = if self.is_playing && self.fluid_ink {
            0.24
        } else if self.is_playing && self.full {
            0.0
        } else {
            1.0
        };
        let score_interval = if self.config.immersive && self.is_playing {
            1000.0 / 60.0 - 1.5
        } else {
            1000.0 / 30.0 - 1.5
        };
        self.frame_interval = if self.mode == EffectMode::Lava && !self.config.immersive {
            24.0
        } else {
            score_interval
        };
        let safe_now = if now_ms.is_finite() {
            now_ms.max(0.0)
        } else {
            0.0
        };
        self.last_ts_ms = safe_now - score_interval;
        self.frame.settled = false;
        self.frame.mode = self.mode;
        self.sync_frame_controls();
    }

    fn sync_frame_controls(&mut self) {
        self.frame.score = self.conductor.score;
        self.frame.lava_motion = self.lava_motion;
        self.frame.ink_cue = self.ink_cycle.cue;
        self.frame.ink_motion = self.ink_dynamics.motion;
        self.frame.ink_accent = self.ink_accents.accent;
        self.frame.mode = self.mode;
        self.frame.light = self.is_light;
        self.frame.full = self.full;
        self.frame.lava = self.mode == EffectMode::Lava;
        self.frame.rorschach = self.mode == EffectMode::Rorschach;
    }

    fn clear_expression(&mut self) {
        self.conductor.reset();
        self.phrase_slot = None;
        self.reflection_slot = None;
        self.glint_reset();
        self.bass_bed_slots = [None; 2];
        self.echo_slots = [None; 2];
        self.low_floor = 0.0;
        self.tone_base = 0.45;
        self.smooth_tone = 0.5;
        self.previous_tone = 0.5;
        self.bright_sustain = 0.0;
        self.low_sustain = 0.0;
        self.recent_energy = 0.0;
        self.cut_gate = 1.0;
        self.reentry_boost = 0.0;
        self.trail_timer = 0.0;
    }

    fn glint_reset(&mut self) {
        self.last_glint_high = 0.0;
        self.glint_cooldown = 0.0;
    }

    fn pick_synesthetic_color(&mut self, band: u8, mut tone_shift: f32) -> [f32; 3] {
        let band_index = band.min(2) as usize;
        let rorschach_print = if self.mode == EffectMode::Rorschach {
            self.ink_print
        } else {
            None
        };
        let base = if let Some(print) = rorschach_print {
            tone_shift *= 0.25;
            print[band_index]
        } else if band_index == 0 {
            self.palette.color_or(0, PaletteColor::default())
        } else if band_index == 1 {
            let last = self.palette.len().saturating_sub(1).min(1);
            let mut chosen = self.palette.color_or(last, PaletteColor::default());
            if !self.fluid_ink && self.palette.len() > 2 && self.rng.next_unit() < 0.45 {
                let span = self.palette.len() - 1;
                let extra = 1 + (self.rng.next_unit() * span as f32).floor() as usize;
                chosen = self
                    .palette
                    .color_or(extra.min(self.palette.len() - 1), chosen);
            }
            chosen
        } else {
            let last = self.palette.len().saturating_sub(1).min(2);
            let mut chosen = self.palette.color_or(last, PaletteColor::default());
            if !self.fluid_ink && self.palette.len() > 3 && self.rng.next_unit() < 0.55 {
                let span = self.palette.len() - 2;
                let extra = 2 + (self.rng.next_unit() * span as f32).floor() as usize;
                chosen = self
                    .palette
                    .color_or(extra.min(self.palette.len() - 1), chosen);
            }
            chosen
        };
        let chromatic = base.s >= 0.02;
        let hue_spread = match band_index {
            0 => 16.0,
            1 => 29.0,
            _ => 42.0,
        };
        let hue = if chromatic {
            base.h + tone_shift * hue_spread
        } else {
            base.h
        };
        let saturation = if chromatic {
            (base.s * 1.06).clamp(0.35, 0.96)
        } else {
            0.0
        };
        let lightness = (base.l
            * match band_index {
                0 => 1.04,
                2 => 1.14,
                _ => 1.0,
            })
        .clamp(0.34, 0.66);
        hsl_to_rgb01(hue, saturation, lightness)
    }

    fn tint_orbs(&mut self) {
        for slot in 0..MAX_ORBS {
            if let Some(mut orb) = self.frame.orbs[slot] {
                let shift = (self.rng.next_unit() - 0.5) * 0.6;
                orb.color = self.pick_synesthetic_color(orb.band, shift);
                self.frame.orbs[slot] = Some(orb);
            }
        }
    }

    fn seed_ambient_orbs(&mut self) {
        let target_ambient = 3;
        let existing = self
            .frame
            .orbs
            .iter()
            .flatten()
            .filter(|orb| orb.kind == OrbKind::Ambient)
            .count();
        for index in existing..target_ambient {
            let band = (index % 3) as u8;
            let x = 0.16 + index as f32 * 0.32 + (self.rng.next_unit() - 0.5) * 0.12;
            let y = 0.24 + (index % 2) as f32 * 0.46 + (self.rng.next_unit() - 0.5) * 0.12;
            let vx = (self.rng.next_unit() - 0.5) * 0.016;
            let vy = (self.rng.next_unit() - 0.5) * 0.012;
            let shift = (self.rng.next_unit() - 0.5) * 0.5;
            let color = self.pick_synesthetic_color(band, shift);
            let mut orb = Orb::new(OrbKind::Ambient, x, y, band, color);
            orb.vx = vx;
            orb.vy = vy;
            orb.r_start = if self.fluid_ink {
                0.24
            } else if self.full {
                0.28
            } else {
                0.34
            };
            orb.r_end = if self.fluid_ink {
                0.36
            } else if self.full {
                0.42
            } else {
                0.48
            };
            orb.radius = if self.fluid_ink {
                0.28
            } else if self.full {
                0.32
            } else {
                0.4
            };
            orb.softness = 1.7;
            orb.peak_alpha = if self.full { 0.4 } else { 0.34 };
            orb.alpha = if self.full { 0.36 } else { 0.3 };
            orb.age = self.rng.next_unit() * 3.0;
            orb.life = 7.5 + self.rng.next_unit() * 3.0;
            orb.seed = self.rng.next_unit();
            orb.focus_z = 0.15;
            self.push_orb(orb);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_scene(
        &mut self,
        bass_duck: f32,
        time_sec: f32,
        ambient: f32,
        kick: f32,
        low: f32,
        mid: f32,
        high: f32,
        pan: f32,
        vibrance: f32,
        separation: f32,
    ) {
        let subtle_scale = if self.user_subtle { 0.65 } else { 1.0 };
        let vib_opacity = 0.72 + vibrance * 0.28;
        self.frame.light = self.is_light;
        self.frame.full = self.full;
        self.frame.lava = self.mode == EffectMode::Lava;
        self.frame.rorschach = self.mode == EffectMode::Rorschach;
        self.frame.mode = self.mode;
        self.frame.bass_duck = bass_duck;
        self.frame.time = time_sec;
        self.frame.ambient_gain = ambient;
        self.frame.kick = kick;
        self.frame.low = low;
        self.frame.mid = mid;
        self.frame.high = high;
        self.frame.pan = pan;
        self.frame.vibrance = vibrance;
        self.frame.separation = separation;
        self.frame.opacity_scale = ((if self.is_light {
            if self.full {
                0.44
            } else {
                0.26
            }
        } else if self.full {
            1.0
        } else {
            0.88
        }) * subtle_scale
            * vib_opacity)
            .min(1.15);
        self.frame.ceiling =
            ((if self.full { 0.92 } else { 0.76 }) * (0.88 + vibrance * 0.12)).min(0.96);
        let mut aurora_opacity = ((if self.is_light {
            if self.full {
                0.5
            } else {
                0.28
            }
        } else if self.full {
            0.96
        } else {
            0.72
        }) * subtle_scale
            * vib_opacity)
            .min(1.0);
        if !self.is_light && self.palette.color_or(0, PaletteColor::default()).s == 0.0 {
            aurora_opacity *= 0.48;
        }
        self.frame.aurora_opacity = aurora_opacity;
        self.frame.aurora_cur = self.aurora_cur;
        self.frame.score = self.conductor.score;
        self.frame.lava_motion = self.lava_motion;
        self.frame.ink_cue = self.ink_cycle.cue;
        self.frame.ink_motion = self.ink_dynamics.motion;
        self.frame.ink_accent = self.ink_accents.accent;
        if self.frame.lava || self.frame.rorschach {
            self.arrange_lenses();
        } else {
            self.frame.lenses = [DEFAULT_LENS; LENS_COUNT];
            self.frame.ink_slit = DEFAULT_LENS;
        }
        self.frame.organic = 0.42 + 0.5 * self.conductor.score.phrase;
        self.frame.timbre = 0.2 + 0.66 * self.conductor.score.air;
        self.frame.power = 1.05;
        self.frame.opt_blur = if self.full { 1.9 } else { 1.45 };
        let base_index = self.palette.len().saturating_sub(1).min(1);
        let base = self.palette.color_or(base_index, PaletteColor::default());
        self.frame.base = hsl_to_rgb01(
            base.h,
            if base.s < 0.02 {
                0.0
            } else {
                (base.s * 0.9).max(0.26)
            },
            base.l.min(0.58),
        );
    }

    fn arrange_lenses(&mut self) {
        if self.mode == EffectMode::Rorschach {
            let cue = self.ink_cycle.cue;
            let score = self.conductor.score;
            let motion = self.ink_dynamics.motion;
            let accent = self.ink_accents.accent;
            let from_pose = INK_POSES[cue.from.min(INK_POSE_COUNT - 1)];
            let to_pose = INK_POSES[cue.to.min(INK_POSE_COUNT - 1)];
            let from_slit = INK_SLITS[cue.from.min(INK_POSE_COUNT - 1)];
            let to_slit = INK_SLITS[cue.to.min(INK_POSE_COUNT - 1)];
            let p = unit(cue.progress);
            let easing = p * p * (3.0 - 2.0 * p);
            let mut slit = Lens::new(
                from_slit[0] + (to_slit[0] - from_slit[0]) * easing,
                from_slit[1] + (to_slit[1] - from_slit[1]) * easing,
                from_slit[2] + (to_slit[2] - from_slit[2]) * easing,
                from_slit[3] + (to_slit[3] - from_slit[3]) * easing,
            );
            let mut lenses = [DEFAULT_LENS; LENS_COUNT];
            for index in 0..LENS_COUNT {
                lenses[index] = Lens::new(
                    from_pose[index][0] + (to_pose[index][0] - from_pose[index][0]) * easing,
                    from_pose[index][1] + (to_pose[index][1] - from_pose[index][1]) * easing,
                    from_pose[index][2] + (to_pose[index][2] - from_pose[index][2]) * easing,
                    from_pose[index][3] + (to_pose[index][3] - from_pose[index][3]) * easing,
                );
            }
            lenses[0].ry += 0.084 * score.phrase;
            lenses[1].y -= 0.047 * score.phrase;
            lenses[2].y += 0.044 * motion.weight;
            lenses[2].ry += 0.024 * motion.weight;
            lenses[3].rx += 0.065 * score.pulse;
            lenses[4].y -= 0.147 * score.air;
            lenses[4].ry += 0.083 * score.air;
            lenses[5].x += 0.054 * score.width;
            lenses[5].rx += 0.062 * score.width;
            let breath_x = 0.088 * (motion.phase * 0.88).sin();
            let breath_y = 0.057 * (motion.phase * 0.71).sin();
            for (index, lens) in lenses.iter_mut().enumerate() {
                lens.x *= 1.0 + 0.22 * motion.breadth + breath_x;
                lens.y = 0.5 + (lens.y - 0.5) * (1.0 + 0.135 * motion.breadth + breath_y);
                lens.rx *= 1.0 + 0.28 * motion.breadth;
                lens.ry *= 1.0 + 0.19 * motion.breadth;
                apply_ink_accent(lens, accent, index as i32);
            }
            slit.x *= 1.0 + 0.22 * motion.breadth + breath_x;
            slit.y = 0.5 + (slit.y - 0.5) * (1.0 + 0.135 * motion.breadth + breath_y);
            slit.rx *= 1.0 + 0.15 * motion.breadth;
            slit.ry *= 1.0 + 0.10 * motion.breadth;
            apply_ink_accent(&mut slit, accent, -1);
            self.frame.lenses = lenses;
            self.frame.ink_slit = slit;
        } else {
            let s = self.lava_motion;
            let t = s.phase;
            let lean = s.pan * 0.103;
            let mut lenses = [DEFAULT_LENS; LENS_COUNT];
            lenses[0] = Lens::new(
                0.5 + 0.11 * (t * 0.6).sin(),
                1.12 - 0.091 * s.lift,
                0.59,
                0.20 + 0.046 * s.pulse,
            );
            let centres = [0.18, 0.38, 0.63, 0.83];
            for index in 1..5 {
                let p = t * (0.91 - index as f32 * 0.105) + (index - 1) as f32 * 1.54;
                let warm = 0.5 - 0.5 * p.cos();
                lenses[index] = Lens::new(
                    centres[index - 1]
                        + 0.105 * p.sin()
                        + if index == 1 { lean } else { lean * 0.43 },
                    1.04 - warm * (0.90 + 0.23 * s.lift),
                    0.069 + 0.043 * warm + 0.024 * s.lift,
                    0.11 + 0.073 * warm + 0.043 * s.lift,
                );
            }
            lenses[5] = Lens::new(
                0.59 + 0.23 * (t * 0.39).sin() + lean,
                -0.14 + 0.11 * s.air,
                0.46,
                0.175 + 0.038 * s.air,
            );
            self.frame.lenses = lenses;
            self.frame.ink_slit = DEFAULT_LENS;
        }
    }

    fn update_bands(&mut self, dt: f32, packet: &MeterInput, raw_kick: f32) {
        let raw_bands = [unit(packet.low), unit(packet.mid), unit(packet.high)];
        if raw_kick > self.kick_env {
            self.kick_env = raw_kick;
        } else {
            self.kick_env *= (-dt / 0.11).exp();
        }
        for (band, raw_band) in raw_bands.iter().copied().enumerate() {
            if self.is_playing {
                self.band_ceiling[band] =
                    self.band_floors[band].max(self.band_ceiling[band] * (-dt / 12.0).exp());
                if raw_band > self.band_ceiling[band] {
                    self.band_ceiling[band] +=
                        (raw_band - self.band_ceiling[band]) * (1.0 - (-dt / 0.22).exp());
                }
                let linear = (raw_band / self.band_ceiling[band]).min(1.0);
                let target = linear.powf(self.band_contrast[band]);
                let tau = if target > self.live_norm[band] {
                    0.008
                } else {
                    self.band_release[band]
                };
                self.live_norm[band] += (target - self.live_norm[band]) * (1.0 - (-dt / tau).exp());
                let fast_tau = if band == 0 { 0.11 } else { 0.14 };
                self.fast_base[band] +=
                    (self.live_norm[band] - self.fast_base[band]) * (1.0 - (-dt / fast_tau).exp());
            } else {
                self.live_norm[band] *= (-dt * 6.0).exp();
                self.fast_base[band] *= (-dt * 5.0).exp();
            }
            self.cooldown[band] = (self.cooldown[band] - dt).max(0.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn update_phrase(
        &mut self,
        dt: f32,
        tonal_bias: f32,
        pan: f32,
        flow_speed: f32,
        separation: f32,
        vibrance: f32,
        packet: &MeterInput,
    ) {
        let has_centroid = unit(packet.centroid) > 0.0;
        let raw_tone = if has_centroid {
            self.conductor.score.tone
        } else {
            tonal_bias
        };
        self.tone_base += (raw_tone - self.tone_base) * (1.0 - (-dt / 3.5).exp());
        let rel_tone = (0.5 + (raw_tone - self.tone_base) * if has_centroid { 3.6 } else { 1.4 })
            .clamp(0.08, 0.92);
        self.smooth_tone += (rel_tone - self.smooth_tone) * (1.0 - (-dt * 11.0).exp());
        let tone_velocity = (self.smooth_tone - self.previous_tone).abs() / dt.max(0.004);
        self.previous_tone = self.smooth_tone;
        let is_steady = tone_velocity < 1.2;
        let high_expr = if self.live_norm[1] > 0.24 && self.smooth_tone > 0.5 && is_steady {
            ((self.smooth_tone - 0.5) / 0.28).min(1.0)
        } else {
            0.0
        };
        let low_expr = if self.live_norm[1] > 0.24
            && self.smooth_tone < 0.38
            && self.kick_env < 0.35
            && is_steady
        {
            ((0.38 - self.smooth_tone) / 0.24).min(1.0)
        } else {
            0.0
        };
        self.bright_sustain = (self.bright_sustain
            + if high_expr > 0.1 {
                dt * (0.65 + high_expr * 0.6)
            } else {
                -dt * 1.5
            })
        .clamp(0.0, 1.0);
        self.low_sustain = (self.low_sustain
            + if low_expr > 0.1 {
                dt * (0.55 + low_expr * 0.5)
            } else {
                -dt * 1.4
            })
        .clamp(0.0, 1.0);

        if self.phrase_slot.is_none() && self.live_norm[1] > 0.14 {
            let color = self.pick_synesthetic_color(1, self.smooth_tone - 0.5);
            let mut orb = Orb::new(
                OrbKind::Sustained,
                0.5 + pan * 0.14,
                0.18 + self.smooth_tone * 0.64,
                1,
                color,
            );
            orb.target_x = 0.5;
            orb.target_y = 0.5;
            orb.r_start = 0.08;
            orb.r_end = 0.20;
            orb.radius = 0.08 + self.live_norm[1] * 0.11;
            orb.softness = 1.95;
            orb.peak_alpha = 0.88;
            orb.alpha = self.live_norm[1] * 0.68;
            orb.life = 999.0;
            orb.seed = 0.37;
            orb.focus_z = 0.78;
            self.phrase_slot = self.push_orb(orb);
        } else if let Some(slot) = self.phrase_slot {
            if let Some(mut orb) = self.frame.orbs[slot] {
                if self.live_norm[1] > 0.08 {
                    orb.silent_time = 0.0;
                    orb.age += dt;
                    orb.target_x =
                        0.5 + self.conductor.score.pan * (0.16 + 0.11 * self.conductor.score.width);
                    orb.target_y = 0.18 + self.smooth_tone * 0.64;
                    let follow_factor = 1.0 - (-dt * 8.0 * flow_speed).exp();
                    orb.x += (orb.target_x - orb.x) * follow_factor;
                    orb.y += (orb.target_y - orb.y) * follow_factor;

                    let base_col = self.pick_synesthetic_color(1, (self.smooth_tone - 0.5) * 0.8);
                    let low_col = self.pick_synesthetic_color(0, 0.0);
                    let chromatic = self.palette.color_or(0, PaletteColor::default()).s >= 0.02;
                    let wh = (self.bright_sustain * 0.66 + self.reentry_boost * 0.22).min(0.8);
                    let lo = self.low_sustain * 0.72;
                    let color_lerp = 1.0 - (-dt * 4.5).exp();
                    for channel in 0..3 {
                        let mixed = base_col[channel] * (1.0 - lo) + low_col[channel] * lo;
                        let tint_w = if chromatic {
                            0.74 + base_col[channel] * 0.26
                        } else {
                            (mixed + 0.28).min(1.0)
                        };
                        let target = (mixed * (1.0 - wh) + tint_w * wh).min(1.0);
                        orb.color[channel] += (target - orb.color[channel]) * color_lerp;
                    }

                    let cut_shrink = 0.38 + 0.62 * self.cut_gate;
                    let target_radius =
                        (0.075 + self.live_norm[1] * 0.145 + self.low_sustain * 0.10
                            - self.bright_sustain * 0.02
                            + self.reentry_boost * 0.06)
                            * cut_shrink;
                    let target_alpha = (self.live_norm[1] * 0.88
                        + self.bright_sustain * 0.16
                        + self.low_sustain * 0.12
                        + self.reentry_boost * 0.16)
                        .min(0.95)
                        * (0.78 + vibrance * 0.22)
                        * self.cut_gate;
                    orb.softness = 2.0 - self.low_sustain * 0.55 + self.bright_sustain * 0.5;
                    orb.focus_z = 0.44 + 0.51 * self.conductor.score.phrase;
                    let env_follow =
                        1.0 - (-dt * if self.cut_gate < 0.3 { 45.0 } else { 14.0 }).exp();
                    orb.radius += (target_radius - orb.radius) * env_follow;
                    orb.alpha += (target_alpha - orb.alpha) * env_follow;
                    self.frame.orbs[slot] = Some(orb);

                    self.trail_timer -= dt;
                    if !self.fluid_ink && self.trail_timer <= 0.0 && self.live_norm[1] > 0.28 {
                        self.spawn_trail(slot);
                        self.trail_timer = 0.085;
                    }
                } else {
                    orb.silent_time += dt;
                    let release = if self.bright_sustain.max(self.low_sustain) > 0.2 {
                        6.5
                    } else {
                        13.0
                    };
                    orb.alpha *= (-dt * release).exp();
                    orb.radius *= (-dt * 2.5).exp();
                    if orb.alpha < 0.008 || orb.silent_time > 0.45 {
                        self.remove_orb(slot);
                    } else {
                        self.frame.orbs[slot] = Some(orb);
                    }
                }
            } else {
                self.phrase_slot = None;
            }
        }

        if self.fluid_ink {
            return;
        }
        let side_width = unit(self.conductor.score.width * separation);
        let phrase_slot = self.phrase_slot;
        if let Some(phrase_slot) = phrase_slot {
            if side_width > 0.08 && self.live_norm[1] > 0.16 {
                if self.echo_slots.iter().all(Option::is_none) {
                    if let Some(phrase) = self.frame.orbs[phrase_slot] {
                        for (index, side) in [-1_i8, 1_i8].iter().enumerate() {
                            let mut echo = Orb::new(
                                OrbKind::Echo,
                                phrase.x + *side as f32 * 0.12,
                                phrase.y,
                                1,
                                phrase.color,
                            );
                            echo.target_x = phrase.x;
                            echo.target_y = phrase.y;
                            echo.r_start = 0.07;
                            echo.r_end = 0.14;
                            echo.radius = 0.08;
                            echo.softness = 1.72;
                            echo.peak_alpha = 0.62;
                            echo.life = 999.0;
                            echo.seed = if *side < 0 { 0.61 } else { 0.83 };
                            echo.focus_z = 0.42;
                            echo.side = *side;
                            self.echo_slots[index] = self.push_orb(echo);
                        }
                    }
                }
                if let Some(phrase_slot) = self.phrase_slot {
                    let phrase = self.frame.orbs[phrase_slot];
                    for index in 0..2 {
                        let slot = match self.echo_slots[index] {
                            Some(slot) => slot,
                            None => continue,
                        };
                        if let (Some(phrase), Some(mut echo)) = (phrase, self.frame.orbs[slot]) {
                            let side = echo.side as f32;
                            let pan_bias = if echo.side < 0 {
                                (1.0 - pan * 0.6).max(0.35)
                            } else {
                                (1.0 + pan * 0.6).max(0.35)
                            };
                            let target_x = phrase.x + side * (0.09 + side_width * 0.11);
                            let target_y = phrase.y + side * (phrase.age * 1.4).sin() * 0.04;
                            echo.x += (target_x - echo.x) * (1.0 - (-dt * 8.0).exp());
                            echo.y += (target_y - echo.y) * (1.0 - (-dt * 8.0).exp());
                            let target_radius = 0.065 + self.live_norm[1] * 0.11 * side_width;
                            echo.radius +=
                                (target_radius - echo.radius) * (1.0 - (-dt * 10.0).exp());
                            let target_alpha =
                                side_width * self.live_norm[1] * 0.56 * pan_bias * self.cut_gate;
                            echo.alpha += (target_alpha - echo.alpha) * (1.0 - (-dt * 11.0).exp());
                            echo.color = phrase.color;
                            self.frame.orbs[slot] = Some(echo);
                        }
                    }
                }
            } else {
                self.decay_echoes(dt, 12.0);
            }
        } else if self.echo_slots.iter().any(Option::is_some) {
            self.decay_echoes(dt, 12.0);
        }
    }

    fn decay_echoes(&mut self, dt: f32, rate: f32) {
        for index in 0..2 {
            let slot = match self.echo_slots[index] {
                Some(slot) => slot,
                None => continue,
            };
            if let Some(mut echo) = self.frame.orbs[slot] {
                echo.alpha *= (-dt * rate).exp();
                if echo.alpha < 0.008 {
                    self.remove_orb(slot);
                } else {
                    self.frame.orbs[slot] = Some(echo);
                }
            } else {
                self.echo_slots[index] = None;
            }
        }
    }

    fn update_bass_beds(&mut self, dt: f32, time_sec: f32) {
        self.low_floor += (self.live_norm[0] - self.low_floor) * (1.0 - (-dt / 0.75).exp());
        let low_var = (self.live_norm[0] - self.low_floor).max(0.0);
        let low_eff = (self.live_norm[0] * 0.28 + low_var * 2.5 + self.kick_env * 0.5).min(1.2);
        if self.is_playing && self.full && low_eff > 0.12 {
            if self.bass_bed_slots.iter().all(Option::is_none) {
                for index in 0..2 {
                    let shift = if index == 0 { -0.3 } else { 0.3 };
                    let color = self.pick_synesthetic_color(0, shift);
                    let mut bed = Orb::new(
                        OrbKind::BassBed,
                        if index == 0 { 0.13 } else { 0.87 },
                        0.19,
                        0,
                        color,
                    );
                    bed.target_x = bed.x;
                    bed.target_y = 0.19;
                    bed.r_start = 0.14;
                    bed.r_end = 0.34;
                    bed.radius = 0.16;
                    bed.softness = 1.55;
                    bed.peak_alpha = 0.76;
                    bed.life = 999.0;
                    bed.seed = if index == 0 { 0.19 } else { 0.73 };
                    bed.focus_z = 0.4;
                    self.bass_bed_slots[index] = self.push_orb(bed);
                }
            }
            for index in 0..2 {
                let slot = match self.bass_bed_slots[index] {
                    Some(slot) => slot,
                    None => continue,
                };
                if let Some(mut bed) = self.frame.orbs[slot] {
                    let sign = if index == 0 { -1.0 } else { 1.0 };
                    let drift =
                        (time_sec * (0.45 + index as f32 * 0.12) + index as f32 * 2.1).sin();
                    let target_x = (if sign < 0.0 { 0.12 } else { 0.88 }) + drift * 0.06;
                    let target_y = 0.18
                        + (time_sec * 0.38 + index as f32 * 1.7).cos() * 0.12
                        + self.live_norm[0] * 0.08;
                    let move_factor = 1.0 - (-dt * 3.5).exp();
                    bed.x += (target_x - bed.x) * move_factor;
                    bed.y += (target_y - bed.y) * move_factor;
                    let target_radius = (0.12 + low_eff * 0.22) * (0.4 + 0.6 * self.cut_gate);
                    let target_alpha = (low_eff * 0.72 * self.cut_gate).min(0.84);
                    bed.radius += (target_radius - bed.radius) * (1.0 - (-dt * 12.0).exp());
                    bed.alpha += (target_alpha - bed.alpha) * (1.0 - (-dt * 14.0).exp());
                    self.frame.orbs[slot] = Some(bed);
                } else {
                    self.bass_bed_slots[index] = None;
                }
            }
        } else if self.bass_bed_slots.iter().any(Option::is_some) {
            for index in 0..2 {
                let slot = match self.bass_bed_slots[index] {
                    Some(slot) => slot,
                    None => continue,
                };
                if let Some(mut bed) = self.frame.orbs[slot] {
                    bed.alpha *= (-dt * 12.0).exp();
                    if bed.alpha < 0.008 {
                        self.remove_orb(slot);
                    } else {
                        self.frame.orbs[slot] = Some(bed);
                    }
                } else {
                    self.bass_bed_slots[index] = None;
                }
            }
        }
    }

    fn play_optical_gestures(&mut self, dt: f32, packet: &MeterInput) {
        let angle = self.conductor.score.pan;
        let mag = unit((angle.abs() - 0.12) * 1.13) * self.conductor.score.energy;
        if let Some(slot) = self.reflection_slot {
            if self.frame.orbs[slot].is_none() {
                self.reflection_slot = None;
            }
        }
        if self.reflection_slot.is_none() && mag > 0.035 {
            let color = self.pick_synesthetic_color(1, -0.23);
            let mut reflection = Orb::new(OrbKind::Reflection, 0.5 + angle * 0.40, 0.38, 1, color);
            reflection.radius = 0.18;
            reflection.softness = 2.55;
            reflection.focus_z = 0.37;
            reflection.seed = 0.68;
            reflection.life = 1.0;
            self.reflection_slot = self.push_orb(reflection);
        }
        if let Some(slot) = self.reflection_slot {
            if let Some(mut reflection) = self.frame.orbs[slot] {
                reflection.x = follow(reflection.x, 0.5 + angle * 0.43, dt, 0.075, 0.075);
                reflection.y = 0.41 + 0.08 * self.conductor.score.phrase;
                reflection.radius = 0.15 + 0.045 * self.conductor.score.phrase;
                reflection.alpha = follow(reflection.alpha, 0.47 * mag, dt, 0.09, 0.14);
                if reflection.alpha < 0.004 && mag <= 0.035 {
                    self.remove_orb(slot);
                } else {
                    self.frame.orbs[slot] = Some(reflection);
                }
            }
        }

        let high = self.live_norm[2];
        let low = self.live_norm[0];
        self.glint_cooldown = (self.glint_cooldown - dt).max(0.0);
        let rise = high - self.last_glint_high;
        self.last_glint_high = high;
        if self.glint_cooldown > 0.0
            || high < 0.44
            || rise < 0.13
            || unit(packet.transient) < 0.16
            || self.conductor.score.pulse > 0.25
            || high < low * 0.82
        {
            return;
        }
        self.glint_cooldown = 0.24;
        let color = self.pick_synesthetic_color(2, 0.6);
        let mut glint = Orb::new(OrbKind::Glint, 0.57 + angle * 0.26, 0.78, 2, color);
        glint.vx = 0.009 * angle;
        glint.vy = 0.015;
        glint.r_start = 0.038;
        glint.r_end = 0.14;
        glint.radius = 0.038;
        glint.softness = 3.65;
        glint.peak_alpha = 0.49;
        glint.life = 0.38;
        glint.seed = 0.25;
        glint.focus_z = 0.86;
        self.push_orb(glint);
    }

    fn react(&mut self, dt: f32, onset: f32, pan: f32, packet: &MeterInput, time_sec: f32) {
        let tuning = self.tuning;
        let inst_energy =
            (self.live_norm[0] * 0.4 + self.live_norm[1] * 0.45 + self.live_norm[2] * 0.25)
                .min(1.0);
        if self.is_playing {
            self.recent_energy = inst_energy.max(self.recent_energy * (-dt / 0.42).exp());
            if self.recent_energy > 0.45 && inst_energy < 0.055 {
                self.cut_gate += (0.04 - self.cut_gate) * (1.0 - (-dt * 75.0).exp());
            } else {
                if self.cut_gate < 0.25 && inst_energy > 0.26 {
                    self.reentry_boost = 0.85;
                }
                self.cut_gate += (1.0 - self.cut_gate) * (1.0 - (-dt * 28.0).exp());
            }
            self.reentry_boost *= (-dt * 5.5).exp();

            if onset > 0.0 && self.cooldown[0] <= 0.0 {
                let base_strength = (onset * 1.15).clamp(0.35, 1.0);
                let strength = (base_strength * tuning.kick_boost).min(1.65);
                if self.fluid_ink {
                    self.spawn_ink(0, strength.min(1.0), pan, 0.46);
                } else {
                    self.spawn_kick(strength, pan);
                }
                self.bass_duck_env = self
                    .bass_duck_env
                    .max(0.55 + strength.min(1.0) * 0.45)
                    .min(1.0);
                self.cooldown[0] = if self.fluid_ink {
                    0.28
                } else if self.full {
                    0.11
                } else {
                    0.24
                };
            } else {
                self.bass_duck_env = (self.bass_duck_env * (-dt / 0.085).exp())
                    .max(self.conductor.score.pulse * 0.72);
            }

            let tonal_bias =
                (0.48 + (self.live_norm[2] - self.live_norm[0]) * 0.42).clamp(0.15, 0.85);
            if self.full || self.fluid_ink {
                self.update_phrase(
                    dt,
                    tonal_bias,
                    pan,
                    tuning.flow_speed,
                    tuning.separation,
                    tuning.vibrance,
                    packet,
                );
                if !self.fluid_ink {
                    self.play_optical_gestures(dt, packet);
                }
            }
            if !self.fluid_ink {
                self.update_bass_beds(dt, time_sec);
            }

            let mid_jump = (self.live_norm[1] - self.fast_base[1]).max(0.0);
            let transient = unit(packet.transient);
            if (mid_jump > 0.095 || transient > 0.45)
                && self.live_norm[1] > 0.18
                && self.cooldown[1] <= 0.0
            {
                if self.fluid_ink {
                    self.spawn_ink(
                        1,
                        (mid_jump * 2.2 + self.live_norm[1] * 0.4).min(1.0),
                        pan,
                        tonal_bias,
                    );
                } else {
                    self.spawn_spark(
                        1,
                        (self.live_norm[1] * 0.92).min(1.0),
                        pan,
                        self.smooth_tone,
                    );
                }
                self.cooldown[1] = if self.fluid_ink {
                    0.32
                } else if self.full {
                    0.15
                } else {
                    0.40
                };
            }

            let high_jump = (self.live_norm[2] - self.fast_base[2]).max(0.0);
            if (high_jump > 0.08 || (transient > 0.52 && self.live_norm[2] > 0.22))
                && self.live_norm[2] > 0.14
                && self.cooldown[2] <= 0.0
            {
                if self.fluid_ink {
                    self.spawn_ink(
                        2,
                        (high_jump * 2.2 + self.live_norm[2] * 0.45).min(1.0),
                        pan,
                        tonal_bias,
                    );
                } else {
                    let y_bias = 0.64 + self.rng.next_unit() * 0.28;
                    self.spawn_spark(
                        2,
                        (self.live_norm[2] * 0.98 + transient * 0.25).min(1.0),
                        pan,
                        y_bias,
                    );
                }
                self.cooldown[2] = if self.fluid_ink {
                    0.20
                } else if self.full {
                    0.08
                } else {
                    0.30
                };
            }
        } else {
            self.cut_gate = 1.0;
            self.recent_energy = 0.0;
            self.reentry_boost = 0.0;
            self.bass_duck_env *= (-dt * 8.0).exp();
            self.update_bass_beds(dt, time_sec);
            if let Some(slot) = self.reflection_slot {
                if let Some(mut reflection) = self.frame.orbs[slot] {
                    reflection.alpha *= (-dt * 9.0).exp();
                    if reflection.alpha < 0.004 {
                        self.remove_orb(slot);
                    } else {
                        self.frame.orbs[slot] = Some(reflection);
                    }
                } else {
                    self.reflection_slot = None;
                }
            }
            if let Some(slot) = self.phrase_slot {
                if let Some(mut phrase) = self.frame.orbs[slot] {
                    phrase.alpha *= (-dt * 9.0).exp();
                    if phrase.alpha < 0.008 {
                        self.remove_orb(slot);
                    } else {
                        self.frame.orbs[slot] = Some(phrase);
                    }
                } else {
                    self.phrase_slot = None;
                }
            }
            self.decay_echoes(dt, 12.0);
        }
    }

    fn spawn_ink(&mut self, band: u8, strength: f32, pan: f32, tone: f32) {
        let bass = band == 0;
        let high = band == 2;
        let pan_scale = if bass {
            0.25
        } else if high {
            1.1
        } else {
            1.0
        };
        let position = self.pick_position(pan * pan_scale, band, tone);
        let radius = if high {
            0.045 + strength * 0.055
        } else {
            0.08 + strength * 0.08
        };
        let r_start = if bass {
            0.08
        } else {
            radius * if high { 0.72 } else { 0.75 }
        };
        let r_end = if bass {
            0.26 + strength * 0.20
        } else {
            radius * if high { 1.22 } else { 1.25 }
        };
        let peak_alpha = if bass {
            0.52 + strength * 0.48
        } else if high {
            0.42 + strength * 0.44
        } else {
            0.34 + strength * 0.42
        };
        let life = if bass {
            1.1 + strength * 0.45
        } else if high {
            0.58 + self.rng.next_unit() * 0.28
        } else {
            0.85 + self.rng.next_unit() * 0.4
        };
        let shift = if bass {
            (self.rng.next_unit() - 0.5) * 1.1
        } else {
            (tone - 0.5) * 1.2
        };
        let vx = (self.rng.next_unit() - 0.5) * 0.02;
        let vy = (self.rng.next_unit() - 0.5) * 0.018;
        let color = self.pick_synesthetic_color(band, shift);
        let kind = if bass { OrbKind::Kick } else { OrbKind::Spark };
        let mut orb = Orb::new(kind, position.x, position.y, band, color);
        orb.vx = vx;
        orb.vy = vy;
        orb.softness = 2.0;
        orb.life = life;
        orb.r_start = r_start;
        orb.r_end = r_end;
        orb.radius = r_start;
        orb.peak_alpha = peak_alpha;
        orb.seed = 0.37;
        self.push_orb(orb);
    }

    fn spawn_kick(&mut self, strength: f32, pan: f32) {
        let mut vx = (self.rng.next_unit() - 0.5) * 0.015;
        let mut vy = (self.rng.next_unit() - 0.5) * 0.015;
        let position;
        if self.full {
            let edge = if pan < -0.18 {
                0
            } else if pan > 0.18 {
                1
            } else {
                (self.rng.next_unit() * 3.0).floor() as u8
            };
            if edge == 0 {
                position = Position {
                    x: 0.06 + self.rng.next_unit() * 0.14,
                    y: 0.14 + self.rng.next_unit() * 0.26,
                };
                vx = 0.028;
                vy = 0.0;
            } else if edge == 1 {
                position = Position {
                    x: 0.80 + self.rng.next_unit() * 0.14,
                    y: 0.14 + self.rng.next_unit() * 0.26,
                };
                vx = -0.028;
                vy = 0.0;
            } else {
                position = Position {
                    x: 0.18 + self.rng.next_unit() * 0.64,
                    y: 0.06 + self.rng.next_unit() * 0.10,
                };
                vx = 0.0;
                vy = 0.022;
            }
        } else {
            position = self.pick_position(pan * 0.25, 0, 0.44);
        }
        let shift = (self.rng.next_unit() - 0.5) * 1.4;
        let color = self.pick_synesthetic_color(0, shift);
        let peak =
            (if self.full { 0.65 } else { 0.36 }) + strength * if self.full { 0.72 } else { 0.34 };
        let r_end =
            if self.full { 0.24 } else { 0.18 } + strength * if self.full { 0.22 } else { 0.14 };
        let mut orb = Orb::new(OrbKind::Kick, position.x, position.y, 0, color);
        orb.vx = vx;
        orb.vy = vy;
        orb.r_start = 0.06;
        orb.r_end = r_end;
        orb.radius = 0.06;
        orb.softness = 1.8;
        orb.peak_alpha = peak;
        orb.alpha = peak * 0.82;
        orb.life = 0.68 + strength * 0.36;
        orb.seed = self.rng.next_unit();
        orb.focus_z = 0.6;
        self.push_orb(orb);
    }

    fn spawn_spark(&mut self, band: u8, strength: f32, pan: f32, y_bias: f32) {
        let pan_scale = if band == 2 { pan * 1.15 } else { pan };
        let mut position = self.pick_position(pan_scale, band, y_bias);
        if band == 2 {
            position.y = 0.57 + position.y * 0.41;
        }
        let shift = (y_bias - 0.5) * 1.6 + (self.rng.next_unit() - 0.5) * 0.8;
        let radius = if band == 2 {
            0.032 + strength * 0.044
        } else {
            0.062 + strength * 0.070
        };
        let peak = ((if band == 2 { 0.56 } else { 0.38 }) + strength * 0.56)
            * if self.full { 1.0 } else { 0.58 };
        let vx = (self.rng.next_unit() - 0.5) * if band == 2 { 0.038 } else { 0.022 };
        let vy = (self.rng.next_unit() - 0.5) * if band == 2 { 0.038 } else { 0.02 };
        let color = self.pick_synesthetic_color(band, shift);
        let life = if band == 2 {
            0.18 + self.rng.next_unit() * 0.12
        } else {
            0.44 + self.rng.next_unit() * 0.24
        };
        let seed = self.rng.next_unit();
        let mut orb = Orb::new(OrbKind::Spark, position.x, position.y, band, color);
        orb.vx = vx;
        orb.vy = vy;
        orb.r_start = radius * 0.78;
        orb.r_end = radius * 1.18;
        orb.radius = radius * 0.78;
        orb.softness = if band == 2 { 2.8 } else { 2.25 };
        orb.peak_alpha = peak;
        orb.alpha = if band == 2 { peak } else { peak * 0.65 };
        orb.life = life;
        orb.seed = seed;
        orb.focus_z = if band == 2 { 0.85 } else { 0.72 };
        self.push_orb(orb);
    }

    fn spawn_trail(&mut self, source_slot: usize) {
        let source = match self.frame.orbs[source_slot] {
            Some(orb) if orb.alpha >= 0.18 && self.cut_gate >= 0.4 => orb,
            _ => return,
        };
        let mut trail = Orb::new(OrbKind::Trail, source.x, source.y, 3, source.color);
        trail.vy = 0.008;
        trail.r_start = source.radius * 0.84;
        trail.r_end = source.radius * 0.46;
        trail.radius = source.radius * 0.84;
        trail.softness = source.softness * 0.9;
        trail.peak_alpha = (source.alpha * 0.28).min(0.42);
        trail.alpha = (source.alpha * 0.26).min(0.42);
        trail.life = 0.46;
        trail.seed = (if source.seed == 0.0 {
            0.37
        } else {
            source.seed
        }) + self.rng.next_unit() * 0.1;
        trail.focus_z = 0.25;
        self.push_orb(trail);
    }

    fn move_orbs(&mut self, dt: f32, flow_speed: f32) -> usize {
        let mut active_transients = 0;
        for slot in (0..MAX_ORBS).rev() {
            let mut orb = match self.frame.orbs[slot] {
                Some(orb) => orb,
                None => continue,
            };
            if matches!(
                orb.kind,
                OrbKind::Sustained | OrbKind::BassBed | OrbKind::Echo | OrbKind::Reflection
            ) {
                active_transients += 1;
                continue;
            }
            if orb.kind == OrbKind::Ambient {
                orb.age += dt * if self.is_playing { 0.85 } else { 0.35 } * flow_speed;
                orb.x += orb.vx * dt * flow_speed;
                orb.y += orb.vy * dt * flow_speed;
                if orb.x < 0.08 || orb.x > 0.92 {
                    orb.vx *= -1.0;
                }
                if orb.y < 0.12 || orb.y > 0.88 {
                    orb.vy *= -1.0;
                }
                if orb.age >= orb.life {
                    orb.age = 0.0;
                    let shift = (self.rng.next_unit() - 0.5) * 0.5;
                    orb.color = self.pick_synesthetic_color(orb.band, shift);
                }
                let phase = (orb.age / orb.life * std::f32::consts::PI).sin();
                orb.radius = orb.r_start + (orb.r_end - orb.r_start) * (0.4 + 0.6 * phase);
                orb.alpha = orb.peak_alpha * (0.55 + 0.45 * phase) * self.cut_gate;
                self.frame.orbs[slot] = Some(orb);
                continue;
            }

            active_transients += 1;
            orb.age += dt;
            orb.x += orb.vx * dt * flow_speed;
            orb.y += orb.vy * dt * flow_speed;
            if orb.age >= orb.life {
                self.remove_orb(slot);
                continue;
            }
            let t = (orb.age / orb.life).clamp(0.0, 1.0);
            if self.fluid_ink {
                let attack = if orb.band == 0 {
                    0.14
                } else if orb.band == 2 {
                    0.20
                } else {
                    0.25
                };
                let decay = if orb.band == 0 {
                    1.5
                } else if orb.band == 2 {
                    1.45
                } else {
                    1.15
                };
                orb.radius = orb.r_start
                    + (orb.r_end - orb.r_start) * t.powf(if orb.band == 0 { 0.55 } else { 0.7 });
                orb.alpha =
                    orb.peak_alpha * (t / attack).min(1.0) * (1.0 - t).powf(decay) * self.cut_gate;
            } else if orb.kind == OrbKind::Kick {
                let attack = (0.72 + t / 0.03).min(1.0);
                let explode = 1.0 - (1.0 - t).powf(4.8);
                let decay = (1.0 - t).powf(1.8);
                orb.radius = orb.r_start + (orb.r_end - orb.r_start) * explode;
                orb.alpha = orb.peak_alpha * attack * decay * self.cut_gate;
            } else if orb.kind == OrbKind::Glint {
                orb.radius = orb.r_start + (orb.r_end - orb.r_start) * (1.0 - (1.0 - t).powf(2.7));
                let bloom = (t * 9.0).min(1.0) * (1.0 - t).powf(1.68);
                orb.alpha = orb.peak_alpha * bloom * self.cut_gate;
            } else if orb.kind == OrbKind::Trail {
                orb.radius = orb.r_start + (orb.r_end - orb.r_start) * t;
                orb.alpha = orb.peak_alpha * (1.0 - t).powf(1.8) * self.cut_gate;
            } else {
                let env = if orb.band == 2 {
                    (1.0 - t).powf(2.3)
                } else if t < 0.08 {
                    ((t / 0.08) * std::f32::consts::FRAC_PI_2).sin()
                } else {
                    (1.0 - (t - 0.08) / 0.92).max(0.0).powf(2.1)
                };
                let grow = 1.0 - (1.0 - t).powf(2.5);
                orb.radius = orb.r_start + (orb.r_end - orb.r_start) * grow;
                orb.alpha = orb.peak_alpha * env * self.cut_gate;
            }
            self.frame.orbs[slot] = Some(orb);
        }
        if self.ambient_gain > 0.02 {
            self.seed_ambient_orbs();
        }
        active_transients
    }

    fn pick_position(&mut self, pan: f32, band: u8, y_bias: f32) -> Position {
        let mut best_x = 0.5;
        let mut best_y = y_bias;
        let mut best_score = -1.0_f32;
        let pull = if pan.abs() > 0.06 {
            (pan.abs() * 1.45).min(1.0)
        } else {
            0.0
        };
        for _ in 0..6 {
            let mut candidate_x = 0.1 + self.rng.next_unit() * 0.8;
            let mut candidate_y = 0.12 + self.rng.next_unit() * 0.76;
            if band == 0 {
                candidate_x = 0.24 + self.rng.next_unit() * 0.52;
                candidate_y = 0.22 + self.rng.next_unit() * 0.54;
            } else {
                if pull > 0.02 {
                    let side = if pan < 0.0 {
                        0.08 + self.rng.next_unit() * 0.34
                    } else {
                        0.58 + self.rng.next_unit() * 0.34
                    };
                    candidate_x = candidate_x * (1.0 - pull) + side * pull;
                }
                candidate_y = candidate_y * 0.55 + (0.16 + y_bias * 0.68) * 0.45;
            }
            let mut minimum = f32::INFINITY;
            for existing in self.frame.orbs.iter().flatten() {
                if existing.kind == OrbKind::Ambient {
                    continue;
                }
                let dx = candidate_x - existing.x;
                let dy = candidate_y - existing.y;
                let distance = dx * dx + dy * dy;
                if distance < minimum {
                    minimum = distance;
                }
            }
            let score = minimum * (0.7 + self.rng.next_unit() * 0.6);
            if score > best_score {
                best_score = score;
                best_x = candidate_x;
                best_y = candidate_y;
            }
        }
        Position {
            x: best_x,
            y: best_y,
        }
    }

    fn push_orb(&mut self, orb: Orb) -> Option<usize> {
        let slot = if let Some(index) = self.frame.orbs.iter().position(Option::is_none) {
            index
        } else {
            let mut victim = None;
            let mut worst = -1.0_f32;
            for index in 0..MAX_ORBS {
                let candidate = match self.frame.orbs[index] {
                    Some(value) if !value.kind.protected_from_eviction() => value,
                    _ => continue,
                };
                let progress = candidate.age / candidate.life.max(0.0001);
                if progress > worst {
                    worst = progress;
                    victim = Some(index);
                }
            }
            let victim = victim?;
            self.remove_orb(victim);
            self.frame.orbs.iter().position(Option::is_none)?
        };
        self.frame.orbs[slot] = Some(orb);
        Some(slot)
    }

    fn remove_orb(&mut self, slot: usize) {
        if slot >= MAX_ORBS || self.frame.orbs[slot].is_none() {
            return;
        }
        shift_tracker(&mut self.phrase_slot, slot);
        shift_tracker(&mut self.reflection_slot, slot);
        for tracked in &mut self.bass_bed_slots {
            shift_tracker(tracked, slot);
        }
        for tracked in &mut self.echo_slots {
            shift_tracker(tracked, slot);
        }
        for index in slot..MAX_ORBS - 1 {
            self.frame.orbs[index] = self.frame.orbs[index + 1];
        }
        self.frame.orbs[MAX_ORBS - 1] = None;
    }
}

impl Default for Synesthesia {
    fn default() -> Self {
        Self::new()
    }
}

fn shift_tracker(tracker: &mut Option<usize>, removed: usize) {
    *tracker = match *tracker {
        Some(index) if index > removed => Some(index - 1),
        Some(index) if index == removed => None,
        other => other,
    };
}

#[derive(Clone, Copy)]
struct Position {
    x: f32,
    y: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_finite_range(value: f32, low: f32, high: f32) {
        assert!(
            value.is_finite() && value >= low && value <= high,
            "value {value} outside [{low}, {high}]"
        );
    }

    fn assert_color_valid(color: [f32; 3]) {
        for channel in color {
            assert_finite_range(channel, 0.0, 1.0);
        }
    }

    fn assert_scene_finite(scene: &Synesthesia) {
        let frame = scene.frame();
        for color in frame.aurora_cur {
            assert_color_valid(color);
        }
        assert_color_valid(frame.base);
        for lens in frame.lenses {
            assert!(lens.x.is_finite() && lens.y.is_finite());
            assert!(lens.rx.is_finite() && lens.ry.is_finite());
        }
        assert!(frame.ink_slit.x.is_finite() && frame.ink_slit.y.is_finite());
        assert!(frame.ink_slit.rx.is_finite() && frame.ink_slit.ry.is_finite());
        assert!(frame.organic.is_finite() && frame.timbre.is_finite());
        assert!(frame.opacity_scale.is_finite() && frame.aurora_opacity.is_finite());
        for orb in frame.orbs() {
            assert!(orb.x.is_finite() && orb.y.is_finite());
            assert!(orb.radius.is_finite() && orb.radius >= 0.0);
            assert!(orb.alpha.is_finite() && orb.alpha >= 0.0);
            assert!(orb.focus_z.is_finite());
            assert!(orb.seed.is_finite());
            assert!(orb.band <= 3);
            assert_color_valid(orb.color);
        }
        assert!(frame.orb_count() <= MAX_ORBS);
    }

    #[test]
    fn demo_phrase_stays_bounded_and_fades_at_both_ends() {
        for edge in [demo_meters(0.0), demo_meters(1.0), demo_meters(f32::NAN)] {
            assert_eq!(edge.low, 0.0);
            assert_eq!(edge.mid, 0.0);
            assert_eq!(edge.high, 0.0);
            assert_eq!(edge.kick, 0.0);
            assert_eq!(edge.transient, 0.0);
            assert!(!edge.audible());
        }
        let mut peak = 0.0_f32;
        for step in 0..=120 {
            let packet = demo_meters(step as f32 / 120.0);
            for value in [
                packet.low,
                packet.mid,
                packet.high,
                packet.kick,
                packet.mid_level,
                packet.side_level,
                packet.transient,
                packet.centroid,
            ] {
                assert_finite_range(value, 0.0, 1.0);
            }
            assert_finite_range(packet.pan, -1.0, 1.0);
            peak = peak.max(packet.kick);
        }
        assert!(
            peak > 0.25,
            "the demo phrase should articulate attacks: {peak}"
        );
        assert!(demo_meters(0.85).pan.abs() > 0.0);
    }

    #[test]
    fn silence_never_spawns_transients() {
        let mut scene = Synesthesia::new();
        scene.begin(0.0, true);
        let silence = MeterInput::default();
        for tick in 1..=180 {
            assert!(scene.step(tick as f64 * 16.0, Some(&silence), true, EffectMode::Bokeh));
        }
        assert_scene_finite(&scene);
        assert_eq!(scene.frame().orbs().count(), 3);
        assert!(scene.frame().orbs().all(|orb| orb.kind == OrbKind::Ambient));
        assert!(!silence.audible());
    }

    #[test]
    fn real_attack_moves_orbs_and_respects_limit() {
        let mut scene = Synesthesia::new();
        scene.begin(0.0, true);
        let attack = MeterInput::new(0.92, 0.74, 0.67, 0.95, 0.62, 0.72, 0.36, 0.78, 0.72);
        assert!(scene.step(16.0, Some(&attack), true, EffectMode::Bokeh));
        assert_scene_finite(&scene);
        assert!(scene.frame().orb_count() > 3);
        let tracked = scene
            .frame()
            .orbs
            .iter()
            .flatten()
            .find(|orb| orb.kind == OrbKind::Kick)
            .copied()
            .expect("attack should spawn a transient");
        for tick in 0..4 {
            assert!(scene.step(32.0 + tick as f64 * 16.0, None, true, EffectMode::Bokeh));
        }
        let moved = scene
            .frame()
            .orbs()
            .find(|orb| orb.kind == tracked.kind && (orb.seed - tracked.seed).abs() < 1e-6)
            .map(|orb| (orb.x - tracked.x).abs() + (orb.y - tracked.y).abs() > 1e-5)
            .unwrap_or(true);
        assert!(moved, "a real attack must move its spawned kick orb");

        let mut max_observed = scene.orb_count();
        for tick in 0..1000 {
            let phase = tick % 12;
            let stress = MeterInput::new(
                if phase < 2 { 1.0 } else { 0.25 },
                if phase % 4 < 2 { 1.0 } else { 0.45 },
                if phase == 10 {
                    1.0
                } else if phase % 5 == 0 {
                    0.65
                } else {
                    0.1
                },
                if phase < 2 { 1.0 } else { 0.0 },
                if tick % 20 < 10 { 0.95 } else { -0.95 },
                if phase < 5 { 1.0 } else { 0.5 },
                if phase % 3 == 0 { 0.9 } else { 0.15 },
                if phase == 10 || tick % 3 == 0 {
                    1.0
                } else {
                    0.2
                },
                0.5 + 0.35 * (tick as f32 * 0.31).sin(),
            );
            assert!(scene.step(
                96.0 + tick as f64 * 16.0,
                Some(&stress),
                true,
                EffectMode::Bokeh,
            ));
            max_observed = max_observed.max(scene.orb_count());
            assert!(scene.orb_count() <= MAX_ORBS);
            assert_scene_finite(&scene);
        }
        assert_eq!(max_observed, MAX_ORBS);
    }

    #[test]
    fn pause_settles_and_stops_advancing() {
        for mode in [EffectMode::Bokeh, EffectMode::Lava, EffectMode::Rorschach] {
            let mut scene = Synesthesia::new();
            scene.set_mode(mode);
            scene.begin(0.0, true);
            let attack = MeterInput::new(0.9, 0.7, 0.65, 0.95, 0.55, 0.7, 0.3, 0.8, 0.68);
            assert!(scene.step(16.0, Some(&attack), true, mode));
            let mut now = 32.0;
            let mut settled = false;
            for _ in 0..500 {
                let advanced = scene.step(now, None, false, mode);
                now += 16.0;
                if scene.frame().settled {
                    settled = true;
                    break;
                }
                assert!(advanced || !scene.frame().settled);
            }
            assert!(settled, "paused {mode:?} scene did not settle");
            assert_scene_finite(&scene);
            assert!(!scene.step(now + 16.0, Some(&attack), false, mode));
        }
    }

    #[test]
    fn every_mode_produces_valid_colors_and_lenses() {
        let palette = Palette::theme([0.78, 0.42, 0.64], [0.5, 0.38, 0.8], [0.2, 0.32, 0.72]);
        for mode in [EffectMode::Bokeh, EffectMode::Lava, EffectMode::Rorschach] {
            let mut scene = Synesthesia::new();
            scene.set_palette(palette);
            scene.set_mode(mode);
            scene.begin(0.0, true);
            let attack = MeterInput::new(0.88, 0.72, 0.63, 0.93, -0.5, 0.7, 0.42, 0.77, 0.66);
            assert!(scene.step(16.0, Some(&attack), true, mode));
            assert_scene_finite(&scene);
            assert_eq!(scene.frame().mode, mode);
            let lens_used = matches!(mode, EffectMode::Lava | EffectMode::Rorschach);
            for lens in scene.frame().lenses {
                if lens_used {
                    assert!(lens.rx > 0.0 && lens.ry > 0.0);
                    assert!(lens.x > -0.5 && lens.x < 1.5);
                    assert!(lens.y > -0.5 && lens.y < 1.5);
                }
            }
            for color in scene.frame().aurora_cur {
                assert_color_valid(color);
            }
        }
    }

    #[test]
    fn palette_helpers_and_reset_entry_are_bounded() {
        let theme = Palette::theme([0.8, 0.35, 0.55], [0.42, 0.3, 0.78], [0.1, 0.25, 0.72]);
        assert_eq!(theme.len(), 3);
        assert_color_valid(build_aurora_colors(&theme, false)[0]);
        assert_color_valid(ink_atmosphere(&theme, true)[3]);

        let mut scene = Synesthesia::new();
        scene.set_palette(theme);
        scene.begin(0.0, true);
        let attack = MeterInput::new(0.9, 0.7, 0.8, 0.96, 0.4, 0.7, 0.2, 0.8, 0.7);
        scene.step(16.0, Some(&attack), true, EffectMode::Bokeh);
        assert!(scene.orb_count() > 0);
        scene.reset_entry();
        assert_eq!(scene.orb_count(), 0);
        assert_eq!(scene.frame().score.energy, 0.0);
        assert_eq!(scene.frame().score.phrase, 0.0);
    }

    #[test]
    fn cover_palette_public_helpers_and_meter_sanitisation() {
        let mut rgba = Vec::with_capacity(44 * 44 * 4);
        for index in 0..44 * 44 {
            let pixel = if index % 2 == 0 {
                [220, 40, 60, 255]
            } else {
                [30, 70, 220, 255]
            };
            rgba.extend_from_slice(&pixel);
        }
        let cover = Palette::from_cover_rgba(&rgba, false);
        assert!((1..=MAX_PALETTE_COLORS).contains(&cover.len()));
        let total_weight: f32 = cover.as_slice().iter().map(|color| color.w).sum();
        assert!((total_weight - 1.0).abs() < 1e-4);
        for color in cover.as_slice() {
            assert_finite_range(color.h, 0.0, 360.0);
            assert_finite_range(color.s, 0.0, 1.0);
            assert_finite_range(color.l, 0.0, 1.0);
            assert_finite_range(color.w, 0.0, 1.0);
        }

        let grey = vec![128_u8; 44 * 44 * 4];
        let neutral = Palette::from_cover_rgba(&grey, true);
        assert_eq!(neutral.len(), 3);
        assert!(neutral.as_slice().iter().all(|color| color.s == 0.0));

        let helper = PaletteColor::from_rgb([0.8, 0.2, 0.4], 0.5);
        assert_finite_range(helper.h, 0.0, 360.0);
        let lens = Lens::from_array([0.1, 0.2, 0.3, 0.4]);
        assert_eq!(lens.to_array(), [0.1, 0.2, 0.3, 0.4]);

        let dirty = MeterInput {
            low: f32::NAN,
            pan: 4.0,
            ..MeterInput::default()
        }
        .sanitized();
        assert_eq!(dirty.low, 0.0);
        assert_eq!(dirty.pan, 1.0);
        assert!(!dirty.audible());
        assert!(MeterInput::new(0.0, 0.0, 0.0, 0.01, 0.0, 0.0, 0.0, 0.0, 0.0).audible());
    }

    #[test]
    fn deterministic_seed_replays_same_state() {
        fn run() -> Synesthesia {
            let mut scene = Synesthesia::with_seed(0x1234_5678);
            scene.begin(100.0, true);
            let input = MeterInput::new(0.8, 0.55, 0.62, 0.91, 0.55, 0.56, 0.35, 0.7, 0.64);
            scene.step(116.0, Some(&input), true, EffectMode::Bokeh);
            scene
        }
        let first = run();
        let second = run();
        assert_eq!(first.frame().orb_count(), second.frame().orb_count());
        for (left, right) in first.frame().orbs().zip(second.frame().orbs()) {
            assert_eq!(left.kind, right.kind);
            assert!((left.x - right.x).abs() < 1e-6);
            assert!((left.y - right.y).abs() < 1e-6);
            assert!((left.alpha - right.alpha).abs() < 1e-6);
        }
    }
}
