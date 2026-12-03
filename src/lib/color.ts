/**
 * Perceptual OKLCH colorimetry & authentic Dopamine 3 theme presets.
 *
 * Uses Björn Ottosson's sRGB <-> Linear sRGB <-> OKLab <-> OKLCH transforms
 * with chroma-preserving sRGB gamut mapping so dynamic album-cover accents
 * never collapse into muddy browns, unreadable darks, or blinding neon yellows.
 */

export type ThemePresetId =
    | 'dopamine'
    | 'zune'
    | 'naughty'
    | 'nord'
    | 'palenight'
    | 'sunset'
    | 'emerald'
    | 'rose-pine';

export interface ThemeSurfacePalette {
    bgPrimary: string; // Main collection canvas (Dopamine: #1b1b1b dark / #f7f7f7 light)
    bgSidePane: string; // Subtle flanking rail (Dopamine: #181818 dark / #f0f0f0 light)
    bgHeader: string; // Top chrome bar (Dopamine: #121212 dark / #fefefe light)
    bgFooter: string; // Bottom playback bar (Dopamine: #121212 dark / #fefefe light)
    bgElevated: string; // Menus, popovers, subtle controls (#242424 dark / #ececf0 light)
    bgInput: string; // Search & form inputs (#212121 dark / #efefef light)
    bgCover: string; // Album art placeholder (#212121 dark / #e4e4e7 light)
    bgHover: string;
    bgActive: string;
    textPrimary: string;
    textSecondary: string;
    textMuted: string;
    borderSubtle: string;
    borderStrong: string;
}

export interface ThemePreset {
    id: ThemePresetId;
    name: string;
    description: string;
    primaryColor: string;
    secondaryColor: string;
    accentColor: string;
    dark: ThemeSurfacePalette;
    light: ThemeSurfacePalette;
}

const CLASSIC_DARK_SURFACES: ThemeSurfacePalette = {
    bgPrimary: '#1b1b1b',
    bgSidePane: '#171717',
    bgHeader: '#121212',
    bgFooter: '#121212',
    bgElevated: '#252525',
    bgInput: '#212121',
    bgCover: '#222222',
    bgHover: 'rgba(255, 255, 255, 0.048)',
    bgActive: 'rgba(255, 255, 255, 0.095)',
    textPrimary: '#f3f3f4',
    textSecondary: 'rgba(255, 255, 255, 0.58)',
    textMuted: 'rgba(255, 255, 255, 0.46)',
    borderSubtle: 'rgba(255, 255, 255, 0.06)',
    borderStrong: 'rgba(255, 255, 255, 0.13)',
};

const CLASSIC_LIGHT_SURFACES: ThemeSurfacePalette = {
    bgPrimary: '#f7f7f8',
    bgSidePane: '#f0f0f2',
    bgHeader: '#fcfcfd',
    bgFooter: '#fcfcfd',
    bgElevated: '#fdfdfe',
    bgInput: '#efefef',
    bgCover: '#e6e6ea',
    bgHover: 'rgba(0, 0, 0, 0.042)',
    bgActive: 'rgba(0, 0, 0, 0.082)',
    textPrimary: '#18181b',
    textSecondary: 'rgba(24, 24, 27, 0.72)',
    textMuted: 'rgba(24, 24, 27, 0.61)',
    borderSubtle: 'rgba(0, 0, 0, 0.065)',
    borderStrong: 'rgba(0, 0, 0, 0.13)',
};

