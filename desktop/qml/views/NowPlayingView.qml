import QtQuick
import QtQuick.Effects
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    clip: true
    required property var store
    property int tab: 0

    readonly property var track: store.currentTrack
    readonly property string artistName: track && track.artists && track.artists.length > 0
                                         ? track.artists[0] : ""
    readonly property var artistInfo: artistName.length > 0 ? store.artistInfoFor(artistName) : null
    readonly property var upcoming: {
        const list = store.queue || [];
        const start = store.currentQueueIndex + 1;
        return start > 0 && start < list.length ? list.slice(start) : [];
    }

    function openArtistTab() {
        tab = 2;
        if (artistName.length > 0) {
            store.loadArtistInfo(artistName, false);
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.bg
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
        opacity: status === Image.Ready ? (Theme.dark ? 0.51 : 0.32) : 0
        Behavior on opacity { NumberAnimation { duration: Theme.durSlow } }
        layer.enabled: source.toString().length > 0
        layer.effect: MultiEffect { blurEnabled: true; blur: 1; blurMax: 48 }
    }

    EffectCanvas {
        anchors.fill: parent
        store: root.store
        intensity: 0.62
        synOn: root.visible
    }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.24) }
            GradientStop { position: 0.65; color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.84) }
        }
    }

    // ----- Top bar -----
    Item {
        id: topBar
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: Theme.titlebarHeight
        height: 48

        IconButton {
            x: 14
            anchors.verticalCenter: parent.verticalCenter
            icon: "chevron-down"
            tooltip: qsTr("Cerrar reproducción")
            buttonSize: 30
            iconSize: 15
            onClicked: root.store.nowPlayingOpen = false
        }

        Text {
            anchors.left: parent.left
            anchors.leftMargin: 52
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Volver")
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.store.nowPlayingOpen = false
            }
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            font.weight: 600
            font.letterSpacing: 0
        }

        Row {
            anchors.right: parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2

            IconButton {
                icon: root.track && root.track.love > 0 ? "heart" : "heart"
                filledIcon: root.track && root.track.love > 0
                active: root.track && root.track.love > 0
                tooltip: qsTr("Favorita")
                baseColor: root.track && root.track.love > 0 ? Theme.love : Theme.textSecondary
                onClicked: if (root.track) { root.store.toggleLove(root.track); }
            }

            IconButton {
                icon: "queue"
                active: root.store.queueOpen
                tooltip: qsTr("Cola")
                onClicked: root.store.queueOpen = !root.store.queueOpen
            }

            IconButton {
                icon: "sleep"
                tooltip: qsTr("Temporizador")
                onClicked: sleepMenu.popup()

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
                icon: "floating"
                tooltip: qsTr("Reproductor flotante")
                active: root.store.settings.floatingPlayerEnabled === true
                onClicked: {
                    const next = root.store.settings.floatingPlayerEnabled !== true;
                    root.store.setSetting("floatingPlayerEnabled", next);
                    root.store.floatingOpen = next;
                }
            }
        }
    }

    // ----- Body -----
    Item {
        id: body
        anchors.left: parent.left
        anchors.leftMargin: Math.max(36, (root.width - 1380) / 2)
        anchors.right: parent.right
        anchors.rightMargin: anchors.leftMargin
        anchors.top: topBar.bottom
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 24

        // Left: cover + transport
        Item {
            id: left
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: Math.min(540, parent.width * 0.44)

            readonly property real coverSize: Math.floor(Math.min(width - 32, height - 220, 480))

            CoverArt {
                id: cover
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.top: parent.top
                anchors.topMargin: Math.max(0, (parent.height - height - 220) / 2)
                width: parent.coverSize
                height: parent.coverSize
                animateReveal: true
                radius: Theme.radiusLg
                masked: true
                title: root.track ? root.track.title : ""
                source: root.track && root.track.artworkId ? root.store.fileUrl(root.track.artworkId) : ""
                scale: 1 + (Theme.motion && root.store.playing ? 0.012 * Math.min(1, root.store.meters.low * 2) : 0)
            }

            Text {
                id: titleText
                anchors.top: cover.bottom
                anchors.left: cover.left
                anchors.right: cover.right
                anchors.topMargin: 16
                horizontalAlignment: Text.AlignLeft
                text: root.track ? root.track.title : qsTr("Nada en reproducción")
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: left.coverSize > 320 ? 29 : 23
                font.letterSpacing: -0.65
                font.weight: 700
                elide: Text.ElideRight
            }

            Text {
                anchors.left: cover.left
                anchors.right: cover.right
                anchors.top: titleText.bottom
                anchors.topMargin: 1
                horizontalAlignment: Text.AlignLeft
                text: root.track
                      ? (root.track.artists || []).join(", ")
                        + (root.track.albumTitle ? "  ·  " + root.track.albumTitle : "")
                      : ""
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 15
                elide: Text.ElideRight
            }

            Row {
                id: transport
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.top: titleText.bottom
                anchors.topMargin: 44
                spacing: left.coverSize > 300 ? 14 : 8

                IconButton {
                    icon: "shuffle"
                    buttonSize: 38
                    iconSize: 22
                    active: root.store.shuffle
                    tooltip: qsTr("Aleatorio")
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: root.store.toggleShuffle()
                }

                IconButton {
                    icon: "prev"
                    buttonSize: 38
                    iconSize: 22
                    tooltip: qsTr("Anterior")
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: root.store.previous()
                }

                Item {
                    width: 56
                    height: 56
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: root.store.playing ? qsTr("Pausa") : qsTr("Reproducir")
                    Accessible.onPressAction: root.store.togglePlay()
                    Keys.onReturnPressed: root.store.togglePlay()
                    Keys.onSpacePressed: root.store.togglePlay()
                    scale: playArea.pressed ? 0.9 : playArea.containsMouse ? 1.08 : 1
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
                        size: 24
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
                    buttonSize: 38
                    iconSize: 22
                    tooltip: qsTr("Siguiente")
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: root.store.next()
                }

                IconButton {
                    icon: root.store.loopMode === "one" ? "repeat-one" : "repeat"
                    buttonSize: 38
                    iconSize: 22
                    active: root.store.loopMode !== "off"
                    tooltip: qsTr("Repetir")
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: root.store.cycleLoop()
                }
            }

            Column {
                anchors.left: cover.left
                anchors.right: cover.right
                anchors.top: transport.bottom
                anchors.topMargin: 18
                spacing: 4

                SeekBar {
                    width: parent.width
                    value: root.store.progressFraction
                    interactionKey: root.store.playbackInteractionKey
                    stepFraction: root.store.durationMs > 0 ? 5000 / root.store.durationMs : 0.02
                    wavy: true
                    playing: root.store.playing
                    level: root.store.meters.level
                    onSeeked: function (fraction) { root.store.seekFraction(fraction); }
                }

                Item {
                    width: parent.width
                    height: 14

                    Text {
                        anchors.left: parent.left
                        text: root.store.formatTime(root.store.positionMs)
                        color: Theme.textSecondary
                        font.family: Theme.mono
                        font.pixelSize: 11
                    }

                    Text {
                        anchors.right: parent.right
                        text: root.store.formatTime(root.store.durationMs)
                        color: Theme.textSecondary
                        font.family: Theme.mono
                        font.pixelSize: 11
                    }

                    Text {
                        anchors.centerIn: parent
                        text: root.store.sleepRemainingSec > 0
                              ? qsTr("Duerme en ") + root.store.formatTime(root.store.sleepRemainingSec * 1000)
                              : ""
                        color: Theme.warning
                        font.family: Theme.mono
                        font.pixelSize: 10
                    }
                }
            }
        }

        // Right: lyrics / queue / artist
        Item {
            id: right
            anchors.left: left.right
            anchors.leftMargin: Math.round(body.width * 0.055)
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom

            Rectangle {
                x: -Math.round(body.width * 0.03)
                height: parent.height
                width: 1
                color: Theme.borderStrong
            }

            Row {
                id: tabs
                spacing: 24

                Repeater {
                    id: tabRepeater
                    model: [qsTr("Letra"), qsTr("A continuación"), qsTr("Artista")]

                    Item {
                        width: tabLabel.implicitWidth
                        height: 34

                        Text {
                            id: tabLabel
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData
                            color: root.tab === index ? Theme.text : Theme.textSecondary
                            opacity: root.tab === index ? 1 : 0.68
                            font.family: Theme.font
                            font.pixelSize: 15
                            font.weight: root.tab === index ? 600 : 500
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (index === 2) {
                                    root.openArtistTab();
                                } else {
                                    root.tab = index;
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: tabUnderline
                y: tabs.y + tabs.height - 1.5
                height: 3
                radius: 1
                color: Theme.ink
                readonly property Item activeTab: root.tab >= 0 && root.tab < tabRepeater.count
                                                  ? tabRepeater.itemAt(root.tab) : null
                x: activeTab ? activeTab.x : 0
                width: activeTab ? activeTab.width : 0
                visible: activeTab !== null

                Behavior on x { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
                Behavior on width { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                height: 1
                color: Theme.border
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
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.topMargin: tabs.width + width + 16 < parent.width ? -32 : 10
                    height: 30
                    width: 78
                    text: qsTr("Letras")
                    enabled: !!root.track
                    Accessible.name: qsTr("Opciones de letra")
                    onClicked: lyricsMenu.open()
                    background: Rectangle {
                        radius: height / 2
                        color: lyricsMenuTrigger.hovered || lyricsMenu.opened ? Theme.hover
                               : Qt.rgba(Theme.elevated.r, Theme.elevated.g, Theme.elevated.b, 0.72)
                        border.width: lyricsMenuTrigger.visualFocus ? 2 : 1
                        border.color: lyricsMenuTrigger.visualFocus ? Theme.focusRing : Theme.border
                    }
                    contentItem: Row {
                        spacing: 6
                        leftPadding: 4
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
                        readonly property string modelNotice: qsTr("La primera vez puede descargarse el modelo local.")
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
                    text: root.store.lyricsAlignmentStatus || root.store.lyricsError
                    textFormat: Text.PlainText
                    font.family: Theme.font
                    font.pixelSize: 13
                    color: root.store.lyricsAlignmentState === "succeeded" ? Theme.success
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
                    visible: !root.store.lyricsAligning || hasText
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
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 22
                                font.weight: 700
                            }

                            Text {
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
                                enabled: root.artistName.length > 0
                                onClicked: root.store.loadArtistInfo(root.artistName, true)
                            }
                        }
                    }

                    Text {
                        width: parent.width
                        text: root.artistInfo && root.artistInfo.biography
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
