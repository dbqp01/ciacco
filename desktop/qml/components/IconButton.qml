import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

KeyboardTarget {
    id: root

    // A virtual delegate increments this only when its identity changes.
    property int gestureRevision: 0
    property string icon: "play"
    // Dock controls can dress the existing paint without moving this Item
    // or allocating decorative contents in virtualized TrackRow instances.
    readonly property alias pointerInside: pointer.containsMouse
    readonly property alias pointerHeld: pointer.pressed
    readonly property alias canAnimate: press.available
    property bool pointerActivation: false
    property bool nativeClickMotion: true
    property bool surfaceOpen: false
    property bool glyphRestVisible: true
    property real glyphLift: 0
    property real glyphTilt: 0
    property real glyphStretchX: 1
    property real glyphStretchY: 1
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
        press.reset();
        impulse.stop();
        impulse.phase = 1;
    }

    function playMotion() {
        if (!press.available) return;
        if (!root.nativeClickMotion) {
            if (root.pointerActivation) press.tap();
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
               : (pointer.containsMouse || root.surfaceOpen ? Theme.glassCardHover : "transparent")
        border.width: (root.active && root.activeStyle === "pill") || pointer.containsMouse ? 1 : 0
        border.color: root.active && root.activeStyle === "pill" ? Theme.navActiveBorder
                                                                 : (pointer.containsMouse ? Theme.glassBorder : "transparent")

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
        anchors.verticalCenterOffset: root.glyphLift + (root.motion === "queue" ? -2.5 * pulse
            : root.motion === "chevron-down" ? 2.5 * pulse : root.motion === "more" ? -1.5 * pulse : 0)
        rotation: {
            if (root.glyphTilt) return root.glyphTilt;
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
        transform: Scale {
            origin.x: iconWrap.width / 2; origin.y: iconWrap.height / 2
            xScale: root.glyphStretchX * (root.motion === "shuffle" ? 1 - 0.1 * iconWrap.pulse : 1)
            yScale: root.glyphStretchY * (root.motion === "eq" ? 1 - 0.44 * impulse.swing : 1)
        }

        AppIcon {
            visible: root.glyphRestVisible
            anchors.fill: parent
            name: root.icon
            filled: root.filledIcon
            strokeWidth: root.iconStrokeWidth
            color: root.active ? Theme.accent : (pointer.containsMouse ? Theme.text : root.baseColor)
            Behavior on color { ColorAnimation { duration: Theme.controlFade } }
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
        objectName: "keyboardCue"
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.activeStyle === "underline" && root.active ? 6 : 3
        width: Math.min(16, Math.max(6, root.width - 10))
        height: root.focusCueHeight
        radius: height / 2
        color: Theme.focusRing
        visible: root.keyboardFocus
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        property int pressedRevision: 0
        onPressed: pressedRevision = root.gestureRevision
        onClicked: {
            if (pressedRevision !== root.gestureRevision) return;
            root.usePointer();
            if (root.nativeClickMotion) { root.triggerAction(); return; }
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
            root.useKeys();
            root.triggerAction();
            event.accepted = true;
        }
    }

    ToolTip.visible: pointer.containsMouse && !root.surfaceOpen && tooltip.length > 0
    ToolTip.text: tooltip
    ToolTip.delay: 480
}