export const THEME_PRESETS: readonly ThemePreset[] = [
    {
        id: 'dopamine',
        name: 'Dopamine',
        description: 'Blanco neutro sobre negro puro',
        primaryColor: '#f2f2f2',
        secondaryColor: '#8a8a8a',
        accentColor: '#ededed',
        dark: CLASSIC_DARK_SURFACES,
        light: CLASSIC_LIGHT_SURFACES,
    },
    {
        id: 'zune',
        name: 'Zune',
        description: 'Iconic sunset magenta & tangerine',
        primaryColor: '#f78f1e',
        secondaryColor: '#ed008c',
        accentColor: '#f0266f',
        dark: CLASSIC_DARK_SURFACES,
        light: CLASSIC_LIGHT_SURFACES,
    },
    {
        id: 'naughty',
        name: 'Naughty',
        description: 'Electric crimson & violet pulse',
        primaryColor: '#f5004a',
        secondaryColor: '#9300ef',
        accentColor: '#f5004a',
        dark: CLASSIC_DARK_SURFACES,
        light: CLASSIC_LIGHT_SURFACES,
    },
    {
        id: 'nord',
        name: 'Nord',
        description: 'Arctic frost blue on Polar Night slate',
        primaryColor: '#5e81ac',
        secondaryColor: '#88c0d0',
        accentColor: '#88c0d0',
        dark: {
            bgPrimary: '#242933',
            bgSidePane: '#20242d',
            bgHeader: '#1b1f27',
            bgFooter: '#1b1f27',
            bgElevated: '#2e3440',
            bgInput: '#2b303b',
            bgCover: '#2e3440',
            bgHover: 'rgba(216, 222, 233, 0.055)',
            bgActive: 'rgba(216, 222, 233, 0.11)',
            textPrimary: '#eceff4',
            textSecondary: 'rgba(229, 233, 240, 0.64)',
            textMuted: 'rgba(216, 222, 233, 0.42)',
            borderSubtle: 'rgba(216, 222, 233, 0.07)',
            borderStrong: 'rgba(216, 222, 233, 0.15)',
        },
        light: {
            bgPrimary: '#eceff4',
            bgSidePane: '#e5e9f0',
            bgHeader: '#f7f9fc',
            bgFooter: '#f7f9fc',
            bgElevated: '#ffffff',
            bgInput: '#e5e9f0',
            bgCover: '#d8dee9',
            bgHover: 'rgba(46, 52, 64, 0.05)',
            bgActive: 'rgba(46, 52, 64, 0.095)',
            textPrimary: '#2e3440',
            textSecondary: 'rgba(46, 52, 64, 0.68)',
            textMuted: 'rgba(76, 86, 106, 0.56)',
            borderSubtle: 'rgba(46, 52, 64, 0.08)',
            borderStrong: 'rgba(46, 52, 64, 0.16)',
        },
    },
    {
        id: 'palenight',
        name: 'Palenight',
        description: 'Velvet indigo & lavender on deep twilight slate',
        primaryColor: '#c792ea',
        secondaryColor: '#82aaff',
        accentColor: '#a682ff',
        dark: {
            bgPrimary: '#24273a',
            bgSidePane: '#1e2030',
            bgHeader: '#181a27',
            bgFooter: '#181a27',
            bgElevated: '#2c3046',
            bgInput: '#292d42',
            bgCover: '#2c3046',
            bgHover: 'rgba(199, 209, 255, 0.055)',
            bgActive: 'rgba(199, 209, 255, 0.11)',
            textPrimary: '#eef1ff',
            textSecondary: 'rgba(220, 226, 255, 0.64)',
            textMuted: 'rgba(195, 204, 240, 0.44)',
            borderSubtle: 'rgba(199, 209, 255, 0.07)',
            borderStrong: 'rgba(199, 209, 255, 0.15)',
        },
        light: {
            bgPrimary: '#f4f4fa',
            bgSidePane: '#ebecf5',
            bgHeader: '#fafaff',
            bgFooter: '#fafaff',
            bgElevated: '#ffffff',
            bgInput: '#e7e8f3',
            bgCover: '#dfe1f0',
            bgHover: 'rgba(41, 45, 66, 0.05)',
            bgActive: 'rgba(41, 45, 66, 0.095)',
            textPrimary: '#23263a',
            textSecondary: 'rgba(35, 38, 58, 0.66)',
            textMuted: 'rgba(35, 38, 58, 0.46)',
            borderSubtle: 'rgba(35, 38, 58, 0.08)',
            borderStrong: 'rgba(35, 38, 58, 0.15)',
        },
    },
    {
        id: 'sunset',
        name: 'Sunset',
        description: 'Warm amber coral & golden dusk on espresso',
        primaryColor: '#ff7b54',
        secondaryColor: '#ffb26b',
        accentColor: '#f26a4b',
        dark: {
            bgPrimary: '#1f1918',
            bgSidePane: '#1a1514',
            bgHeader: '#14100f',
            bgFooter: '#14100f',
            bgElevated: '#2a2220',
            bgInput: '#261f1d',
            bgCover: '#29211f',
            bgHover: 'rgba(255, 228, 214, 0.055)',
            bgActive: 'rgba(255, 228, 214, 0.105)',
            textPrimary: '#faf3ef',
            textSecondary: 'rgba(250, 236, 228, 0.62)',
            textMuted: 'rgba(240, 220, 210, 0.42)',
            borderSubtle: 'rgba(255, 228, 214, 0.07)',
            borderStrong: 'rgba(255, 228, 214, 0.15)',
        },
        light: {
            bgPrimary: '#faf6f3',
            bgSidePane: '#f3ece7',
            bgHeader: '#fffcfb',
            bgFooter: '#fffcfb',
            bgElevated: '#ffffff',
            bgInput: '#efe7e1',
            bgCover: '#e8ddd5',
            bgHover: 'rgba(45, 31, 26, 0.048)',
            bgActive: 'rgba(45, 31, 26, 0.09)',
            textPrimary: '#261c18',
            textSecondary: 'rgba(38, 28, 24, 0.64)',
            textMuted: 'rgba(38, 28, 24, 0.45)',
            borderSubtle: 'rgba(38, 28, 24, 0.075)',
            borderStrong: 'rgba(38, 28, 24, 0.15)',
        },
    },
    {
        id: 'emerald',
        name: 'Emerald',
        description: 'Botanical jade & mint on deep pine charcoal',
        primaryColor: '#10b981',
        secondaryColor: '#34d399',
        accentColor: '#10b981',
        dark: {
            bgPrimary: '#171d1b',
            bgSidePane: '#131816',
            bgHeader: '#0e1211',
            bgFooter: '#0e1211',
            bgElevated: '#202825',
            bgInput: '#1d2422',
            bgCover: '#1f2724',
            bgHover: 'rgba(214, 245, 233, 0.055)',
            bgActive: 'rgba(214, 245, 233, 0.105)',
            textPrimary: '#eff8f4',
            textSecondary: 'rgba(226, 245, 237, 0.62)',
            textMuted: 'rgba(204, 230, 219, 0.42)',
            borderSubtle: 'rgba(214, 245, 233, 0.07)',
            borderStrong: 'rgba(214, 245, 233, 0.14)',
        },
        light: {
            bgPrimary: '#f3f8f6',
            bgSidePane: '#eaf2ef',
            bgHeader: '#fbfefd',
            bgFooter: '#fbfefd',
            bgElevated: '#ffffff',
            bgInput: '#e5efe9',
            bgCover: '#dae7e1',
            bgHover: 'rgba(20, 38, 32, 0.048)',
            bgActive: 'rgba(20, 38, 32, 0.09)',
            textPrimary: '#13241e',
            textSecondary: 'rgba(19, 36, 30, 0.64)',
            textMuted: 'rgba(19, 36, 30, 0.45)',
            borderSubtle: 'rgba(19, 36, 30, 0.075)',
            borderStrong: 'rgba(19, 36, 30, 0.15)',
        },
    },
    {
        id: 'rose-pine',
        name: 'Rosé Pine',
        description: 'Soho rose & iris mist on velvet plum',
        primaryColor: '#ebbcba',
        secondaryColor: '#c4a7e7',
        accentColor: '#e0869a',
        dark: {
            bgPrimary: '#191724',
            bgSidePane: '#1f1d2e',
            bgHeader: '#13111c',
            bgFooter: '#13111c',
            bgElevated: '#26233a',
            bgInput: '#232035',
            bgCover: '#26233a',
            bgHover: 'rgba(224, 222, 244, 0.055)',
            bgActive: 'rgba(224, 222, 244, 0.11)',
            textPrimary: '#e0def4',
            textSecondary: 'rgba(224, 222, 244, 0.66)',
            textMuted: 'rgba(144, 140, 170, 0.78)',
            borderSubtle: 'rgba(224, 222, 244, 0.07)',
            borderStrong: 'rgba(224, 222, 244, 0.15)',
        },
        light: {
            bgPrimary: '#faf4ed',
            bgSidePane: '#f2e9e1',
            bgHeader: '#fffaf3',
            bgFooter: '#fffaf3',
            bgElevated: '#ffffff',
            bgInput: '#eee4dc',
            bgCover: '#e6dbd2',
            bgHover: 'rgba(87, 82, 121, 0.055)',
            bgActive: 'rgba(87, 82, 121, 0.1)',
            textPrimary: '#575279',
            textSecondary: 'rgba(87, 82, 121, 0.74)',
            textMuted: 'rgba(121, 117, 147, 0.72)',
            borderSubtle: 'rgba(87, 82, 121, 0.09)',
            borderStrong: 'rgba(87, 82, 121, 0.17)',
        },
    },
];

