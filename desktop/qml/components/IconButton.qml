import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    property string icon: "play"
    property string tooltip: ""
    property bool active: false
    property string activeStyle: "pill" // "pill" | "underline"
    property bool circular: false
    property bool filledIcon: false
    property real buttonSize: 32
    property real iconSize: 18
    property real iconStrokeWidth: 2.15
    property color baseColor: Theme.textSecondary
    // Characteristic click motion: "pop" | "heart" | "nudge-left" | "nudge-right" | "shuffle" | "repeat" | "timer" | "eq" | "queue" | "moon" | "volume"
    property string motion: "pop"
    property bool timerMenuOpen: false
    readonly property bool timerCanAnimate: motion === "timer" && Theme.motion && enabled && visible

    signal clicked()

    implicitWidth: buttonSize
    implicitHeight: buttonSize
    activeFocusOnTab: true
    scale: !Theme.motion ? 1 : pointer.pressed ? 0.91 : pointer.containsMouse ? 1.04 : 1
    Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
    opacity: enabled ? 1 : 0.38
    Accessible.role: Accessible.Button
    Accessible.name: tooltip.length > 0 ? tooltip : icon
    Accessible.expanded: motion === "timer" && timerMenuOpen
    Accessible.onPressAction: root.triggerAction()

    function triggerAction() {
        if (!root.enabled) return;
        playMotion();
        root.clicked();
    }

    function playMotion() {
        if (!Theme.motion) return;
        switch (motion) {
        case "heart":
            heartAnim.restart();
            if (!root.filledIcon) {
                heartBurstAnim.restart();
            }
            break;
        case "nudge-left":
            nudgeLeftAnim.restart();
            break;
        case "nudge-right":
            nudgeRightAnim.restart();
            break;
        case "shuffle":
            shuffleAnim.restart();
            break;
        case "repeat":
            repeatAnim.restart();
            break;
        case "timer":
            // React to a menu that actually opened, not just to the trigger.
            break;
        case "eq":
            eqAnim.restart();
            break;
        case "queue":
            queueAnim.restart();
            break;
        case "moon":
            moonAnim.restart();
            break;
        case "volume":
            volumeAnim.restart();
            break;
        default:
            popAnim.restart();
            break;
        }
    }

    function resetTimerMotion() {
        timerOpenAnim.stop();
        timerChoiceAnim.stop();
        iconWrap.rot = 0;
        iconWrap.offsetY = 0;
    }

    function confirmTimerChoice() {
        if (!timerCanAnimate) return;
        resetTimerMotion();
        timerChoiceAnim.start();
    }

    onTimerCanAnimateChanged: if (motion === "timer" && !timerCanAnimate) resetTimerMotion()

    onTimerMenuOpenChanged: {
        if (timerMenuOpen && timerCanAnimate) {
            resetTimerMotion();
            timerOpenAnim.start();
        } else if (timerOpenAnim.running) {
            resetTimerMotion();
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: root.circular ? width / 2 : Theme.radiusSm
        color: (root.active && root.activeStyle === "pill")
               ? Theme.accentSoft
               : (pointer.containsMouse ? Theme.glassCardHover : "transparent")
        border.width: root.activeFocus ? 2 : ((root.active && root.activeStyle === "pill") || pointer.containsMouse ? 1 : 0)
        border.color: root.activeFocus
                      ? Theme.focusRing
                      : ((root.active && root.activeStyle === "pill") ? Theme.navActiveBorder
                                                                     : (pointer.containsMouse ? Theme.glassBorder : "transparent"))

        Behavior on color {
            ColorAnimation { duration: Theme.durFast }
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
        opacity: 0
        scale: 0.7
        visible: opacity > 0.01
    }

    Item {
        id: iconWrap
        objectName: root.motion === "timer" ? "sleepTimerGlyph" : ""
        width: root.iconSize
        height: root.iconSize
        anchors.centerIn: parent
        transformOrigin: Item.Center

        property real offsetX: 0
        property real offsetY: 0
        property real sx: 1
        property real sy: 1
        property real rot: 0

        transform: [
            Translate { x: iconWrap.offsetX; y: iconWrap.offsetY },
            Scale { origin.x: iconWrap.width / 2; origin.y: iconWrap.height / 2; xScale: iconWrap.sx; yScale: iconWrap.sy },
            Rotation { origin.x: iconWrap.width / 2; origin.y: iconWrap.height / 2; angle: iconWrap.rot }
        ]

        AppIcon {
            anchors.fill: parent
            name: root.icon
            filled: root.filledIcon
            strokeWidth: root.iconStrokeWidth
            color: root.active ? Theme.accent : (pointer.containsMouse ? Theme.text : root.baseColor)
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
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
            Behavior on xScale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
        }
        Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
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

    // ----- Characteristic animations -----
    SequentialAnimation {
        id: popAnim
        NumberAnimation { target: iconWrap; property: "sx"; from: 1; to: 1.16; duration: 90; easing.type: Easing.OutQuad }
        NumberAnimation { target: iconWrap; property: "sx"; to: 1; duration: 150; easing.type: Easing.OutBack }
    }

    SequentialAnimation {
        id: heartAnim
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1.34; duration: 110; easing.type: Easing.OutCubic }
            NumberAnimation { target: iconWrap; property: "sy"; to: 1.34; duration: 110; easing.type: Easing.OutCubic }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 0.90; duration: 95; easing.type: Easing.InOutQuad }
            NumberAnimation { target: iconWrap; property: "sy"; to: 0.90; duration: 95; easing.type: Easing.InOutQuad }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1.0; duration: 140; easing.type: Easing.OutBack }
            NumberAnimation { target: iconWrap; property: "sy"; to: 1.0; duration: 140; easing.type: Easing.OutBack }
        }
    }

    ParallelAnimation {
        id: heartBurstAnim
        NumberAnimation { target: heartBurst; property: "scale"; from: 0.7; to: 1.85; duration: 340; easing.type: Easing.OutCubic }
        SequentialAnimation {
            NumberAnimation { target: heartBurst; property: "opacity"; from: 0.85; to: 0.85; duration: 70 }
            NumberAnimation { target: heartBurst; property: "opacity"; to: 0; duration: 270; easing.type: Easing.OutQuad }
        }
    }

    SequentialAnimation {
        id: nudgeLeftAnim
        NumberAnimation { target: iconWrap; property: "offsetX"; from: 0; to: -4.5; duration: 95; easing.type: Easing.OutCubic }
        NumberAnimation { target: iconWrap; property: "offsetX"; to: 1.0; duration: 95; easing.type: Easing.InOutQuad }
        NumberAnimation { target: iconWrap; property: "offsetX"; to: 0; duration: 110; easing.type: Easing.OutQuad }
    }

    SequentialAnimation {
        id: nudgeRightAnim
        NumberAnimation { target: iconWrap; property: "offsetX"; from: 0; to: 4.5; duration: 95; easing.type: Easing.OutCubic }
        NumberAnimation { target: iconWrap; property: "offsetX"; to: -1.0; duration: 95; easing.type: Easing.InOutQuad }
        NumberAnimation { target: iconWrap; property: "offsetX"; to: 0; duration: 110; easing.type: Easing.OutQuad }
    }

    SequentialAnimation {
        id: shuffleAnim
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 0.74; duration: 90; easing.type: Easing.OutQuad }
            NumberAnimation { target: iconWrap; property: "rot"; to: -10; duration: 90; easing.type: Easing.OutQuad }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1.12; duration: 110; easing.type: Easing.OutQuad }
            NumberAnimation { target: iconWrap; property: "rot"; to: 6; duration: 110; easing.type: Easing.OutQuad }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
            NumberAnimation { target: iconWrap; property: "rot"; to: 0; duration: 120; easing.type: Easing.OutCubic }
        }
    }

    SequentialAnimation {
        id: repeatAnim
        NumberAnimation { target: iconWrap; property: "rot"; from: 0; to: 180; duration: 280; easing.type: Easing.OutBack }
        PropertyAction { target: iconWrap; property: "rot"; value: 0 }
    }

    // One upward clock tick makes room for the menu. A choice uses a
    // separate short down/up click; neither substitutes for the active state.
    SequentialAnimation {
        id: timerOpenAnim
        objectName: root.motion === "timer" ? "sleepMenuMotion" : ""
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "rot"; to: -12; duration: 70; easing.type: Easing.OutCubic }
            NumberAnimation { target: iconWrap; property: "offsetY"; to: -1.5; duration: 70; easing.type: Easing.OutCubic }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "rot"; to: 0; duration: 110; easing.type: Easing.OutCubic }
            NumberAnimation { target: iconWrap; property: "offsetY"; to: 0; duration: 110; easing.type: Easing.OutCubic }
        }
    }

    SequentialAnimation {
        id: timerChoiceAnim
        objectName: root.motion === "timer" ? "sleepChoiceMotion" : ""
        NumberAnimation { target: iconWrap; property: "offsetY"; to: 1.6; duration: 55; easing.type: Easing.OutCubic }
        NumberAnimation { target: iconWrap; property: "offsetY"; to: 0; duration: 125; easing.type: Easing.OutCubic }
    }

    SequentialAnimation {
        id: eqAnim
        NumberAnimation { target: iconWrap; property: "sy"; from: 1; to: 0.70; duration: 85; easing.type: Easing.OutQuad }
        NumberAnimation { target: iconWrap; property: "sy"; to: 1.18; duration: 110; easing.type: Easing.OutCubic }
        NumberAnimation { target: iconWrap; property: "sy"; to: 1.0; duration: 120; easing.type: Easing.OutBack }
    }

    SequentialAnimation {
        id: queueAnim
        NumberAnimation { target: iconWrap; property: "offsetY"; from: 0; to: -3.5; duration: 100; easing.type: Easing.OutCubic }
        NumberAnimation { target: iconWrap; property: "offsetY"; to: 0; duration: 150; easing.type: Easing.OutBack }
    }

    SequentialAnimation {
        id: moonAnim
        NumberAnimation { target: iconWrap; property: "rot"; from: 0; to: -24; duration: 130; easing.type: Easing.OutCubic }
        NumberAnimation { target: iconWrap; property: "rot"; to: 6; duration: 110; easing.type: Easing.InOutQuad }
        NumberAnimation { target: iconWrap; property: "rot"; to: 0; duration: 120; easing.type: Easing.OutQuad }
    }

    SequentialAnimation {
        id: volumeAnim
        NumberAnimation { target: iconWrap; property: "offsetX"; from: 0; to: -2.5; duration: 55; easing.type: Easing.OutQuad }
        NumberAnimation { target: iconWrap; property: "offsetX"; to: 2.5; duration: 65; easing.type: Easing.InOutQuad }
        NumberAnimation { target: iconWrap; property: "offsetX"; to: -1.2; duration: 55; easing.type: Easing.InOutQuad }
        NumberAnimation { target: iconWrap; property: "offsetX"; to: 0; duration: 60; easing.type: Easing.OutQuad }
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.forceActiveFocus();
            root.triggerAction();
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (root.motion !== "timer" || !event.isAutoRepeat) root.triggerAction();
            event.accepted = true;
        }
    }

    ToolTip.visible: pointer.containsMouse && tooltip.length > 0
    ToolTip.text: tooltip
    ToolTip.delay: 480
}
