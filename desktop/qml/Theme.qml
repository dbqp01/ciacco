pragma Singleton
import QtQuick

QtObject {
    id: theme

    property bool light: false
    property bool glassBlur: true
    readonly property color defaultAccent: light ? "#18181b" : "#f2f2f2"
    property color accentColor: defaultAccent
    property color accentTextColor: light ? "#ffffff" : "#0a0a0c"
    property color ambientColor: light ? "#e6e6eb" : "#18181b"
    property color ambient2Color: light ? "#eef1f7" : "#1e1e22"
    property color bloomLowColor: light ? "#8f9bb0" : "#52525b"
    property color bloomMidColor: light ? "#a6b2c6" : "#71717a"
    property color bloomHighColor: light ? "#c7d1e0" : "#a1a1aa"
    property bool hasAmbientColor: false

    readonly property bool dark: !light
    readonly property color bg: dark ? "#000000" : "#f6f7fb"
    readonly property color side: dark ? "#050506" : "#f1f3f8"
    readonly property color elevated: dark ? "#141416" : "#ffffff"
    readonly property color hero: dark ? "#0c0c0e" : "#ffffff"
    readonly property color text: dark ? "#f5f5f7" : "#14151a"
    readonly property color textSecondary: dark ? "#a6a7b0" : "#52535c"
    readonly property color muted: dark ? "#94949a" : "#6b6c75"
    readonly property color faint: muted
    readonly property color accent: accentColor
    // Solid roles must remain legible even when the artwork changes the accent.
    readonly property color accentText: readableInk(accent)
    readonly property color accentInk: foregroundOn(accent, uniteSurfaces([bg, bg], [elevated, elevated]), 4.6, text)
    readonly property color focusRing: dark ? "#f5f5f7" : "#20222b"

    // Round up to cache-friendly physical pixels: never request less detail
    // than the item may display. Do not reload a photo on each px of resize.
    function rasterPixels(logical, dpr, overscan) {
        const target = Math.max(1, Math.ceil(logical * Math.max(1, dpr || 1) * overscan));
        const bucket = target <= 128 ? 16 : target <= 256 ? 32 : target <= 512 ? 64 : 128;
        return Math.ceil(target / bucket) * bucket;
    }

    function linearChannel(value) {
        return value <= 0.04045 ? value / 12.92 : Math.pow((value + 0.055) / 1.055, 2.4);
    }

    function luminance(color) {
        return 0.2126 * linearChannel(color.r)
             + 0.7152 * linearChannel(color.g)
             + 0.0722 * linearChannel(color.b);
    }

    function readableInk(surface) {
        const l = luminance(surface);
        // Pick the stronger of the two contrast ratios for an opaque surface.
        return 1.05 / (l + 0.05) >= (l + 0.05) / 0.05 ? "#ffffff" : "#000000";
    }

    function vividAccent(color, darkMode) {
        const c = Qt.color(color);
        if (c.hslSaturation < 0.08) return darkMode ? "#f5f5f7" : "#18181b";
        const hue = c.hslHue < 0 ? 0 : c.hslHue;
        const sat = darkMode ? Math.max(c.hslSaturation, 0.56) : Math.max(c.hslSaturation, 0.58);
        const light = darkMode
            ? Math.max(0.56, Math.min(0.76, c.hslLightness + 0.24))
            : Math.max(0.26, Math.min(0.42, c.hslLightness));
        return Qt.hsla(hue, Math.min(0.88, sat), light, 1.0);
    }
    // Opt-in contrast for chrome. Inputs to a range are effective sRGB
    // colors, not raw layers: translucent paint must be composited first.
    function compositeOn(source, destination) {
        const opacity = source.a + destination.a * (1 - source.a);
        if (opacity === 0) return Qt.rgba(0, 0, 0, 0);
        const back = destination.a * (1 - source.a);
        return Qt.rgba((source.r * source.a + destination.r * back) / opacity,
                       (source.g * source.a + destination.g * back) / opacity,
                       (source.b * source.a + destination.b * back) / opacity, opacity);
    }

    // Each channel of any opaque surface in the interval lies between
    // these endpoints. The endpoints need not be literal sampled pixels.
    function uniteSurfaces(a, b) {
        return [
            Qt.rgba(Math.min(a[0].r, b[0].r), Math.min(a[0].g, b[0].g), Math.min(a[0].b, b[0].b), 1),
            Qt.rgba(Math.max(a[1].r, b[1].r), Math.max(a[1].g, b[1].g), Math.max(a[1].b, b[1].b), 1)
        ];
    }

    function surfaceOver(layer, surface) {
        return [compositeOn(layer, surface[0]), compositeOn(layer, surface[1])];
    }

    function accentWash(base, hue, pigment, opacity) {
        return Qt.rgba(base.r + (hue.r - base.r) * pigment,
                       base.g + (hue.g - base.g) * pigment,
                       base.b + (hue.b - base.b) * pigment, opacity);
    }

    function foregroundRatio(ink, surface) {
        const bottom = luminance(surface[0]);
        const top = luminance(surface[1]);
        const f0 = luminance(ink.a === 1 ? ink : compositeOn(ink, surface[0]));
        const f1 = ink.a === 1 ? f0 : luminance(compositeOn(ink, surface[1]));
        if (f0 >= top) return (f0 + 0.05) / (top + 0.05);
        if (f1 <= bottom) return (bottom + 0.05) / (f1 + 0.05);
        // A dark-to-light background can straddle the foreground. Treat
        // the overlap conservatively, not as two independent swatches.
        return 1;
    }

    function foregroundOn(preferred, surface, minimum, neutral) {
        if (foregroundRatio(preferred, surface) >= minimum) return preferred;
        let safe = neutral;
        if (foregroundRatio(safe, surface) < minimum) {
            const white = Qt.rgba(1, 1, 1, 1);
            const black = Qt.rgba(0, 0, 0, 1);
            safe = foregroundRatio(white, surface) >= foregroundRatio(black, surface) ? white : black;
            if (foregroundRatio(safe, surface) < minimum) return safe;
        }
        // Restore the accent as far as this role permits. Limited pigment
        // keeps readable controls distinct from the atmospheric color.
        for (const pigment of [0.65, 0.46, 0.28, 0.12]) {
            const softened = accentWash(safe, preferred, pigment, 1);
            if (foregroundRatio(softened, surface) >= minimum) return softened;
        }
        return safe;
    }

    function railColors(strong) {
        // Unchanged glass in normal mode. A system high-contrast preference
        // quiets only the rail backdrop; it never changes accent, cover or stage.
        const pigment = strong ? (dark ? .18 : .20) : .28;
        const topBias = dark ? .02 : strong ? .78 : .72;
        const washTop = hasAmbientColor
            ? Qt.rgba(ambientColor.r * pigment + topBias,
                      ambientColor.g * pigment + topBias,
                      ambientColor.b * pigment + topBias,
                      dark ? (strong ? .97 : .88) : strong ? .96 : .90)
            : dark ? Qt.rgba(.09, .09, .09, strong ? .96 : .90) : glassRailTop;
        const washBottom = hasAmbientColor
            ? Qt.rgba(ambientColor.r * .10 + (dark ? .015 : .86),
                      ambientColor.g * .10 + (dark ? .015 : .86),
                      ambientColor.b * .10 + (dark ? .015 : .86),
                      dark ? .94 : .90)
            : glassRailBottom;
        const backing = [Qt.rgba(0, 0, 0, 1), Qt.rgba(1, 1, 1, 1)];
        const rail = uniteSurfaces(surfaceOver(washTop, backing), surfaceOver(washBottom, backing));
        const pill = dark ? accentWash(side, accent, strong ? .3 : .46, navPill.a) : navPill;
        const glow = dark ? accentWash(side, accent, strong ? .29 : .54, strong ? .14 : shadowGlow.a)
                          : Qt.rgba(.07, .08, .13, strong ? .08 : .12);
        const shadowFill = dark ? Qt.color("#0b0b0d") : navPill;
        const shadow = uniteSurfaces(rail, uniteSurfaces(surfaceOver(glow, rail), [shadowFill, shadowFill]));
        // The selected pill passes beneath other rows. Include every layer
        // it paints, plus hover, without sampling pixels or reacting to scroll.
        const traveling = uniteSurfaces(shadow, surfaceOver(pill, shadow));
        const surface = uniteSurfaces(traveling, surfaceOver(hover, traveling));
        const badgeFill = accentWash(dark ? side : elevated, accent, strong ? .26 : .52, dark ? .18 : .14);
        const controls = strong ? 4.65 : 3.16;
        const smallType = strong ? 7.12 : 4.68;
        const selected = foregroundOn(accent, traveling, controls, text);
        return {
            washTop, washBottom, pill, glow, shadowFill, surface,
            activeGlyph: selected,
            marker: selected,
            glyph: foregroundOn(textSecondary, surface, controls, text),
            hoveredGlyph: foregroundOn(text, surface, controls, text),
            title: foregroundOn(text, surface, smallType, text),
            mutedTitle: foregroundOn(textSecondary, surface, smallType, text),
            dot: foregroundOn(success, surface, controls, text),
            badge: foregroundOn(accent, surfaceOver(badgeFill, traveling), smallType, text),
            mutedBadge: foregroundOn(textSecondary, surfaceOver(hover, surface), smallType, text),
            badgeFill,
            focus: foregroundOn(focusRing, surface, controls, text),
            focusWidth: strong ? 3 : 2
        };
    }

    readonly property color accentSoft: Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.14 : 0.10)
    readonly property color accentGlow: Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.24 : 0.18)
    readonly property color accentRing: Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.48 : 0.40)

    // AMOLED frosted glass tokens: grounded dark obsidian for sidebar/cards, blurred cover glass for PlaybackBar
    readonly property color glassRailTop: dark ? Qt.rgba(0.035, 0.035, 0.04, 0.86) : Qt.rgba(0.98, 0.98, 0.99, 0.88)
    readonly property color glassRailBottom: dark ? Qt.rgba(0.02, 0.02, 0.025, 0.92) : Qt.rgba(0.95, 0.96, 0.98, 0.86)
    readonly property color glassBar: dark ? Qt.rgba(0.025, 0.025, 0.03, 0.90) : Qt.rgba(0.98, 0.98, 0.99, 0.92)
    readonly property color glassDrawer: dark ? Qt.rgba(0.05, 0.05, 0.06, 0.95) : Qt.rgba(0.99, 0.99, 1.0, 0.96)
    readonly property color glassPanel: dark ? Qt.rgba(0.07, 0.07, 0.08, 0.92) : Qt.rgba(0.99, 0.99, 1.0, 0.94)
    readonly property color glassCard: dark ? Qt.rgba(0.055, 0.055, 0.065, 0.82) : Qt.rgba(1, 1, 1, 0.82)
    readonly property color glassCardHover: dark ? Qt.rgba(1, 1, 1, 0.065) : Qt.rgba(1, 1, 1, 0.94)
    readonly property color glassInput: dark ? Qt.rgba(1, 1, 1, 0.05) : Qt.rgba(1, 1, 1, 0.86)
    readonly property color glassBorder: dark ? Qt.rgba(1, 1, 1, 0.08) : Qt.rgba(0, 0, 0, 0.08)
    readonly property color glassBorderStrong: dark ? Qt.rgba(1, 1, 1, 0.15) : Qt.rgba(0, 0, 0, 0.15)
    readonly property color glassHighlight: dark ? Qt.rgba(1, 1, 1, 0.13) : Qt.rgba(1, 1, 1, 0.92)
    readonly property color glassHighlightSoft: dark ? Qt.rgba(1, 1, 1, 0.06) : Qt.rgba(1, 1, 1, 0.65)

    // Elevation and light. Light mode carries depth with soft grey shadows and
    // paper-white cards; dark keeps black depth with thin inset highlights.
    readonly property color shadowColor: dark ? Qt.rgba(0, 0, 0, 0.58) : Qt.rgba(0.07, 0.08, 0.13, 0.16)
    readonly property color shadowSoft: dark ? Qt.rgba(0, 0, 0, 0.42) : Qt.rgba(0.07, 0.08, 0.13, 0.11)
    readonly property color shadowGlow: Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.26 : 0.18)
    readonly property color sheenTop: dark ? Qt.rgba(1, 1, 1, 0.12) : Qt.rgba(1, 1, 1, 0.92)
    readonly property color sheenTint: dark ? Qt.rgba(1, 1, 1, 0.045) : Qt.rgba(1, 1, 1, 0.55)
    readonly property color barShadow: dark ? Qt.rgba(0, 0, 0, 0.46) : Qt.rgba(0.07, 0.08, 0.13, 0.12)
    readonly property color navPill: dark ? Qt.rgba(accent.r, accent.g, accent.b, 0.16) : "#fdfdfe"
    readonly property color navPillBorder: dark ? navActiveBorder : glassBorderStrong
    readonly property color heroTop: dark ? "#18181b" : "#ffffff"
    readonly property color heroBottom: dark ? "#0a0a0c" : "#f0f2f8"
    readonly property color cardTop: dark ? Qt.rgba(1, 1, 1, 0.055) : Qt.rgba(1, 1, 1, 0.92)
    readonly property color cardBottom: dark ? Qt.rgba(1, 1, 1, 0.025) : Qt.rgba(0.97, 0.98, 1.0, 0.86)
    // Frosted settings glass: tint over the blurred live backdrop.
    readonly property color glassPaneTop: dark ? Qt.rgba(0.085, 0.085, 0.10, 0.62) : Qt.rgba(1, 1, 1, 0.66)
    readonly property color glassPaneBottom: dark ? Qt.rgba(0.045, 0.045, 0.056, 0.54) : Qt.rgba(0.97, 0.98, 1.0, 0.56)
    readonly property color glassInset: dark ? Qt.rgba(0.02, 0.02, 0.026, 0.44) : Qt.rgba(1, 1, 1, 0.52)
    readonly property color glassInsetBorder: dark ? Qt.rgba(1, 1, 1, 0.07) : Qt.rgba(0, 0, 0, 0.06)
    // 4.6.2 backdrop scrims for Now Playing (radial center/edge + vertical wash).
    readonly property color npScrimCenter: dark ? Qt.rgba(0.055, 0.055, 0.063, 0.44) : Qt.rgba(0.973, 0.976, 0.988, 0.68)
    readonly property color npScrimEdge: dark ? Qt.rgba(0.039, 0.039, 0.047, 0.84) : Qt.rgba(0.957, 0.965, 0.980, 0.92)
    readonly property color npScrimTop: dark ? Qt.rgba(0.031, 0.031, 0.039, 0.56) : Qt.rgba(0.980, 0.984, 0.992, 0.76)
    readonly property color npScrimMid: dark ? Qt.rgba(0.031, 0.031, 0.039, 0.30) : Qt.rgba(0.973, 0.976, 0.988, 0.50)
    readonly property color npScrimBot: dark ? Qt.rgba(0.031, 0.031, 0.039, 0.78) : Qt.rgba(0.961, 0.969, 0.984, 0.90)

    readonly property color border: dark ? Qt.rgba(1, 1, 1, 0.075) : Qt.rgba(0, 0, 0, 0.08)
    readonly property color borderStrong: dark ? Qt.rgba(1, 1, 1, 0.14) : Qt.rgba(0, 0, 0, 0.15)
    readonly property color hover: dark ? Qt.rgba(1, 1, 1, 0.055) : Qt.rgba(0, 0, 0, 0.045)
    readonly property color active: dark ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(0, 0, 0, 0.085)
    readonly property color ink: accent
    readonly property color navActive: Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.14 : 0.10)
    readonly property color navActiveBorder: Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.24 : 0.18)
    readonly property color railTop: glassRailTop
    readonly property color railBottom: glassRailBottom
    readonly property color searchBg: glassInput
    readonly property color footerBg: glassBar
    readonly property color cardBg: glassCard
    readonly property color coverBg: dark ? "#141416" : "#e5e7ef"
    readonly property color love: dark ? "#fb7185" : "#be123c"
    readonly property color success: dark ? "#34d399" : "#047857"
    readonly property color warning: dark ? "#fbbf24" : "#854d0e"
    readonly property color danger: dark ? "#f87171" : "#b91c1c"
    readonly property color scrim: Qt.rgba(0, 0, 0, dark ? 0.68 : 0.28)

    property bool motion: true
    readonly property int durPress: motion ? 90 : 0
    readonly property int durFast: motion ? 150 : 0
    readonly property int durMed: motion ? 220 : 0
    readonly property int durSlow: motion ? 300 : 0

    readonly property int radiusSm: 8
    readonly property int radiusMd: 12
    readonly property int radiusLg: 16
    readonly property int radiusXl: 20
    readonly property int coverRadius: 12

    readonly property string font: "Segoe UI Variable Text"
    readonly property string display: "Segoe UI Variable Display"
    readonly property string editorial: "Georgia"
    readonly property string mono: "Cascadia Mono"

    readonly property int titlebarHeight: 34
    readonly property int sidebarWidth: 220
    readonly property int footerHeight: 88
    readonly property int pagePadding: 30
}
