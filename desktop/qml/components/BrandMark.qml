import QtQuick
import Ciacco.Desktop

// Animated Ciacco vinyl "C" mark ported from v4.6.1 BrandMark.svelte:
// Two concentric open C-arcs + rim gloss + RMS-pulsing center dot.
// Spins like a record while playing and smoothly brakes to upright when paused.
Item {
    id: root

    property bool live: false
    property real level: 0
    property real size: 28
    // Optional scene palette. The normal player keeps its cover-derived ink.
    property var sceneInk: null

    width: size
    height: size

    readonly property bool canAnimate: Theme.motion && visible && Window.window !== null
                                       && Window.window.visible && Window.window.active
                                       && Window.window.visibility !== Window.Minimized
    readonly property real energy: canAnimate && live && Number.isFinite(level)
                                   ? Math.max(0, Math.min(1, level * 2.4)) : 0
    readonly property color outerColor: {
        if (sceneInk) return sceneInk.outer;
        if (!Theme.hasAmbientColor) return Theme.text;
        const base = Theme.ambientColor;
        const h = (base.hsvHue >= 0 ? base.hsvHue : 0.14);
        return Qt.hsla((h + 0.16) % 1.0, 0.42, Theme.dark ? 0.72 : 0.42, 1.0);
    }
    readonly property color innerColor: {
        if (sceneInk) return sceneInk.inner;
        if (!Theme.hasAmbientColor) return Theme.textSecondary;
        const base = Theme.ambientColor;
        const h = (base.hsvHue >= 0 ? base.hsvHue : 0.02);
        return Qt.hsla((h + 0.96) % 1.0, 0.72, Theme.dark ? 0.72 : 0.48, 1.0);
    }
    readonly property color dotColor: sceneInk ? sceneInk.dot : Theme.vividAccent(Theme.accent, Theme.dark)

    property real rotorAngle: 0
    property bool settling: false
    property real clickPulse: 0

    function pulse() {
        if (!canAnimate) return;
        clickPulseAnim.restart();
    }

    onLiveChanged: syncMotion()
    onCanAnimateChanged: syncMotion()

    function syncMotion() {
        markCanvas.requestPaint();
        if (!canAnimate) {
            spinAnim.stop();
            settleAnim.stop();
            rotorAngle = 0;
            settling = false;
            return;
        }
        if (live) {
            settleAnim.stop();
            settling = false;
            spinAnim.sampledAt = Date.now();
            spinAnim.restart();
        } else {
            spinAnim.stop();
            const current = ((rotorAngle % 360) + 360) % 360;
            if (current > 1 && current < 359) {
                settling = true;
                const remaining = 360 - current;
                settleAnim.from = current;
                settleAnim.to = 360;
                settleAnim.duration = Math.min(1400, Math.max(320, Math.round(remaining / 0.12)));
                settleAnim.restart();
            } else {
                rotorAngle = 0;
                settling = false;
            }
        }
    }

    // A 30 Hz accent does not force the whole window to render at 144 Hz.
    Timer {
        id: spinAnim
        objectName: "brandSpinClock"
        interval: 33
        repeat: true
        property double sampledAt: 0
        onTriggered: {
            const now = Date.now();
            const elapsed = Math.max(0, Math.min(100, now - sampledAt));
            sampledAt = now;
            root.rotorAngle = (root.rotorAngle + elapsed * 0.12) % 360;
        }
    }

    NumberAnimation {
        id: settleAnim
        target: root
        property: "rotorAngle"
        easing.type: Easing.OutCubic
        onFinished: {
            root.rotorAngle = 0;
            root.settling = false;
        }
    }

    SequentialAnimation {
        id: clickPulseAnim
        NumberAnimation {
            target: root
            property: "clickPulse"
            to: 1
            duration: 95
            easing.type: Easing.OutQuad
        }
        NumberAnimation {
            target: root
            property: "clickPulse"
            to: 0
            duration: 280
            easing.type: Easing.OutBack
            easing.overshoot: 1.8
        }
    }

    onOuterColorChanged: markCanvas.requestPaint()
    onInnerColorChanged: markCanvas.requestPaint()
    onSettlingChanged: markCanvas.requestPaint()

    Item {
        anchors.fill: parent
        rotation: root.rotorAngle
        transformOrigin: Item.Center
        transform: Scale {
            origin.x: root.width / 2
            origin.y: root.height / 2
            xScale: 1 + root.clickPulse * 0.16
            yScale: xScale
        }

        Canvas {
            id: markCanvas
            anchors.fill: parent
            antialiasing: true
            renderStrategy: Canvas.Cooperative

            onPaint: {
                const ctx = getContext("2d");
                ctx.reset();
                const s = Math.min(width, height);
                if (s <= 0) return;
                const scale = s / 24.0;
                ctx.scale(scale, scale);
                ctx.lineCap = "round";

                // Rim gloss while spinning or winding down
                if (root.live || root.settling) {
                    ctx.beginPath();
                    ctx.strokeStyle = Qt.rgba(1, 1, 1, 0.42);
                    ctx.lineWidth = 1.1;
                    ctx.arc(12, 12, 8.2, Math.PI * 1.11, Math.PI * 1.39, false);
                    ctx.stroke();
                }

                // Outer C arc (open on the right, -45deg to +45deg gap)
                ctx.beginPath();
                ctx.strokeStyle = root.outerColor;
                ctx.lineWidth = 2.6;
                ctx.arc(12, 12, 8.2, Math.PI * 0.25, Math.PI * 1.75, false);
                ctx.stroke();

                // Inner c arc
                ctx.beginPath();
                ctx.strokeStyle = root.innerColor;
                ctx.lineWidth = 2.2;
                ctx.arc(12, 12, 4.6, Math.PI * 0.25, Math.PI * 1.75, false);
                ctx.stroke();
            }
        }
    }

    // Center dot: GPU-composited RMS pulse (never repaints the canvas)
    Rectangle {
        anchors.centerIn: parent
        width: Math.max(4, root.width * 0.20)
        height: width
        radius: width / 2
        color: root.dotColor
        scale: 1 + root.energy * 0.38 + root.clickPulse * 0.24

        Behavior on scale {
            NumberAnimation { duration: root.canAnimate ? Theme.durPress : 0; easing.type: Easing.OutQuad }
        }
        Behavior on color {
            ColorAnimation { duration: Theme.durMed }
        }
    }
}
