import QtQuick
import QtQuick.Shapes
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

        // A forward pickup trails two speed lines. During playback the pause
        // bars answer each other like the L/R meters. Only a confirmed change
        // to playing can morph the icon, never the press itself.
        id: mark
        readonly property real impulse: score.approach * (1 - root.morphProgress)
        readonly property real beat: score.approach * root.morphProgress
        readonly property real forward: impulse * 2.7 - score.press * 1.9
        readonly property real tilt: beat * Math.cos(score.phase * 2 * Math.PI) * 3.8
        readonly property real squeeze: score.press * 2
        transform: Translate { x: mark.forward * root.size / 24 }
        ShapePath {
            strokeWidth: 1.7
            strokeColor: Qt.rgba(root.color.r, root.color.g, root.color.b, mark.impulse)
            capStyle: ShapePath.RoundCap
            fillColor: "transparent"
            PathSvg { path: "M" + (4 - 4 * mark.impulse) + " 10H4M" + (4 - 2.8 * mark.impulse) + " 14H4" }
        }

        ShapePath {
            strokeWidth: -1
            fillColor: root.color
            PathSvg {
                path: root.outline([[7.5, 3.8], [14.1, 7.7], [14.1, 16.3], [7.5, 20.2]],
                                   [[6, 3 + mark.tilt + mark.squeeze], [11, 3 + mark.tilt + mark.squeeze],
                                    [11, 21 - mark.squeeze], [6, 21 - mark.squeeze]], root.morphProgress)
            }
        }
        ShapePath {
            strokeWidth: -1
            fillColor: root.color
            PathSvg {
                path: root.outline([[12.6, 7.0], [21.0, 11.8], [21.0, 12.2], [12.6, 17.0]],
                                   [[13, 3 - mark.tilt + mark.squeeze], [18, 3 - mark.tilt + mark.squeeze],
                                    [18, 21 - mark.squeeze], [13, 21 - mark.squeeze]], root.morphProgress)
            }
        }
    }
}
