import QtQuick
import Ciacco.Desktop

// A drag changes only the visible preview unless this is a live control (volume).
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
    property bool continuous: false
    property real stepFraction: 0.02
    property var interactionKey: null

    signal seeked(real fraction)

    implicitHeight: 20
    activeFocusOnTab: enabled
    Accessible.role: Accessible.Slider
    Accessible.name: qsTr("Posición")
    Accessible.onIncreaseAction: root.requestSeek(root.clamped + root.stepFraction)
    Accessible.onDecreaseAction: root.requestSeek(root.clamped - root.stepFraction)

    property bool focusOnClick: true
    property bool pointerFocus: false
    readonly property bool showKeyFocus: activeFocus && !pointerFocus
    readonly property bool hovering: pointer.containsMouse
    readonly property real hoverFraction: pointer.containsMouse ? pointerFraction(pointer.mouseX) : displayFraction
    readonly property real clamped: clamp(value)
    readonly property real displayFraction: dragging ? previewFraction : clamped
    readonly property bool highlighted: pointer.containsMouse || dragging || showKeyFocus
    readonly property bool drawable: visible && Window.window !== null
                                         && Window.window.visible && Window.window.active
                                         && Window.window.visibility !== Window.Minimized
    readonly property bool canWave: wavy && Theme.motion && drawable
    // A paused player and digital silence show a stationary, legible rule.
    readonly property bool waveActive: canWave && playing && level > 0.001
    readonly property bool paintWave: canWave && smoothAmp >= 0.08
    readonly property real lineWidth: highlighted ? trackThickness + 1 : trackThickness
    readonly property real pad: Math.max(2, Math.ceil((lineWidth + 1.2) / 2))
    readonly property real run: Math.max(0, width - 2 * pad)
    readonly property real thumbX: pad + run * displayFraction
    readonly property real thumbRadius: dragging ? 5.4 : (highlighted ? 4.4 : 3.2)

    property bool dragging: false
    property real previewFraction: 0
    property real lastContinuousFraction: -1
    property real phase: 0
    property real smoothAmp: 0
    property real smoothLevel: 0

    function clamp(fraction) {
        return Number.isFinite(fraction) ? Math.max(0, Math.min(1, fraction)) : 0;
    }

    function requestSeek(fraction) {
        if (enabled && Number.isFinite(fraction)) {
            seeked(clamp(fraction));
        }
    }

    function pointerFraction(x) {
        return clamp(x / Math.max(1, width));
    }

    function setPreview(x) {
        previewFraction = pointerFraction(x);
        if (continuous && previewFraction !== lastContinuousFraction) {
            lastContinuousFraction = previewFraction;
            requestSeek(previewFraction);
        }
    }

    onActiveFocusChanged: if (!activeFocus) pointerFocus = false
    onInteractionKeyChanged: dragging = false
    onEnabledChanged: if (!enabled) dragging = false
    onDrawableChanged: if (!drawable) dragging = false
    onCanWaveChanged: {
        if (!canWave) {
            smoothAmp = 0;
            smoothLevel = 0;
        }
    }

    function redrawWave() {
        if (paintWave) waveCanvas.requestPaint();
    }

    onDisplayFractionChanged: redrawWave()
    onHighlightedChanged: redrawWave()
    onFillColorChanged: redrawWave()
    onWidthChanged: redrawWave()
    onHeightChanged: redrawWave()

    Timer {
        objectName: "seekWaveClock"
        interval: 40
        repeat: true
        running: root.canWave && (root.waveActive || root.smoothAmp >= 0.08)
        onTriggered: {
            const raw = root.waveActive ? root.clamp(root.level * 2.2) : 0;
            root.smoothLevel += (raw - root.smoothLevel) * (raw > root.smoothLevel ? 0.34 : 0.14);
            const targetAmp = root.waveActive ? (1.5 + root.smoothLevel * 3.2) : 0;
            root.smoothAmp += (targetAmp - root.smoothAmp) * 0.24;
            if (!root.waveActive && root.smoothAmp < 0.08) {
                root.smoothAmp = 0;
                root.smoothLevel = 0;
            }
            root.phase += 0.040 * (4.6 + root.smoothLevel * 2.4);
            root.redrawWave();
        }
    }

    Rectangle {
        x: root.pad - height / 2
        anchors.verticalCenter: parent.verticalCenter
        width: root.run + height
        height: root.lineWidth
        radius: height / 2
        color: root.trackColor
    }

    Rectangle {
        x: root.pad - height / 2
        anchors.verticalCenter: parent.verticalCenter
        width: root.run * root.displayFraction + height
        height: root.lineWidth
        radius: height / 2
        color: root.enabled ? root.fillColor : Theme.faint
        visible: root.displayFraction > 0 && !root.paintWave
    }

    Canvas {
        id: waveCanvas
        anchors.fill: parent
        visible: root.paintWave
        antialiasing: true
        renderStrategy: Canvas.Cooperative
        onVisibleChanged: if (visible) requestPaint()

        onPaint: {
            const ctx = getContext("2d");
            ctx.reset();
            if (width <= 0 || height <= 0 || !root.paintWave || root.displayFraction <= 0) return;

            const midY = height / 2;
            const wavelength = 24;
            const span = root.run * root.displayFraction;
            const stride = Math.max(4, span / 96);
            ctx.beginPath();
            ctx.lineWidth = root.lineWidth + 0.4;
            ctx.lineCap = "round";
            ctx.strokeStyle = root.enabled ? root.fillColor : Theme.faint;
            ctx.moveTo(root.pad, midY);
            for (let x = stride; x < span; x += stride) {
                const taper = Math.min(1, Math.min(x, span - x) / 14);
                const ripple = 1 + 0.20 * root.smoothLevel * Math.sin(x / (wavelength * 2.2) * Math.PI * 2 - root.phase * 1.55);
                const dy = Math.sin(x / wavelength * Math.PI * 2 - root.phase) * root.smoothAmp * taper * ripple;
                ctx.lineTo(root.pad + x, midY + dy);
            }
            ctx.lineTo(root.pad + span, midY);
            ctx.stroke();
        }
    }

    Rectangle {
        width: 2 * root.thumbRadius + 6
        height: width
        radius: width / 2
        x: root.thumbX - width / 2
        anchors.verticalCenter: parent.verticalCenter
        color: root.fillColor
        opacity: 0.24
        visible: root.enabled && root.highlighted
        scale: root.dragging ? 1.15 : (root.highlighted ? 1.0 : 0.7)
        Behavior on scale { NumberAnimation { duration: Theme.motion ? Theme.durFast : 0; easing.type: Easing.OutBack } }
    }

    Rectangle {
        width: 2 * root.thumbRadius
        height: width
        radius: width / 2
        x: Math.max(1, Math.min(root.width - width - 1, root.thumbX - width / 2))
        anchors.verticalCenter: parent.verticalCenter
        color: root.fillColor
        visible: root.enabled && (root.highlighted || (root.alwaysShowThumb && root.displayFraction > 0))
        scale: root.dragging ? 1.12 : (root.highlighted ? 1.05 : 1.0)
        Behavior on scale { NumberAnimation { duration: Theme.motion ? Theme.durFast : 0; easing.type: Easing.OutBack } }
    }

    Rectangle {
        width: 2 * root.thumbRadius + 8
        height: width
        radius: width / 2
        x: Math.max(0, Math.min(root.width - width, root.thumbX - width / 2))
        anchors.verticalCenter: parent.verticalCenter
        color: "transparent"
        border.width: 1.5
        border.color: root.fillColor
        opacity: 0.72
        visible: root.enabled && root.showKeyFocus
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        preventStealing: true

        onPressed: function (mouse) {
            root.pointerFocus = true;
            if (root.focusOnClick) root.forceActiveFocus(Qt.MouseFocusReason);
            root.lastContinuousFraction = -1;
            root.dragging = true;
            root.setPreview(mouse.x);
        }
        onPositionChanged: function (mouse) {
            if (pressed && root.dragging) root.setPreview(mouse.x);
        }
        onReleased: function (mouse) {
            if (!root.dragging) return;
            root.setPreview(mouse.x);
            root.dragging = false;
            if (!root.continuous) root.requestSeek(root.previewFraction);
        }
        onCanceled: root.dragging = false
    }

    Keys.onPressed: function (event) {
        if (!root.enabled) return;
        if (event.key === Qt.Key_Right || event.key === Qt.Key_Up) {
            root.pointerFocus = false;
            root.requestSeek(root.clamped + root.stepFraction);
        } else if (event.key === Qt.Key_Left || event.key === Qt.Key_Down) {
            root.pointerFocus = false;
            root.requestSeek(root.clamped - root.stepFraction);
        } else if (event.key === Qt.Key_Home) {
            root.pointerFocus = false;
            root.requestSeek(0);
        } else if (event.key === Qt.Key_End) {
            root.pointerFocus = false;
            root.requestSeek(1);
        } else {
            return;
        }
        event.accepted = true;
    }
}