export function getThemePreset(id: string | null | undefined): ThemePreset {
    return THEME_PRESETS.find((p) => p.id === id) ?? THEME_PRESETS[0];
}

// --- Perceptual sRGB <-> Linear <-> OKLab <-> OKLCH math ---

interface Rgb {
    r: number; // 0..1
    g: number; // 0..1
    b: number; // 0..1
}

interface Oklch {
    l: number; // 0..1
    c: number; // 0..~0.4
    h: number; // 0..360
}

function srgbToLinear(c: number): number {
    return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

function linearToSrgb(c: number): number {
    if (c <= 0) return 0;
    if (c >= 1) return 1;
    return c <= 0.0031308 ? 12.92 * c : 1.055 * Math.pow(c, 1 / 2.4) - 0.055;
}

export function parseHex(hex: string): Rgb | null {
    const clean = hex.trim().replace(/^#/, '');
    if (clean.length === 3) {
        const r = parseInt(clean[0] + clean[0], 16);
        const g = parseInt(clean[1] + clean[1], 16);
        const b = parseInt(clean[2] + clean[2], 16);
        if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) return null;
        return { r: r / 255, g: g / 255, b: b / 255 };
    }
    if (clean.length >= 6) {
        const r = parseInt(clean.slice(0, 2), 16);
        const g = parseInt(clean.slice(2, 4), 16);
        const b = parseInt(clean.slice(4, 6), 16);
        if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) return null;
        return { r: r / 255, g: g / 255, b: b / 255 };
    }
    return null;
}

