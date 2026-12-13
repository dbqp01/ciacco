import QtQuick

Item {
    id: root

    property Store store

    readonly property var shelf: [1, 2, 5, 0, 3, 7]

    Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: col.height + 32
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: col
            x: 18
            y: 20
            width: parent.width - 36
            spacing: 22

            Column {
                spacing: 4

                Text {
                    text: "Buenas noches"
                    color: root.store ? root.store.theme.text : "#f3f3f4"
                    font.family: root.store ? root.store.theme.font : "Roboto"
                    font.pixelSize: 26
                    font.weight: 700
                }

                Text {
                    text: root.store
                          ? root.store.data.stats.tracks + " canciones · "
                            + root.store.data.stats.albums + " álbumes · "
                            + root.store.data.stats.hours + " h"
                          : ""
                    color: root.store ? root.store.theme.textSecondary : "#b8b8b8"
                    font.family: root.store ? root.store.theme.font : "Roboto"
                    font.pixelSize: 12
                }
            }

            // Hero: the track that is already loaded in the store.
            Rectangle {
                width: parent.width
                height: 88
                radius: 14
                color: root.store ? root.store.theme.hero : "#0b0b0b"
                border.width: 1
                border.color: root.store ? root.store.theme.border : "#1a1a1a"

                MouseArea {
                    anchors.fill: parent
                    onClicked: root.store.openNowPlaying()
                }

                Rectangle {
                    id: heroCover
                    x: 14
                    anchors.verticalCenter: parent.verticalCenter
                    width: 60
                    height: 60
                    radius: 8
                    color: root.store ? root.store.theme.coverBg : "#121212"
                    clip: true

                    Image {
                        anchors.fill: parent
                        source: root.store && root.store.currentTrack ? root.store.currentTrack.cover : ""
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                    }
                }

                Column {
                    anchors.left: heroCover.right
                    anchors.leftMargin: 14
                    anchors.right: heroPlay.left
                    anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3

                    Text {
                        text: "SEGUIR ESCUCHANDO"
                        color: root.store ? root.store.theme.muted : "#888888"
                        font.family: root.store ? root.store.theme.font : "Roboto"
                        font.pixelSize: 9
                        font.weight: 600
                        font.letterSpacing: 1.2
                    }

                    Text {
                        width: parent.width
                        text: root.store && root.store.currentTrack ? root.store.currentTrack.title : ""
                        color: root.store ? root.store.theme.text : "#f3f3f4"
                        font.family: root.store ? root.store.theme.font : "Roboto"
                        font.pixelSize: 15
                        font.weight: 600
                        elide: Text.ElideRight
                    }

                    Text {
                        width: parent.width
                        text: root.store && root.store.currentTrack
                              ? root.store.currentTrack.artist + " · " + root.store.currentTrack.album
                              : ""
                        color: root.store ? root.store.theme.textSecondary : "#b8b8b8"
                        font.family: root.store ? root.store.theme.font : "Roboto"
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }
                }

                Rectangle {
                    id: heroPlay
                    anchors.right: parent.right
                    anchors.rightMargin: 14
                    anchors.verticalCenter: parent.verticalCenter
                    width: 44
                    height: 44
                    radius: 22
                    color: root.store ? root.store.theme.accent : "#ededed"

                    TransportIcon {
                        anchors.centerIn: parent
                        width: 22
                        height: 22
                        kind: root.store && root.store.playing ? "pause" : "play"
                        color: root.store ? root.store.theme.accentText : "#111114"
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: root.store.togglePlay()
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 10

                Text {
                    text: "ESCUCHADO RECIENTEMENTE"
                    color: root.store ? root.store.theme.muted : "#888888"
                    font.family: root.store ? root.store.theme.font : "Roboto"
                    font.pixelSize: 9
                    font.weight: 600
                    font.letterSpacing: 1.2
                }

                ListView {
                    width: parent.width
                    height: 164
                    orientation: ListView.Horizontal
                    spacing: 12
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    model: root.shelf

                    delegate: MobileAlbumTile {
                        width: 120
                        store: root.store
                        albumIndex: modelData
                        onActivated: {
                            root.store.playAlbum(modelData)
                            root.store.openNowPlaying()
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 12

                Text {
                    text: "TU BIBLIOTECA"
                    color: root.store ? root.store.theme.muted : "#888888"
                    font.family: root.store ? root.store.theme.font : "Roboto"
                    font.pixelSize: 9
                    font.weight: 600
                    font.letterSpacing: 1.2
                }

                Flow {
                    width: parent.width
                    spacing: 12

                    Repeater {
                        model: root.store ? root.store.data.albums.length : 0

                        delegate: MobileAlbumTile {
                            width: (col.width - 12) / 2
                            store: root.store
                            albumIndex: index
                            onActivated: {
                                root.store.playAlbum(index)
                                root.store.openNowPlaying()
                            }
                        }
                    }
                }
            }
        }
    }
}
