import QtQuick

Item {
    id: root

    property Store store

    function lyricAt(offset) {
        if (!store)
            return ""
        var i = store.currentLyricIndex + offset
        return i >= 0 && i < store.currentLyrics.length ? store.currentLyrics[i].text : ""
    }

    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 104

        Text {
            x: 24
            y: 15
            text: "CIACCO · BIBLIOTECA"
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.6
        }

        Text {
            x: 23
            y: 31
            text: "Buenas noches"
            color: store ? store.theme.text : "#f3f3f4"
            font.family: store ? store.theme.serif : "Palatino Linotype"
            font.pixelSize: 42
            font.weight: 700
            font.letterSpacing: -1.0
        }

        Text {
            x: 25
            y: 82
            text: "SÁBADO, 12 DE DICIEMBRE"
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.2
        }

        Row {
            anchors.right: parent.right
            anchors.rightMargin: 24
            anchors.top: parent.top
            anchors.topMargin: 44
            spacing: 28

            Repeater {
                model: store ? [
                    { n: store.data.stats.tracks, l: "CANCIONES" },
                    { n: store.data.stats.albums, l: "ÁLBUMES" },
                    { n: store.data.stats.artists, l: "ARTISTAS" },
                    { n: store.data.stats.hours, l: "HORAS" }
                ] : []

                Column {
                    Text {
                        text: modelData.n
                        color: store ? store.theme.text : "#f3f3f4"
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: 27
                        font.weight: 600
                        horizontalAlignment: Text.AlignRight
                    }
                    Text {
                        text: modelData.l
                        color: store ? store.theme.textSecondary : "#b8b8b8"
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: 9
                        font.weight: 600
                        font.letterSpacing: 1.0
                    }
                }
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            anchors.bottom: parent.bottom
            height: 1
            color: store ? store.theme.border : "#1a1a1a"
        }
    }

    Flickable {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        contentWidth: width
        contentHeight: body.height + 40
        clip: true

        Row {
            id: body
            x: 24
            y: 20
            width: parent.width - 48
            spacing: 24

            transform: Translate { id: bodyShift }

            ParallelAnimation {
                id: intro
                NumberAnimation {
                    target: body; property: "opacity"; from: 0; to: 1
                    duration: store ? store.theme.durSlow : 320; easing.type: Easing.OutCubic
                }
                NumberAnimation {
                    target: bodyShift; property: "y"; from: 14; to: 0
                    duration: store ? store.theme.durSlow : 320; easing.type: Easing.OutCubic
                }
            }

            Component.onCompleted: intro.start()

            Column {
                width: parent.width - 344
                spacing: 26

                Rectangle {
                    id: hero
                    width: parent.width
                    height: 250
                    radius: 16
                    color: store ? store.theme.hero : "#0b0b0b"
                    border.width: 1
                    border.color: store ? store.theme.border : "#1a1a1a"

                    Column {
                        anchors.left: parent.left
                        anchors.leftMargin: 28
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 4

                        Row {
                            spacing: 7

                            Item {
                                width: 16
                                height: 12
                                anchors.verticalCenter: parent.verticalCenter

                                Rectangle {
                                    x: 0
                                    y: parent.height - height
                                    width: 2.5
                                    height: 3 + 7 * (store ? store.kick : 0.4)
                                    radius: 1
                                    color: store ? store.theme.accent : "#ededed"
                                }
                                Rectangle {
                                    x: 5
                                    y: parent.height - height
                                    width: 2.5
                                    height: 3 + 7 * (store ? store.low : 0.5)
                                    radius: 1
                                    color: store ? store.theme.accent : "#ededed"
                                }
                                Rectangle {
                                    x: 10
                                    y: parent.height - height
                                    width: 2.5
                                    height: 3 + 7 * (store ? store.mid : 0.3)
                                    radius: 1
                                    color: store ? store.theme.accent : "#ededed"
                                }
                            }

                            Text {
                                text: "EN REPRODUCCIÓN"
                                color: store ? store.theme.textSecondary : "#b8b8b8"
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 10
                                font.weight: 600
                                font.letterSpacing: 1.4
                            }
                        }

                        Item { width: 1; height: 4 }

                        Text {
                            width: 520
                            text: store && store.currentTrack ? store.currentTrack.title : ""
                            color: store ? store.theme.text : "#f3f3f4"
                            font.family: store ? store.theme.serif : "Palatino Linotype"
                            font.pixelSize: 38
                            font.weight: 700
                            font.letterSpacing: -0.8
                            elide: Text.ElideRight
                        }

                        Text {
                            text: store && store.currentTrack
                                  ? store.currentTrack.artist + "  ·  " + store.currentTrack.album
                                  : ""
                            color: store ? store.theme.textSecondary : "#b8b8b8"
                            font.family: store ? store.theme.font : "Segoe UI Variable"
                            font.pixelSize: 14
                        }

                        Item { width: 1; height: 8 }

                        Item {
                            width: 300
                            height: 14

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                height: 1
                                color: store ? store.theme.borderStrong : "#333333"
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width * (store ? store.progress : 0)
                                height: 2
                                color: store ? store.theme.text : "#f3f3f4"
                            }

                            Text {
                                anchors.left: parent.left
                                anchors.top: parent.bottom
                                text: store ? store.formatTime(store.positionMs) : "0:00"
                                color: store ? store.theme.muted : "#888888"
                                font.family: store ? store.theme.mono : "Cascadia Mono"
                                font.pixelSize: 10
                            }

                            Text {
                                anchors.right: parent.right
                                anchors.top: parent.bottom
                                text: store && store.currentTrack ? store.formatTime(store.currentTrack.duration) : "0:00"
                                color: store ? store.theme.muted : "#888888"
                                font.family: store ? store.theme.mono : "Cascadia Mono"
                                font.pixelSize: 10
                            }
                        }

                        Item { width: 1; height: 8 }

                        Row {
                            spacing: 10

                            Rectangle {
                                width: 112
                                height: 36
                                radius: 18
                                color: "transparent"
                                border.width: 1
                                border.color: store ? store.theme.borderStrong : "#333333"

                                Row {
                                    anchors.centerIn: parent
                                    spacing: 7

                                    Text {
                                        text: "⇄"
                                        color: store ? store.theme.text : "#f3f3f4"
                                        font.family: "Segoe UI Symbol"
                                        font.pixelSize: 13
                                    }

                                    Text {
                                        text: "Aleatorio"
                                        color: store ? store.theme.text : "#f3f3f4"
                                        font.family: store ? store.theme.font : "Segoe UI Variable"
                                        font.pixelSize: 12
                                        font.weight: 600
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: store.playRandomAlbum()
                                }
                            }

                            Rectangle {
                                width: 36
                                height: 36
                                radius: 18
                                color: "transparent"
                                border.width: 1
                                border.color: store ? store.theme.borderStrong : "#333333"

                                Text {
                                    anchors.centerIn: parent
                                    text: store && store.lovedIndices.indexOf(store.currentIndex) >= 0 ? "♥" : "♡"
                                    color: store && store.lovedIndices.indexOf(store.currentIndex) >= 0
                                           ? store.theme.love
                                           : store.theme.text
                                    font.family: "Segoe UI Symbol"
                                    font.pixelSize: 17
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: store.toggleLove(store.currentIndex)
                                }
                            }

                            Rectangle {
                                width: 44
                                height: 44
                                radius: 22
                                color: store ? store.theme.accent : "#ededed"

                                Text {
                                    anchors.centerIn: parent
                                    text: store && store.playing ? "❚❚" : "▶"
                                    color: store ? store.theme.accentText : "#111114"
                                    font.family: "Segoe UI Symbol"
                                    font.pixelSize: store && store.playing ? 14 : 16
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: store.togglePlay()
                                }
                            }
                        }
                    }

                    Item {
                        id: heroCover
                        anchors.right: parent.right
                        anchors.rightMargin: 28
                        anchors.verticalCenter: parent.verticalCenter
                        width: 214
                        height: 214
                        transformOrigin: Item.Center
                        // cover pulse, like the real app: beat plus hover lift
                        scale: 1 + 0.02 * (store && store.playing ? store.kick : 0)
                        transform: [
                            Scale {
                                origin.x: heroCover.width / 2
                                origin.y: heroCover.height / 2
                                xScale: heroHover.hovered ? 1.035 : 1
                                yScale: xScale
                                Behavior on xScale {
                                    NumberAnimation { duration: store ? store.theme.durMed : 190; easing.type: Easing.OutCubic }
                                }
                            },
                            Translate { id: coverEntrance }
                        ]

                        // editorial-art: enters last, over 720 ms
                        opacity: 0
                        ParallelAnimation {
                            id: coverIntro
                            NumberAnimation {
                                target: heroCover; property: "opacity"; from: 0; to: 1
                                duration: 720; easing.type: Easing.OutCubic
                            }
                            NumberAnimation {
                                target: coverEntrance; property: "y"; from: 18; to: 0
                                duration: 720; easing.type: Easing.OutCubic
                            }
                        }
                        Timer { id: coverTimerStart; interval: 110; onTriggered: coverIntro.start() }
                        Component.onCompleted: coverTimerStart.start()

                        HoverHandler { id: heroHover }

                        Rectangle {
                            width: parent.width
                            height: parent.height
                            x: 7
                            y: 7
                            radius: 10
                            color: "#000000"
                            opacity: store && store.dark ? 0.85 : 0.10
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 10
                            color: store ? store.theme.coverBg : "#121212"
                            clip: true

                            Image {
                                anchors.fill: parent
                                source: store && store.currentTrack ? store.currentTrack.cover : ""
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: store.openNowPlaying()
                        }
                    }
                }

                Column {
                    width: parent.width
                    spacing: 14

                    Row {
                        spacing: 9

                        Text {
                            text: "01"
                            color: store ? store.theme.muted : "#888888"
                            font.family: store ? store.theme.serif : "Palatino Linotype"
                            font.pixelSize: 14
                            font.italic: true
                        }

                        Text {
                            text: "Escuchado recientemente"
                            color: store ? store.theme.text : "#f3f3f4"
                            font.family: store ? store.theme.font : "Segoe UI Variable"
                            font.pixelSize: 18
                            font.weight: 700
                            font.letterSpacing: -0.3
                        }
                    }

                    Row {
                        spacing: 16

                        Repeater {
                            model: store ? store.data.albums.slice(0, 5) : []

                            AlbumCard {
                                width: 150
                                height: 202
                                store: root.store
                                albumIndex: index
                                revealIndex: index
                            }
                        }
                    }
                }
            }

            Column {
                width: 320
                spacing: 18

                Row {
                    width: parent.width

                    Text {
                        text: "TOP ARTISTAS"
                        color: store ? store.theme.textSecondary : "#b8b8b8"
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: 10
                        font.weight: 600
                        font.letterSpacing: 1.2
                    }

                    Item { width: parent.width - 170; height: 1 }

                    Text {
                        text: "Ver todos"
                        color: store ? store.theme.muted : "#888888"
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: 11
                    }
                }

                Column {
                    width: parent.width
                    spacing: 10

                    Repeater {
                        model: store ? store.data.topArtists : []

                        Rectangle {
                            width: parent.width
                            height: 44
                            radius: 6
                            color: artistHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"
                            Behavior on color {
                                ColorAnimation { duration: store ? store.theme.durFast : 110 }
                            }

                            HoverHandler { id: artistHover }

                            Text {
                                x: 0
                                anchors.verticalCenter: parent.verticalCenter
                                text: "0" + (index + 1)
                                color: store ? store.theme.muted : "#888888"
                                font.family: store ? store.theme.mono : "Cascadia Mono"
                                font.pixelSize: 10
                            }

                            Rectangle {
                                x: 26
                                width: 32
                                height: 32
                                radius: 8
                                anchors.verticalCenter: parent.verticalCenter
                                color: store ? store.theme.coverBg : "#121212"
                                clip: true

                                Image {
                                    anchors.fill: parent
                                    source: modelData.cover
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }
                            }

                            Text {
                                x: 68
                                y: 6
                                text: modelData.name
                                color: store ? store.theme.text : "#f3f3f4"
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 14
                                font.weight: 600
                            }

                            Text {
                                x: 68
                                y: 24
                                text: modelData.count + " canciones"
                                color: store ? store.theme.muted : "#888888"
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 11
                            }

                            Text {
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: "›"
                                color: store ? store.theme.muted : "#888888"
                                font.pixelSize: 18
                            }

                            MouseArea {
                                anchors.fill: parent
                                onClicked: store.searchFor(modelData.name)
                            }
                        }
                    }
                }

                Rectangle {
                    width: parent.width
                    height: 226
                    radius: 12
                    color: store ? store.theme.cardBg : "#141414"
                    border.width: 1
                    border.color: store ? store.theme.border : "#1a1a1a"

                    Row {
                        x: 14
                        y: 14
                        spacing: 10

                        Rectangle {
                            width: 30
                            height: 30
                            radius: 5
                            color: store ? store.theme.coverBg : "#121212"
                            clip: true

                            Image {
                                anchors.fill: parent
                                source: store && store.currentTrack ? store.currentTrack.cover : ""
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                            }
                        }

                        Column {
                            Text {
                                text: store && store.currentTrack ? store.currentTrack.title : ""
                                color: store ? store.theme.text : "#f3f3f4"
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 12
                                font.weight: 600
                            }
                            Text {
                                text: store && store.currentTrack ? store.currentTrack.artist : ""
                                color: store ? store.theme.textSecondary : "#b8b8b8"
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 11
                            }
                        }
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.rightMargin: 14
                        anchors.top: parent.top
                        anchors.topMargin: 18
                        text: "≋"
                        color: store ? store.theme.muted : "#888888"
                        font.family: "Segoe UI Symbol"
                        font.pixelSize: 15
                    }

                    Column {
                        x: 16
                        y: 58
                        width: parent.width - 32
                        spacing: 9

                        Repeater {
                            model: 5

                            Text {
                                width: parent.width
                                text: root.lyricAt(index)
                                color: store ? (index === 0 ? store.theme.text : store.theme.textSecondary) : "#f3f3f4"
                                opacity: index === 0 ? 1 : 0.62
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 13
                                font.weight: index === 0 ? 600 : 400
                                wrapMode: Text.WordWrap
                                maximumLineCount: 2
                                elide: Text.ElideRight
                            }
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: store.openNowPlaying()
                    }
                }

                Item { width: 1; height: 1 }
            }
        }
    }
}
