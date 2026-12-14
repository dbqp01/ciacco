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
