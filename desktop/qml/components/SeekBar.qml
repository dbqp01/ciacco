import QtQuick
import Ciacco.Desktop

// Audio-reactive wavy progress bar ported from v4.6.1 WavyProgressBar.svelte.
// When `wavy` and `playing` are true, draws a live undulating sine wave that
// swells with the audio RMS level and smoothly flattens when paused.
Item {
    id: root

    property real value: 0
    property color trackColor: Theme.active
    property color fillColor: Theme.accent
    property bool wavy: false
    property bool playing: false
    property real level: 0
    property bool alwaysShowThumb: true
    property real trackThickness: 2.2

    signal seeked(real fraction)

    implicitHeight: 20
    activeFocusOnTab: enabled
    Accessible.role: Accessible.Slider
    Accessible.name: qsTr("Posición")
    Accessible.onIncreaseAction: root.seeked(Math.min(1, root.clamped + 0.02))
    Accessible.onDecreaseAction: root.seeked(Math.max(0, root.clamped - 0.02))

    readonly property real clamped: Math.max(0, Math.min(1, value))
    readonly property bool highlighted: pointer.containsMouse || pointer.pressed || activeFocus
    readonly property bool waveActive: wavy && playing && Theme.motion && visible

    property real phase: 0
    property real smoothAmp: 0
    property real smoothLevel: 0

    Timer {
        id: waveTimer
        interval: 24
        repeat: true
        running: root.waveActive || root.smoothAmp > 0.08
        onTriggered: {
            const dt = 0.024;
            const raw = root.waveActive ? Math.max(0, Math.min(1, root.level * 2.2)) : 0;
            root.smoothLevel += (raw - root.smoothLevel) * (raw > root.smoothLevel ? 0.34 : 0.14);
            const targetAmp = root.waveActive ? (1.8 + root.smoothLevel * 3.4) : 0;
            root.smoothAmp += (targetAmp - root.smoothAmp) * 0.22;
            if (!root.waveActive && root.smoothAmp < 0.08) {
                root.smoothAmp = 0;
            }
            root.phase += dt * (4.6 + root.smoothLevel * 2.4);
            waveCanvas.requestPaint();
        }
    }

    onClampedChanged: waveCanvas.requestPaint()
    onHighlightedChanged: waveCanvas.requestPaint()
    onFillColorChanged: waveCanvas.requestPaint()
    onTrackColorChanged: waveCanvas.requestPaint()
    onWidthChanged: waveCanvas.requestPaint()

    Canvas {
        id: waveCanvas
        anchors.fill: parent
        antialiasing: true
        renderStrategy: Canvas.Cooperative

        onPaint: {
            const ctx = getContext("2d");
            ctx.reset();
            const w = width;
            const h = height;
            if (w <= 0 || h <= 0) return;

            const midY = h / 2;
            const lw = root.highlighted ? root.trackThickness + 1.0 : root.trackThickness;
            const pad = Math.max(2, Math.ceil((lw + 1.2) / 2));
            const usableW = Math.max(1, w - pad * 2);
            const px = pad + usableW * root.clamped;

            // Remaining flat rail (full pill behind for clean rounded caps on both ends)
            ctx.beginPath();
            ctx.strokeStyle = root.trackColor;
            ctx.lineWidth = lw;
            ctx.lineCap = "round";
            ctx.moveTo(root.wavy ? px : pad, midY);
            ctx.lineTo(w - pad, midY);
            ctx.stroke();

            // Played segment: wavy when playing, crisp pill line otherwise
            if (px > pad + 0.5) {
                ctx.beginPath();
                ctx.strokeStyle = root.enabled ? root.fillColor : Theme.faint;
                ctx.lineWidth = root.highlighted ? root.trackThickness + 1.0 : (root.wavy ? root.trackThickness + 0.4 : root.trackThickness);
                ctx.lineCap = "round";

                const amp = root.smoothAmp;
                if (amp > 0.15 && (px - pad) > 4) {
                    const wavelength = 24;
                    const rippleLen = wavelength * 2.2;
                    const rippleDepth = 0.2 * root.smoothLevel;
                    for (let x = pad; x <= px; x += 2.5) {
                        const dist = Math.min(x - pad, px - x);
                        const taper = Math.min(1, dist / 14);
                        const env = rippleDepth > 0.01
                                    ? 1 + rippleDepth * Math.sin(((x - pad) / rippleLen) * Math.PI * 2 - root.phase * 1.55)
                                    : 1;
                        const y = midY + Math.sin(((x - pad) / wavelength) * Math.PI * 2 - root.phase) * amp * taper * env;
                        if (x === pad) ctx.moveTo(x, y);
                        else ctx.lineTo(x, y);
                    }
                } else {
                    ctx.moveTo(pad, midY);
                    ctx.lineTo(px, midY);
                }
                ctx.stroke();
            }

            // Thumb with translucent halo on hover/drag
            if (root.enabled && (root.highlighted || (root.alwaysShowThumb && root.clamped > 0))) {
                const r = pointer.pressed ? 5.4 : (root.highlighted ? 4.4 : 3.2);
                const tx = Math.max(r + 1, Math.min(w - r - 1, px));
                if (root.highlighted) {
                    ctx.save();
                    ctx.globalAlpha = 0.24;
                    ctx.beginPath();
                    ctx.fillStyle = root.fillColor;
                    ctx.arc(tx, midY, r + 3.0, 0, Math.PI * 2);
                    ctx.fill();
                    ctx.restore();
                }
                ctx.beginPath();
                ctx.fillStyle = root.fillColor;
                ctx.arc(tx, midY, r, 0, Math.PI * 2);
                ctx.fill();
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.topMargin: 3
        anchors.bottomMargin: 3
        color: "transparent"
        border.width: 1
        border.color: Theme.accentRing
        radius: height / 2
        visible: root.activeFocus
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        preventStealing: true

        function seekAt(px) {
            const fraction = Math.max(0, Math.min(1, px / Math.max(1, root.width)));
            root.seeked(fraction);
        }

        onPressed: function (mouse) {
            root.forceActiveFocus();
            seekAt(mouse.x);
        }
        onPositionChanged: function (mouse) {
            if (pressed) {
                seekAt(mouse.x);
            }
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Right) {
            root.seeked(Math.min(1, root.clamped + 0.02));
            event.accepted = true;
        } else if (event.key === Qt.Key_Left) {
            root.seeked(Math.max(0, root.clamped - 0.02));
            event.accepted = true;
        } else if (event.key === Qt.Key_Home) {
            root.seeked(0);
            event.accepted = true;
        } else if (event.key === Qt.Key_End) {
            root.seeked(1);
            event.accepted = true;
        }
    }
}
