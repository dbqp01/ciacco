import QtQuick
import QtQuick.Effects

Item {
    id: root
    objectName: "nowplaying"

    property Store store
    property int tab: 0
    property var artistEntry: {
        if (!store || !store.currentTrack)
            return null
        var list = store.data.artists()
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === store.currentTrack.artist)
                return list[i]
        }
        return null
    }

    Rectangle {
        anchors.fill: parent
        color: store ? store.theme.bg : "#000000"
    }

    Item {
        anchors.fill: parent
        visible: store && store.effects

        Image {
            id: backdrop
            anchors.fill: parent
            source: store && store.currentTrack ? store.currentTrack.cover : ""
            fillMode: Image.PreserveAspectCrop
            visible: false
            asynchronous: false
        }

        MultiEffect {
            anchors.fill: parent
            source: backdrop
            blurEnabled: true
            blur: 1.0
            blurMax: 64
            saturation: 0.55
            brightness: -0.22
        }
    }

    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: store && store.effects ? 0.38 : 0
    }

    Synesthesia {
        anchors.fill: parent
        store: root.store
        intensity: 0.90
    }

    Item {
        id: topBar
        objectName: "npTop"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 58

        Rectangle {
            x: 20
            anchors.verticalCenter: parent.verticalCenter
            width: 32
            height: 32
            radius: 16
            color: backHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"

            Text {
                anchors.centerIn: parent
                text: "⌄"
                color: store ? store.theme.text : "#f3f3f4"
                font.family: "Segoe UI Symbol"
                font.pixelSize: 20
            }

            HoverHandler { id: backHover }

            MouseArea {
                anchors.fill: parent
                onClicked: store.closeNowPlaying()
            }
        }

        Text {
            anchors.centerIn: parent
            text: "REPRODUCIENDO AHORA"
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.5
        }

        Row {
            anchors.right: parent.right
            anchors.rightMargin: 18
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2

            IconButton {
                store: root.store
                glyph: store && store.lovedIndices.indexOf(store.currentIndex) >= 0 ? "♥" : "♡"
                active: store && store.lovedIndices.indexOf(store.currentIndex) >= 0
                onClicked: store.toggleLove(store.currentIndex)
            }

            IconButton {
                store: root.store
                glyph: "☰"
                active: store && store.queueOpen
                onClicked: store.queueOpen = !store.queueOpen
            }

            IconButton {
                store: root.store
                glyph: "◔"
                onClicked: store.showToast("Temporizador: 30 min (mock)")
            }
        }
    }

    Item {
        id: body
        objectName: "npBody"
        x: 48
        y: topBar.height + 8
        width: parent.width - 96
        height: parent.height - y - 28

        transform: Translate { id: bodyShift }

        ParallelAnimation {
            id: intro
            NumberAnimation {
                target: body; property: "opacity"; from: 0; to: 1
                duration: 420; easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: bodyShift; property: "y"; from: 16; to: 0
                duration: 420; easing.type: Easing.OutCubic
            }
        }

        Component.onCompleted: intro.start()

        Item {
            id: left
            width: 400
            height: parent.height

            Rectangle {
                id: coverShadow
                x: 44
                y: 12
                width: 312
                height: 312
                radius: 12
                color: "#000000"
                opacity: 0.45
            }

            Rectangle {
                id: cover
                x: 36
                y: 4
                width: 312
                height: 312
                radius: 12
                color: store ? store.theme.coverBg : "#121212"
                clip: true
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.12)
                transformOrigin: Item.Center
                // breathing cover, driven by the low band like the real app
                scale: 1 + 0.012 * (store && store.playing ? store.low : 0)

                Image {
                    anchors.fill: parent
                    source: store && store.currentTrack ? store.currentTrack.cover : ""
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: false
                }
            }

            Text {
                id: title
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: cover.bottom
                anchors.topMargin: 20
                horizontalAlignment: Text.AlignHCenter
                text: store && store.currentTrack ? store.currentTrack.title : ""
                color: store ? store.theme.text : "#f3f3f4"
                font.family: store ? store.theme.serif : "Palatino Linotype"
                font.pixelSize: 27
                font.weight: 700
                elide: Text.ElideRight
            }

            Text {
                id: artist
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: title.bottom
                anchors.topMargin: 2
                horizontalAlignment: Text.AlignHCenter
                text: store && store.currentTrack
                      ? store.currentTrack.artist + "  ·  " + store.currentTrack.album
                      : ""
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 13
                elide: Text.ElideRight
            }

            Row {
                id: controls
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.top: artist.bottom
                anchors.topMargin: 14
                spacing: 10

                IconButton {
                    store: root.store
                    glyph: "⇄"
                    active: store && store.shuffle
                    size: 34
                    onClicked: store.toggleShuffle()
                }

                IconButton {
                    store: root.store
                    glyph: "⏮"
                    size: 34
                    onClicked: store.prev()
                }

                Item {
                    width: 56
                    height: 56

                    Rectangle {
                        anchors.fill: parent
                        radius: 28
                        color: store ? store.theme.accent : "#ededed"
                    }

                    Text {
                        anchors.centerIn: parent
                        text: store && store.playing ? "❚❚" : "▶"
                        color: store ? store.theme.accentText : "#111114"
                        font.family: "Segoe UI Symbol"
                        font.pixelSize: store && store.playing ? 16 : 19
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: store.togglePlay()
                    }
                }

                IconButton {
                    store: root.store
                    glyph: "⏭"
                    size: 34
                    onClicked: store.next()
                }

                IconButton {
                    store: root.store
                    glyph: "↻"
                    active: store && store.loopMode > 0
                    size: 34
                    onClicked: store.cycleLoop()
                }
            }

            ShaderEffect {
                id: wave
                visible: store && store.effects
                anchors.top: controls.bottom
                anchors.topMargin: 16
                anchors.horizontalCenter: parent.horizontalCenter
                width: 340
                height: 46
                fragmentShader: "../shaders/wave.frag.qsb"
                property color uParams: Qt.rgba(
                    store ? store.progress : 0,
                    store ? store.phase : 0,
                    0.075 + 0.05 * Math.abs(Math.sin((store ? store.phase : 0) * 1.4)),
                    width / height
                )

                MouseArea {
                    anchors.fill: parent
                    onClicked: function (mouse) { store.seekFraction(mouse.x / width) }
                }
            }

            Item {
                id: flatSeek
                visible: store && !store.effects
                anchors.top: controls.bottom
                anchors.topMargin: 26
                anchors.horizontalCenter: parent.horizontalCenter
                width: 340
                height: 20

                SeekBar {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width
                    value: store ? store.progress : 0
                    trackColor: store ? store.theme.active : "#333333"
                    fillColor: store ? store.theme.text : "#f3f3f4"
                    onSeeked: function (fraction) { store.seekFraction(fraction) }
                }
            }

            Text {
                id: elapsed
                anchors.left: wave.left
                anchors.top: wave.bottom
                anchors.topMargin: 2
                text: store ? store.formatTime(store.positionMs) : "0:00"
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.mono : "Cascadia Mono"
                font.pixelSize: 11
            }

            Text {
                anchors.right: wave.right
                anchors.top: wave.bottom
                anchors.topMargin: 2
                text: store && store.currentTrack ? store.formatTime(store.currentTrack.duration) : "0:00"
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.mono : "Cascadia Mono"
                font.pixelSize: 11
            }
        }

        Item {
            id: right
            x: left.width + 40
            width: parent.width - x
            height: parent.height

            Row {
                id: tabs
                objectName: "npTabs"
                spacing: 26

                Repeater {
                    id: tabsRepeater
                    model: ["Letra", "A continuación", "Artista"]

                    Item {
                        width: tabText.implicitWidth
                        height: 34

                        Text {
                            id: tabText
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData
                            color: root.tab === index
                                   ? (store ? store.theme.text : "#f3f3f4")
                                   : (store ? store.theme.textSecondary : "#b8b8b8")
                            opacity: root.tab === index ? 1 : 0.66
                            font.family: store ? store.theme.font : "Segoe UI Variable"
                            font.pixelSize: 13
                            font.weight: root.tab === index ? 600 : 500
                            Behavior on opacity {
                                NumberAnimation { duration: store ? store.theme.durMed : 190 }
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: root.tab = index
                        }
                    }
                }
            }

            // Wide tab underline slides between tabs with a slight overshoot.
            Rectangle {
                id: tabUnderline
                y: tabs.y + tabs.height - 1.5
                height: 1.5
                radius: 1
                color: store ? store.theme.accent : "#ededed"
                readonly property Item activeTab: root.tab >= 0 && root.tab < tabsRepeater.count
                                                  ? tabsRepeater.itemAt(root.tab) : null
                x: activeTab ? activeTab.x : 0
                width: activeTab ? activeTab.width : 0
                visible: activeTab !== null
                Behavior on x {
                    NumberAnimation { duration: 340; easing.type: Easing.OutBack }
                }
                Behavior on width {
                    NumberAnimation { duration: 340; easing.type: Easing.OutBack }
                }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                height: 1
                color: store ? store.theme.border : "#1a1a1a"
            }

            ListView {
                id: lyrics
                visible: root.tab === 0
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.topMargin: 18
                anchors.bottom: parent.bottom
                clip: true
                model: store ? store.currentLyrics : []
                boundsBehavior: Flickable.StopAtBounds
                spacing: 2
                property int lyricIdx: store ? store.currentLyricIndex : 0

                onLyricIdxChanged: positionViewAtIndex(lyricIdx, ListView.Center)
                Component.onCompleted: positionViewAtIndex(Math.max(0, lyricIdx - 2), ListView.Beginning)

                delegate: Item {
                    width: lyrics.width
                    height: dimText.implicitHeight + 18

                    property bool active: index === store.currentLyricIndex
                    property real fill: active ? store.lyricProgress : 0

                    Text {
                        id: dimText
                        x: 6
                        width: parent.width - 40
                        text: modelData.text
                        color: store ? store.theme.text : "#f3f3f4"
                        opacity: 0.34
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: active ? 22 : 20
                        font.weight: active ? 600 : 400
                        wrapMode: Text.WordWrap
                        lineHeight: 1.25
                    }

                    Item {
                        x: dimText.x
                        y: dimText.y
                        width: dimText.width * fill
                        height: parent.height
                        clip: true

                        Text {
                            width: dimText.width
                            text: modelData.text
                            color: store ? store.theme.text : "#ffffff"
                            font.family: store ? store.theme.font : "Segoe UI Variable"
                            font.pixelSize: active ? 22 : 20
                            font.weight: active ? 600 : 400
                            wrapMode: Text.WordWrap
                            lineHeight: 1.25
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: store.seekTo(modelData.t)
                    }
                }
            }

            ListView {
                id: upcoming
                visible: root.tab === 1
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.topMargin: 14
                anchors.bottom: parent.bottom
                clip: true
                model: store ? store.queue.slice(store.queuePos + 1) : []
                boundsBehavior: Flickable.StopAtBounds

                delegate: Rectangle {
                    width: upcoming.width
                    height: 52
                    radius: 6
                    color: upHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"

                    MouseArea {
                        anchors.fill: parent
                        onClicked: store.playTrack(modelData)
                    }

                    Rectangle {
                        id: upCover
                        x: 4
                        width: 36
                        height: 36
                        radius: 5
                        anchors.verticalCenter: parent.verticalCenter
                        color: store ? store.theme.coverBg : "#121212"
                        clip: true

                        Image {
                            anchors.fill: parent
                            source: store ? store.data.allTracks[modelData].cover : ""
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                        }
                    }

                    Text {
                        x: 52
                        width: parent.width - 52 - 60
                        anchors.verticalCenter: parent.verticalCenter
                        text: store ? store.data.allTracks[modelData].title : ""
                        color: store ? store.theme.text : "#f3f3f4"
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        text: store ? store.data.allTracks[modelData].artist : ""
                        color: store ? store.theme.textSecondary : "#b8b8b8"
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: 12
                        elide: Text.ElideRight
                        width: 180
                        horizontalAlignment: Text.AlignRight
                    }

                    HoverHandler { id: upHover }
                }
            }

            Item {
                id: artistTab
                visible: root.tab === 2
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.topMargin: 24
                anchors.bottom: parent.bottom

                Rectangle {
                    id: artistAvatar
                    width: 132
                    height: 132
                    radius: 66
                    color: store ? store.theme.coverBg : "#121212"
                    clip: true

                    Image {
                        anchors.fill: parent
                        source: store && store.currentTrack ? store.currentTrack.cover : ""
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                    }
                }

                Text {
                    id: artistName
                    anchors.left: artistAvatar.right
                    anchors.leftMargin: 24
                    anchors.top: artistAvatar.top
                    anchors.topMargin: 18
                    text: store && store.currentTrack ? store.currentTrack.artist : ""
                    color: store ? store.theme.text : "#f3f3f4"
                    font.family: store ? store.theme.serif : "Palatino Linotype"
                    font.pixelSize: 30
                    font.weight: 700
                }

                Text {
                    anchors.left: artistName.left
                    anchors.top: artistName.bottom
                    anchors.topMargin: 4
                    text: root.artistEntry
                          ? root.artistEntry.albums + " álbumes · " + root.artistEntry.tracks + " canciones"
                          : ""
                    color: store ? store.theme.textSecondary : "#b8b8b8"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 13
                }

                Text {
                    anchors.left: artistName.left
                    anchors.right: parent.right
                    anchors.top: artistName.bottom
                    anchors.topMargin: 36
                    text: "Artista de la biblioteca local. Ciacco cruza los metadatos de tus archivos y las carátulas embebidas."
                    color: store ? store.theme.textSecondary : "#b8b8b8"
                    opacity: 0.8
                    wrapMode: Text.WordWrap
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 13
                    lineHeight: 1.3
                }

                Rectangle {
                    anchors.left: artistName.left
                    anchors.top: artistName.bottom
                    anchors.topMargin: 106
                    width: 116
                    height: 34
                    radius: 17
                    color: "transparent"
                    border.width: 1
                    border.color: store ? store.theme.borderStrong : "#333333"

                    Text {
                        anchors.centerIn: parent
                        text: "Ver artista"
                        color: store ? store.theme.text : "#f3f3f4"
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: 12
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            if (store && store.currentTrack) {
                                store.closeNowPlaying()
                                store.searchFor(store.currentTrack.artist)
                            }
                        }
                    }
                }

                Text {
                    id: moreLabel
                    anchors.left: parent.left
                    anchors.top: artistAvatar.bottom
                    anchors.topMargin: 28
                    text: "DEL MISMO ARTISTA"
                    color: store ? store.theme.muted : "#888888"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 9
                    font.weight: 600
                    font.letterSpacing: 1.1
                }

                Repeater {
                    model: {
                        if (!store || !store.currentTrack)
                            return []
                        var out = []
                        for (var i = 0; i < store.data.albums.length; i++) {
                            if (store.data.albums[i].artist === store.currentTrack.artist)
                                out.push(i)
                        }
                        return out
                    }

                    AlbumCard {
                        x: index * 170
                        y: moreLabel.y + 22
                        width: 150
                        height: 202
                        store: root.store
                        albumIndex: modelData
                    }
                }
            }
        }
    }
}
