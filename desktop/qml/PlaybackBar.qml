import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import Ciacco.Desktop

Item {
    id: root

    required property var store
    property Item backdropSource: null
    readonly property alias coverAnchor: cover
    height: Theme.footerHeight

    readonly property bool compactDock: width <= 1080
    readonly property int zoneGap: compactDock ? 14 : 20
    readonly property real currentVolume: root.store.player.volume !== undefined ? root.store.player.volume : 0.75
    readonly property bool ambientVolumeLocked: root.store.settings.ambientMode === true
    readonly property string ambientVolumeHint: qsTr("Ajusta el volumen de Ambiente en Ajustes → Reproducción.")
    readonly property bool audioLive: root.store.playing && root.visible && Theme.motion && !root.store.settings.liteMode
                                     && Window.window !== null && Window.window.active && Window.window.visible
                                     && Window.window.visibility !== Window.Minimized
    readonly property real bassEnergy: audioLive ? Math.max(0, Math.min(1, (root.store.meters?.low ?? root.store.meters?.level ?? 0) * 2.4)) : 0
    readonly property real midEnergy: audioLive ? Math.max(0, Math.min(1, (root.store.meters?.mid ?? root.store.meters?.level ?? 0) * 2.4)) : 0
    readonly property real highEnergy: audioLive ? Math.max(0, Math.min(1, (root.store.meters?.high ?? root.store.meters?.level ?? 0) * 2.4)) : 0
    readonly property real playEnergy: audioLive ? Math.max(0, Math.min(1, (root.store.meters?.level ?? 0) * 2.6)) : 0
    readonly property color dockAccent: Theme.vividAccent(Theme.accent, Theme.dark)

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

    // 2. Paint the cover palette as four glows, not a scaled cover image.
    // Palette and size changes repaint the canvas; audio only changes opacity.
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

            drawEllipticalGlow(ctx, width * 0.14, height * 0.55, width * 0.36, height * 1.80, cLow, 0.72);
            drawEllipticalGlow(ctx, width * 0.50, height * 0.45, width * 0.34, height * 1.70, cMid, 0.62);
            drawEllipticalGlow(ctx, width * 0.86, height * 0.60, width * 0.36, height * 1.80, cHigh, 0.65);
            drawEllipticalGlow(ctx, width * 0.32, height * 0.50, width * 0.50, height * 1.50, cAmb2, 0.58);
        }
    }

    // The desktop transport uses playback shortcuts, not Tab traversal.
    // Keep accessibility actions and pointer input without stealing focus.
    component DockButton: IconButton {
        activeFocusOnTab: false
        focusOnClick: false
    }

    component DockSlider: SeekBar {
        activeFocusOnTab: false
        focusOnClick: false
    }

    // Metadata remains actionable by pointer and assistive technology.
    component DockLink: MouseArea {
    id: linkPointer
    property bool pointerFocus: false
    ButtonGesture {
        id: linkScore
        anchors.fill: parent
        cue: true
        hovered: linkPointer.containsMouse
        held: linkPointer.pressed
    }
        required property string label
        signal follow()
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        activeFocusOnTab: false
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.onPressAction: { linkScore.activate(); follow(); }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        onPressed: pointerFocus = true
        onClicked: follow()
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space) event.accepted = true;
        }
        Keys.onPressed: function(event) {
            pointerFocus = false;
            if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return;
            event.accepted = true;
            if (!event.isAutoRepeat) { linkScore.activate(); follow(); }
        }

        Rectangle {
            visible: parent.activeFocus && !parent.pointerFocus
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
            anchors.leftMargin: root.compactDock ? 2 : 4
            anchors.right: parent.right
            anchors.rightMargin: root.compactDock ? 2 : 4
            anchors.verticalCenter: parent.verticalCenter
            spacing: root.compactDock ? 8 : 12
            visible: root.store.currentTrack === null
            opacity: 0.72

            BlankCover {
                objectName: "dock-idle"
                width: 52
                height: 52
                anchors.verticalCenter: parent.verticalCenter
            }

            Column {
                width: Math.max(0, parent.width - 52 - parent.spacing)
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2

                Text {
                    width: parent.width
                    text: qsTr("Nada en reproducción")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: root.compactDock ? 13 : 15
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width
                    text: qsTr("Elige una canción")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    elide: Text.ElideRight
                }
            }
        }

        CoverArt {
            id: cover
            visible: root.store.currentTrack !== null
            width: 60
            height: 60
            radius: 5
            masked: true
            animateReveal: true
            anchors.verticalCenter: parent.verticalCenter
            title: root.store.currentTrack ? (root.store.currentTrack.albumTitle || root.store.currentTrack.title || "") : ""
            source: typeof root.store.coverUrlForTrack === "function"
                ? root.store.coverUrlForTrack(root.store.currentTrack)
                : (root.store.currentTrack?.artworkId ? root.store.fileUrl(root.store.currentTrack.artworkId) : "")
            scale: !Theme.motion ? 1 : (coverPointer.pressed ? 0.94 : (coverPointer.containsMouse ? 1.09 : 1))
            transform: Translate {
                y: Theme.motion && coverPointer.containsMouse && !coverPointer.pressed ? -2.5 : 0
                Behavior on y { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutBack } }
            }

            Behavior on scale {
                NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutBack }
            }

            property real sheenT: 0
            NumberAnimation {
                id: coverSheenAnim
                target: cover
                property: "sheenT"
                from: 0
                to: 1
                duration: 420
                easing.type: Easing.OutCubic
            }

            Item {
                anchors.fill: parent
                clip: true
                visible: coverSheenLoader.active
                Loader {
                    id: coverSheenLoader
                    anchors.fill: parent
                    active: Theme.motion && coverSheenAnim.running
                    sourceComponent: Rectangle {
                        width: 24
                        height: cover.height * 1.8
                        y: -cover.height * 0.4
                        x: -width + (cover.width + width * 2) * cover.sheenT
                        rotation: 24
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0) }
                            GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.34) }
                            GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0) }
                        }
                    }
                }
            }

            BlankCover {
                objectName: "dock-empty-cover"
                anchors.fill: parent
                visible: String(cover.source).length === 0
            }

            DockLink {
                id: coverPointer
                objectName: "dockCover"
                label: qsTr("Abrir reproducción")
                onEntered: if (Theme.motion) coverSheenAnim.restart()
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
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            height: 44

            property int trackedId: root.store.currentId
            onTrackedIdChanged: if (Theme.motion && trackedId >= 0) metaSwapAnim.restart()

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
                                    onFollow: if (enabled) {
                                        if (typeof root.store.openArtistForTrack === "function")
                                            root.store.openArtistForTrack(root.store.currentTrack, credit.modelData);
                                        else root.store.openArtist(credit.modelData);
                                    }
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

        DockButton {
            id: heartButton
            objectName: "dock-love"
            visible: (root.store.currentTrack?.id || 0) > 0
            x: Math.min(parent.width - width, cover.width + 12 + Math.max(title.implicitWidth, artistLine.implicitWidth) + 12)
            anchors.verticalCenter: parent.verticalCenter
            icon: "heart"
            motion: "heart"
            favoriteKey: root.store.currentTrack?.id > 0 ? String(root.store.currentTrack.id) : ""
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

            DockButton {
                icon: "shuffle"
                objectName: "dockShuffle"
                motion: "shuffle"
                circular: true
                visible: root.store.hasControl("shuffle")
                tooltip: root.store.shuffle ? qsTr("Aleatorio activado") : qsTr("Aleatorio")
                active: root.store.shuffle
                activeColor: root.dockAccent
                audioPulse: root.audioLive && root.store.shuffle ? root.highEnergy : 0
                activeStyle: "underline"
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 36
                iconSize: 16
                iconStrokeWidth: 1.95
                baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
                onClicked: root.store.toggleShuffle()
            }

            DockButton {
                icon: root.store.pluginPreviousPending ? "close" : "prev"
                objectName: "dockPrevious"
                motion: "nudge-left"
                circular: true
                filledIcon: true
                enabled: root.store.currentTrack !== null
                visible: root.store.hasControl("previous")
                tooltip: root.store.pluginPreviousPending ? qsTr("Preparando la pista anterior · Cancelar")
                                                         : qsTr("Anterior (Ctrl+←)")
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 36
                iconSize: 18
                baseColor: Theme.text
                onClicked: root.store.previous()
            }

            // The halo follows the meters; the groove pulses only on confirmed playback.
            Item {
                id: playSlot
                objectName: "dock-play"
                width: 40
                height: 40
                anchors.verticalCenter: parent.verticalCenter
                readonly property real haloEnergy: root.bassEnergy * 0.65 + root.playEnergy * 0.35

                // Live GPU-composited audio-reactive halo
                Rectangle {
                    z: -2
                    anchors.centerIn: parent
                    width: parent.width + 18
                    height: parent.height + 18
                    radius: width / 2
                    color: Theme.accent
                    opacity: root.store.currentTrack === null ? 0
                             : (Theme.dark ? (0.24 + playSlot.haloEnergy * 0.32) : (0.14 + playSlot.haloEnergy * 0.20))
                    scale: 0.88 + playSlot.haloEnergy * 0.30
                    Behavior on opacity { NumberAnimation { duration: 120 } }
                    Behavior on scale { NumberAnimation { duration: 120 } }
                    layer.enabled: Theme.glassBlur
                    layer.effect: MultiEffect {
                        blurEnabled: true
                        blur: 1.0
                        blurMax: 24
                    }
                }

                // A single record groove expands on confirmed play, then rests.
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

                    Connections {
                        target: root.store
                        function onPlayingChanged() {
                            if (root.store.playing && root.visible && Theme.motion) groove.restart();
                        }
                    }
                    onVisibleChanged: if (!visible) {
                        groove.stop();
                        opacity = 0;
                    }
                    ParallelAnimation {
                        id: groove
                        objectName: "confirmedPlayGroove"
                        NumberAnimation { target: playPulseRing; property: "scale"; from: 1.0; to: 1.38; duration: 520; easing.type: Easing.OutCubic }
                        NumberAnimation { target: playPulseRing; property: "opacity"; from: 0.52; to: 0.0; duration: 520; easing.type: Easing.OutQuad }
                    }
                }

                SoftShadow {
                    anchors.fill: playButton
                    radius: width / 2
                    color: Theme.shadowColor
                    fillColor: Theme.accent
                    blur: 0.7
                    verticalOffset: 5
                    blurMax: 24
                }

                Rectangle {
                    id: playButton
                    property bool pointerFocus: false
                    readonly property bool showKeyFocus: activeFocus && !pointerFocus
                    anchors.fill: parent
                    radius: width / 2
                    enabled: root.store.currentTrack !== null
                    opacity: enabled ? 1 : 0.45
                    scale: !Theme.motion ? 1 : (playPointer.pressed ? 0.93 : (playPointer.containsMouse ? 1.06 : 1))
                    Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutBack } }
                    activeFocusOnTab: false
                    onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                    Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
                    Accessible.role: Accessible.Button
                    Accessible.name: root.store.playing ? qsTr("Pausar") : qsTr("Reproducir")
                    function activate() {
                        if (!enabled) return;
                        playGlyph.gesture.activate();
                        root.store.togglePlay();
                    }
                    Accessible.onPressAction: activate()
                    Keys.onReturnPressed: event => { if (!event.isAutoRepeat) activate(); }
                    Keys.onEnterPressed: event => { if (!event.isAutoRepeat) activate(); }
                    Keys.onSpacePressed: event => { if (!event.isAutoRepeat) activate(); }
                    border.width: showKeyFocus ? 2 : 1
                    border.color: showKeyFocus ? Theme.text : Qt.rgba(1, 1, 1, 0.20)
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: playPointer.containsMouse ? Qt.lighter(Theme.accent, 1.10) : Qt.lighter(Theme.accent, 1.04) }
                        GradientStop { position: 1.0; color: playPointer.containsMouse ? Theme.accent : Qt.darker(Theme.accent, 1.06) }
                    }

                    PlayGlyph {
                        id: playGlyph
                        hovered: playPointer.containsMouse
                        pressed: playPointer.pressed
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
                        onClicked: {
                            playButton.activate();
                        }
                    }

                    ToolTip.visible: playPointer.containsMouse
                    ToolTip.text: root.store.playing ? qsTr("Pausar (Espacio)") : qsTr("Reproducir (Espacio)")
                    ToolTip.delay: 500
                }
            }

            DockButton {
                icon: root.store.pluginNextPending ? "close" : "next"
                objectName: "dockNext"
                motion: "nudge-right"
                circular: true
                filledIcon: true
                enabled: root.store.currentTrack !== null
                visible: root.store.hasControl("next")
                tooltip: root.store.pluginNextPending ? qsTr("Cancelar preparación de la siguiente pista")
                         : root.store.nextUpTrack
                           ? qsTr("Siguiente (Ctrl+→) · ") + root.store.nextUpTrack.title
                           : qsTr("Siguiente (Ctrl+→)")
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 36
                iconSize: 18
                baseColor: Theme.text
                onClicked: root.store.next()
            }

            DockButton {
                icon: root.store.loopMode === "one" ? "repeat-one" : "repeat"
                motion: "repeat"
                objectName: "dockRepeat"
                circular: true
                visible: root.store.hasControl("loop")
                tooltip: root.store.loopMode === "off" ? qsTr("Repetir: no")
                                                       : (root.store.loopMode === "all" ? qsTr("Repetir: todo")
                                                                                        : qsTr("Repetir: una"))
                active: root.store.loopMode !== "off"
                activeColor: root.dockAccent
                audioPulse: root.audioLive && root.store.loopMode !== "off" ? root.midEnergy : 0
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
            id: seekRow
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: transport.bottom
            anchors.topMargin: 4
            height: 18
            spacing: 10

            Text {
                readonly property bool previewing: (seek.hovering || seek.dragging) && root.store.currentTrack !== null && root.store.durationMs > 0
                readonly property real previewMs: (seek.dragging ? seek.displayFraction : seek.hoverFraction) * root.store.durationMs
                width: 40
                height: parent.height
                text: root.store.formatTime(previewing ? previewMs : root.store.positionMs)
                color: previewing ? root.dockAccent : Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                font.weight: previewing ? 600 : 400
                font.features: {"tnum": 1}
                horizontalAlignment: Text.AlignRight
                verticalAlignment: Text.AlignVCenter
                Behavior on color { ColorAnimation { duration: Theme.motion ? Theme.durFast : 0 } }
            }

            DockSlider {
                id: seek
                objectName: "dock-seek"
                width: parent.width - 100
                height: 20
                anchors.verticalCenter: parent.verticalCenter
                enabled: root.store.currentTrack !== null
                value: root.store.progressFraction
                interactionKey: root.store.playbackInteractionKey
                stepFraction: root.store.durationMs > 0 ? 5000 / root.store.durationMs : 0.02
                wavy: root.visible
                playing: root.store.playing
                level: root.store.meters.level
                trackColor: Theme.active
                fillColor: root.dockAccent
                Accessible.name: qsTr("Posición de reproducción")
                onSeeked: function (fraction) { root.store.seekFraction(fraction) }
            }

            Text {
                width: 40
                height: parent.height
                text: root.store.formatTime(root.store.durationMs)
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
                font.features: {"tnum": 1}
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
        // Fit the buttons near the breakpoint without overlapping
        // the time label or shrinking the slider. Keep a 24 px hit target.
        readonly property int actions: 1 + Number(sleepButton.visible) + Number(eqButton.visible) + Number(queueButton.visible)
        readonly property real budget: root.compactDock ? 42
                                       : (root.width - anchors.rightMargin - center.x - center.width
                                          - (volumeCluster.visible ? volumeCluster.width : 0)) / actions
        readonly property real buttonWidth: Math.min(36, Math.max(24, Math.floor(budget) - 6))
        spacing: Math.min(6, Math.max(0, Math.floor(budget) - buttonWidth))

        DockButton {
            id: sleepButton
            objectName: "dockSleep"
            icon: "timer"
            motion: "timer"
            visible: root.store.hasControl("sleep")
            anchors.verticalCenter: parent.verticalCenter
            readonly property string sleepKind: root.store.sleepMode?.kind || "off"
            tooltip: sleepKind === "minutes" ? qsTr("Temporizador · ")
                                              + root.store.formatTime((root.store.sleepRemainingSec || 0) * 1000)
                    : sleepKind === "end_of_track" ? qsTr("Parar al terminar la pista")
                                                   : qsTr("Temporizador de sueño")
            active: sleepKind !== "off"
            activeColor: root.dockAccent
            audioPulse: root.audioLive && sleepKind !== "off" ? root.playEnergy : 0
            timerMenuOpen: sleepMenu.opened
            buttonSize: 36
            width: right.buttonWidth
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: sleepMenu.popup(sleepButton, 0, -sleepMenu.height - 6)

            Menu {
                id: sleepMenu
                objectName: "dockSleepMenu"
                width: 200

                component SleepChoice: GestureMenuItem {
                    id: choice
                    required property string mode
                    property int minutes: 0
                    readonly property bool selected: ((root.store.sleepMode?.kind || "off") === mode)
                                                     && (mode !== "minutes" || root.store.sleepMode.minutes === minutes)
                    checkable: true
                    checked: selected
                    onTriggered: {
                        if (mode === "off") root.store.sleepOff();
                        else if (mode === "end_of_track") root.store.sleepEndOfTrack();
                        else root.store.sleepMinutes(minutes);
                        // A checked Qt item toggles on click even when the same duration
                        // was selected again. Show the canonical choice after dispatch.
                        checked = Qt.binding(() => choice.selected);
                        if (choice.selected) sleepButton.confirmTimerChoice();
                    }
                }

                SleepChoice { text: qsTr("Desactivado"); mode: "off" }
                SleepChoice { text: qsTr("Al terminar la pista"); mode: "end_of_track" }
                MenuSeparator {}
                SleepChoice { text: qsTr("15 minutos"); mode: "minutes"; minutes: 15 }
                SleepChoice { text: qsTr("30 minutos"); mode: "minutes"; minutes: 30 }
                SleepChoice { text: qsTr("45 minutos"); mode: "minutes"; minutes: 45 }
                SleepChoice { text: qsTr("60 minutos"); mode: "minutes"; minutes: 60 }
            }
        }

        DockButton {
            id: eqButton
            objectName: "dockEq"
            icon: "eq"
            motion: "eq"
            visible: root.store.hasControl("eq")
            anchors.verticalCenter: parent.verticalCenter
            tooltip: qsTr("Ecualizador (E)")
            panelOpen: root.store.eqOpen
            active: root.store.eqOpen || root.store.settings.equalizer?.enabled === true
            activeColor: root.dockAccent
            audioPulse: root.audioLive && (root.store.eqOpen || root.store.settings.equalizer?.enabled === true) ? root.midEnergy : 0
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

        DockButton {
            id: queueButton
            objectName: "dockQueue"
            icon: "queue"
            motion: "queue"
            visible: root.store.hasControl("queue")
            anchors.verticalCenter: parent.verticalCenter
            tooltip: qsTr("A continuación")
            panelOpen: root.store.queueOpen
            active: root.store.queueOpen
            activeColor: root.dockAccent
            buttonSize: 36
            width: right.buttonWidth
            iconSize: 17
            iconStrokeWidth: 1.95
            baseColor: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
            onClicked: {
                root.store.eqOpen = false;
                root.store.queueOpen = !root.store.queueOpen;
            }
        }

        DockButton {
            icon: "moon"
            objectName: "dockAmbient"
            motion: "moon"
            anchors.verticalCenter: parent.verticalCenter
            tooltip: active ? qsTr("Desactivar modo ambiente") + ". " + root.ambientVolumeHint
                            : qsTr("Modo ambiente")
            active: root.ambientVolumeLocked
            activeColor: root.dockAccent
            audioPulse: root.audioLive && root.store.settings.ambientMode === true ? root.playEnergy : 0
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

            HoverHandler { id: lockedVolumeHover; enabled: root.ambientVolumeLocked }
            ToolTip.visible: lockedVolumeHover.hovered
            ToolTip.delay: 400
            ToolTip.text: root.ambientVolumeHint

            WheelHandler {
                target: null
                enabled: !root.ambientVolumeLocked
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                property real accumulated: 0
                onEnabledChanged: if (!enabled) {
                    accumulated = 0;
                    root.volumeBadgeVisible = false;
                }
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

                DockButton {
                    objectName: "dock-mute"
                    enabled: !root.ambientVolumeLocked
                    Accessible.description: root.ambientVolumeLocked ? root.ambientVolumeHint : ""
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

                DockSlider {
                    id: volumeBar
                    objectName: "dock-volume"
                    enabled: !root.ambientVolumeLocked
                    Accessible.description: root.ambientVolumeLocked ? root.ambientVolumeHint : ""
                    width: root.compactDock ? 72 : 96
                    height: 20
                    continuous: true
                    stepFraction: 0.01
                    anchors.verticalCenter: parent.verticalCenter
                    value: root.currentVolume
                    alwaysShowThumb: false
                    trackThickness: 4.0
                    trackColor: Theme.active
                    fillColor: root.dockAccent
                    Accessible.name: qsTr("Volumen")
                    onSeeked: function (fraction) {
                        root.store.setVolume(Math.round(fraction * 100) / 100);
                    }
                }
            }

            // Floating volume percentage badge when nudged by mouse wheel
            Rectangle {
                opacity: root.volumeBadgeVisible ? 1 : 0
                visible: opacity > 0.01
                anchors.bottom: parent.top
                anchors.bottomMargin: 10
                anchors.horizontalCenter: parent.horizontalCenter
                width: volBadgeText.implicitWidth + 20
                height: 24
                radius: Theme.radiusSm
                color: Theme.elevated
                border.width: 1
                border.color: Theme.glassBorderStrong
                transform: Translate {
                    y: root.volumeBadgeVisible ? 0 : 6
                    Behavior on y { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                }
                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }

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
