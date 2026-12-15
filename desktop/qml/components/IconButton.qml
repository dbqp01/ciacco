import QtQuick
import QtQuick.Controls
import QtQuick.Shapes
import Ciacco.Desktop

Item {
    id: root

    // A virtual delegate increments this only when its identity changes.
    property int gestureRevision: 0
    property string icon: "play"
    // Two opt-in dock controls share the same short state path:
    // hover anticipation → pointer pressure → confirmed local consequence.
    property string microGesture: "" // "sleep" | "queue"
    property bool surfaceOpen: false
    property bool pointerActivation: false
    readonly property real openEcho: microEngine.item?.echo ?? 0
    readonly property real microPhase: microEngine.item?.phase ?? 1
    readonly property real microBlend: microEngine.item?.strength ?? 0
    readonly property bool microBusy: microEngine.item?.busy ?? false
    readonly property real liftoff: microGesture === "sleep"
        ? softPulse(microPhase, 0.13, 0.40, 0.83) * microBlend : 0
    readonly property real windup: microGesture === "sleep"
        ? softPulse(microPhase, 0, 0.11, 0.23) * microBlend : 0
    function softPulse(t, start, crest, end) {
        if (t <= start || t >= end) return 0;
        if (t < crest) return 1 - Math.pow((crest - t) / (crest - start), 2);
        const tail = (end - t) / (end - crest);
        return tail * tail * (3 - 2 * tail);
    }
    function confirmSurfaceOpened() {
        if (surfaceOpen && pointerActivation && Theme.controlMotion)
            microEngine.item?.confirm();
    }
    onSurfaceOpenChanged: if (!surfaceOpen) microEngine.item?.clearEcho()
    onMicroGestureChanged: microEngine.item?.reset()
    // Virtualized track rows also use IconButton. Do not allocate their
    // decorative timelines, painted particles or popup marker.
    Loader {
        id: microEngine
        active: root.microGesture.length > 0
        sourceComponent: Item {
            id: engine
            property real phase: 1
            property real strength: 0
            property real echo: 0
            readonly property bool busy: phaseClock.running || fadeClock.running || echoFall.running
            function reset() {
                phaseClock.stop();
                fadeClock.stop();
                phase = 1;
                strength = 0;
                clearEcho();
            }
            function clearEcho() { echoFall.stop(); echo = 0; }
            function confirm() { echoFall.stop(); echo = 1; echoFall.start(); }
            function veil(value, ms) {
                fadeClock.stop();
                if (Math.abs(strength - value) < 0.001) return;
                fadeClock.duration = ms;
                fadeClock.to = value;
                fadeClock.start();
            }
            function flirt() {
                if (phaseClock.running && phase < 0.88) {
                    // Re-enter into the current pose, avoiding a visible jump.
                    veil(1, 45);
                    return;
                }
                fadeClock.stop();
                strength = 1;
                phaseClock.restart();
            }
            function leave(ms) { if (phaseClock.running) veil(0, ms); }
            NumberAnimation {
                id: phaseClock
                target: engine; property: "phase"; from: 0; to: 1
                duration: root.microGesture === "queue" ? 230 : 270
                onFinished: { fadeClock.stop(); engine.strength = 0; }
            }
            NumberAnimation {
                id: fadeClock
                target: engine; property: "strength"; to: 0
                easing.type: Easing.OutCubic; duration: 75
                onFinished: if (engine.strength < 0.001) {
                    phaseClock.stop();
                    engine.phase = 1;
                }
            }
            NumberAnimation {
                id: echoFall
                target: engine; property: "echo"; to: 0; duration: 190
                easing.type: Easing.OutCubic
            }
        }
    }

    property string tooltip: ""
    property bool active: false
    property string activeStyle: "pill" // "pill" | "underline"
    property bool circular: false
    property bool filledIcon: false
    property real buttonSize: 32
    property real iconSize: 18
    property real iconStrokeWidth: 2.15
    property color baseColor: Theme.textSecondary
    // The dock can override these (e.g. a rotated arrow). A repeated symbol
    // elsewhere, such as Next on the floating player, keeps its vocabulary.
    property string motion: {
        switch (icon) {
        case "prev": case "arrow-left": case "chevron-left": return "nudge-left";
        case "next": case "chevron-right": return "nudge-right";
        case "volume-low": case "volume-mute": return "volume";
        case "repeat-one": return "repeat";
        case "settings": case "refresh": case "sync": return "turn";
        case "heart": case "shuffle": case "repeat": case "timer":
        case "eq": case "queue": case "moon": case "volume":
        case "more": case "plus": case "chevron-down": return icon;
        default: return "pop";
        }
    }

    signal clicked()

    implicitWidth: buttonSize
    implicitHeight: buttonSize
    activeFocusOnTab: true
    // Only the painted plate and glyph move. Keep the full target, focus
    // outline, and popup anchor still, including while the button is down.
    property real hoverAmount: press.available && pointer.containsMouse ? 1 : 0
    Behavior on hoverAmount { enabled: press.available; NumberAnimation { duration: 120; easing.type: Easing.OutQuart } }
    readonly property real visualScale: press.scaleFor(0.92, 1 + 0.04 * hoverAmount)
    opacity: enabled ? 1 : 0.38
    Accessible.role: Accessible.Button
    Accessible.name: tooltip.length > 0 ? tooltip : icon
    Accessible.onPressAction: root.triggerAction()

    function triggerAction() {
        if (!root.enabled) return;
        playMotion();
        root.clicked();
    }

    ControlPress {
        id: press
        control: root
        held: pointer.pressed && pointer.containsMouse
        onAvailableChanged: if (!available && impulse) root.cancelMotion()
    }

    function cancelMotion() {
        microEngine.item?.reset();
        press.reset();
        impulse.stop();
        impulse.phase = 1;
    }

    function playMotion() {
        if (!press.available) return;
        if (microGesture.length) {
            if (pointerActivation) press.tap();
            return;
        }
        press.tap();
        impulse.burst = motion === "heart" && !filledIcon;
        impulse.restart();
    }

    // One finite impulse instead of instantiating every possible animation
    // graph in every delegate. No clock, input handler or timer runs at rest.
    NumberAnimation {
        id: impulse
        property real phase: 1
        property bool burst: false
        readonly property real pulse: 4 * phase * (1 - phase)
        readonly property real swing: pulse * (1 - 2 * phase)
        target: impulse
        property: "phase"
        from: 0
        to: 1
        duration: root.motion === "heart" ? 260 : root.motion === "pop" ? 160 : 210
    }

    Rectangle {
        anchors.fill: parent
        scale: root.visualScale
        radius: root.circular ? width / 2 : Theme.radiusSm
        color: (root.active && root.activeStyle === "pill")
               ? Theme.accentSoft
               : root.surfaceOpen ? Theme.glassCardHover
                                  : (pointer.containsMouse ? Theme.glassCardHover : "transparent")
        border.width: root.activeFocus ? 2 : ((root.active && root.activeStyle === "pill") || pointer.containsMouse ? 1 : 0)
        border.color: root.activeFocus
                      ? Theme.focusRing
                      : ((root.active && root.activeStyle === "pill") ? Theme.navActiveBorder
                                                                     : (pointer.containsMouse ? Theme.glassBorder : "transparent"))

        Behavior on color {
            ColorAnimation { duration: Theme.controlFade }
        }
    }

    // Expanding burst ring for heart-love feedback
    Rectangle {
        id: heartBurst
        anchors.centerIn: parent
        width: root.iconSize
        height: root.iconSize
        radius: width / 2
        color: "transparent"
        border.width: 1.5
        border.color: Theme.love
        opacity: impulse.burst && impulse.running ? 0.6 * (1 - impulse.phase) : 0
        scale: 0.75 + impulse.phase
        visible: opacity > 0.01
    }

    Item {
        id: iconWrap
        width: root.iconSize
        height: root.iconSize
        readonly property real pulse: impulse.pulse
        // Preserve the pixel-aligned resting position for odd-sized glyphs.
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: root.motion === "nudge-left" ? -3 * pulse
            : root.motion === "nudge-right" ? 3 * pulse : root.motion === "volume" ? 4 * impulse.swing : 0
        anchors.verticalCenterOffset: root.motion === "queue" ? -2.5 * pulse
            : root.motion === "chevron-down" ? 2.5 * pulse : root.motion === "more" ? -1.5 * pulse : 0
        transform: [
            Translate { y: 1.6 * root.windup - 4.1 * root.liftoff },
            Scale {
                origin.x: iconWrap.width / 2; origin.y: iconWrap.height * 0.73
                xScale: 1 + 0.16 * root.windup - 0.07 * root.liftoff
                yScale: 1 - 0.19 * root.windup + 0.12 * root.liftoff
            },
            Scale {
                origin.x: iconWrap.width / 2; origin.y: iconWrap.height / 2
                xScale: root.motion === "shuffle" ? 1 - 0.1 * iconWrap.pulse : 1
                yScale: root.motion === "eq" ? 1 - 0.44 * impulse.swing : 1
            }
        ]
        rotation: {
            if (root.microGesture === "sleep")
                return -9 * root.liftoff + 4 * root.windup;
            switch (root.motion) {
            case "shuffle": return -22 * impulse.swing;
            case "repeat": return 30 * pulse;
            case "timer": return -32 * impulse.swing;
            case "moon": return -15 * pulse;
            case "turn": return 18 * pulse;
            case "plus": return 12 * pulse;
            default: return 0;
            }
        }
        scale: root.visualScale * (1 + (root.motion === "heart" ? 0.20
            : root.motion === "plus" ? 0.11 : root.motion === "pop" ? 0.06 : 0) * pulse)
        Loader {
            id: queueLines
            active: root.microGesture === "queue"
            anchors.fill: parent
            sourceComponent: Item {
                // Segment the actual selected family. Preserve Contorno,
                // Sólido and Dúo instead of replacing them with generic lines.
                visible: root.microPhase < 1 && root.microBlend > 0.01
                Repeater {
                    model: 3
                    Item {
                        id: rung
                        required property int index
                        readonly property real kick: root.softPulse(root.microPhase, index * 0.10,
                                                                     0.25 + index * 0.10, 0.75 + index * 0.10) * root.microBlend
                        y: index * height
                        width: parent.width; height: parent.height / 3
                        clip: true
                        transform: Translate { x: (rung.index % 2 ? -1 : 1) * 3.0 * rung.kick; y: -1.65 * rung.kick }
                        AppIcon {
                            y: -rung.y
                            width: root.iconSize; height: root.iconSize
                            name: root.icon
                            filled: root.filledIcon
                            strokeWidth: root.iconStrokeWidth
                            color: root.active ? Theme.accent : Theme.text
                        }
                    }
                }
            }
        }
        AppIcon {
            visible: !queueLines.item?.visible
            anchors.fill: parent
            name: root.icon
            filled: root.filledIcon
            strokeWidth: root.iconStrokeWidth
            color: root.active ? Theme.accent : (pointer.containsMouse ? Theme.text : root.baseColor)
            Behavior on color { ColorAnimation { duration: Theme.controlFade } }
        }
    }

    Loader {
        // Static vector paint: the only changing properties are transforms
        // and opacity. These marks draw no input area and play no audio.
        active: root.microGesture === "sleep"
        anchors.centerIn: parent
        width: root.iconSize; height: width
        sourceComponent: Item {
            visible: root.microPhase < 1 && root.microBlend > 0.01
            Repeater {
                model: 3
                Shape {
                    id: accent
                    required property int index
                    readonly property real onset: 0.22 + index * 0.048
                    readonly property real flight: Math.max(0, Math.min(1, (root.microPhase - onset) / 0.55))
                    readonly property real go: 1 - Math.pow(1 - flight, 2)
                    width: 7; height: 9
                    x: parent.width / 2 + ([8, -8, 4][index] - width / 2)
                    y: parent.height / 2 + ([-7,-8,-10][index] - height / 2)
                    opacity: root.microBlend * Math.min(1, 8 * flight) * (1 - flight * flight)
                    rotation: [42,-47,-16][index] + 18 * go * (index === 1 ? -1 : 1)
                    scale: (index === 2 ? 0.65 : 0.88) + 0.14 * go
                    transform: Translate {
                        x: [4.5,-4.5,2][accent.index] * accent.go
                        y: [-5.0,-2.5,-5.7][accent.index] * accent.go + 2.5 * accent.flight * accent.flight
                    }
                    ShapePath {
                        strokeWidth: 0
                        strokeColor: "transparent"
                        fillColor: Theme.text
                        PathSvg { path: "M3.3 1.0 C6.5 3.8 6.5 7.1 4.1 7.4 C1.5 7.8 0.8 5.3 3.3 1.0 Z" }
                    }
                }
            }
        }
    }

    // Confirm the actual menu, not an armed timer. The anchor remains
    // legible at rest while the menu is open; only the brief weight changes.
    Loader {
        active: root.surfaceOpen
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 2
        width: 9; height: 1.5
        sourceComponent: Rectangle {
            radius: height / 2
            color: Theme.text
            opacity: 0.45 + 0.55 * root.openEcho
            transform: Scale {
                origin.x: 4.5
                xScale: 1 + 0.67 * root.openEcho
            }
        }
    }

    // Animated accent underline indicator for transport toggles (shuffle / repeat)
    Rectangle {
        id: underlineBar
        visible: root.activeStyle === "underline"
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 2
        width: 12
        height: 2
        radius: 1
        color: Theme.accent
        opacity: root.active ? 1 : 0
        transform: Scale {
            origin.x: underlineBar.width / 2
            origin.y: underlineBar.height / 2
            xScale: root.active ? 1 : 0
            Behavior on xScale { NumberAnimation { duration: Theme.controlFade; easing.type: Easing.OutCubic } }
        }
        Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -2
        radius: root.circular ? width / 2 : Theme.radiusSm + 2
        color: "transparent"
        border.width: 1
        border.color: Theme.focusRing
        visible: root.activeFocus
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        property int pressedRevision: 0
        onEntered: if (press.available && !pressed) microEngine.item?.flirt()
        onExited: microEngine.item?.leave(75)
        onPressed: {
            pressedRevision = root.gestureRevision;
            microEngine.item?.leave(62);
        }
        onClicked: {
            if (pressedRevision !== root.gestureRevision) return;
            root.forceActiveFocus();
            if (!microEngine.active) { root.triggerAction(); return; }
            root.pointerActivation = true;
            try { root.triggerAction(); }
            finally { root.pointerActivation = false; }
        }
    }

    Keys.onShortcutOverride: function (event) {
        if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
    }
    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.triggerAction();
            event.accepted = true;
        }
    }

    ToolTip.visible: pointer.containsMouse && !root.surfaceOpen && tooltip.length > 0
    ToolTip.text: tooltip
    ToolTip.delay: 480
}
