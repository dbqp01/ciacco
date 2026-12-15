import QtQuick
import QtQuick.Shapes
import Ciacco.Desktop

// The rounded triangle is split across two overlapping contours. The same
// two contours straighten into the pause bars without a crossfade or a swap.
Item {
    id: root

    property bool playing: false
    property color color: Theme.accentText
    property real size: 18
    readonly property bool animateTransition: Theme.motion && visible
    property real morphProgress: 0
    property bool ready: false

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

        ShapePath {
            strokeWidth: -1
            fillColor: root.color
            PathSvg {
                path: root.outline([[7.5, 3.8], [14.1, 7.7], [14.1, 16.3], [7.5, 20.2]],
                                   [[6, 3], [11, 3], [11, 21], [6, 21]], root.morphProgress)
            }
        }
        ShapePath {
            strokeWidth: -1
            fillColor: root.color
            PathSvg {
                path: root.outline([[12.6, 7.0], [21.0, 11.8], [21.0, 12.2], [12.6, 17.0]],
                                   [[13, 3], [18, 3], [18, 21], [13, 21]], root.morphProgress)
            }
        }
    }
}
