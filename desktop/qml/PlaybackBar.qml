import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import QtQuick.Shapes
import Ciacco.Desktop

Item {
    id: root

    required property var store
    signal queuePeekRequested()
    property Item backdropSource: null
    height: Theme.footerHeight

    readonly property bool compactDock: width <= 1080
    readonly property int zoneGap: compactDock ? 14 : 20
    readonly property real currentVolume: root.store.player.volume !== undefined ? root.store.player.volume : 0.75
    readonly property real playEnergy: {
        if (!root.store.playing) return 0;
        const lv = root.store.meters.level || 0;
        return Math.max(0, Math.min(1, lv * 2.6));
    }

    property bool volumeBadgeVisible: false
    Timer {
        id: volumeBadgeTimer
        interval: 900
        onTriggered: root.volumeBadgeVisible = false
    }

    // 1. Frosted glass base over the live scene backdrop
    GlassSurface {
        anchors.fill: parent
        backdropSource: root.backdropSource
        backdropX: root.x
        backdropY: root.y
        blurAmount: 1.0
        blurMax: 56
        tint: Theme.glassBar
        borderColor: Theme.glassBorderStrong
        topBorder: true
        topHighlight: true
    }

    // Ambient occlusion lifts the dock off the scrolling content.
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.top
        height: 26
        gradient: Gradient {
            GradientStop { position: 0.0; color: "transparent" }
            GradientStop { position: 1.0; color: Theme.barShadow }
        }
    }

    // 2. Interpreted cover-palette bloom (v4.6.2 .pane-bloom: 4 soft radial color stops, NOT stretched cover)
    // Painted on palette/size change only; GPU opacity breathes smoothly with live audio energy.
    Canvas {
        id: paneBloom
        anchors.fill: parent
        visible: root.store.currentTrack !== null && !root.store.settings.liteMode
        antialiasing: true
        opacity: {
            if (!Theme.motion) return Theme.dark ? 0.42 : 0.20;
            return Theme.dark
                ? (0.34 + root.playEnergy * 0.28)
                : (0.10 + root.playEnergy * 0.11);
        }
        Behavior on opacity { NumberAnimation { duration: 160 } }

        property color cLow: Theme.bloomLowColor
        property color cMid: Theme.bloomMidColor
        property color cHigh: Theme.bloomHighColor
        property color cAmb2: Theme.ambient2Color
        onCLowChanged: requestPaint()
        onCMidChanged: requestPaint()
        onCHighChanged: requestPaint()
        onCAmb2Changed: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        Component.onCompleted: requestPaint()

        function drawEllipticalGlow(ctx, cx, cy, rx, ry, col, alpha) {
            ctx.save();
            ctx.translate(cx, cy);
            ctx.scale(1, ry / Math.max(1, rx));
            const grad = ctx.createRadialGradient(0, 0, 0, 0, 0, rx);
            grad.addColorStop(0, Qt.rgba(col.r, col.g, col.b, alpha));
            grad.addColorStop(0.52, Qt.rgba(col.r, col.g, col.b, alpha * 0.38));
            grad.addColorStop(1, Qt.rgba(col.r, col.g, col.b, 0));
            ctx.fillStyle = grad;
            ctx.beginPath();
            ctx.arc(0, 0, rx, 0, Math.PI * 2);
            ctx.fill();
            ctx.restore();
        }

        onPaint: {
            const ctx = getContext("2d");
            ctx.reset();
            if (width <= 0 || height <= 0) return;

            // Exact v4.6.2 positions & proportions:
            // (14%, 55%) bloomLow, (50%, 45%) bloomMid, (86%, 60%) bloomHigh, (32%, 50%) ambient2
            drawEllipticalGlow(ctx, width * 0.14, height * 0.55, width * 0.36, height * 1.80, cLow, 0.72);
            drawEllipticalGlow(ctx, width * 0.50, height * 0.45, width * 0.34, height * 1.70, cMid, 0.62);
            drawEllipticalGlow(ctx, width * 0.86, height * 0.60, width * 0.36, height * 1.80, cHigh, 0.65);
            drawEllipticalGlow(ctx, width * 0.32, height * 0.50, width * 0.50, height * 1.50, cAmb2, 0.58);
        }
    }

    // Dock-only decoration. Virtualized rows continue to use bare IconButton.
    component DockGestureButton: IconButton {
        id: dock
        property string microGesture: "" // "sleep" | "queue"
        readonly property real openEcho: engine?.echo ?? 0
        readonly property real microPhase: engine?.phase ?? 1
        readonly property real microBlend: engine?.strength ?? 0
        readonly property bool microBusy: engine?.busy ?? false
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
                engine?.confirm();
        }
        onSurfaceOpenChanged: if (!surfaceOpen) engine?.clearEcho()
        onMicroGestureChanged: engine?.reset()
        Item {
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
                duration: dock.microGesture === "queue" ? 230 : 270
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

        nativeClickMotion: false
        glyphRestVisible: !queueLines.item?.visible
        glyphLift: 1.6 * windup - 4.1 * liftoff
        glyphTilt: -9 * liftoff + 4 * windup
        glyphStretchX: 1 + 0.16 * windup - 0.07 * liftoff
        glyphStretchY: 1 - 0.19 * windup + 0.12 * liftoff
        onCanAnimateChanged: if (!canAnimate) engine?.reset()
        onPointerInsideChanged: {
            if (pointerInside && canAnimate && !pointerHeld) engine?.flirt();
            else if (!pointerInside) engine?.leave(75);
        }
        onPointerHeldChanged: if (pointerHeld) engine?.leave(62)
        Loader {
            id: queueLines
            active: dock.microGesture === "queue"
            anchors.centerIn: parent
            width: dock.iconSize; height: width
            scale: dock.visualScale
            sourceComponent: Item {
                // Segment the actual selected family. Preserve Contorno,
                // Sólido and Dúo instead of replacing them with generic lines.
                visible: dock.microPhase < 1 && dock.microBlend > 0.01
                Repeater {
                    model: 3
                    Item {
                        id: rung
                        required property int index
                        readonly property real kick: dock.softPulse(dock.microPhase, index * 0.10,
                                                                     0.25 + index * 0.10, 0.75 + index * 0.10) * dock.microBlend
                        y: index * height
                        width: parent.width; height: parent.height / 3
                        clip: true
                        transform: Translate { x: (rung.index % 2 ? -1 : 1) * 3.0 * rung.kick; y: -1.65 * rung.kick }
                        AppIcon {
                            y: -rung.y
                            width: dock.iconSize; height: dock.iconSize
                            name: dock.icon
                            filled: dock.filledIcon
                            strokeWidth: dock.iconStrokeWidth
                            color: dock.active ? Theme.accent : Theme.text
                        }
                    }
                }
            }
        }
        Loader {
            // Static vector paint: the only changing properties are transforms
            // and opacity. These marks draw no input area and play no audio.
            active: dock.microGesture === "sleep"
            anchors.centerIn: parent
            width: dock.iconSize; height: width
            sourceComponent: Item {
                visible: dock.microPhase < 1 && dock.microBlend > 0.01
                Repeater {
                    model: 3
                    Shape {
                        id: accent
                        required property int index
                        readonly property real onset: 0.22 + index * 0.048
                        readonly property real flight: Math.max(0, Math.min(1, (dock.microPhase - onset) / 0.55))
                        readonly property real go: 1 - Math.pow(1 - flight, 2)
                        width: 7; height: 9
                        x: parent.width / 2 + ([8, -8, 4][index] - width / 2)
                        y: parent.height / 2 + ([-7,-8,-10][index] - height / 2)
                        opacity: dock.microBlend * Math.min(1, 8 * flight) * (1 - flight * flight)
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
            active: dock.surfaceOpen
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 2
            width: 9; height: 1.5
            sourceComponent: Rectangle {
                radius: height / 2
                color: Theme.text
                opacity: 0.45 + 0.55 * dock.openEcho
                transform: Scale {
                    origin.x: 4.5
                    xScale: 1 + 0.67 * dock.openEcho
                }
            }
        }

    }

    // Metadata links are keyboard targets; Space must not also toggle transport.
    component DockLink: MouseArea {
        required property string label
        signal follow()
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.onPressAction: follow()
        onClicked: follow()
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space) event.accepted = true;
        }
        Keys.onPressed: function(event) {
            if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return;
            event.accepted = true;
            if (!event.isAutoRepeat) follow();
        }

        Rectangle {
            visible: parent.activeFocus
            anchors.fill: parent
            anchors.margins: -1
            color: "transparent"
            border.color: Theme.focusRing
            border.width: 1
            radius: 3
        }
    }

    component BlankCover: Rectangle {
        radius: 5
        color: Theme.coverBg
        AppIcon {
            anchors.centerIn: parent
            name: "album"
            width: Math.round(parent.width * 0.42)
            height: width
            strokeWidth: 1.35
            color: Theme.muted
        }
    }

    // ----- Left zone: Cover + Track meta + Heart -----
    Item {
        id: left
        objectName: "dock-left"
        anchors.left: parent.left
        anchors.leftMargin: 10
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, center.x - root.zoneGap - x)
        height: 60

        Row {
            anchors.left: parent.left
            anchors.leftMargin: 4
            anchors.right: parent.right
            anchors.rightMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12
            visible: root.store.currentTrack === null
            opacity: 0.72

            BlankCover {
                objectName: "dock-idle"
                width: 52
                height: 52
                anchors.verticalCenter: parent.verticalCenter
            }

            Column {
                width: Math.max(0, parent.width - 64)
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2

                Text {
                    width: parent.width
                    text: qsTr("Nada en reproducción")
                    color: Theme.textSecondary
                    font.family: "Segoe UI"
                    font.pixelSize: 15
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width
                    text: qsTr("Elige una canción")
                    color: Theme.textSecondary
                    font.family: "Segoe UI"
                    font.pixelSize: 13
                    elide: Text.ElideRight
                }
            }
        }

        Item {
            id: cover
            visible: root.store.currentTrack !== null
            width: 60
            height: 60
            anchors.verticalCenter: parent.verticalCenter
            ControlPress { id: sleevePress; control: cover; held: coverPointer.pressed && coverPointer.containsMouse }
            property real restScale: sleevePress.available && coverPointer.containsMouse ? 1.045 : 1
            Behavior on restScale { enabled: sleevePress.available; NumberAnimation { duration: 160; easing.type: Easing.OutQuart } }

            CoverArt {
                objectName: "dock-cover-art"
                anchors.fill: parent
                radius: 5
                masked: true
                title: root.store.currentTrack ? (root.store.currentTrack.albumTitle || root.store.currentTrack.title || "") : ""
                source: (root.store.currentTrack && root.store.currentTrack.artworkId)
                        ? root.store.fileUrl(root.store.currentTrack.artworkId) : ""
                scale: sleevePress.scaleFor(0.95, cover.restScale)

                BlankCover {
                    objectName: "dock-empty-cover"
                    anchors.fill: parent
                    visible: !root.store.currentTrack?.artworkId
                }
            }

            DockLink {
                id: coverPointer
                objectName: "dockCover"
                label: qsTr("Abrir reproducción")
                onFollow: { sleevePress.tap(); root.store.openNowPlaying(); }
            }

            ToolTip.visible: coverPointer.containsMouse
            ToolTip.text: coverPointer.label
            ToolTip.delay: 500
        }

        Item {
            id: metaWrap
            visible: root.store.currentTrack !== null
            anchors.left: cover.right
            anchors.leftMargin: 12
            anchors.right: heartButton.left
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            height: 44

            // Subtle vertical rise when the track changes (v4.6.2 .meta-swap)
            property int trackedId: root.store.currentId
            onTrackedIdChanged: if (Theme.controlMotion && trackedId >= 0) metaSwapAnim.restart()

            ParallelAnimation {
                id: metaSwapAnim
                NumberAnimation { target: metaWrap; property: "opacity"; from: 0.35; to: 1.0; duration: 200; easing.type: Easing.OutCubic }
                NumberAnimation { target: metaWrap; property: "anchors.verticalCenterOffset"; from: 5; to: 0; duration: 210; easing.type: Easing.OutCubic }
            }

            Text {
                id: title
                height: 22
                verticalAlignment: Text.AlignVCenter
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                text: root.store.currentTrack?.title || root.store.currentTrack?.fileName || ""
                textFormat: Text.PlainText
                color: Theme.text
                font.family: "Segoe UI"
                font.pixelSize: 15
                font.weight: 600
                font.underline: titlePointer.containsMouse
                elide: Text.ElideRight

                DockLink {
                    id: titlePointer
                    objectName: "dockTitle"
                    label: title.text
                    onFollow: root.store.openNowPlaying()
                }
            }

            Item {
                id: artistLine
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: title.bottom
                anchors.topMargin: 2
                height: unknown.implicitHeight
                implicitWidth: names.length ? Math.ceil(metrics.advanceWidth(names.join(", "))) : unknown.implicitWidth
                clip: implicitWidth > width || credits.implicitWidth > width
                property Item focusedCredit: null

                readonly property var names: root.store.currentTrack?.artists?.length
                                             ? root.store.currentTrack.artists : root.store.currentTrack?.albumArtists || []
                FontMetrics { id: metrics; font: unknown.font }
                Text {
                    id: unknown
                    visible: !artistLine.names.length
                    width: parent.width
                    text: qsTr("Artista desconocido")
                    color: Theme.textSecondary
                    font.family: "Segoe UI"
                    font.pixelSize: 13
                    elide: Text.ElideRight
                }

                // Keep natural credit widths; only reveal more of the line on keyboard focus.
                Row {
                    id: credits
                    readonly property Item target: artistLine.focusedCredit
                    x: target ? Math.min(0, artistLine.width - target.x - target.labelWidth) : 0
                    Repeater {
                        model: artistLine.names
                        delegate: Row {
                            id: credit
                            required property string modelData
                            required property int index
                            readonly property real labelWidth: artist.width
                            Text {
                                id: artist
                                text: credit.modelData
                                textFormat: Text.PlainText
                                readonly property real remaining: artistLine.width - credit.x
                                width: Math.min(implicitWidth, artistLine.focusedCredit || remaining <= 0
                                               ? artistLine.width : remaining)
                                font.family: unknown.font.family
                                font.pixelSize: unknown.font.pixelSize
                                font.underline: artistPointer.containsMouse
                                elide: Text.ElideRight
                                color: artistPointer.containsMouse ? Theme.text : Theme.textSecondary
                                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                                DockLink {
                                    id: artistPointer
                                    objectName: "dockArtist-" + credit.index
                                    enabled: root.store.currentTrack?.sessionOnly !== true
                                    visible: enabled
                                    label: credit.modelData
                                    onActiveFocusChanged: {
                                        if (activeFocus) artistLine.focusedCredit = credit;
                                        else if (artistLine.focusedCredit === credit) artistLine.focusedCredit = null;
                                    }
                                    onFollow: if (enabled) root.store.openArtist(credit.modelData)
                                }

                                ToolTip.visible: (truncated || credits.x + credit.x < 0
                                                  || credits.x + credit.x + width > artistLine.width)
                                                 && (artistPointer.containsMouse || artistPointer.activeFocus)
                                ToolTip.text: artist.text
                                ToolTip.delay: 500
                            }
                            Text {
                                text: credit.index + 1 < artistLine.names.length ? ", " : ""
                                font: unknown.font
                                color: Theme.textSecondary
                            }
                        }
                    }
                }
            }
        }

        IconButton {
            id: heartButton
            objectName: "dock-love"
            visible: root.store.currentTrack !== null
            x: Math.min(parent.width - width, cover.width + 12 + Math.max(title.implicitWidth, artistLine.implicitWidth) + 12)
            anchors.verticalCenter: parent.verticalCenter
            icon: "heart"
            motion: "heart"
            circular: true
            filledIcon: root.store.currentTrack !== null && root.store.currentTrack.love > 0
            baseColor: root.store.currentTrack !== null && root.store.currentTrack.love > 0
                       ? Theme.love : (Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary)
            tooltip: (root.store.currentTrack !== null && root.store.currentTrack.love > 0)
                     ? qsTr("Quitar de Me gusta") : qsTr("Me gusta")
            buttonSize: 36
            iconSize: 18
            iconStrokeWidth: 2.2
            onClicked: root.store.toggleLove(root.store.currentTrack)
        }
    }

    // ----- Center zone: Transport + Wavy SeekBar -----
    Item {
        id: center
        objectName: "dock-center"
        anchors.verticalCenter: parent.verticalCenter
        // The old dock has two equal side columns, except below 1081 where
        // the right column takes only the space needed by the visible controls.
        // At the minimum window width the left column needs 202 px.
        width: root.compactDock ? Math.max(260, Math.min(420, right.x - 2 * root.zoneGap - left.x - 202)) : 560
        x: root.compactDock ? right.x - root.zoneGap - width : (root.width - width - 8) / 2
        height: 62

        Row {
            id: transport
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top
            height: 40
            spacing: 14

            IconButton {
                icon: "shuffle"
                motion: "shuffle"
                circular: true
                visible: root.store.hasControl("shuffle")
                tooltip: root.store.shuffle ? qsTr("Aleatorio activado") : qsTr("Aleatorio")
                active: root.store.shuffle
                activeStyle: "underline"
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 36
                iconSize: 16
                iconStrokeWidth: 1.95
                baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
                onClicked: root.store.toggleShuffle()
            }

            IconButton {
                icon: "prev"
                motion: "nudge-left"
                circular: true
                filledIcon: true
                enabled: root.store.currentTrack !== null
                visible: root.store.hasControl("previous")
                tooltip: qsTr("Anterior (Ctrl+←)")
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 36
                iconSize: 18
                baseColor: Theme.text
                onClicked: root.store.previous()
            }

            // Protagonist Play/Pause button with live RMS halo & refined pulse ring (v4.6.2)
            Item {
                id: playSlot
                objectName: "dock-play"
                width: 40
                height: 40
                anchors.verticalCenter: parent.verticalCenter

                // Live GPU-composited audio-reactive halo
                Rectangle {
                    z: -2
                    anchors.centerIn: parent
                    width: parent.width + 18
                    height: parent.height + 18
                    radius: width / 2
                    color: Theme.accent
                    opacity: root.store.currentTrack === null ? 0
                             : (Theme.dark ? (0.24 + root.playEnergy * 0.28) : (0.14 + root.playEnergy * 0.18))
                    scale: 0.88 + root.playEnergy * 0.28
                    Behavior on opacity { NumberAnimation { duration: 120 } }
                    Behavior on scale { NumberAnimation { duration: 120 } }
                    layer.enabled: Theme.glassBlur
                    layer.effect: MultiEffect {
                        blurEnabled: true
                        blur: 1.0
                        blurMax: 24
                    }
                }

                // One downbeat on playback start; the live RMS layer carries the rest.
                Rectangle {
                    id: playPulseRing
                    z: -1
                    anchors.centerIn: parent
                    width: parent.width
                    height: parent.height
                    radius: width / 2
                    color: "transparent"
                    border.width: 1.2
                    border.color: Theme.accent
                    opacity: 0
                    scale: 1.0
                    visible: root.store.playing && Theme.controlMotion

                    ParallelAnimation {
                        running: playPulseRing.visible
                        NumberAnimation { target: playPulseRing; property: "scale"; from: 1.0; to: 1.38; duration: 480; easing.type: Easing.OutCubic }
                        NumberAnimation { target: playPulseRing; property: "opacity"; from: 0.42; to: 0.0; duration: 480; easing.type: Easing.OutQuad }
                    }
                }

                SoftShadow {
                    anchors.fill: playButton
                    scale: playButton.visualScale
                    radius: width / 2
                    color: Theme.shadowColor
                    fillColor: Theme.accent
                    blur: 0.7
                    verticalOffset: 5
                    blurMax: 24
                }

                Item {
                    id: playButton
                    objectName: "dockPlayToggle"
                    anchors.fill: parent
                    enabled: root.store.currentTrack !== null
                    opacity: enabled ? 1 : 0.45
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: root.store.playing ? qsTr("Pausar") : qsTr("Reproducir")
                    Accessible.onPressAction: activate()
                    Keys.onShortcutOverride: function(event) {
                        if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
                    }
                    Keys.onPressed: function(event) {
                        if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return;
                        event.accepted = true;
                        if (!event.isAutoRepeat) activate();
                    }
                    function activate() {
                        if (!enabled) return;
                        transportPress.tap();
                        root.store.togglePlay();
                    }
                    ControlPress { id: transportPress; control: playButton; held: playPointer.pressed && playPointer.containsMouse }
                    property real restScale: transportPress.available && playPointer.containsMouse ? 1.06 : 1
                    Behavior on restScale { enabled: transportPress.available; NumberAnimation { duration: 160; easing.type: Easing.OutBack } }
                    readonly property real visualScale: transportPress.scaleFor(0.91, restScale)

                    Rectangle {
                        objectName: "dock-play-plate"
                        anchors.fill: parent
                        radius: width / 2
                        scale: playButton.visualScale
                        border.width: 1
                        border.color: Qt.rgba(1, 1, 1, 0.20)
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: playPointer.containsMouse ? Qt.lighter(Theme.accent, 1.10) : Qt.lighter(Theme.accent, 1.04) }
                            GradientStop { position: 1.0; color: playPointer.containsMouse ? Theme.accent : Qt.darker(Theme.accent, 1.06) }
                        }

                        PlayGlyph {
                            anchors.centerIn: parent
                            size: 18
                            playing: root.store.playing
                            color: Theme.accentText
                        }
                    }

                    Rectangle {
                        visible: playButton.activeFocus
                        anchors.fill: parent
                        anchors.margins: -3
                        radius: width / 2
                        color: "transparent"
                        border.width: 2
                        border.color: Theme.focusRing
                    }

                    MouseArea {
                        id: playPointer
                        anchors.fill: parent
                        enabled: playButton.enabled
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: playButton.activate()
                    }

                    ToolTip.visible: playPointer.containsMouse
                    ToolTip.text: root.store.playing ? qsTr("Pausar (Espacio)") : qsTr("Reproducir (Espacio)")
                    ToolTip.delay: 500
                }
            }

            IconButton {
                icon: "next"
                motion: "nudge-right"
                circular: true
                filledIcon: true
                enabled: root.store.currentTrack !== null
                visible: root.store.hasControl("next")
                tooltip: root.store.nextUpTrack
                         ? qsTr("Siguiente (Ctrl+→) · ") + root.store.nextUpTrack.title
                         : qsTr("Siguiente (Ctrl+→)")
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 36
                iconSize: 18
                baseColor: Theme.text
                onClicked: root.store.next()
            }

            IconButton {
                icon: root.store.loopMode === "one" ? "repeat-one" : "repeat"
                motion: "repeat"
                circular: true
                visible: root.store.hasControl("loop")
                tooltip: root.store.loopMode === "off" ? qsTr("Repetir: no")
                                                       : (root.store.loopMode === "all" ? qsTr("Repetir: todo")
                                                                                        : qsTr("Repetir: una"))
                active: root.store.loopMode !== "off"
                activeStyle: "underline"
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 36
                iconSize: 16
                iconStrokeWidth: 1.95
                baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
                onClicked: root.store.cycleLoop()
            }
        }

        Row {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: transport.bottom
            anchors.topMargin: 4
            height: 18
            spacing: 10

            Text {
                width: 40
                height: parent.height
                text: root.store.formatTime(root.store.positionMs)
                color: Theme.textSecondary
                font.family: "Segoe UI"
                font.pixelSize: 12
                horizontalAlignment: Text.AlignRight
                verticalAlignment: Text.AlignVCenter
            }

            SeekBar {
                id: seek
                objectName: "dock-seek"
                width: parent.width - 100
                height: 20
                anchors.verticalCenter: parent.verticalCenter
                enabled: root.store.currentTrack !== null
                value: root.store.progressFraction
                interactionKey: root.store.playbackInteractionKey
                stepFraction: root.store.durationMs > 0 ? 5000 / root.store.durationMs : 0.02
                wavy: true
                playing: root.store.playing
                level: root.store.meters.level
                trackColor: Theme.active
                fillColor: Theme.accent
                Accessible.name: qsTr("Posición de reproducción")
                onSeeked: function (fraction) { root.store.seekFraction(fraction) }
            }

            Text {
                width: 40
                height: parent.height
                text: root.store.formatTime(root.store.durationMs)
                color: Theme.muted
                font.family: "Segoe UI"
                font.pixelSize: 12
                verticalAlignment: Text.AlignVCenter
            }
        }
    }

    // ----- Right zone: Sleep Timer / EQ / Queue / Ambient Mode / Volume -----
    Row {
        id: right
        objectName: "dock-right"
        anchors.right: parent.right
        anchors.rightMargin: 18
        anchors.verticalCenter: parent.verticalCenter
        // Match flexible v4 buttons near the breakpoint without overlapping
        // the time label or shrinking the slider. Keep a 24 px hit target.
        readonly property int actions: 1 + Number(sleepButton.visible) + Number(eqButton.visible) + Number(queueButton.visible)
        readonly property real budget: root.compactDock ? 42
                                       : (root.width - anchors.rightMargin - center.x - center.width
                                          - (volumeCluster.visible ? volumeCluster.width : 0)) / actions
        readonly property real buttonWidth: Math.min(36, Math.max(24, Math.floor(budget) - 6))
        spacing: Math.min(6, Math.max(0, Math.floor(budget) - buttonWidth))

        DockGestureButton {
            id: sleepButton
            objectName: "dockSleep"
            microGesture: "sleep"
            surfaceOpen: sleepMenu.visible
            icon: "timer"
            motion: "timer"
            visible: root.store.hasControl("sleep")
            anchors.verticalCenter: parent.verticalCenter
            tooltip: root.store.sleepMode.kind === "off" ? qsTr("Temporizador de sueño")
                                                         : (root.store.sleepRemainingSec > 0
                                                            ? qsTr("Temporizador · ") + root.store.formatTime(root.store.sleepRemainingSec * 1000)
                                                            : qsTr("Parar al terminar la pista"))
            active: root.store.sleepMode.kind !== "off"
            buttonSize: 36
            width: right.buttonWidth
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: {
                sleepMenu.popup(sleepButton, 0, -sleepMenu.height - 6);
                sleepButton.confirmSurfaceOpened();
            }

            Menu {
                id: sleepMenu
                objectName: "dockSleepMenu"
                width: 200
                // Match the dock instead of flashing a light sheet over it.
                // Keep the OS colors when its high-contrast mode is selected.
                readonly property bool systemContrast: Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
                SystemPalette { id: sleepSystemPalette }
                palette.window: systemContrast ? sleepSystemPalette.window : Theme.side
                palette.windowText: systemContrast ? sleepSystemPalette.windowText : Theme.text
                palette.dark: systemContrast ? sleepSystemPalette.dark : Theme.borderStrong
                palette.light: systemContrast ? sleepSystemPalette.light : Theme.hover
                palette.mid: systemContrast ? sleepSystemPalette.mid : Theme.border
                palette.midlight: systemContrast ? sleepSystemPalette.midlight : Theme.active

                MenuItem {
                    text: qsTr("Desactivado")
                    checkable: true
                    checked: root.store.sleepMode.kind === "off"
                    onTriggered: root.store.sleepOff()
                }
                MenuItem {
                    text: qsTr("Al terminar la pista")
                    checkable: true
                    checked: root.store.sleepMode.kind === "end_of_track"
                    onTriggered: root.store.sleepEndOfTrack()
                }
                MenuSeparator {}
                MenuItem {
                    text: qsTr("15 minutos")
                    onTriggered: root.store.sleepMinutes(15)
                }
                MenuItem {
                    text: qsTr("30 minutos")
                    onTriggered: root.store.sleepMinutes(30)
                }
                MenuItem {
                    text: qsTr("45 minutos")
                    onTriggered: root.store.sleepMinutes(45)
                }
                MenuItem {
                    text: qsTr("60 minutos")
                    onTriggered: root.store.sleepMinutes(60)
                }
            }
        }

        IconButton {
            id: eqButton
            icon: "eq"
            motion: "eq"
            visible: root.store.hasControl("eq")
            anchors.verticalCenter: parent.verticalCenter
            tooltip: qsTr("Ecualizador (E)")
            active: root.store.eqOpen || root.store.settings.eqEnabled === true
            buttonSize: 36
            width: right.buttonWidth
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: {
                root.store.queueOpen = false;
                root.store.eqOpen = !root.store.eqOpen;
            }
        }

        DockGestureButton {
            id: queueButton
            objectName: "dockQueue"
            microGesture: "queue"
            icon: "queue"
            motion: "queue"
            visible: root.store.hasControl("queue")
            anchors.verticalCenter: parent.verticalCenter
            tooltip: qsTr("A continuación")
            active: root.store.queueOpen
            buttonSize: 36
            width: right.buttonWidth
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: {
                root.store.eqOpen = false;
                root.store.queueOpen = !root.store.queueOpen;
                if (pointerActivation && root.store.queueOpen) root.queuePeekRequested();
            }
        }

        IconButton {
            icon: "moon"
            motion: "moon"
            anchors.verticalCenter: parent.verticalCenter
            tooltip: root.store.settings.ambientMode === true
                     ? qsTr("Desactivar modo ambiente") : qsTr("Modo ambiente")
            active: root.store.settings.ambientMode === true
            buttonSize: 36
            width: right.buttonWidth
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: root.store.setAmbientMode(!(root.store.settings.ambientMode === true))
        }

        Item {
            id: volumeCluster
            width: 36 + 6 + volumeBar.width
            height: 36
            anchors.verticalCenter: parent.verticalCenter
            visible: root.store.hasControl("volume")

            WheelHandler {
                target: null
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                property real accumulated: 0
                onWheel: function(event) {
                    const fine = event.modifiers & Qt.ShiftModifier;
                    // Shift+wheel may arrive as horizontal motion on Windows.
                    const pixels = event.pixelDelta.y || (fine ? event.pixelDelta.x : 0);
                    const angle = event.angleDelta.y || (fine ? event.angleDelta.x : 0);
                    const delta = pixels || angle * 100 / 120;
                    if (!delta || (event.modifiers & (Qt.ControlModifier | Qt.MetaModifier))) {
                        event.accepted = false;
                        return;
                    }
                    event.accepted = true;
                    if (accumulated * delta < 0) accumulated = 0;
                    accumulated += delta;
                    const steps = Math.trunc(accumulated / 50);
                    if (!steps) return;
                    accumulated -= steps * 50;
                    root.store.setVolume(root.currentVolume + steps * (fine ? 0.005 : 0.025));
                    root.volumeBadgeVisible = true;
                    volumeBadgeTimer.restart();
                }
            }

            Row {
                anchors.fill: parent
                spacing: 6

                IconButton {
                    objectName: "dock-mute"
                    icon: root.currentVolume <= 0 ? "volume-mute"
                          : (root.currentVolume < 0.5 ? "volume-low" : "volume")
                    motion: "volume"
                    anchors.verticalCenter: parent.verticalCenter
                    tooltip: root.currentVolume <= 0
                             ? qsTr("Activar sonido (M)")
                             : qsTr("Volumen %1% (M)").arg(Math.round(root.currentVolume * 100) || "<1")
                    buttonSize: 36
                    iconSize: 17
                    iconStrokeWidth: 1.95
                    baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
                    onClicked: root.store.toggleMute()
                }

                SeekBar {
                    id: volumeBar
                    objectName: "dock-volume"
                    width: root.compactDock ? 72 : 96
                    height: 20
                    continuous: true
                    stepFraction: 0.01
                    anchors.verticalCenter: parent.verticalCenter
                    value: root.currentVolume
                    alwaysShowThumb: false
                    trackThickness: 4.0
                    trackColor: Theme.active
                    fillColor: Theme.accent
                    Accessible.name: qsTr("Volumen")
                    onSeeked: function (fraction) {
                        root.store.setVolume(Math.round(fraction * 100) / 100);
                    }
                }
            }

            // Floating volume percentage badge when nudged by mouse wheel
            Rectangle {
                visible: root.volumeBadgeVisible
                anchors.bottom: parent.top
                anchors.bottomMargin: 10
                anchors.horizontalCenter: parent.horizontalCenter
                width: volBadgeText.implicitWidth + 20
                height: 24
                radius: Theme.radiusSm
                color: Theme.elevated
                border.width: 1
                border.color: Theme.glassBorderStrong

                Text {
                    id: volBadgeText
                    anchors.centerIn: parent
                    text: Math.round(root.currentVolume * 100) + "%"
                    color: Theme.text
                    font.family: Theme.mono
                    font.pixelSize: 11
                    font.weight: 600
                }
            }
        }
    }
}
