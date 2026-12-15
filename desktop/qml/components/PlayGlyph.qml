import QtQuick
import QtQuick.Shapes
import "GlyphScore.js" as GlyphScore
import Ciacco.Desktop

// The rounded triangle is split across two overlapping contours. The same
// two contours straighten into the pause bars without a crossfade or a swap.
Item {
    id: root

    property bool playing: false
    property bool hovered: false
    property bool pressed: false
    property color color: Theme.accentText
    property real size: 18
    readonly property bool animateTransition: Theme.motion && visible
    property real morphProgress: 0
    property bool ready: false

    readonly property alias gesture: score
    ButtonGesture {
        id: score
        hovered: root.hovered
        held: root.pressed
    }

    width: size
    height: size

    Component.onCompleted: {
        morphProgress = playing ? 1 : 0;
        ready = true;
    }

    onPlayingChanged: {
        if (!ready) return;
        morph.stop();
        if (animateTransition) {
            morph.to = playing ? 1 : 0;
            if (morphProgress !== morph.to) morph.start();
        } else {
            morphProgress = playing ? 1 : 0;
        }
    }
    onAnimateTransitionChanged: if (ready && !animateTransition) {
        morph.stop();
        morphProgress = playing ? 1 : 0;
    }

    NumberAnimation {
        id: morph
        objectName: "playGlyphMorph"
        target: root
        property: "morphProgress"
        duration: 205
        easing.type: Easing.InOutCubic
    }

    function midpoint(a, b, t) {
        return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    }

    function outline(from, to, progress) {
        const corners = from.map((p, i) => midpoint(p, to[i], progress));
        function pair(p) { return p[0] + " " + p[1]; }
        function at(i) { return corners[(i + corners.length) % corners.length]; }
        function near(i, j) {
            const a = at(i);
            const b = at(j);
            const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
            return midpoint(a, b, Math.min(.29, (0.75 + progress * .4) / Math.max(.1, length)));
        }
        let path = "M" + pair(near(0, -1));
        for (let i = 0; i < corners.length; ++i)
            path += "L" + pair(near(i, i - 1)) + "Q" + pair(at(i)) + " " + pair(near(i, i + 1));
        return path + "Z";
    }

    Shape {
        anchors.centerIn: parent
        width: 24
        height: 24
        scale: root.size / 24
        preferredRendererType: Shape.CurveRenderer

        id: mark
        objectName: "transportMark"

        // All motion stays inside the existing button. The triangle winds
        // up and dashes forward. Each pause bar hops over its own footprint;
        // pressing seats both together. Only playing can change the symbol.
        readonly property bool inviting: score.running && score.action === "hover"
        readonly property real flight: inviting ? (1 - root.morphProgress) * GlyphScore.takeoff(score.phase) : 0
        readonly property real wake: Math.max(0, flight / 5.5)
        readonly property real leftHop: inviting ? GlyphScore.hop(score.phase, 0) : 0
        readonly property real rightHop: inviting ? GlyphScore.hop(score.phase, .38) : 0
        readonly property real leftTop: 3 - 5 * leftHop + 6 * score.press
        readonly property real rightTop: 3 - 5 * rightHop + 6 * score.press
        readonly property real leftFoot: 21 - 6.5 * leftHop
        readonly property real rightFoot: 21 - 6.5 * rightHop
        transform: Translate {
            x: (mark.flight - 3 * score.press * (1 - root.morphProgress)) * root.size / 24
        }
        ShapePath {
            strokeWidth: 2.05
            strokeColor: Qt.rgba(root.color.r, root.color.g, root.color.b, mark.wake)
            capStyle: ShapePath.RoundCap
            fillColor: "transparent"
            PathSvg {
                path: "M" + (4 - 7*mark.wake) + " 8H4M" + (4 - 11*mark.wake)
                    + " 12H4M" + (4 - 7*mark.wake) + " 16H4"
            }
        }
        ShapePath {
            strokeWidth: 1.8
            strokeColor: Qt.rgba(root.color.r, root.color.g, root.color.b,
                                .75 * Math.max(0, mark.leftHop) * root.morphProgress)
            capStyle: ShapePath.RoundCap
            PathSvg { path: "M6.5 21.5H10.5" }
        }
        ShapePath {
            strokeWidth: 1.8
            strokeColor: Qt.rgba(root.color.r, root.color.g, root.color.b,
                                .75 * Math.max(0, mark.rightHop) * root.morphProgress)
            capStyle: ShapePath.RoundCap
            PathSvg { path: "M13.5 21.5H17.5" }
        }

        ShapePath {
            strokeWidth: -1
            fillColor: root.color
            PathSvg {
                path: root.outline([[7.5, 3.8], [14.1, 7.7], [14.1, 16.3], [7.5, 20.2]],
                                   [[6, mark.leftTop], [11, mark.leftTop],
                                    [11, mark.leftFoot], [6, mark.leftFoot]], root.morphProgress)
            }
        }
        ShapePath {
            strokeWidth: -1
            fillColor: root.color
            PathSvg {
                path: root.outline([[12.6, 7.0], [21.0, 11.8], [21.0, 12.2], [12.6, 17.0]],
                                   [[13, mark.rightTop], [18, mark.rightTop],
                                    [18, mark.rightFoot], [13, mark.rightFoot]], root.morphProgress)
            }
        }
    }
}
