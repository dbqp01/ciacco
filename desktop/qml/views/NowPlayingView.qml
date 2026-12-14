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

                Row {
                    id: lyricsActions
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.topMargin: tabs.width + width + 24 < parent.width ? -32 : 10
                    spacing: 6
                    opacity: (root.store.playing && !lyricsActionsHover.hovered) ? 0.35 : 1.0
                    Behavior on opacity { NumberAnimation { duration: Theme.durMed } }
                    HoverHandler { id: lyricsActionsHover }

                    ActionButton {
                        text: root.store.lyricsAligning ? qsTr("Alineando…")
                                                        : qsTr("Alinear")
                        icon: "sparkle"
                        small: true
                        enabled: root.track !== null && !root.store.lyricsAligning
                        onClicked: root.store.requestAlignment()
                    }

                    ActionButton {
                        text: qsTr("Estudio")
                        icon: "edit"
                        small: true
                        enabled: root.track !== null
                        onClicked: root.store.studioOpen = true
                    }

                    ActionButton {
                        text: qsTr("Actualizar")
                        icon: "refresh"
                        small: true
                        enabled: root.track !== null && !root.store.lyricsLoading
                        onClicked: root.store.requestLyrics()
                    }
                }

                ListView {
                    id: lyricsList
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: lyricsActions.bottom
                    anchors.topMargin: 16
                    anchors.bottom: parent.bottom
                    clip: true
                    model: root.store.lyricLines
                    boundsBehavior: Flickable.StopAtBounds
                    spacing: 6

                    delegate: Item {
                        required property int index
                        required property var modelData
                        width: lyricsList.width - 8
                        height: lineText.implicitHeight + 16

                        readonly property bool active: index === root.store.activeLyricIndex
                        readonly property int distance: root.store.activeLyricIndex >= 0
                                                        ? Math.abs(index - root.store.activeLyricIndex) : 0

                        Text {
                            id: lineText
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width
                            text: modelData.text
                            color: parent.active ? Theme.text : Theme.textSecondary
                            opacity: {
                                if (parent.active || linePointer.containsMouse) return 1.0;
                                if (root.store.activeLyricIndex < 0) return 0.72;
                                if (parent.distance === 1) return 0.56;
                                if (parent.distance === 2) return 0.36;
                                return 0.22;
                            }
                            scale: parent.active ? 1.02 : 1.0
                            transformOrigin: Item.Left
                            Behavior on opacity { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
                            Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
                            Behavior on color { ColorAnimation { duration: Theme.durMed } }
                            font.family: Theme.display
                            font.pixelSize: Math.round(Math.min(34, Math.max(22, body.width * 0.025)))
                            font.weight: parent.active ? 700 : 600
                            font.letterSpacing: -0.45
                            wrapMode: Text.Wrap
                            lineHeight: 1.28
                        }

                        MouseArea {
                            id: linePointer
                            hoverEnabled: true
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.store.seekTo(modelData.timeMs)
                        }

                    }

                    Connections {
                        target: root.store
                        function onActiveLyricIndexChanged() {
                            if (root.store.activeLyricIndex >= 0) {
                                lyricsList.positionViewAtIndex(root.store.activeLyricIndex, ListView.Center);
                            }
                        }
                    }
                }

                Column {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 40, 320)
                    spacing: 10
                    visible: root.store.lyricLines.length === 0
                    opacity: visible ? 1 : 0

                    AppIcon {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 28
                        height: 28
                        name: root.store.lyricsLoading ? "clock" : "lyrics"
                        color: Theme.faint
                    }

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: root.store.lyricsLoading
                              ? qsTr("Cargando letra…")
                              : (root.store.lyricsError.length > 0
                                 ? root.store.lyricsError
                                 : (root.track ? qsTr("Sin letra para esta pista.")
                                               : qsTr("Reproduce una pista para ver su letra.")))
                        color: root.store.lyricsError.length > 0 ? Theme.warning : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        visible: root.store.lyricsLoading
                              && (root.store.lyricsData.source === undefined
                                  || root.store.lyricsData.source === "local")
                        text: qsTr("Si falta el .lrc se puede alinear en local desde el Estudio.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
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
