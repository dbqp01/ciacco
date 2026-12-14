import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import Ciacco.Desktop

Item {
    id: root

    required property var store
    property Item backdropSource: null
    height: Theme.footerHeight

    readonly property bool compactDock: width < 1120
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

    // ----- Left zone: Cover + Track meta + Heart -----
    Item {
        id: left
        anchors.left: parent.left
        anchors.leftMargin: 16
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(320, Math.max(220, root.width * (root.compactDock ? 0.24 : 0.265)))
        height: 60

        // Dedicated empty state (never truncates)
        Row {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12
            visible: root.store.currentTrack === null

            Rectangle {
                width: 50
                height: 50
                radius: Theme.radiusSm
                color: Theme.elevated
                border.width: 1
                border.color: Theme.border
                anchors.verticalCenter: parent.verticalCenter

                AppIcon {
                    anchors.centerIn: parent
                    width: 20
                    height: 20
                    name: "music"
                    color: Theme.muted
                }
            }

            Column {
                width: parent.width - 62
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2

                Text {
                    width: parent.width
                    text: root.store.trackCount > 0 ? qsTr("Listo para sonar") : qsTr("Sin música aún")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 14
                    font.weight: 600
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width
                    text: root.store.trackCount > 0 ? qsTr("Elige una canción") : qsTr("Añade una carpeta")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }
        }

        CoverArt {
            id: cover
            visible: root.store.currentTrack !== null
            width: 58
            height: 58
            radius: Theme.radiusSm
            masked: true
            anchors.verticalCenter: parent.verticalCenter
            title: root.store.currentTrack ? (root.store.currentTrack.albumTitle || root.store.currentTrack.title || "") : ""
            source: (root.store.currentTrack && root.store.currentTrack.artworkId)
                    ? root.store.fileUrl(root.store.currentTrack.artworkId) : ""
            scale: !Theme.motion ? 1 : (coverPointer.pressed ? 0.95 : (coverPointer.containsMouse ? 1.045 : 1))

            Behavior on scale {
                NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
            }

            DockLink {
                id: coverPointer
                objectName: "dockCover"
                label: qsTr("Abrir reproducción")
                onFollow: root.store.openNowPlaying()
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
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            height: 40

            // Subtle vertical rise when the track changes (v4.6.2 .meta-swap)
            property int trackedId: root.store.currentId
            onTrackedIdChanged: if (Theme.motion && trackedId >= 0) metaSwapAnim.restart()

            ParallelAnimation {
                id: metaSwapAnim
                NumberAnimation { target: metaWrap; property: "opacity"; from: 0.35; to: 1.0; duration: 200; easing.type: Easing.OutCubic }
                NumberAnimation { target: metaWrap; property: "anchors.verticalCenterOffset"; from: 5; to: 0; duration: 210; easing.type: Easing.OutCubic }
            }

            Text {
                id: title
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                text: root.store.currentTrack?.title || root.store.currentTrack?.fileName || ""
                textFormat: Text.PlainText
                color: Theme.text
                font.family: Theme.font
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
                clip: credits.implicitWidth > width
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
                    font.family: Theme.font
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
                                width: Math.min(implicitWidth, artistLine.width)
                                font.family: unknown.font.family
                                font.pixelSize: unknown.font.pixelSize
                                font.underline: artistPointer.containsMouse
                                elide: Text.ElideRight
                                color: artistPointer.containsMouse ? Theme.text : Theme.textSecondary
                                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                                DockLink {
                                    id: artistPointer
                                    objectName: "dockArtist-" + credit.index
                                    label: credit.modelData
                                    onActiveFocusChanged: {
                                        if (activeFocus) artistLine.focusedCredit = credit;
                                        else if (artistLine.focusedCredit === credit) artistLine.focusedCredit = null;
                                    }
                                    onFollow: root.store.openArtist(credit.modelData)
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
            visible: root.store.currentTrack !== null
            x: Math.min(parent.width - width, cover.width + 12 + Math.max(title.implicitWidth, artistLine.implicitWidth) + 10)
            anchors.verticalCenter: parent.verticalCenter
            icon: "heart"
            motion: "heart"
            circular: true
            filledIcon: root.store.currentTrack !== null && root.store.currentTrack.love > 0
            baseColor: root.store.currentTrack !== null && root.store.currentTrack.love > 0
                       ? Theme.love : (Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary)
            tooltip: (root.store.currentTrack !== null && root.store.currentTrack.love > 0)
                     ? qsTr("Quitar de Me gusta") : qsTr("Me gusta")
            buttonSize: 34
            iconSize: 18
            iconStrokeWidth: 2.2
            onClicked: root.store.toggleLove(root.store.currentTrack)
        }
    }

    // ----- Center zone: Transport + Wavy SeekBar -----
    Item {
        id: center
        anchors.verticalCenter: parent.verticalCenter
        readonly property real start: left.x + left.width + 16
        readonly property real end: right.x - 16
        width: Math.max(0, Math.min(560, end - start))
        x: start + Math.max(0, (end - start - width) / 2)
        height: 64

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

                // Expanding pulse ring while playing (.play-btn.playing::after)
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
                    visible: root.store.playing && Theme.motion

                    SequentialAnimation {
                        running: playPulseRing.visible
                        loops: Animation.Infinite
                        ParallelAnimation {
                            NumberAnimation { target: playPulseRing; property: "scale"; from: 1.0; to: 1.38; duration: 1900; easing.type: Easing.OutCubic }
                            NumberAnimation { target: playPulseRing; property: "opacity"; from: 0.42; to: 0.0; duration: 1900; easing.type: Easing.OutQuad }
                        }
                        PauseAnimation { duration: 950 }
                    }
                }

                Rectangle {
                    id: playButton
                    anchors.fill: parent
                    radius: width / 2
                    enabled: root.store.currentTrack !== null
                    opacity: enabled ? 1 : 0.45
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: root.store.playing ? qsTr("Pausar") : qsTr("Reproducir")
                    Accessible.onPressAction: root.store.togglePlay()
                    Keys.onReturnPressed: root.store.togglePlay()
                    Keys.onSpacePressed: root.store.togglePlay()
                    border.width: activeFocus ? 2 : 1
                    border.color: activeFocus ? Theme.text : Qt.rgba(1, 1, 1, 0.20)
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: playPointer.containsMouse ? Qt.lighter(Theme.accent, 1.10) : Qt.lighter(Theme.accent, 1.04) }
                        GradientStop { position: 1.0; color: playPointer.containsMouse ? Theme.accent : Qt.darker(Theme.accent, 1.06) }
                    }
                    scale: !Theme.motion ? 1 : (playPointer.pressed ? 0.91 : (playPointer.containsMouse ? 1.06 : 1))

                    Behavior on scale {
                        NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutBack }
                    }

                    PlayGlyph {
                        anchors.centerIn: parent
                        size: 18
                        playing: root.store.playing
                        color: Theme.accentText
                    }

                    MouseArea {
                        id: playPointer
                        anchors.fill: parent
                        enabled: playButton.enabled
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.store.togglePlay()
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
            height: 20
            spacing: 10

            Text {
                width: 42
                height: 20
                text: root.store.formatTime(root.store.positionMs)
                color: Theme.textSecondary
                font.family: Theme.mono
                font.pixelSize: 11
                horizontalAlignment: Text.AlignRight
                verticalAlignment: Text.AlignVCenter
            }

            SeekBar {
                id: seek
                width: parent.width - 104
                height: 20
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
                width: 42
                height: 20
                text: root.store.formatTime(root.store.durationMs)
                color: Theme.muted
                font.family: Theme.mono
                font.pixelSize: 11
                verticalAlignment: Text.AlignVCenter
            }
        }
    }

    // ----- Right zone: Sleep Timer / EQ / Queue / Ambient Mode / Volume -----
    Row {
        id: right
        anchors.right: parent.right
        anchors.rightMargin: 18
        anchors.verticalCenter: parent.verticalCenter
        spacing: 6

        IconButton {
            id: sleepButton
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
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: sleepMenu.popup(sleepButton, 0, -sleepMenu.height - 6)

            Menu {
                id: sleepMenu
                width: 200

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
            icon: "eq"
            motion: "eq"
            visible: root.store.hasControl("eq")
            anchors.verticalCenter: parent.verticalCenter
            tooltip: qsTr("Ecualizador (E)")
            active: root.store.eqOpen || root.store.settings.eqEnabled === true
            buttonSize: 36
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: {
                root.store.queueOpen = false;
                root.store.eqOpen = !root.store.eqOpen;
            }
        }

        IconButton {
            icon: "queue"
            motion: "queue"
            visible: root.store.hasControl("queue")
            anchors.verticalCenter: parent.verticalCenter
            tooltip: qsTr("A continuación")
            active: root.store.queueOpen
            buttonSize: 36
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: {
                root.store.eqOpen = false;
                if (root.store.queue.length > 0 || root.store.currentTrack) {
                    root.store.queueOpen = !root.store.queueOpen;
                } else {
                    root.store.showToast(qsTr("La cola está vacía."));
                }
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
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: root.store.setAmbientMode(!(root.store.settings.ambientMode === true))
        }

        Item {
            id: volumeCluster
            width: root.compactDock ? 100 : 142
            height: 36
            anchors.verticalCenter: parent.verticalCenter
            visible: root.store.hasControl("volume")

            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: function (event) {
                    const step = (event.modifiers & Qt.ShiftModifier) ? 0.01 : 0.05;
                    const delta = event.angleDelta.y > 0 ? step : -step;
                    root.store.setVolume(root.currentVolume + delta);
                    root.volumeBadgeVisible = true;
                    volumeBadgeTimer.restart();
                    event.accepted = true;
                }
            }

            Row {
                anchors.fill: parent
                spacing: 10

                IconButton {
                    icon: root.currentVolume <= 0.005 ? "volume-mute"
                          : (root.currentVolume < 0.5 ? "volume-low" : "volume")
                    motion: "volume"
                    anchors.verticalCenter: parent.verticalCenter
                    tooltip: root.currentVolume <= 0.005
                             ? qsTr("Activar sonido (M)")
                             : qsTr("Volumen %1% (M)").arg(Math.round(root.currentVolume * 100))
                    buttonSize: 36
                    iconSize: 17
                    iconStrokeWidth: 1.95
                    baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
                    onClicked: root.store.toggleMute()
                }

                SeekBar {
                    id: volumeBar
                    width: root.compactDock ? 54 : 96
                    height: 20
                    continuous: true
                    stepFraction: 0.05
                    anchors.verticalCenter: parent.verticalCenter
                    value: root.currentVolume
                    alwaysShowThumb: false
                    trackThickness: 4.0
                    trackColor: Theme.active
                    fillColor: Theme.accent
                    Accessible.name: qsTr("Volumen")
                    onSeeked: function (fraction) {
                        root.store.setVolume(fraction);
                    }
                }
            }

            // Floating volume percentage badge when nudged by mouse wheel
            Rectangle {
                visible: root.volumeBadgeVisible
                anchors.bottom: parent.top
                anchors.bottomMargin: 8
                anchors.horizontalCenter: parent.horizontalCenter
                width: volBadgeText.implicitWidth + 16
                height: 24
                radius: 6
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
