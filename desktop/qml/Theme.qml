pragma Singleton
import QtQuick

QtObject {
    id: theme

    // Standalone qmltestrunner has no desktop shell. In the app, the
    // validated, profile-scoped property stays live for every icon.
    readonly property string iconFamily: typeof shell === "undefined" ? "line" : shell.iconFamily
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
    readonly property color muted: dark ? "#7c7d87" : "#6b6c75"
    readonly property color faint: muted
    readonly property color accent: accentColor
    // Solid roles must remain legible even when the artwork changes the accent.
    readonly property color accentText: readableInk(accent)
    readonly property color focusRing: dark ? "#f5f5f7" : "#20222b"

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
    // Interaction feedback is separate from playback, lyrics and ambient art.
    // Store already folds reducedMotion and liteMode into motion.
    readonly property bool controlMotion: motion && Application.styleHints.accessibility?.motionPreference !== Qt.ReducedMotion
    readonly property int controlFade: controlMotion ? 120 : 0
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
