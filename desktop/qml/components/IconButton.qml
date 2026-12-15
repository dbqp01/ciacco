import QtQuick
import QtQuick.Controls
import QtQuick.Shapes
import Ciacco.Desktop

Control {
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
    property string favoriteKey: ""
    readonly property bool glyphOnly: motion === "timer" || motion === "heart" || motion === "queue"
    readonly property bool hovering: glyphOnly ? glyphHover.hovered : pointer.containsMouse
    readonly property bool gestureMotion: Theme.motion && enabled && visible
    readonly property bool timerCanAnimate: motion === "timer" && gestureMotion
    property string pendingFavoriteKey: ""
    property bool pointerFocus: false
    property bool keyboardFocus: false
    readonly property bool showGlyphKeyFocus: activeFocus && !pointerFocus && (visualFocus || keyboardFocus)
    property real favoriteFill: filledIcon ? 1 : 0
    Behavior on favoriteFill {
        enabled: root.motion === "heart" && root.gestureMotion
        NumberAnimation { duration: 145; easing.type: Easing.OutCubic }
    }

    signal clicked()

    implicitWidth: buttonSize
    implicitHeight: buttonSize
    activeFocusOnTab: true
    scale: glyphOnly || !Theme.motion ? 1 : pointer.pressed ? 0.91 : root.hovering ? 1.04 : 1
    Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
    opacity: enabled ? 1 : 0.38
    Accessible.role: Accessible.Button
    Accessible.name: tooltip.length > 0 ? tooltip : icon
    Accessible.expanded: (motion === "timer" && timerMenuOpen) || (motion === "queue" && active)
    Accessible.checkable: motion === "heart"
    Accessible.checked: motion === "heart" && filledIcon
    Accessible.onPressAction: root.triggerAction()

    function triggerAction() {
        if (!root.enabled) return;
        if (motion === "heart") {
            // The request alone is not success. Only pulse after the library
            // publishes a filled heart for the same track.
            pendingFavoriteKey = filledIcon ? "" : favoriteKey;
        }
        playMotion();
        root.clicked();
    }

    function playMotion() {
        if (!Theme.motion) return;
        switch (motion) {
        case "heart":
            // A declined or stale request never emits a confirmation.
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

    onFocusReasonChanged: if (focusReason === Qt.TabFocusReason || focusReason === Qt.BacktabFocusReason)
        pointerFocus = false
    onActiveFocusChanged: if (!activeFocus && focusReason !== Qt.PopupFocusReason) {
        pointerFocus = false;
        keyboardFocus = false;
    }

    onFavoriteKeyChanged: if (motion === "heart") {
        pendingFavoriteKey = "";
        stopFavoriteMotion();
    }
    onFilledIconChanged: {
        if (motion === "heart" && filledIcon && favoriteKey !== "" && pendingFavoriteKey === favoriteKey) {
            pendingFavoriteKey = "";
            if (gestureMotion) {
                heartAnim.restart();
                heartBurstAnim.restart();
            }
        } else if (motion === "heart" && !filledIcon) {
            stopFavoriteMotion();
        }
    }

    function stopFavoriteMotion() {
        heartAnim.stop();
        heartBurstAnim.stop();
        iconWrap.sx = iconWrap.sy = 1;
        heartBurst.opacity = 0;
        heartBurst.reach = 0;
    }

    onGestureMotionChanged: {
        if (gestureMotion) return;
        if (motion === "heart") {
            pendingFavoriteKey = "";
            stopFavoriteMotion();
        } else if (motion === "queue") {
            queueAnim.stop();
            iconWrap.offsetY = 0;
        }
    }

    onHoveringChanged: if (hovering && timerCanAnimate && !timerMenuOpen && !pointer.pressed)
        timerSplash.item?.launch()

    onTimerCanAnimateChanged: if (motion === "timer" && !timerCanAnimate) {
        resetTimerMotion();
        timerSplash.item?.settle();
    }

    onTimerMenuOpenChanged: {
        if (timerMenuOpen && timerCanAnimate) {
            timerSplash.item?.settle();
            resetTimerMotion();
            timerOpenAnim.start();
        } else if (timerOpenAnim.running) {
            resetTimerMotion();
        }
    }

    Rectangle {
        objectName: root.glyphOnly ? "glyphHitHint" : ""
        anchors.fill: parent
        radius: root.circular ? width / 2 : Theme.radiusSm
        color: root.glyphOnly
               ? (root.hovering ? (Theme.dark ? Qt.rgba(.68, .68, .68, .065)
                                                      : Qt.rgba(.36, .36, .36, .065)) : "transparent")
               : (root.active && root.activeStyle === "pill") ? Theme.accentSoft
                                                             : (root.hovering ? Theme.glassCardHover : "transparent")
        border.width: root.glyphOnly ? 0
                     : root.activeFocus ? 2 : ((root.active && root.activeStyle === "pill") || root.hovering ? 1 : 0)
        border.color: root.activeFocus
                      ? Theme.focusRing
                      : ((root.active && root.activeStyle === "pill") ? Theme.navActiveBorder
                                                                     : (root.hovering ? Theme.glassBorder : "transparent"))

        Behavior on color {
            ColorAnimation { duration: root.glyphOnly && !root.gestureMotion ? 0 : Theme.durFast }
        }
    }

    // Two short sparks on the confirmation edge, not a permanent badge.
    Item {
        id: heartBurst
        anchors.centerIn: parent
        width: root.iconSize
        height: root.iconSize
        property real reach: 0
        opacity: 0
        visible: opacity > 0
        Repeater {
            model: root.motion === "heart" ? 2 : 0
            Rectangle {
                required property int index
                width: index === 0 ? 1.6 : 1.3
                height: index === 0 ? 4 : 2.7
                radius: width / 2
                color: Theme.love
                x: heartBurst.width * .77 + heartBurst.reach * (index === 0 ? .64 : 1.05)
                y: heartBurst.height * (index === 0 ? .14 : .42) - heartBurst.reach * (index === 0 ? .85 : .25)
                rotation: index === 0 ? 39 : 65
            }
        }
    }

    Item {
        id: iconWrap
        objectName: root.motion === "timer" ? "sleepTimerGlyph" : root.glyphOnly ? "transportGlyph" : ""
        width: root.iconSize
        height: root.iconSize
        anchors.centerIn: parent
        transformOrigin: Item.Center

        property real offsetX: 0
        property real offsetY: 0
        property real sx: 1
        property real sy: 1
        property real rot: 0
        property real hoverLift: root.motion === "timer" && root.gestureMotion && root.hovering ? -1.6 : 0
        scale: !root.glyphOnly || !root.gestureMotion ? 1
               : pointer.pressed ? .94 : root.hovering ? (root.motion === "timer" ? 1.11 : 1.055) : 1
        Behavior on scale { NumberAnimation { duration: root.gestureMotion ? 140 : 0; easing.type: Easing.OutCubic } }
        Behavior on hoverLift { NumberAnimation { duration: root.gestureMotion ? 155 : 0; easing.type: Easing.OutBack } }

        transform: [
            Translate {
                x: iconWrap.offsetX
                y: iconWrap.offsetY + iconWrap.hoverLift + (timerSplash.item?.jumpY ?? 0)
            },
            Scale { origin.x: iconWrap.width / 2; origin.y: iconWrap.height / 2; xScale: iconWrap.sx; yScale: iconWrap.sy },
            Rotation {
                origin.x: iconWrap.width / 2
                origin.y: iconWrap.height / 2
                angle: iconWrap.rot + (timerSplash.item?.twist ?? 0)
            }
        ]

        AppIcon {
            anchors.fill: parent
            name: root.icon
            filled: root.motion !== "heart" && root.filledIcon
            strokeWidth: root.iconStrokeWidth
            color: root.active ? Theme.accent : root.filledIcon && root.motion === "heart" ? Theme.love
                                               : (root.hovering ? Theme.text : root.baseColor)
            Behavior on color { ColorAnimation { duration: root.glyphOnly && !root.gestureMotion ? 0 : Theme.durFast } }
        }
        Loader {
            active: root.motion === "heart"
            anchors.fill: parent
            opacity: root.favoriteFill
            visible: opacity > 0
            sourceComponent: AppIcon { name: root.icon; filled: true; color: Theme.love }
        }
    }

    // One quiet ejection per mouse entry, using the three teardrops from
    // the original clock gesture. Only transform and opacity change in flight.
    Loader {
        id: timerSplash
        active: root.motion === "timer"
        anchors.fill: parent
        sourceComponent: Item {
            id: splash
            property real phase: 1
            readonly property real arc: Math.sin(Math.PI * Math.max(0, Math.min(1, (phase - .05) / .55)))
            readonly property real jumpY: phase >= .60 ? 0 : -4.0 * arc
            readonly property real twist: phase >= .60 ? 0 : -8 * arc

            function launch() {
                // Brief reversals across a hitbox edge cannot restart a burst
                // halfway through.
                if (!flightAnimation.running) flightAnimation.start();
            }

            function settle() {
                flightAnimation.stop();
                phase = 1;
            }

            NumberAnimation {
                id: flightAnimation
                objectName: "sleepDropFlight"
                target: splash
                property: "phase"
                from: 0
                to: 1
                duration: 395
            }

            Repeater {
                model: 3
                Shape {
                    id: drop
                    required property int index
                    objectName: "sleepDrop" + index
                    readonly property real flight: Math.max(0, Math.min(1, (splash.phase - [.12, .18, .23][index]) / [.64, .70, .69][index]))
                    readonly property real reach: 1 - (1 - flight) * (1 - flight)
                    width: 7
                    height: 9
                    x: splash.width / 2 + [7.5, -7, 3][index] - width / 2
                    y: splash.height / 2 + [-6, -7, -9][index] - height / 2
                    preferredRendererType: Shape.CurveRenderer
                    rotation: [42, -48, -8][index] + [17, -19, -12][index] * reach
                    scale: [.96, .93, .84][index] + .11 * reach
                    opacity: Math.min(1, flight * 9) * (1 - flight * flight) * [.88, .82, .94][index]
                    visible: opacity > .01
                    transform: Translate {
                        x: [7.5, -7.5, 1.3][drop.index] * drop.reach
                        y: [-20, -25, -30][drop.index] * drop.flight + [23, 25, 29][drop.index] * drop.flight * drop.flight
                    }

                    ShapePath {
                        strokeWidth: -1
                        fillColor: Theme.text
                        PathSvg { path: "M3.3 1 C6.5 3.8 6.5 7.1 4.1 7.4 C1.5 7.8 .8 5.3 3.3 1 Z" }
                    }
                }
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
            Behavior on xScale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
        }
        Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -2
        objectName: root.glyphOnly ? "glyphKeyFocus" : ""
        radius: root.circular ? width / 2 : Theme.radiusSm + 2
        color: "transparent"
        border.width: 1
        border.color: Theme.focusRing
        visible: root.glyphOnly ? root.showGlyphKeyFocus : root.activeFocus
    }

    // ----- Characteristic animations -----
    SequentialAnimation {
        id: popAnim
        NumberAnimation { target: iconWrap; property: "sx"; from: 1; to: 1.16; duration: 90; easing.type: Easing.OutQuad }
        NumberAnimation { target: iconWrap; property: "sx"; to: 1; duration: 150; easing.type: Easing.OutBack }
    }

    SequentialAnimation {
        id: heartAnim
        objectName: root.motion === "heart" ? "favoriteConfirmationMotion" : ""
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1.18; duration: 110; easing.type: Easing.OutCubic }
            NumberAnimation { target: iconWrap; property: "sy"; to: 1.18; duration: 110; easing.type: Easing.OutCubic }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: .97; duration: 70; easing.type: Easing.InOutQuad }
            NumberAnimation { target: iconWrap; property: "sy"; to: .97; duration: 70; easing.type: Easing.InOutQuad }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1.0; duration: 140; easing.type: Easing.OutBack }
            NumberAnimation { target: iconWrap; property: "sy"; to: 1.0; duration: 140; easing.type: Easing.OutBack }
        }
    }

    ParallelAnimation {
        id: heartBurstAnim
        NumberAnimation { target: heartBurst; property: "reach"; from: 0; to: 5; duration: 250; easing.type: Easing.OutCubic }
        SequentialAnimation {
            NumberAnimation { target: heartBurst; property: "opacity"; from: 0; to: .88; duration: 55 }
            NumberAnimation { target: heartBurst; property: "opacity"; to: 0; duration: 195; easing.type: Easing.OutQuad }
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
        objectName: root.motion === "queue" ? "queueGlyphMotion" : ""
        NumberAnimation { target: iconWrap; property: "offsetY"; to: 3.6; duration: 95; easing.type: Easing.OutCubic }
        NumberAnimation { target: iconWrap; property: "offsetY"; to: 0; duration: 155; easing.type: Easing.OutBack }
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

    HoverHandler {
        id: glyphHover
        enabled: root.glyphOnly && root.enabled
        cursorShape: Qt.PointingHandCursor
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: !root.glyphOnly
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.forceActiveFocus(root.glyphOnly ? Qt.MouseFocusReason : Qt.OtherFocusReason);
            if (root.glyphOnly) {
                root.pointerFocus = true;
                root.keyboardFocus = false;
            }
            root.triggerAction();
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (!root.glyphOnly || !event.isAutoRepeat) {
                if (root.glyphOnly) {
                    root.pointerFocus = false;
                    root.keyboardFocus = true;
                }
                root.triggerAction();
            }
            event.accepted = true;
        }
    }

    ToolTip.visible: root.hovering && tooltip.length > 0
    ToolTip.text: tooltip
    ToolTip.delay: 480
}
