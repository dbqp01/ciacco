import QtQuick

Item {
    id: tile

    property Store store
    property int albumIndex: 0
    property var album: store ? store.data.albums[albumIndex] : null

    signal activated()

    implicitHeight: width + 44

    Rectangle {
        id: frame
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: width
        radius: 8
        color: tile.store ? tile.store.theme.coverBg : "#121212"
        clip: true

        Image {
            anchors.fill: parent
            source: tile.album ? tile.album.cover : ""
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
        }
    }

    Text {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: frame.bottom
        anchors.topMargin: 8
        text: tile.album ? tile.album.title : ""
        color: tile.store ? tile.store.theme.text : "#f3f3f4"
        font.family: tile.store ? tile.store.theme.font : "Roboto"
        font.pixelSize: 13
        font.weight: 500
        elide: Text.ElideRight
    }

    Text {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: frame.bottom
        anchors.topMargin: 27
        text: tile.album ? tile.album.artist : ""
        color: tile.store ? tile.store.theme.textSecondary : "#b8b8b8"
        font.family: tile.store ? tile.store.theme.font : "Roboto"
        font.pixelSize: 11
        elide: Text.ElideRight
    }

    MouseArea {
        anchors.fill: parent
        onClicked: tile.activated()
    }
}
