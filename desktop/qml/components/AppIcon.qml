import QtQuick
import QtQuick.Shapes
import "GlyphScore.js" as GlyphScore
import "CiaccoGlyphs.js" as Ink
import Ciacco.Desktop

Item {
    id: root

    property string name: "music"
    property color color: Theme.text
    // Only controls that know their backdrop opt in. Keep an explicit
    // foreground (e.g. black on a white play button) untouched otherwise.
    property color surface: "transparent"
    readonly property color ink: surface.a > .99 ? legible(color, surface) : color
    property real strokeWidth: 1.8
    property bool filled: false
    property ButtonGesture gesture: null

    implicitWidth: 20
    implicitHeight: 20

    // Static icons never run a timer or allocate a motion object. Only
    // the hovered / activated button asks the atlas for additional frames.
    readonly property string restPath: iconPath(name)
    readonly property bool moving: gesture?.running ?? false
    readonly property string pathData: moving ? Ink.draw(name, gesture) : restPath
    readonly property real opticalStroke: name === "timer" ? strokeWidth
        : Math.max(strokeWidth, Math.min(2.35, 29 / Math.max(1, width)))
    readonly property real turnAngle: moving ? GlyphScore.turn(name, gesture) : 0

    Shape {
        width: 24
        height: 24
        anchors.centerIn: parent
        scale: root.width / 24
        rotation: root.turnAngle
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: root.ink
            fillColor: root.filled ? root.ink : "transparent"
            strokeWidth: root.filled ? 0 : root.opticalStroke
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            PathSvg { path: root.pathData }
        }
    }

    function iconPath(icon) { return Ink.rest(icon); }
    function iconNames() { return Object.keys(Ink.families); }
    function iconFamily(icon) { return Ink.has(icon) ? Ink.families[icon] : ""; }
    function iconVersion() { return Ink.version; }

    // Preserve the album hue. Mix towards the readable pole only as much
    // as necessary; never force the entire interface to black and white.
    function legible(requested, backdrop) {
        if (requested.a < .99) return requested;
        const base = Theme.luminance(backdrop);
        function ratio(ink) {
            const l = Theme.luminance(ink);
            return (Math.max(l, base) + .05) / (Math.min(l, base) + .05);
        }
        if (ratio(requested) >= 3) return requested;
        const pole = 1.05 / (base + .05) > (base + .05) / .05 ? 1 : 0;
        let low = 0, high = 1;
        let best = Qt.rgba(pole, pole, pole, 1);
        for (let i = 0; i < 6; ++i) {
            const t = (low + high) / 2;
            const c = Qt.rgba(requested.r + (pole - requested.r) * t,
                              requested.g + (pole - requested.g) * t,
                              requested.b + (pole - requested.b) * t, 1);
            if (ratio(c) >= 3.08) { best = c; high = t; }
            else low = t;
        }
        return best;
    }
}
