import QtQuick

Item {
    id: root

    property Store store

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
            spacing: 18

            Column {
                spacing: 4

                Text {
                    text: "Álbumes"
                    color: root.store ? root.store.theme.text : "#f3f3f4"
                    font.family: root.store ? root.store.theme.font : "Roboto"
                    font.pixelSize: 26
                    font.weight: 700
                }

                Text {
                    text: root.store
                          ? root.store.data.stats.albums + " álbumes · "
                            + root.store.data.stats.tracks + " canciones"
                          : ""
                    color: root.store ? root.store.theme.textSecondary : "#b8b8b8"
                    font.family: root.store ? root.store.theme.font : "Roboto"
                    font.pixelSize: 12
                }
            }

            Flow {
                width: parent.width
                spacing: 14

                Repeater {
                    model: root.store ? root.store.data.albums.length : 0

                    delegate: MobileAlbumTile {
                        width: (col.width - 14) / 2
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
