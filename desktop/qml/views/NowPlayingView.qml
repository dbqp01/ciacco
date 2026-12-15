import QtQuick
import QtQuick.Effects
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    clip: true
    required property var store
    property int tab: 0
    objectName: "nowScene"

    readonly property bool sceneOpen: visible && store.nowPlayingOpen && !!track
    readonly property bool mayRest: sceneOpen && Theme.controlMotion
    readonly property bool chromeHeld: controlsHover.hovered || metaHover.hovered || scenePress.active
                                        || inChromeFocus || sleepMenu.visible || store.eqOpen
                                        || store.similarOpen || store.studioOpen
    readonly property bool inChromeFocus: {
        for (let item = root.Window.window?.activeFocusItem; item; item = item.parent) {
            if (item === controls || item === meta) return true;
            if (item === root) break;
        }
        return false;
    }
    property bool resting: false
    readonly property bool chromeShown: !resting || !mayRest
    readonly property bool restPending: restDelay.running
    readonly property bool chromeAnimating: coverMotion.running || chromeFade.running

    // One deadline, never a recurring composition loop. Paused playback does
    // not hold the controls open, focused inputs and in-flight gestures do.
    function wakeChrome() {
        if (!sceneOpen) return;
        resting = false;
        if (mayRest && !chromeHeld) restDelay.restart();
    }
    function focusControls(reverse) {
        wakeChrome();
        // Wait for enabled to resolve before focus. A keyboard request is
        // explicit, so it must not depend on the pointer waking the scene.
        Qt.callLater(function() {
            if (sceneOpen) (reverse ? muteButton : playButton).forceActiveFocus(
                reverse ? Qt.BacktabFocusReason : Qt.TabFocusReason);
        });
    }
    onSceneOpenChanged: {
        restDelay.stop();
        resting = false;
        if (sceneOpen) wakeChrome();
    }
    onMayRestChanged: {
        restDelay.stop();
        resting = false;
        if (mayRest) wakeChrome();
    }
    onChromeHeldChanged: {
        if (!sceneOpen) return;
        if (chromeHeld) restDelay.stop();
        else if (mayRest && !resting) restDelay.restart();
    }

    Timer {
        id: restDelay
        interval: 1600
        onTriggered: if (root.mayRest && !root.chromeHeld) root.resting = true
    }

    HoverHandler {
        id: scenePointer
        enabled: root.sceneOpen
        property point lastWake: Qt.point(-100, -100)
        onPointChanged: {
            const here = point.position;
            if (!hovered || Math.abs(here.x - lastWake.x) + Math.abs(here.y - lastWake.y) < 3) return;
            lastWake = here;
            root.wakeChrome();
        }
        onHoveredChanged: if (!hovered) lastWake = Qt.point(-100, -100)
    }
    PointHandler {
        id: scenePress
        enabled: root.sceneOpen
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
    }

    readonly property var track: store.currentTrack
    readonly property string artistName: track && track.artists && track.artists.length > 0
                                         ? track.artists[0] : ""
    // The host projects this bit on queue entries even if the source was
    // uninstalled. Do not send this credit to a biography or image provider.
    readonly property bool temporarySource: track?.sessionOnly === true
    readonly property var artistInfo: !temporarySource && artistName.length > 0
                                      ? store.artistInfoFor(artistName) : null
    readonly property var upcoming: {
        const list = store.queue || [];
        const start = store.currentQueueIndex + 1;
        return start > 0 && start < list.length ? list.slice(start) : [];
    }

    function openArtistTab() {
        tab = 2;
        if (!temporarySource && artistName.length > 0) {
            store.loadArtistInfo(artistName, false);
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.bg
    }

    // Palette ambient wash: gives both themes a colored base even before the
    // artwork loads or when the library has no covers.
    RadialWash {
        anchors.fill: parent
        visible: !root.store.settings.liteMode
        tintA: Theme.dark
               ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b,
                         Theme.hasAmbientColor ? 0.55 : 0.24)
               : Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b,
                         Theme.hasAmbientColor ? 0.75 : 0.35)
        tintB: Theme.dark
               ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.hasAmbientColor ? 0.28 : 0.12)
               : Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.hasAmbientColor ? 0.22 : 0.10)
        tintC: Theme.dark ? Qt.rgba(1, 1, 1, 0.035) : Qt.rgba(1, 1, 1, 0.7)
        spotA: [0.2, 0.2, 0.75, 0.9]
        spotB: [0.86, 0.78, 0.64, 0.8]
        spotC: [0.52, 0.42, 0.5, 0.5]
    }

    // Blur a small texture once, rather than a window-sized layer every frame.
    Image {
        anchors.centerIn: parent
        width: 144
        height: 144
        scale: Math.max(root.width, root.height) / 110
        sourceSize: Qt.size(144, 144)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        source: root.visible && root.track && root.track.artworkId && !root.store.settings.liteMode
                ? root.store.fileUrl(root.track.artworkId) : ""
        opacity: status === Image.Ready ? (Theme.dark ? 0.80 : 0.60) : 0
        Behavior on opacity { NumberAnimation { duration: Theme.durSlow } }
        layer.enabled: source.toString().length > 0
        layer.effect: MultiEffect {
            blurEnabled: true; blur: 1; blurMax: 48
            saturation: Theme.dark ? 0.55 : 0.65; brightness: -0.04
        }
    }

    // 4.6.2 layered scrim: vertical wash plus edge vignette in both themes.
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: Theme.npScrimTop }
            GradientStop { position: 0.42; color: Theme.npScrimMid }
            GradientStop { position: 0.62; color: Theme.npScrimMid }
            GradientStop { position: 1.0; color: Theme.npScrimBot }
        }
    }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: Theme.npScrimEdge }
            GradientStop { position: 0.16; color: "transparent" }
            GradientStop { position: 0.78; color: "transparent" }
            GradientStop { position: 1.0; color: Theme.npScrimEdge }
        }
    }

    EffectCanvas {
        anchors.fill: parent
        store: root.store
        intensity: 0.82
        synOn: root.visible
    }

    // Main owns the native titlebar. Keep Back in the left gutter below its
    // drag surface without reserving another full toolbar across the window.
    IconButton {
        objectName: "nowBack"
        anchors.top: parent.top
        anchors.topMargin: Theme.titlebarHeight
        x: Math.max(2, (body.gutter - width) / 2)
        icon: "chevron-left"
        tooltip: qsTr("Volver (Esc)")
        buttonSize: 34
        iconSize: 18
        onClicked: root.store.nowPlayingOpen = false
    }

    readonly property color secondary: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
    readonly property color detail: Theme.dark ? Qt.rgba(1, 1, 1, 0.58) : Theme.textSecondary
    readonly property string qualityLabel: {
        if (!track) return "";
        const name = track.fileName || "";
        const extension = name.lastIndexOf(".");
        const sample = track.sampleRate || 0;
        const rate = track.bitRate || 0;
        return [extension >= 0 ? name.slice(extension + 1).toUpperCase() : "",
                sample ? (sample / 1000).toFixed(sample % 1000 === 0 ? 0 : 1) + " kHz" : "",
                rate ? Math.round(rate) + " kbps" : ""].filter(Boolean).join(" · ");
    }

    component MetadataLink: Text {
        id: link
        property bool navigable: true
        signal activated()
        elide: Text.ElideRight
        font.family: "Segoe UI"
        font.underline: navigable && (hover.containsMouse || activeFocus)
        textFormat: Text.PlainText
        activeFocusOnTab: navigable
        Accessible.role: navigable ? Accessible.Link : Accessible.StaticText
        Accessible.name: text
        Accessible.onPressAction: if (navigable) activated()
        Keys.onReturnPressed: if (navigable) activated()
        MouseArea {
            id: hover
            anchors.fill: parent
            enabled: link.navigable
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: link.activated()
        }
    }

    Column {
        anchors.centerIn: parent
        visible: !root.track
        spacing: 12
        AppIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: "album"
            width: 64
            height: width
            color: Theme.muted
        }
        Text {
            text: qsTr("No se está reproduciendo nada")
            color: Theme.text
            font.family: "Segoe UI"
            font.pixelSize: 24
        }
        ActionButton {
            anchors.horizontalCenter: parent.horizontalCenter
            text: qsTr("Volver")
            onClicked: root.store.nowPlayingOpen = false
        }
    }

    // 4.6.2 wide stage: 1 : 1.1 columns, fluid gutters and a bounded art
    // size. Only the left column scrolls when long metadata needs more room.
    Item {
        id: body
        visible: !!root.track
        readonly property real gutter: Math.max(28, Math.min(72, root.width * 0.04))
        readonly property real gap: Math.max(32, gutter)
        readonly property real inset: Math.max(20, Math.min(40, root.width * 0.025))
        anchors.fill: parent
        anchors.topMargin: Math.max(46, Theme.titlebarHeight) + 4
        anchors.bottomMargin: 28
        anchors.leftMargin: gutter
        anchors.rightMargin: gutter

        Flickable {
            id: hero
            objectName: "nowHero"
            width: Math.max(0, (parent.width - body.gap) / 2.1)
            height: parent.height
            // Budget against the available height as well as the column.
            // Resting scales only the artwork/metadata, not the pane or controls.
            readonly property real coverSize: Math.max(128, Math.floor(Math.min(480,
                width - 26, height * 0.57, root.height * 0.46)))
            readonly property real restSize: Math.min(width - 22, coverSize * 1.22)
            contentWidth: width
            contentHeight: Math.max(height, heroInner.height + 16)
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            flickableDirection: Flickable.VerticalFlick
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            Column {
                id: heroInner
                anchors.horizontalCenter: parent.horizontalCenter
                y: Math.max(8, (hero.height - height) / 2)
                width: Math.min(hero.width, Math.max(320, hero.coverSize))
                spacing: 10

                Item {
                    width: parent.width
                    height: hero.coverSize + 12

                    // Light spilled under the artwork, like 4.6.2's cover reflection.
                    RadialWash {
                        x: stage.x - stage.width * 0.08
                        y: stage.y + stage.height - stage.height * 0.08
                        width: stage.width * 1.16
                        height: stage.height * 0.3
                        visible: !!root.track && !root.store.settings.liteMode
                        opacity: root.store.playing ? 1 : 0.55
                        tintA: Theme.dark
                               ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, 0.42)
                               : Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, 0.30)
                        tintB: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.dark ? 0.22 : 0.14)
                        spotA: [0.5, 0.12, 0.52, 0.9]
                        spotB: [0.5, 0.08, 0.36, 0.7]
                        Behavior on opacity { NumberAnimation { duration: Theme.motion ? 360 : 0 } }
                    }

                    Item {
                        id: stage
                        objectName: "nowCover"
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: hero.coverSize
                        height: width
                        transformOrigin: Item.Top
                        scale: root.chromeShown ? 1 : hero.restSize / hero.coverSize
                        Behavior on scale {
                            NumberAnimation { id: coverMotion; duration: Theme.controlMotion ? 230 : 0; easing.type: Easing.OutCubic }
                        }

                        SoftShadow {
                            anchors.fill: parent
                            radius: 14
                            color: Theme.shadowColor
                            fillColor: Theme.dark ? "#161618" : "#ffffff"
                            blur: 0.8
                            verticalOffset: 22
                            blurMax: 56
                        }

                        Rectangle {
                            anchors.fill: parent
                            visible: !cover.visible
                            radius: 14
                            color: Theme.dark ? "#121212" : Theme.coverBg
                            AppIcon {
                                anchors.centerIn: parent
                                width: 36
                                height: width
                                name: "album"
                                color: Theme.muted
                                strokeWidth: 1.35
                            }
                        }
                        CoverArt {
                            id: cover
                            anchors.fill: parent
                            visible: !!root.track && !!root.track.artworkId
                            animateReveal: true
                            radius: 14
                            masked: true
                            title: root.track ? root.track.title : ""
                            source: root.track && root.track.artworkId ? root.store.fileUrl(root.track.artworkId) : ""
                            scale: 1 + (Theme.motion && root.store.playing ? 0.012 * Math.min(1, root.store.meters.low * 2) : 0)
                        }
                        // Inset rim highlight along the cover's top edge.
                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.leftMargin: 18
                            anchors.rightMargin: 18
                            height: 1
                            color: Theme.sheenTop
                            opacity: 0.75
                        }
                    }
                }

                Item {
                    id: meta
                    objectName: "nowMetadata"
                    width: parent.width
                    height: Math.max(76, details.implicitHeight)
                    transform: Translate {
                        y: root.chromeShown ? 0 : hero.restSize - hero.coverSize
                        Behavior on y { NumberAnimation { duration: Theme.controlMotion ? 230 : 0; easing.type: Easing.OutCubic } }
                    }
                    HoverHandler { id: metaHover; enabled: root.chromeShown }

                    Column {
                        id: details
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: parent.width
                        spacing: 3
                        Text {
                            objectName: "nowTrackTitle"
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: Math.max(1, parent.width - 2 * (love.width + 4))
                            text: root.track ? root.track.title || root.track.fileName || "" : ""
                            textFormat: Text.PlainText
                            color: Theme.text
                            font.family: "Segoe UI"
                            font.pixelSize: 25
                            horizontalAlignment: Text.AlignHCenter
                            font.letterSpacing: -0.36
                            font.weight: 600
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 31
                            elide: Text.ElideRight
                        }

                        Flow {
                            id: artistRow
                            width: Math.min(parent.width, artistRow.implicitWidth)
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: 4
                            Row {
                                visible: root.store.playing
                                spacing: 2.5
                                width: 21
                                height: 20
                                Repeater {
                                    model: 3
                                    delegate: Rectangle {
                                        required property int index
                                        width: 3
                                        radius: 1.5
                                        anchors.bottom: parent.bottom
                                        anchors.bottomMargin: 3
                                        color: Theme.accent
                                        opacity: root.store.playing ? 0.85 : 0.65
                                        height: !Theme.motion || !root.store.playing ? 4
                                                : 4 + 11 * Math.min(1, (root.store.meters[["low", "mid", "high"][index]] || 0) * 2)
                                        Behavior on height { NumberAnimation { duration: Theme.motion ? 120 : 0 } }
                                    }
                                }
                            }
                            Repeater {
                                id: artists
                                model: !root.track ? [] : root.track.artists?.length ? root.track.artists
                                                       : root.track.albumArtists || []
                                delegate: MetadataLink {
                                    required property string modelData
                                    required property int index
                                    objectName: "nowArtist" + index
                                    navigable: !root.temporarySource
                                    width: Math.min(implicitWidth, details.width)
                                    height: 20
                                    font.pixelSize: 15
                                    color: Theme.text
                                    opacity: 0.82
                                    text: modelData + (index + 1 < artists.count ? "," : "")
                                    onActivated: if (navigable) root.store.openArtist(modelData)
                                }
                            }
                            Text {
                                visible: artists.count === 0
                                text: qsTr("Artista desconocido")
                                color: root.secondary
                                font.family: "Segoe UI"
                                font.pixelSize: 15
                            }
                        }

                        Row {
                            id: albumRow
                            anchors.horizontalCenter: parent.horizontalCenter
                            opacity: root.chromeShown ? 1 : 0
                            enabled: root.chromeShown
                            Accessible.ignored: !enabled
                            Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
                            spacing: 8
                            MetadataLink {
                                objectName: "nowAlbum"
                                width: Math.min(implicitWidth, details.width * 0.46)
                                text: root.track && root.track.albumTitle ? root.track.albumTitle : qsTr("Álbum desconocido")
                                navigable: !!root.track && !!root.track.albumKey
                                font.pixelSize: 13
                                color: root.secondary
                                onActivated: root.store.openAlbum(root.track.albumKey)
                            }
                            Text {
                                visible: !!text
                                text: root.track && root.track.year > 0 ? String(root.track.year) : ""
                                color: root.secondary
                                font.family: "Segoe UI"
                                font.pixelSize: 13
                            }
                            Text {
                                objectName: "nowQuality"
                                width: Math.min(implicitWidth, details.width * 0.40)
                                visible: !!text
                                text: root.qualityLabel
                                textFormat: Text.PlainText
                                color: root.detail
                                font.family: "Segoe UI"
                                font.pixelSize: 13
                                elide: Text.ElideRight
                            }
                        }
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            visible: !!text
                            text: root.store.sleepRemainingSec > 0
                                  ? qsTr("Duerme en ") + root.store.formatTime(root.store.sleepRemainingSec * 1000)
                                  : (root.track?.moodLabel || "")
                            color: root.store.sleepRemainingSec > 0 ? Theme.warning : root.secondary
                            textFormat: Text.PlainText
                            font.family: "Segoe UI"
                            font.pixelSize: 13
                            elide: Text.ElideRight
                        }
                    }
                    IconButton {
                        id: love
                        objectName: "nowLove"
                        anchors.right: parent.right
                        anchors.top: parent.top
                        opacity: root.chromeShown ? 1 : 0
                        enabled: root.chromeShown
                        Accessible.ignored: !enabled
                        Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
                        buttonSize: 30
                        iconSize: 16
                        icon: "heart"
                        circular: true
                        motion: "heart"
                        filledIcon: !!root.track && root.track.love > 0
                        tooltip: qsTr("Me gusta")
                        baseColor: filledIcon ? Theme.love : root.secondary
                        onClicked: if (root.track) root.store.toggleLove(root.track)
                    }
                }

                Item {
                    id: controlsSlot
                    width: Math.min(heroInner.width, Math.max(320, hero.coverSize))
                    anchors.horizontalCenter: parent.horizontalCenter
                    height: 112
                    HoverHandler { id: controlsHover; enabled: root.chromeShown }
                    Item {
                        id: controls
                        objectName: "nowControls"
                        anchors.fill: parent
                        opacity: root.chromeShown ? 1 : 0
                        enabled: root.chromeShown && !wakeShield.pressed
                        Accessible.ignored: !enabled
                        Behavior on opacity {
                            NumberAnimation { id: chromeFade; duration: Theme.controlFade; easing.type: Easing.OutCubic }
                        }
                        // The slot is permanent: hitboxes do not change when
                        // transparency changes or when the cover grows.

                        readonly property real volume: root.store.player?.volume ?? 0.75
                        Row {
                            id: transport
                            objectName: "nowTransport"
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: 12

                            IconButton {
                                icon: "shuffle"
                                objectName: "nowShuffle"
                                buttonSize: 44
                                iconSize: 23
                                active: root.store.shuffle
                                tooltip: qsTr("Aleatorio")
                                anchors.verticalCenter: parent.verticalCenter
                                onClicked: root.store.toggleShuffle()
                            }

                            IconButton {
                                icon: "prev"
                                objectName: "nowPrevious"
                                filledIcon: true
                                buttonSize: 44
                                iconSize: 30
                                tooltip: qsTr("Anterior")
                                anchors.verticalCenter: parent.verticalCenter
                                onClicked: root.store.previous()
                            }

                            Item {
                                id: playButton
                                objectName: "nowPlay"
                                width: 48
                                height: 48
                                activeFocusOnTab: true
                                Accessible.role: Accessible.Button
                                Accessible.name: root.store.playing ? qsTr("Pausa") : qsTr("Reproducir")
                                Accessible.onPressAction: root.store.togglePlay()
                                Keys.onReturnPressed: root.store.togglePlay()
                                Keys.onSpacePressed: root.store.togglePlay()
                                scale: !Theme.motion ? 1 : playArea.pressed ? 0.9 : playArea.containsMouse ? 1.08 : 1
                                Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                Rectangle {
                                    anchors.fill: parent
                                    radius: width / 2
                                    color: Theme.accent
                                    border.width: parent.activeFocus ? 3 : 0
                                    border.color: Theme.accentText
                                }
                                PlayGlyph {
                                    anchors.centerIn: parent
                                    size: 23
                                    playing: root.store.playing
                                    color: Theme.accentText
                                }
                                MouseArea {
                                    id: playArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.store.togglePlay()
                                }
                            }

                            IconButton {
                                icon: "next"
                                objectName: "nowNext"
                                filledIcon: true
                                buttonSize: 44
                                iconSize: 30
                                tooltip: qsTr("Siguiente")
                                anchors.verticalCenter: parent.verticalCenter
                                onClicked: root.store.next()
                            }

                            IconButton {
                                objectName: "nowRepeat"
                                icon: root.store.loopMode === "one" ? "repeat-one" : "repeat"
                                buttonSize: 44
                                iconSize: 23
                                active: root.store.loopMode !== "off"
                                tooltip: qsTr("Repetir")
                                anchors.verticalCenter: parent.verticalCenter
                                onClicked: root.store.cycleLoop()
                            }
                        }

                        Item {
                            anchors.top: transport.bottom
                            anchors.topMargin: 2
                            width: parent.width
                            height: 20
                            Text {
                                id: elapsed
                                width: Math.max(42, implicitWidth)
                                anchors.verticalCenter: parent.verticalCenter
                                horizontalAlignment: Text.AlignRight
                                text: root.store.formatTime(root.store.positionMs)
                                color: root.secondary
                                font.family: "Segoe UI"
                                font.pixelSize: 11
                            }
                            SeekBar {
                                objectName: "nowSeek"
                                anchors.left: elapsed.right
                                anchors.leftMargin: 8
                                anchors.right: duration.left
                                anchors.rightMargin: 8
                                anchors.verticalCenter: parent.verticalCenter
                                value: root.store.progressFraction
                                interactionKey: root.store.playbackInteractionKey
                                stepFraction: root.store.durationMs > 0 ? 5000 / root.store.durationMs : 0.02
                                wavy: true
                                playing: root.store.playing
                                level: root.store.meters.level
                                onSeeked: function(fraction) { root.store.seekFraction(fraction); }
                            }
                            Text {
                                id: duration
                                width: Math.max(42, implicitWidth)
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.store.formatTime(root.store.durationMs)
                                color: root.detail
                                font.family: "Segoe UI"
                                font.pixelSize: 11
                            }
                        }
                        Row {
                            anchors.bottom: parent.bottom
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: 6
                            IconButton {
                                id: timerButton
                                objectName: "nowSleep"
                                icon: "timer"
                                buttonSize: 36
                                iconSize: 17
                                tooltip: qsTr("Temporizador")
                                active: (root.store.sleepMode?.kind || "off") !== "off"
                                onClicked: sleepMenu.popup(timerButton, 0, -sleepMenu.height - 6)

                                Menu {
                                    id: sleepMenu
                                    width: 200

                                    MenuItem {
                                        text: qsTr("Desactivar")
                                        onTriggered: root.store.sleepOff()
                                    }
                                    MenuItem {
                                        text: qsTr("Al final de la pista")
                                        onTriggered: root.store.sleepEndOfTrack()
                                    }
                                    MenuSeparator {}
                                    MenuItem { text: qsTr("15 minutos"); onTriggered: root.store.sleepMinutes(15) }
                                    MenuItem { text: qsTr("30 minutos"); onTriggered: root.store.sleepMinutes(30) }
                                    MenuItem { text: qsTr("45 minutos"); onTriggered: root.store.sleepMinutes(45) }
                                    MenuItem { text: qsTr("60 minutos"); onTriggered: root.store.sleepMinutes(60) }
                                }
                            }
                            IconButton {
                                objectName: "nowEq"
                                icon: "eq"
                                buttonSize: 36
                                iconSize: 17
                                tooltip: qsTr("Ecualizador")
                                active: root.store.settings.eqEnabled === true
                                onClicked: {
                                    root.store.queueOpen = false;
                                    root.store.eqOpen = true;
                                }
                            }
                            IconButton {
                                objectName: "nowAmbient"
                                icon: "moon"
                                buttonSize: 36
                                iconSize: 17
                                tooltip: active ? qsTr("Desactivar modo ambiente") : qsTr("Modo ambiente")
                                active: root.store.settings.ambientMode === true
                                onClicked: root.store.setAmbientMode(!active)
                            }
                            Item {
                                width: 128
                                height: 36
                                WheelHandler {
                                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                                    onWheel: function(event) {
                                        if (event.modifiers & (Qt.ControlModifier | Qt.MetaModifier)) return;
                                        const delta = event.angleDelta.y || event.angleDelta.x;
                                        if (!delta) return;
                                        const step = event.modifiers & Qt.ShiftModifier ? 0.005 : 0.025;
                                        root.store.setVolume(controls.volume + delta / 120 * step);
                                        event.accepted = true;
                                    }
                                }
                                IconButton {
                                    id: muteButton
                                    objectName: "nowMute"
                                    icon: controls.volume <= 0 ? "volume-mute" : controls.volume < 0.5 ? "volume-low" : "volume"
                                    buttonSize: 36
                                    iconSize: 17
                                    tooltip: controls.volume <= 0 ? qsTr("Activar sonido")
                                             : qsTr("Volumen %1 %").arg(Math.round(controls.volume * 100) || "<1")
                                    onClicked: root.store.toggleMute()
                                }
                                SeekBar {
                                    objectName: "nowVolume"
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 84
                                    height: 20
                                    continuous: true
                                    alwaysShowThumb: false
                                    stepFraction: 0.05
                                    trackThickness: 4
                                    value: controls.volume
                                    Accessible.name: qsTr("Volumen")
                                    onSeeked: function(fraction) { root.store.setVolume(fraction); }
                                }
                            }
                        }
                    }
                    // A click/touch delivered without preceding hover wakes
                    // the scene only. Keep the grab until release.
                    MouseArea {
                        id: wakeShield
                        anchors.fill: parent
                        enabled: !controls.enabled || pressed
                        preventStealing: true
                        onPressed: root.wakeChrome()
                    }
                }
            }
        }

        Item {
            id: pane
            objectName: "nowPane"
            anchors.left: hero.right
            anchors.leftMargin: body.gap + body.inset + 1
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom

            Rectangle {
                id: divider
                objectName: "nowDivider"
                x: -body.inset - 1
                height: parent.height
                width: 1
                color: Theme.border
            }

            Row {
                id: tabs
                width: Math.max(0, Math.min(360, parent.width - 132))
                height: 44
                readonly property real middle: Math.max(112, width / 3)

                Repeater {
                    id: tabRepeater
                    model: [qsTr("Letra"), qsTr("A continuación"), qsTr("Artista")]

                    delegate: Button {
                        id: panelTab
                        required property int index
                        required property string modelData
                        objectName: "nowTab" + index
                        width: index === 1 ? tabs.middle : Math.max(0, (tabs.width - tabs.middle) / 2)
                        height: tabs.height
                        padding: 0
                        text: modelData
                        hoverEnabled: true
                        Accessible.role: Accessible.PageTab
                        Accessible.selected: root.tab === index
                        onClicked: {
                            if (index === 2) root.openArtistTab();
                            else root.tab = index;
                        }
                        background: Rectangle {
                            radius: 6
                            color: "transparent"
                            border.color: panelTab.visualFocus ? Theme.focusRing : "transparent"
                        }
                        contentItem: Text {
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            text: panelTab.text
                            color: root.tab === panelTab.index || panelTab.hovered ? Theme.text : root.secondary
                            font.family: "Segoe UI"
                            font.pixelSize: 15
                            font.weight: 600
                            elide: Text.ElideRight
                        }
                    }
                }
            }

            Rectangle {
                id: tabUnderline
                y: tabs.y + tabs.height - height
                height: 3
                radius: 1.5
                color: Theme.ink
                readonly property Item activeTab: root.tab >= 0 && root.tab < tabRepeater.count
                                                  ? tabRepeater.itemAt(root.tab) : null
                x: activeTab ? activeTab.x + (activeTab.width - width) / 2 : 0
                width: activeTab ? Math.min(56, activeTab.width * 0.7) : 0
                visible: activeTab !== null
                Behavior on x { NumberAnimation { duration: Theme.motion ? 340 : 0; easing.type: Easing.OutBack; easing.overshoot: 0.72 } }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                height: 1
                color: Theme.border
            }

            // Keep the native floating player accessible without duplicating
            // the window's controls. The queue drawer also sits below this view.
            Rectangle {
                anchors.fill: nowFloat
                z: nowFloat.z - 1
                visible: !nowFloat.active && nowFloat.visible
                radius: Theme.radiusSm
                color: Qt.rgba(Theme.elevated.r, Theme.elevated.g, Theme.elevated.b, 0.72)
                border.width: 1
                border.color: Theme.border
            }

            IconButton {
                id: nowFloat
                objectName: "nowFloat"
                anchors.right: parent.right
                anchors.rightMargin: root.tab === 0 ? 86 : root.tab === 1 ? 38 : 0
                anchors.verticalCenter: tabs.verticalCenter
                icon: "floating"
                buttonSize: 30
                iconSize: 15
                tooltip: qsTr("Reproductor flotante")
                active: root.store.settings.floatingPlayerEnabled === true
                onClicked: {
                    const next = root.store.settings.floatingPlayerEnabled !== true;
                    root.store.setSetting("floatingPlayerEnabled", next);
                    root.store.floatingOpen = next;
                }
            }

            IconButton {
                visible: root.tab === 1
                objectName: "nowFullQueue"
                anchors.right: parent.right
                anchors.verticalCenter: tabs.verticalCenter
                icon: "queue"
                buttonSize: 30
                iconSize: 17
                tooltip: qsTr("Abrir cola completa")
                onClicked: {
                    root.store.eqOpen = false;
                    root.store.queueOpen = true;
                }
            }

            // Lyrics
            Item {
                id: lyricsTab
                visible: root.tab === 0
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.bottom: parent.bottom

                // 4.6.2 keeps the actions behind one compact "Letras" trigger.
                // Progress and errors live outside the popup so closing it
                // (or having an existing lyric) never hides the result.
                Button {
                    id: lyricsMenuTrigger
                    objectName: "lyricsMenuTrigger"
                    visible: !root.store.remoteLyricsUnavailable
                    anchors.right: parent.right
                    y: tabs.width + width + 16 < parent.width ? -tabs.height / 2 - height / 2 : 10
                    height: 30
                    width: 78
                    text: qsTr("Letras")
                    enabled: !!root.track
                    Accessible.name: qsTr("Opciones de letra")
                    onClicked: lyricsMenu.open()
                    background: Rectangle {
                        radius: Theme.radiusSm
                        color: lyricsMenuTrigger.hovered || lyricsMenu.opened ? Theme.hover
                               : Qt.rgba(Theme.elevated.r, Theme.elevated.g, Theme.elevated.b, 0.72)
                        border.width: lyricsMenuTrigger.visualFocus ? 2 : 1
                        border.color: lyricsMenuTrigger.visualFocus ? Theme.focusRing : Theme.border
                    }
                    contentItem: Item {
                        Row {
                            anchors.centerIn: parent
                            spacing: 6
                            AppIcon {
                                width: 14
                                height: 14
                                anchors.verticalCenter: parent.verticalCenter
                                visible: !root.store.lyricsAligning
                                name: "lyrics"
                                color: Theme.textSecondary
                            }
                            BusyIndicator {
                                width: 14
                                height: 14
                                anchors.verticalCenter: parent.verticalCenter
                                running: root.store.lyricsAligning && lyricsTab.visible
                                visible: running
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: lyricsMenuTrigger.text
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 12
                                font.weight: 600
                            }
                        }
                    }

                    Menu {
                        id: lyricsMenu
                        objectName: "lyricsMenu"
                        popupType: Popup.Item
                        x: lyricsMenuTrigger.width - width
                        y: lyricsMenuTrigger.height + 8
                        width: 272
                        padding: 5
                        readonly property bool busy: root.store.lyricsAligning || root.store.lyricsLoading
                        readonly property bool hasWords: root.store.lyricsData.hasWordTiming === true
                        readonly property bool localOnly: root.store.settings.downloadLyricsOnline === false
                        readonly property string modelNotice: {
                            const st = root.store.localAlignStatus;
                            if (st && st.supported === true && st.ready !== true)
                                return qsTr("Se descargará el modelo local la primera vez.");
                            return qsTr("La primera vez puede descargarse el modelo local.");
                        }
                        readonly property string modelDownloadNotice: {
                            if (!root.store.lyricsAligning || root.store.localAlignBusy !== true) return "";
                            const pct = Math.round((root.store.localAlignProgress || 0) * 100);
                            return pct > 0
                                    ? qsTr("Preparando el motor de letras… %1 %").arg(pct)
                                    : qsTr("Preparando el motor de letras…");
                        }
                        readonly property string trackKey: root.store.playbackInteractionKey
                        // Basic's ListView defers layout and culls the last added
                        // row. Resolve all four hit targets before the first click.
                        onAboutToShow: {
                            const rows = contentItem as ListView;
                            if (rows) {
                                rows.displayMarginEnd = count * itemAt(0).height;
                                rows.forceLayout();
                            }
                        }
                        onTrackKeyChanged: if (visible) close()
                        background: Rectangle {
                            radius: 10
                            color: Theme.elevated
                            border.color: Theme.borderStrong
                        }

                        component LyricsOption: MenuItem {
                            id: option
                            property string symbol: "lyrics"
                            property bool offered: true
                            property string hint: ""
                            visible: offered
                            height: offered ? 34 : 0
                            Accessible.description: hint
                            ToolTip.visible: highlighted && hint.length > 0
                            ToolTip.text: hint
                            ToolTip.delay: 350
                            leftPadding: 9
                            rightPadding: 9
                            contentItem: Row {
                                spacing: 9
                                opacity: option.enabled ? 1 : 0.48
                                AppIcon {
                                    width: 14
                                    height: 14
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: option.symbol
                                    color: Theme.textSecondary
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    font.family: Theme.font
                                    font.pixelSize: 13
                                    text: option.text
                                    color: Theme.text
                                }
                            }
                            background: Rectangle {
                                radius: 6
                                color: option.highlighted ? Theme.hover : "transparent"
                            }
                        }

                        LyricsOption {
                            objectName: "refreshCurrentLyrics"
                            enabled: !lyricsMenu.busy
                            text: lyricsMenu.localOnly ? qsTr("Actualizar letra local") : qsTr("Buscar letras en LRCLIB")
                            symbol: "refresh"
                            hint: !lyricsMenu.localOnly && root.store.settings.localSyncPlan !== "lite"
                                  ? qsTr("Si falta la sincronización, se alineará la letra. ") + lyricsMenu.modelNotice : ""
                            onTriggered: root.store.requestLyrics(!lyricsMenu.localOnly)
                        }
                        LyricsOption {
                            objectName: "openCurrentLyricsStudio"
                            text: qsTr("Corregir tiempos")
                            symbol: "edit"
                            offered: root.store.hasSyncedLyrics
                            enabled: offered && !lyricsMenu.busy
                            onTriggered: root.store.studioOpen = true
                        }
                        LyricsOption {
                            objectName: lyricsMenu.hasWords ? "repairCurrentLyrics" : "alignCurrentLyrics"
                            enabled: !lyricsMenu.busy
                            text: root.store.lyricsAligning ? qsTr("Alineando…")
                                  : lyricsMenu.hasWords ? qsTr("Reparar sincronización")
                                  : lyricView.hasText ? qsTr("Alinear a la palabra") : qsTr("Generar letras")
                            symbol: "sparkle"
                            hint: !lyricView.hasText && root.store.settings.localSyncPlan === "lite"
                                  ? qsTr("Para crear la letra desde el audio, elige Turbo, Studio o Smart.")
                                  : lyricsMenu.modelNotice
                            onTriggered: root.store.requestAlignment(lyricsMenu.hasWords, false)
                        }
                        LyricsOption {
                            objectName: "regenerateCurrentLyrics"
                            text: qsTr("Regenerar letra desde el audio")
                            symbol: "sparkle"
                            offered: lyricsMenu.hasWords && root.store.settings.localSyncPlan !== "lite"
                            enabled: offered && !lyricsMenu.busy
                            hint: qsTr("Se reescribirá la letra actual. ") + lyricsMenu.modelNotice
                            onTriggered: root.store.requestAlignment(false, true)
                        }
                    }
                }

                Text {
                    id: lyricsFeedback
                    objectName: "lyricsFeedback"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: lyricsMenuTrigger.bottom
                    anchors.topMargin: 10
                    visible: text.length > 0
                    text: lyricsMenu.modelDownloadNotice.length > 0
                          ? lyricsMenu.modelDownloadNotice
                          : (root.store.lyricsAlignmentStatus || root.store.lyricsError)
                    textFormat: Text.PlainText
                    font.family: Theme.font
                    font.pixelSize: 13
                    color: root.store.remoteLyricsUnavailable ? Theme.textSecondary
                           : root.store.lyricsAlignmentState === "succeeded" ? Theme.success
                           : root.store.lyricsAligning ? Theme.textSecondary : Theme.warning
                    wrapMode: Text.Wrap
                    maximumLineCount: 4
                    elide: Text.ElideRight
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                    HoverHandler { id: feedbackHover }
                    ToolTip.visible: feedbackHover.hovered && truncated
                    ToolTip.text: text
                }

                SyncedLyrics {
                    id: lyricView
                    visible: !root.store.remoteLyricsUnavailable && (!root.store.lyricsAligning || hasText)
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: lyricsFeedback.visible ? lyricsFeedback.bottom : lyricsMenuTrigger.bottom
                    anchors.topMargin: 16
                    anchors.bottom: parent.bottom
                    trackKey: root.track ? root.store.playbackInteractionKey : ""
                    lyrics: root.track ? root.store.lyricsData : null
                    loading: root.store.lyricsLoading
                    positionMs: root.store.positionMs
                    playing: root.store.playing && !root.store.studioOpen
                    heuristic: root.store.settings.karaokeHeuristic !== false
                    onSeekRequested: function(ms) { root.store.seekTo(ms); }
                    onRefreshRequested: root.store.requestLyrics()
                }
            }

            // Upcoming queue
            ListView {
                id: upcomingList
                visible: root.tab === 1
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.topMargin: 12
                anchors.bottom: parent.bottom
                clip: true
                model: root.upcoming
                spacing: 2
                boundsBehavior: Flickable.StopAtBounds

                delegate: Rectangle {
                    required property int index
                    required property var modelData
                    width: upcomingList.width
                    height: 50
                    radius: Theme.radiusSm
                    color: rowHover.hovered ? Theme.hover : "transparent"

                    CoverArt {
                        x: 4
                        width: 34
                        height: 34
                        anchors.verticalCenter: parent.verticalCenter
                        radius: Theme.radiusSm
                        title: modelData.title || ""
                        source: modelData.artworkId ? root.store.fileUrl(modelData.artworkId) : ""
                    }

                    Text {
                        x: 50
                        width: parent.width - 50 - 150
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.title || ""
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        width: 140
                        anchors.verticalCenter: parent.verticalCenter
                        horizontalAlignment: Text.AlignRight
                        text: modelData.artist || ""
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.store.playQueueIndex(root.store.currentQueueIndex + 1 + index)
                    }

                    HoverHandler { id: rowHover }
                }

                Column {
                    anchors.centerIn: parent
                    width: 300
                    spacing: 6
                    visible: root.upcoming.length === 0

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: qsTr("No hay más pistas en la cola.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                    }
                }
            }

            // Artist
            Flickable {
                id: artistTab
                visible: root.tab === 2
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.bottom: parent.bottom
                anchors.topMargin: 12
                contentWidth: width
                contentHeight: artistColumn.height
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                Column {
                    id: artistColumn
                    width: parent.width - 12
                    spacing: 12

                    Row {
                        spacing: 14

                        CoverArt {
                            width: 76
                            height: 76
                            radius: Theme.radiusMd
                            title: root.artistName
                            source: root.artistInfo
                                    ? (root.artistInfo.imagePath
                                       ? root.store.fileUrl(root.artistInfo.imagePath)
                                       : (root.artistInfo.imageUrl || ""))
                                    : ""
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4

                            Text {
                                text: root.artistName.length > 0 ? root.artistName : qsTr("Artista")
                                textFormat: Text.PlainText
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 22
                                font.weight: 700
                            }

                            Text {
                                visible: !root.temporarySource
                                text: root.store.artistInfoLoading === root.artistName
                                      ? qsTr("Cargando biografía…")
                                      : (root.artistInfo ? qsTr("Biografía local") : qsTr("Sin biografía descargada"))
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }

                            ActionButton {
                                text: qsTr("Actualizar")
                                icon: "refresh"
                                small: true
                                visible: !root.temporarySource
                                enabled: !root.temporarySource && root.artistName.length > 0
                                onClicked: root.store.loadArtistInfo(root.artistName, true)
                            }
                        }
                    }

                    Text {
                        width: parent.width
                        objectName: "nowArtistBiography"
                        text: root.temporarySource
                              ? qsTr("Para esta fuente, Ciacco no consulta biografías en otros servicios.")
                              : root.artistInfo && root.artistInfo.biography
                              ? root.artistInfo.biography
                              : qsTr("Descarga la información del artista desde Ajustes o con el botón Actualizar.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        lineHeight: 1.45
                        wrapMode: Text.WordWrap
                        textFormat: Text.PlainText
                    }

                    Column {
                        width: parent.width
                        spacing: 4
                        visible: root.artistInfo && root.artistInfo.similarArtists
                                 && root.artistInfo.similarArtists.length > 0

                        SectionLabel { caption: qsTr("Artistas similares") }

                        Repeater {
                            model: root.artistInfo && root.artistInfo.similarArtists
                                   ? root.artistInfo.similarArtists : []

                            ActionButton {
                                text: modelData.name
                                small: true
                                onClicked: root.store.openArtist(modelData.name)
                            }
                        }
                    }
                }
            }
        }
    }
}
