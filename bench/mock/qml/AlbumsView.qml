import QtQuick

Item {
    id: root

    property Store store

    ViewHeader {
        id: viewHeader
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        store: root.store
        title: "Álbumes"
        detail: "70 álbumes · 416 canciones"
    }

    GridView {
        id: grid
        x: 24
        anchors.top: viewHeader.bottom
        anchors.topMargin: 16
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        width: parent.width - 24 - 24 - 404
        cellWidth: 208
        cellHeight: 260
        model: store ? store.data.albums : []
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        delegate: AlbumCard {
            width: 194
            height: 246
            store: root.store
            albumIndex: index
            revealIndex: index
        }
    }

    Rectangle {
        id: panel
        anchors.right: parent.right
        anchors.rightMargin: 24
        anchors.top: viewHeader.bottom
        anchors.topMargin: 16
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        width: 380
        radius: 14
        color: store ? store.theme.cardBg : "#141414"
        border.width: 1
        border.color: store ? store.theme.border : "#1a1a1a"
        clip: true

        property var album: store ? store.data.albums[store.selectedAlbum] : null

        Rectangle {
            id: bigCover
            anchors.horizontalCenter: parent.horizontalCenter
            y: 18
            width: parent.width - 60
            height: width
            radius: store && store.squareCovers ? 0 : 8
            color: store ? store.theme.coverBg : "#121212"
            clip: true

            Image {
                anchors.fill: parent
                source: panel.album ? panel.album.cover : ""
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }

        Text {
            id: panelTitle
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 24
            anchors.rightMargin: 24
            anchors.top: bigCover.bottom
            anchors.topMargin: 16
            text: panel.album ? panel.album.title : ""
            color: store ? store.theme.text : "#f3f3f4"
            font.family: store ? store.theme.serif : "Palatino Linotype"
            font.pixelSize: 23
            font.weight: 700
            elide: Text.ElideRight
        }

        Text {
            id: panelArtist
            anchors.left: panelTitle.left
            anchors.right: panelTitle.right
            anchors.top: panelTitle.bottom
            anchors.topMargin: 2
            text: panel.album ? panel.album.artist + "  ·  " + panel.album.year : ""
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 13
            elide: Text.ElideRight
        }

        Row {
            id: panelActions
            anchors.left: panelTitle.left
            anchors.top: panelArtist.bottom
            anchors.topMargin: 12
            spacing: 10

            Rectangle {
                width: 122
                height: 36
                radius: 18
                color: store ? store.theme.accent : "#ededed"

                Text {
                    anchors.centerIn: parent
                    text: "▶  Reproducir"
                    color: store ? store.theme.accentText : "#111114"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 12
                    font.weight: 600
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: store.playAlbum(store.selectedAlbum)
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
                    text: "⇄"
                    color: store ? store.theme.text : "#f3f3f4"
                    font.family: "Segoe UI Symbol"
                    font.pixelSize: 14
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        store.playAlbum(store.selectedAlbum)
                        if (!store.shuffle)
                            store.toggleShuffle()
                    }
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
                    text: "☰"
                    color: store ? store.theme.text : "#f3f3f4"
                    font.family: "Segoe UI Symbol"
                    font.pixelSize: 14
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: store.queueOpen = true
                }
            }
        }

        Text {
            id: tracksLabel
            anchors.left: panelTitle.left
            anchors.top: panelActions.bottom
            anchors.topMargin: 16
            text: "CANCIONES"
            color: store ? store.theme.muted : "#888888"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 9
            font.weight: 600
            font.letterSpacing: 1.2
        }

        Column {
            id: trackList
            anchors.left: panelTitle.left
            anchors.right: panelTitle.right
            anchors.top: tracksLabel.bottom
            anchors.topMargin: 6
            spacing: 2

            Repeater {
                model: panel.album ? panel.album.tracks : []

                Rectangle {
                    width: parent.width
                    height: 38
                    radius: 6
                    color: rowHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"

                    Text {
                        x: 2
                        anchors.verticalCenter: parent.verticalCenter
                        text: index + 1
                        color: store ? store.theme.muted : "#888888"
                        font.family: store ? store.theme.mono : "Cascadia Mono"
                        font.pixelSize: 10
                    }

                    Text {
                        x: 24
                        width: parent.width - 24 - 62
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.title
                        color: store ? store.theme.text : "#f3f3f4"
                        font.family: store ? store.theme.font : "Segoe UI Variable"
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.rightMargin: 2
                        anchors.verticalCenter: parent.verticalCenter
                        text: store.formatTime(modelData.duration)
                        color: store ? store.theme.muted : "#888888"
                        font.family: store ? store.theme.mono : "Cascadia Mono"
                        font.pixelSize: 11
                    }

                    HoverHandler { id: rowHover }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            var i = store.trackIndexFor(store.selectedAlbum, index)
                            if (i >= 0)
                                store.playTrack(i)
                        }
                    }
                }
            }
        }
    }
}
