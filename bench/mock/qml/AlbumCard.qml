import QtQuick

Item {
    id: card

    property Store store
    property int albumIndex: 0
    property var album: store ? store.data.albums[albumIndex] : null
    property bool hovered: false
    // >= 0 runs the staggered editorial rise used by the real grid/shelf.
    property int revealIndex: -1

    implicitWidth: 160
    implicitHeight: width + 52

    transform: Translate { id: revealShift }

    Timer {
        id: revealTimer
        interval: Math.min(Math.max(card.revealIndex, 0), 12) * 35
        onTriggered: reveal.start()
    }

    ParallelAnimation {
        id: reveal
        NumberAnimation {
            target: card; property: "opacity"; from: 0; to: 1
            duration: 300; easing.type: Easing.OutCubic
        }
        NumberAnimation {
            target: revealShift; property: "y"; from: 12; to: 0
            duration: 300; easing.type: Easing.OutCubic
        }
    }

    Component.onCompleted: {
        if (card.revealIndex >= 0) {
            card.opacity = 0
            revealTimer.start()
        }
    }

    scale: card.hovered ? 1.02 : 1
    Behavior on scale {
        NumberAnimation { duration: store ? store.theme.durMed : 190; easing.type: Easing.OutCubic }
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton
        onEntered: card.hovered = true
        onExited: card.hovered = false
        onClicked: {
            if (card.store)
                card.store.openAlbum(card.albumIndex)
        }
        onDoubleClicked: {
            if (card.store)
                card.store.playAlbum(card.albumIndex)
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: 8
        color: store && store.selectedAlbum === card.albumIndex && store.section === "albums"
               ? store.theme.accentSoft
               : card.hovered ? store.theme.hover : "transparent"
        Behavior on color {
            ColorAnimation { duration: store ? store.theme.durFast : 110 }
        }
    }

    Item {
        id: coverWrap
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 7
        height: width

        Rectangle {
            id: coverFrame
            anchors.fill: parent
            radius: store && store.squareCovers ? 0 : 5
            color: store ? store.theme.coverBg : "#121212"
            clip: true
            border.width: store && store.selectedAlbum === card.albumIndex && store.section === "albums" ? 1 : 0
            border.color: store ? store.theme.accentRing : "transparent"

            Image {
                anchors.fill: parent
                source: card.album ? card.album.cover : ""
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }

        Rectangle {
            width: 38
            height: 38
            radius: 19
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 8
            color: store ? store.theme.accent : "#ededed"
            opacity: card.hovered ? 1 : 0
            scale: card.hovered ? 1 : 0.6
            visible: opacity > 0
            Behavior on opacity {
                NumberAnimation { duration: store ? store.theme.durFast : 110 }
            }
            Behavior on scale {
                NumberAnimation { duration: store ? store.theme.durMed : 190; easing.type: Easing.OutBack }
            }

            Text {
                anchors.centerIn: parent
                text: "▶"
                color: store ? store.theme.accentText : "#111114"
                font.pixelSize: 14
                font.family: "Segoe UI Symbol"
            }

            MouseArea {
                anchors.fill: parent
                onClicked: {
                    if (card.store)
                        card.store.playAlbum(card.albumIndex)
                }
            }
        }
    }

    Text {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: coverWrap.bottom
        anchors.leftMargin: 7
        anchors.rightMargin: 7
        anchors.topMargin: 7
        text: card.album ? card.album.title : ""
        color: store ? store.theme.text : "#f3f3f4"
        font.family: store ? store.theme.font : "Segoe UI Variable"
        font.pixelSize: 15
        font.weight: 500
        elide: Text.ElideRight
        maximumLineCount: 1
    }

    Text {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: coverWrap.bottom
        anchors.leftMargin: 7
        anchors.rightMargin: 7
        anchors.topMargin: 27
        text: card.album ? card.album.artist : ""
        color: store ? store.theme.textSecondary : "#b8b8b8"
        font.family: store ? store.theme.font : "Segoe UI Variable"
        font.pixelSize: 13
        elide: Text.ElideRight
        maximumLineCount: 1
    }
}
