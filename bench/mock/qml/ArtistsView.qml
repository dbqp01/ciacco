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
        title: "Artistas"
        detail: "70 artistas"
    }

    GridView {
        id: grid
        x: 24
        anchors.top: viewHeader.bottom
        anchors.topMargin: 18
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        width: parent.width - 48
        cellWidth: Math.floor(width / 5)
        cellHeight: cellWidth + 26
        model: store ? store.data.artists() : []
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        delegate: Item {
            id: tile
            width: grid.cellWidth - 16
            height: grid.cellHeight - 16

            Rectangle {
                anchors.fill: parent
                radius: 12
                color: hover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"
            }

            Rectangle {
                id: avatar
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 8
                height: width
                radius: 10
                color: store ? store.theme.coverBg : "#121212"
                clip: true

                Image {
                    anchors.fill: parent
                    source: modelData.cover
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 10
                    gradient: Gradient {
                        GradientStop { position: 0.55; color: "transparent" }
                        GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.45) }
                    }
                }
            }

            Text {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 9
                anchors.rightMargin: 9
                anchors.top: avatar.bottom
                anchors.topMargin: 6
                text: modelData.name
                color: store ? store.theme.text : "#f3f3f4"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 15
                font.weight: 600
                elide: Text.ElideRight
            }

            Text {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 9
                anchors.rightMargin: 9
                anchors.top: avatar.bottom
                anchors.topMargin: 25
                text: modelData.albums + (modelData.albums === 1 ? " álbum" : " álbumes")
                      + " · " + modelData.tracks + " canciones"
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 12
                elide: Text.ElideRight
            }

            HoverHandler { id: hover }

            MouseArea {
                anchors.fill: parent
                onClicked: store.searchFor(modelData.name)
            }
        }
    }
}