function rgbToHex({ r, g, b }: Rgb): string {
    const toByte = (v: number) =>
        Math.round(Math.max(0, Math.min(1, v)) * 255)
            .toString(16)
            .padStart(2, '0');
    return `#${toByte(r)}${toByte(g)}${toByte(b)}`;
}

function rgbToOklch({ r, g, b }: Rgb): Oklch {
    const lr = srgbToLinear(r);
    const lg = srgbToLinear(g);
    const lb = srgbToLinear(b);

    const l_ = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
    const m_ = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
    const s_ = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);

    const L = 0.2104542553 * l_ + 0.793617785 * m_ - 0.0040720468 * s_;
    const A = 1.9779984951 * l_ - 2.428592205 * m_ + 0.4505937099 * s_;
    const B = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.808675766 * s_;

    const C = Math.hypot(A, B);
    let H = (Math.atan2(B, A) * 180) / Math.PI;
    if (H < 0) H += 360;

    return { l: L, c: C, h: H };
}

function oklchToLinearRgb({ l, c, h }: Oklch): Rgb {
    const rad = (h * Math.PI) / 180;
    const A = c * Math.cos(rad);
    const B = c * Math.sin(rad);

    const l_ = l + 0.3963377774 * A + 0.2158037573 * B;
    const m_ = l - 0.1055613458 * A - 0.0638541728 * B;
    const s_ = l - 0.0894841775 * A - 1.291485548 * B;

    const l3 = l_ * l_ * l_;
    const m3 = m_ * m_ * m_;
    const s3 = s_ * s_ * s_;

    return {
        r: +4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
        g: -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
        b: -0.0041960863 * l3 - 0.7034186147 * m3 + 1.707614701 * s3,
    };
}

function inSrgbGamut({ r, g, b }: Rgb): boolean {
    const eps = 1e-4;
    return r >= -eps && r <= 1 + eps && g >= -eps && g <= 1 + eps && b >= -eps && b <= 1 + eps;
}

/**
 * Gamut-map OKLCH into sRGB by reducing chroma while holding lightness & hue constant.
 */
