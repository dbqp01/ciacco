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
        kicker: "CIACCO · BÚSQUEDA"
        title: "Resultados para “" + (store ? store.query : "") + "”"
        detail: store
                ? store.searchAlbums.length + " álbumes · " + store.searchTracks.length + " canciones"
                : ""
    }

    Flickable {
        x: 24
        anchors.top: viewHeader.bottom
        anchors.topMargin: 16
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        width: parent.width - 48
        contentWidth: width
        contentHeight: results.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: results
            width: parent.width
            spacing: 22

            Column {
                width: parent.width
                spacing: 12
                visible: store && store.searchAlbums.length > 0

                Text {
                    text: "ÁLBUMES"
                    color: store ? store.theme.textSecondary : "#b8b8b8"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1.2
                }

                Row {
                    spacing: 16

                    Repeater {
                        model: store ? store.searchAlbums.slice(0, 6) : []

                        AlbumCard {
                            width: 150
                            height: 202
                            store: root.store
                            albumIndex: modelData.albumIndex
                            revealIndex: index
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 4

                Text {
                    text: "CANCIONES"
                    color: store ? store.theme.textSecondary : "#b8b8b8"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1.2
                }

                Repeater {
                    model: store ? store.searchTracks : []

                    Rectangle {
                        width: results.width
                        height: 46
                        radius: 6
                        color: rowHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"

                        Rectangle {
                            id: rowCover
                            x: 4
                            width: 30
                            height: 30
                            radius: 4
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
                            x: 46
                            width: parent.width * 0.42
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.title
                            color: store ? store.theme.text : "#f3f3f4"
                            font.family: store ? store.theme.font : "Segoe UI Variable"
                            font.pixelSize: 13
                            font.weight: 500
                            elide: Text.ElideRight
                        }

                        Text {
                            x: parent.width * 0.46
                            width: parent.width * 0.24
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.artist
                            color: store ? store.theme.textSecondary : "#b8b8b8"
                            font.family: store ? store.theme.font : "Segoe UI Variable"
                            font.pixelSize: 12
                            elide: Text.ElideRight
                        }

                        Text {
                            x: parent.width * 0.72
                            width: parent.width * 0.2
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.album
                            color: store ? store.theme.muted : "#888888"
                            font.family: store ? store.theme.font : "Segoe UI Variable"
                            font.pixelSize: 12
                            elide: Text.ElideRight
                        }

                        Text {
                            anchors.right: parent.right
                            anchors.rightMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            text: store.formatTime(modelData.duration)
                            color: store ? store.theme.muted : "#888888"
                            font.family: store ? store.theme.mono : "Cascadia Mono"
                            font.pixelSize: 11
                        }

                        HoverHandler { id: rowHover }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: store.playTrack(modelData.index)
                        }
                    }
                }
            }

            Item {
                width: parent.width
                height: 120
                visible: store && store.searchAlbums.length === 0 && store.searchTracks.length === 0

                Text {
                    anchors.centerIn: parent
                    text: "Sin resultados. Prueba con otro título, artista o álbum."
                    color: store ? store.theme.muted : "#888888"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 14
                }
            }
        }
    }
}
