import QtQuick

QtObject {
    id: theme

    property bool dark: true
    property bool accentSet: false
    property color accentChoice: "#00000000"

    readonly property color bg: dark ? "#000000" : "#f6f7fb"
    readonly property color side: dark ? "#050505" : "#f1f3f8"
    readonly property color elevated: dark ? "#141414" : "#fdfdfe"
    readonly property color hero: dark ? "#0b0b0b" : "#fdfdfe"
    readonly property color text: dark ? "#f3f3f4" : "#14151a"
    readonly property color textSecondary: dark ? Qt.rgba(1, 1, 1, 0.72) : Qt.rgba(20 / 255, 21 / 255, 26 / 255, 0.68)
    readonly property color muted: dark ? Qt.rgba(1, 1, 1, 0.58) : Qt.rgba(20 / 255, 21 / 255, 26 / 255, 0.48)
    readonly property color accent: accentSet ? accentChoice : (dark ? "#ededed" : "#2563eb")
    readonly property color accentText: "#111114"
    readonly property color accentSoft: dark ? Qt.rgba(72 / 255, 131 / 255, 224 / 255, 0.11) : Qt.rgba(37 / 255, 99 / 255, 235 / 255, 0.085)
    readonly property color accentRing: dark ? Qt.rgba(72 / 255, 131 / 255, 224 / 255, 0.46) : Qt.rgba(37 / 255, 99 / 255, 235 / 255, 0.36)
    readonly property color border: dark ? Qt.rgba(1, 1, 1, 0.06) : Qt.rgba(20 / 255, 21 / 255, 26 / 255, 0.075)
    readonly property color borderStrong: dark ? Qt.rgba(1, 1, 1, 0.13) : Qt.rgba(20 / 255, 21 / 255, 26 / 255, 0.14)
    readonly property color hover: dark ? Qt.rgba(1, 1, 1, 0.048) : Qt.rgba(20 / 255, 21 / 255, 26 / 255, 0.045)
    readonly property color active: dark ? Qt.rgba(1, 1, 1, 0.095) : Qt.rgba(20 / 255, 21 / 255, 26 / 255, 0.085)
    readonly property color navActive: dark ? Qt.rgba(237 / 255, 237 / 255, 237 / 255, 0.16) : "#fdfdfe"
    readonly property color railTop: dark ? Qt.rgba(1, 1, 1, 0.045) : Qt.rgba(252 / 255, 252 / 255, 254 / 255, 0.86)
    readonly property color railBottom: dark ? Qt.rgba(1, 1, 1, 0.018) : Qt.rgba(247 / 255, 248 / 255, 251 / 255, 0.78)
    readonly property color searchBg: dark ? Qt.rgba(1, 1, 1, 0.05) : Qt.rgba(252 / 255, 252 / 255, 254 / 255, 0.9)
    readonly property color footerBg: dark ? Qt.rgba(0, 0, 0, 0.56) : Qt.rgba(252 / 255, 252 / 255, 254 / 255, 0.86)
    readonly property color cardBg: dark ? Qt.rgba(20 / 255, 20 / 255, 20 / 255, 0.84) : Qt.rgba(253 / 255, 253 / 255, 254 / 255, 0.86)
    readonly property color coverBg: dark ? "#121212" : "#e5e8f0"
    readonly property color love: "#f43f5e"
    readonly property color success: "#10b981"

    readonly property int durFast: 110
    readonly property int durMed: 190
    readonly property int durSlow: 320

    readonly property int radiusSm: 4
    readonly property int radiusMd: 8
    readonly property int radiusLg: 12
    readonly property int radiusXl: 16
    readonly property int coverRadius: 10
    readonly property string font: "Segoe UI Variable"
    readonly property string serif: "Palatino Linotype"
    readonly property string mono: "Cascadia Mono"
}