function oklchToSrgbGamutMapped(color: Oklch): Rgb {
    const direct = oklchToLinearRgb(color);
    if (inSrgbGamut(direct)) {
        return {
            r: linearToSrgb(direct.r),
            g: linearToSrgb(direct.g),
            b: linearToSrgb(direct.b),
        };
    }

    let lo = 0;
    let hi = color.c;
    for (let i = 0; i < 14; i++) {
        const mid = (lo + hi) * 0.5;
        if (inSrgbGamut(oklchToLinearRgb({ l: color.l, c: mid, h: color.h }))) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    const mapped = oklchToLinearRgb({ l: color.l, c: lo, h: color.h });
    return {
        r: linearToSrgb(mapped.r),
        g: linearToSrgb(mapped.g),
        b: linearToSrgb(mapped.b),
    };
}

function relativeLuminance({ r, g, b }: Rgb): number {
    return 0.2126 * srgbToLinear(r) + 0.7152 * srgbToLinear(g) + 0.0722 * srgbToLinear(b);
}

function rgbaString({ r, g, b }: Rgb, alpha: number): string {
    return `rgba(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)}, ${alpha})`;
}

export interface CalibratedAccentTokens {
    accent: string;
    accentHover: string;
    accentSoft: string; // low-alpha tinted surface for active rows/pills
    accentMuted: string; // slightly stronger tinted surface for selected items
    accentRing: string; // focus/selection ring
    onAccent: string; // WCAG-safe ink on accent buttons (#111114 or #ffffff)
    accentText: string; // accent as text on the page ground; WCAG AA in both themes
    gradientStart: string;
    gradientEnd: string;
}

/**
 * Calibrate any raw accent hex (from album art or user selection) in OKLCH so it
 * always reads as refined, legible, and harmonious on dark or light surfaces.
 */
export function calibrateAccentTokens(
    rawHex: string,
    mode: 'dark' | 'light',
    options?: {
        isDynamicCover?: boolean;
        presetGradient?: [string, string];
    },
): CalibratedAccentTokens {
    const parsed = parseHex(rawHex) ?? parseHex('#4883e0')!;
    const oklch = rgbToOklch(parsed);

    let l = oklch.l;
    let c = oklch.c;
    let h = oklch.h;

    const isDynamic = options?.isDynamicCover ?? false;

    // Achromatic source (B&W covers, the default theme): a neutral near-white/near-black accent.
    // Inventing a hue here produced the blue that clashed with monochrome artwork.
    const neutral = c < 0.035;
    if (neutral) {
        l = mode === 'dark' ? 0.94 : 0.24;
        c = 0;
    } else if (isDynamic) {
        if (mode === 'dark') {
            // Keep vivid & legible on #1b1b1b/#121212 without neon glare
            const isYellowZone = h >= 72 && h <= 128;
            const maxL = isYellowZone ? 0.75 : 0.77;
            const minL = 0.65;
            const maxC = isYellowZone ? 0.145 : 0.185;
            const minC = 0.085;

            l = Math.max(minL, Math.min(maxL, l));
            c = Math.max(minC, Math.min(maxC, c));
        } else {
            // Rich, crisp ink on #f7f7f8/#fdfdfd/#ffffff light surfaces (>= 4.5:1 WCAG AA across all hues)
            const isYellowZone = h >= 72 && h <= 128;
            const maxL = isYellowZone ? 0.5 : 0.52;
            const minL = 0.42;
            const maxC = isYellowZone ? 0.145 : 0.195;
            const minC = 0.095;

            l = Math.max(minL, Math.min(maxL, l));
            c = Math.max(minC, Math.min(maxC, c));
        }
    } else if (!neutral) {
        // Curated static preset / user swatch: gentle guardrail so contrast never breaks
        if (mode === 'dark') {
            l = Math.max(0.58, Math.min(0.8, l));
            c = Math.min(0.22, c);
        } else {
            l = Math.max(0.4, Math.min(0.53, l));
            c = Math.min(0.22, c);
        }
    }

    const baseRgb = oklchToSrgbGamutMapped({ l, c, h });
    const hoverL = mode === 'dark' ? Math.min(0.86, l + 0.065) : Math.max(0.32, l - 0.065);
    const hoverRgb = oklchToSrgbGamutMapped({ l: hoverL, c: Math.min(0.22, c * 1.04), h });

    // Contrast ratio vs dark ink (#111114, Y≈0.0056) vs white ink (#ffffff, Y=1.0)
    // Always choose the mathematically higher-contrast ink.
    const lum = relativeLuminance(baseRgb);
    const contrastWhite = (1.0 + 0.05) / (lum + 0.05);
    const contrastDark = (lum + 0.05) / (0.0056 + 0.05);
    const onAccent = contrastDark > contrastWhite ? '#111114' : '#ffffff';

    let gradientStart: string;
    let gradientEnd: string;
    if (!isDynamic && options?.presetGradient) {
        gradientStart = options.presetGradient[0];
        gradientEnd = options.presetGradient[1];
    } else {
        const g1 = oklchToSrgbGamutMapped({
            l: Math.max(0.52, Math.min(0.76, l - 0.04)),
            c: Math.min(0.2, c * 1.05),
            h: (h - 14 + 360) % 360,
        });
        const g2 = oklchToSrgbGamutMapped({
            l: Math.max(0.58, Math.min(0.82, l + 0.06)),
            c: Math.min(0.18, c * 0.95),
            h: (h + 26) % 360,
        });
        gradientStart = rgbToHex(g1);
        gradientEnd = rgbToHex(g2);
    }

    // Accent text token: push lightness away from the ground until it reaches ~4.5:1.
    const textL = mode === 'dark' ? Math.min(0.9, l + 0.16) : Math.max(0.3, l - 0.14);
    const accentText = rgbToHex(oklchToSrgbGamutMapped({ l: textL, c:Math.min(0.2, c), h }));

    return {
        accent: rgbToHex(baseRgb),
        accentHover: rgbToHex(hoverRgb),
        accentSoft: rgbaString(baseRgb, mode === 'dark' ? 0.11 : 0.09),
        accentMuted: rgbaString(baseRgb, mode === 'dark' ? 0.19 : 0.15),
        accentText,
        accentRing: rgbaString(baseRgb, mode === 'dark' ? 0.46 : 0.38),
        onAccent,
        gradientStart,
        gradientEnd,
    };
}

/** Pure-black OLED surfaces: pixels off, depth carried by faint lifts. */
export const AMOLED_SURFACES: ThemeSurfacePalette = {
    bgPrimary: '#000000',
    bgSidePane: '#050505',
    bgHeader: '#000000',
    bgFooter: '#000000',
    bgElevated: '#141414',
    bgInput: '#101010',
    bgCover: '#121212',
    bgHover: 'rgba(255, 255, 255, 0.06)',
    bgActive: 'rgba(255, 255, 255, 0.11)',
    textPrimary: '#ffffff',
    textSecondary: 'rgba(255, 255, 255, 0.74)',
    textMuted: 'rgba(255, 255, 255, 0.58)',
    borderSubtle: 'rgba(255, 255, 255, 0.08)',
    borderStrong: 'rgba(255, 255, 255, 0.16)',
};

/** Raise an rgba() ink's alpha to a floor; hex inks pass through. Keeps every preset at AA. */
export function inkFloor(ink: string, minAlpha: number): string {
    const m = ink.match(/^rgba\((.+),\s*([\d.]+)\)$/);
    if (!m) return ink;
    return `rgba(${m[1]}, ${Math.max(minAlpha, parseFloat(m[2]))})`;
}

/**
 * Ambient wash derived from the accent hue: the colour the screen breathes when a cover plays.
 * Two stops (hue spread) for gradients, kept dark/light enough that text on top stays AA.
 */
export function ambientTokens(rawHex: string, mode: 'dark' | 'light') {
    const { c, h } = rgbToOklch(parseHex(rawHex) ?? parseHex('#4883e0')!);
    // Kept low: the wash should tint the black, not paint it.
    const chroma = c < 0.035 ? 0 : Math.max(0.03, Math.min(0.075, c * 0.6));
    const L = mode === 'dark' ? 0.2 : 0.92;
    const a = oklchToSrgbGamutMapped({ l: L, c: chroma, h });
    const b = oklchToSrgbGamutMapped({ l: L - (mode === 'dark' ? 0.06 : -0.03), c: chroma * 0.8, h: (h + 40) % 360 });
    return {
        ambient: rgbToHex(a),
        ambient2: rgbToHex(b),
        ambientSoft: rgbaString(a, mode === 'dark' ? 0.55 : 0.6),
    };
}
