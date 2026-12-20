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
    property color activeColor: Theme.accentInk
    property real audioPulse: 0
    property bool circular: false
    property bool filledIcon: false
    property real buttonSize: 32
    property real iconSize: 18
    property real iconStrokeWidth: 2.15
    property color baseColor: Theme.textSecondary
    // Semantic overrides are retained for existing callers. The remaining
    // controls draw their own internal gesture straight from the glyph name.
    property string motion: icon
    property bool timerMenuOpen: false
    property bool panelOpen: timerMenuOpen
    property string favoriteKey: ""
    // Callers with recycled delegates can invalidate an outstanding pointer press.
    property int gestureRevision: 0
    readonly property alias gesture: score
    readonly property bool hovering: glyphHover.hovered
    readonly property bool gestureMotion: Theme.motion && enabled && visible
    readonly property bool timerCanAnimate: motion === "timer" && gestureMotion
    property string pendingFavoriteKey: ""
    property bool focusOnClick: true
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
    opacity: enabled ? 1 : 0.38
    Accessible.role: Accessible.Button
    Accessible.name: tooltip.length > 0 ? tooltip : icon
    Accessible.expanded: panelOpen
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

    readonly property bool hasActionBurst: root.motion === "nudge-left" || root.motion === "nudge-right"
                                           || root.motion === "shuffle" || root.motion === "repeat"
                                           || root.motion === "volume" || root.motion === "eq"
                                           || root.motion === "queue"
    property real burstPhase: 1
    NumberAnimation {
        id: burstAnim
        target: root
        property: "burstPhase"
        from: 0
        to: 1
        duration: 380
    }

    function playMotion() {
        if (!gestureMotion || motion === "timer" || panelOpen) return;
        score.activate();
        if (motion === "queue") queueAnim.restart();
        if (hasActionBurst) burstAnim.restart();
    }

    ButtonGesture {
        id: score
        objectName: "buttonGesture"
        hovered: root.hovering && root.motion !== "timer"
        held: pointer.pressed && root.motion !== "timer"
        panelOpen: root.panelOpen
        onStarted: kind => {
            if (root.motion === "queue" && kind === "close") {
                queueAnim.stop();
                iconWrap.offsetY = 0;
            }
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
        score.acceptChoice();
        timerChoiceAnim.start();
    }

    onFocusReasonChanged: if (focusReason === Qt.TabFocusReason || focusReason === Qt.BacktabFocusReason)
        pointerFocus = false
    onActiveFocusChanged: {
        // Restoring the same focus reason does not emit focusReasonChanged.
        if (activeFocus && (focusReason === Qt.TabFocusReason || focusReason === Qt.BacktabFocusReason)) {
            pointerFocus = false;
        } else if (!activeFocus && focusReason !== Qt.PopupFocusReason) {
            pointerFocus = false;
            keyboardFocus = false;
        }
    }

    onFavoriteKeyChanged: if (motion === "heart") {
        pendingFavoriteKey = "";
        score.settle();
        stopFavoriteMotion();
    }
    onFilledIconChanged: {
        if (motion === "heart" && filledIcon && favoriteKey !== "" && pendingFavoriteKey === favoriteKey) {
            pendingFavoriteKey = "";
            if (gestureMotion) {
                score.settle();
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
        burstAnim.stop();
        burstPhase = 1;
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
            score.play("press");
            timerOpenAnim.start();
        } else if (timerOpenAnim.running) {
            resetTimerMotion();
        }
    }

    Rectangle {
        objectName: "glyphHitHint"
        border.width: 0
        anchors.fill: parent
        radius: root.circular ? width / 2 : Theme.radiusSm
        color: root.hovering ? (Theme.dark ? Qt.rgba(.68, .68, .68, .065)
                                           : Qt.rgba(.36, .36, .36, .065)) : "transparent"
        Behavior on color { ColorAnimation { duration: root.gestureMotion ? Theme.durFast : 0 } }
    }

    // A second heart is ink, not a focus ring. It exists only during the
    // acknowledged save, and leaves the bounds of the glyph, not the button.
    Loader {
        id: heartBurst
        objectName: root.motion === "heart" ? "savedHeartEcho" : ""
        anchors.centerIn: parent
        width: root.iconSize
        height: root.iconSize
        property real reach: 0
        opacity: 0
        visible: opacity > 0
        active: heartBurstAnim.running
        sourceComponent: AppIcon {
            name: "heart"
            strokeWidth: 1.65 - .95 * heartBurst.reach
            color: Theme.love
            scale: 1.15 + 1.47 * heartBurst.reach
        }
    }

    Item {
        id: iconWrap
        objectName: root.motion === "timer" ? "sleepTimerGlyph" : "transportGlyph"
        width: root.iconSize
        height: root.iconSize
        anchors.centerIn: parent
        transformOrigin: Item.Center

        property real offsetY: 0
        property real sx: 1
        property real sy: 1
        property real rot: 0
        readonly property real dirSign: root.motion === "nudge-left" ? -1 : (root.motion === "nudge-right" ? 1 : 0)
        property real hoverLift: root.gestureMotion && root.hovering ? (root.motion === "timer" ? -1.6 : -1.0) : 0
        scale: !root.gestureMotion ? 1
               : pointer.pressed ? .91 : root.hovering ? (root.motion === "timer" ? 1.11 : 1.085) : 1
        Behavior on scale { NumberAnimation { duration: root.gestureMotion ? 175 : 0; easing.type: Easing.OutBack } }
        Behavior on hoverLift { NumberAnimation { duration: root.gestureMotion ? 165 : 0; easing.type: Easing.OutBack } }

        transform: [
            Translate {
                x: iconWrap.dirSign * (2.2 * score.hoverImpulse + 4.5 * score.pressImpulse)
                y: iconWrap.offsetY + iconWrap.hoverLift + (timerSplash.item?.jumpY ?? 0)
                   - (root.motion === "queue" ? 3.4 * score.release : 0)
                   - (root.motion === "eq" ? 2.4 * score.pressImpulse : 0)
                   - (root.motion === "shuffle" ? 2.6 * score.pressImpulse : 0)
                   - (root.motion === "repeat" ? 2.0 * score.pressImpulse : 0)
            },
            Scale { origin.x: iconWrap.width / 2; origin.y: iconWrap.height / 2; xScale: iconWrap.sx; yScale: iconWrap.sy },
            Rotation {
                origin.x: iconWrap.width / 2
                origin.y: iconWrap.height / 2
                angle: iconWrap.rot + (timerSplash.item?.twist ?? 0)
                       + (root.motion === "shuffle" ? -11 * score.hoverImpulse + 18 * score.pressImpulse : 0)
                       + (root.motion === "eq" ? -5 * score.hoverImpulse : 0)
                       + (root.motion === "volume" ? -8 * score.pressImpulse : 0)
            }
        ]

        AppIcon {
            anchors.fill: parent
            name: root.icon
            surface: root.active ? Theme.bg : "transparent"
            gesture: score
            filled: root.motion !== "heart" && root.filledIcon
            strokeWidth: root.iconStrokeWidth
            color: root.active ? root.activeColor : root.filledIcon && root.motion === "heart" ? Theme.love
                                                  : (root.hovering ? Theme.text : root.baseColor)
            Behavior on color { ColorAnimation { duration: root.gestureMotion ? Theme.durFast : 0 } }
        }
        Loader {
            active: root.motion === "heart"
            anchors.fill: parent
            opacity: root.favoriteFill
            visible: opacity > 0
            sourceComponent: AppIcon { name: root.icon; gesture: score; filled: true; color: Theme.love }
        }

        // The pen is a silent ECG, not another success marker. A single
        // travelling trace is visible on hover, even on a filled heart.
        Loader {
            active: root.motion === "heart" && score.approach > .01
            anchors.centerIn: parent
            width: 24; height: 24
            scale: root.iconSize / 24
            opacity: Math.min(1, 2.4 * score.approach)
            sourceComponent: Shape {
                objectName: "heartTrace"
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: 1.6
                    strokeColor: root.filledIcon ? Theme.readableInk(Theme.love) : Theme.love
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg {
                        path: "M" + (1 + 7*score.phase) + " 13H9l2 -3 2 6 2 -3H" + (16 + 7*score.phase)
                    }
                }
            }
        }

        // Three tiny rays over the dark edge of the crescent. No extra item
        // or timer while this control is idle.
        Loader {
            active: root.icon === "moon" && score.running
            width: root.iconSize * .52
            height: width
            x: parent.width * (.53 - .2*score.press)
            y: -height * (.35 * score.approach + .1)
            scale: score.wave
            rotation: score.phase * 88
            sourceComponent: AppIcon { name: "sparkle"; color: Theme.text; filled: true }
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

    // Expressive filled particles fired on action confirmation (zero allocation at rest).
    Loader {
        id: actionBurst
        active: root.gestureMotion && root.hasActionBurst && burstAnim.running
        anchors.fill: parent
        sourceComponent: Item {
            id: burst
            readonly property real t: root.burstPhase
            readonly property color ink: root.active ? root.activeColor : Theme.text

            // 1. Nudge Left / Right: 2 kinetic chevrons shooting out
            Repeater {
                model: (root.motion === "nudge-left" || root.motion === "nudge-right") ? 2 : 0
                Shape {
                    id: chevron
                    required property int index
                    readonly property real dir: root.motion === "nudge-left" ? -1 : 1
                    readonly property real flight: Math.max(0, Math.min(1, (burst.t - index * 0.14) / 0.82))
                    readonly property real reach: 1 - (1 - flight) * (1 - flight)
                    width: 10
                    height: 10
                    x: burst.width / 2 - width / 2 + dir * (6 + index * 3)
                    y: burst.height / 2 - height / 2 + (index === 0 ? -4 : 4)
                    preferredRendererType: Shape.CurveRenderer
                    rotation: dir > 0 ? 0 : 180
                    scale: 1.05 - 0.55 * reach
                    opacity: Math.min(1, flight * 8) * (1 - flight * flight) * 0.92
                    visible: opacity > 0.01
                    transform: Translate {
                        x: chevron.dir * (14 + 5 * chevron.index) * chevron.reach
                        y: (chevron.index === 0 ? -3 : 3) * chevron.reach
                    }
                    ShapePath {
                        strokeWidth: -1
                        fillColor: burst.ink
                        PathSvg { path: "M2 1.5 L8 5 L2 8.5 L3.8 5 Z" }
                    }
                }
            }

            // 2. Shuffle: 3 diamond sparks arcing out with gravity
            Repeater {
                model: root.motion === "shuffle" ? 3 : 0
                Shape {
                    id: spark
                    required property int index
                    readonly property real flight: Math.max(0, Math.min(1, (burst.t - [0.04, 0.12, 0.18][index]) / 0.78))
                    readonly property real reach: 1 - (1 - flight) * (1 - flight)
                    width: 8
                    height: 8
                    x: burst.width / 2 - width / 2 + [-5, 1, 6][index]
                    y: burst.height / 2 - height / 2 + [-4, -7, -3][index]
                    preferredRendererType: Shape.CurveRenderer
                    rotation: [0, 20, -15][index] + [-75, 45, 85][index] * reach
                    scale: [1.0, 0.92, 0.85][index] * (1 - 0.4 * flight)
                    opacity: Math.min(1, flight * 9) * (1 - flight * flight) * 0.95
                    visible: opacity > 0.01
                    transform: Translate {
                        x: [-14, 2, 15][spark.index] * spark.reach
                        y: [-20, -25, -18][spark.index] * spark.flight + [16, 18, 16][spark.index] * spark.flight * spark.flight
                    }
                    ShapePath {
                        strokeWidth: -1
                        fillColor: burst.ink
                        PathSvg { path: "M4 0.5 L7.5 4 L4 7.5 L0.5 4 Z" }
                    }
                }
            }

            // 3. Repeat: 2 orbital comet droplets sweeping 210° around the glyph
            Repeater {
                model: root.motion === "repeat" ? 2 : 0
                Shape {
                    id: comet
                    required property int index
                    readonly property real flight: Math.max(0, Math.min(1, (burst.t - index * 0.10) / 0.86))
                    readonly property real reach: 1 - (1 - flight) * (1 - flight)
                    readonly property real theta: (index * Math.PI) + reach * (Math.PI * 1.16)
                    readonly property real rad: 12 + 5 * Math.sin(Math.PI * flight)
                    width: 7
                    height: 7
                    x: burst.width / 2 - width / 2 + Math.cos(theta) * rad
                    y: burst.height / 2 - height / 2 + Math.sin(theta) * rad
                    preferredRendererType: Shape.CurveRenderer
                    rotation: theta * 180 / Math.PI + 90
                    scale: (index === 0 ? 1.05 : 0.82) * (1 - 0.35 * flight)
                    opacity: Math.min(1, flight * 8) * (1 - flight * flight) * 0.94
                    visible: opacity > 0.01
                    ShapePath {
                        strokeWidth: -1
                        fillColor: burst.ink
                        PathSvg { path: "M3.5 0.5 C6 2.8 6 5.8 3.5 6.3 C1 5.8 1 2.8 3.5 0.5 Z" }
                    }
                }
            }

            // 4. EQ: 3 staggered capsule peaks bouncing above the 3 faders
            Repeater {
                model: root.motion === "eq" ? 3 : 0
                Rectangle {
                    id: peak
                    required property int index
                    readonly property real flight: Math.max(0, Math.min(1, (burst.t - [0.02, 0.11, 0.20][index]) / 0.74))
                    width: 3.5
                    height: 8
                    radius: 1.75
                    x: burst.width / 2 - width / 2 + [-6, 0, 6][index]
                    y: burst.height / 2 - height / 2 - 5
                    color: burst.ink
                    opacity: Math.min(1, flight * 8) * (1 - flight * flight) * 0.92
                    visible: opacity > 0.01
                    scale: 1 - 0.35 * flight
                    transform: Translate {
                        y: [-16, -21, -17][peak.index] * peak.flight + [18, 22, 19][peak.index] * peak.flight * peak.flight
                    }
                }
            }

            // 5. Queue: 2 floating bars lifting cleanly out of the stack
            Repeater {
                model: root.motion === "queue" ? 2 : 0
                Rectangle {
                    id: barParticle
                    required property int index
                    readonly property real flight: Math.max(0, Math.min(1, (burst.t - index * 0.12) / 0.82))
                    readonly property real reach: 1 - (1 - flight) * (1 - flight)
                    width: index === 0 ? 11 : 8
                    height: 2.5
                    radius: 1.25
                    x: burst.width / 2 - width / 2
                    y: burst.height / 2 - height / 2 - 6
                    color: burst.ink
                    opacity: Math.min(1, flight * 8) * (1 - flight * flight) * 0.90
                    visible: opacity > 0.01
                    scale: 1 + 0.20 * reach
                    transform: Translate {
                        y: -(10 + 7 * barParticle.index) * barParticle.reach
                    }
                }
            }

            // 6. Volume: 2 acoustic waves expanding rightward
            Repeater {
                model: root.motion === "volume" ? 2 : 0
                Shape {
                    id: waveRing
                    required property int index
                    readonly property real flight: Math.max(0, Math.min(1, (burst.t - index * 0.16) / 0.78))
                    readonly property real reach: 1 - (1 - flight) * (1 - flight)
                    width: 10
                    height: 16
                    x: burst.width / 2 + 2
                    y: burst.height / 2 - height / 2
                    preferredRendererType: Shape.CurveRenderer
                    scale: 0.8 + 0.55 * reach
                    opacity: Math.min(1, flight * 8) * (1 - flight * flight) * 0.90
                    visible: opacity > 0.01
                    transform: Translate { x: (6 + 7 * waveRing.index) * waveRing.reach }
                    ShapePath {
                        strokeWidth: 2.1
                        strokeColor: burst.ink
                        fillColor: "transparent"
                        capStyle: ShapePath.RoundCap
                        PathSvg { path: "M2 3 Q8 8 2 13" }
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
        color: root.activeColor
        opacity: root.active ? (0.85 + 0.15 * Math.max(0, Math.min(1, root.audioPulse))) : 0
        transform: Scale {
            origin.x: underlineBar.width / 2
            origin.y: underlineBar.height / 2
            xScale: root.active ? (1 + 0.22 * Math.max(0, Math.min(1, root.audioPulse))) : 0
            Behavior on xScale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
        }
        Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -2
        objectName: "glyphKeyFocus"
        radius: root.circular ? width / 2 : Theme.radiusSm + 2
        color: "transparent"
        border.width: 1
        border.color: Theme.focusRing
        visible: root.showGlyphKeyFocus
    }

    // ----- Characteristic animations -----
    // Lub-dub: a tall first beat, a soft compression, a broader reply.
    SequentialAnimation {
        id: heartAnim
        objectName: root.motion === "heart" ? "favoriteConfirmationMotion" : ""
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1.39; duration: 95; easing.type: Easing.OutCubic }
            NumberAnimation { target: iconWrap; property: "sy"; to: 1.55; duration: 95; easing.type: Easing.OutCubic }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: .97; duration: 95; easing.type: Easing.InOutQuad }
            NumberAnimation { target: iconWrap; property: "sy"; to: .82; duration: 95; easing.type: Easing.InOutQuad }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1.31; duration: 100; easing.type: Easing.OutCubic }
            NumberAnimation { target: iconWrap; property: "sy"; to: 1.23; duration: 100; easing.type: Easing.OutCubic }
        }
        ParallelAnimation {
            NumberAnimation { target: iconWrap; property: "sx"; to: 1; duration: 180; easing.type: Easing.OutBack }
            NumberAnimation { target: iconWrap; property: "sy"; to: 1; duration: 180; easing.type: Easing.OutBack }
        }
    }

    ParallelAnimation {
        id: heartBurstAnim
        NumberAnimation { target: heartBurst; property: "reach"; from: 0; to: 1; duration: 420; easing.type: Easing.OutCubic }
        SequentialAnimation {
            NumberAnimation { target: heartBurst; property: "opacity"; from: 0; to: .86; duration: 85 }
            NumberAnimation { target: heartBurst; property: "opacity"; to: 0; duration: 335; easing.type: Easing.OutQuad }
        }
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
        id: queueAnim
        objectName: root.motion === "queue" ? "queueGlyphMotion" : ""
        NumberAnimation { target: iconWrap; property: "offsetY"; to: 3.6; duration: 95; easing.type: Easing.OutCubic }
        NumberAnimation { target: iconWrap; property: "offsetY"; to: 0; duration: 155; easing.type: Easing.OutBack }
    }

    HoverHandler {
        id: glyphHover
        enabled: root.enabled
        cursorShape: Qt.PointingHandCursor
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: false
        cursorShape: Qt.PointingHandCursor
        property int pressedRevision: 0
        onPressed: pressedRevision = root.gestureRevision
        onClicked: {
            if (pressedRevision !== root.gestureRevision) return;
            if (root.focusOnClick) root.forceActiveFocus(Qt.MouseFocusReason);
            root.pointerFocus = true;
            root.keyboardFocus = false;
            root.triggerAction();
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (!event.isAutoRepeat) {
                root.pointerFocus = false;
                root.keyboardFocus = true;
                root.triggerAction();
            }
            event.accepted = true;
        }
    }

    ToolTip.visible: root.hovering && tooltip.length > 0
    ToolTip.text: tooltip
    ToolTip.delay: 480
}
