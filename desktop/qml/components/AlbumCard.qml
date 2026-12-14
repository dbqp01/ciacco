import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    property var store
    property var album
    property real cardWidth: 150
    property bool rounded: false
    property bool openOnClick: false
    property int badgeIndex: 0

    signal activated()

    width: cardWidth
    height: cardWidth + 54
    activeFocusOnTab: true
    scale: !Theme.motion ? 1 : pointer.pressed ? 0.985 : pointer.containsMouse ? 1 : 1
    Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
    Accessible.role: Accessible.Button
    Accessible.name: album ? (album.title + " — " + (album.artists || []).join(", ")) : ""
    Accessible.onPressAction: activate()

    function playAlbum() {
        if (store && album) {
            store.playAlbum(album);
        }
    }

    function activate() {
        if (openOnClick) {
            root.activated();
        } else {
            playAlbum();
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -8
        radius: Theme.radiusMd
        color: pointer.containsMouse ? Theme.glassCardHover : "transparent"
        border.width: 1
        border.color: pointer.containsMouse ? Theme.glassBorder : "transparent"

        Behavior on color {
            ColorAnimation { duration: Theme.durFast }
        }
        Behavior on border.color {
            ColorAnimation { duration: Theme.durFast }
        }
    }

    CoverArt {
        id: cover
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: width
        title: album ? album.title : ""
        source: (store && album && album.artworkId) ? store.fileUrl(album.artworkId) : ""
        radius: Theme.coverRadius
        masked: root.rounded
        scale: Theme.motion && pointer.containsMouse ? 1.015 : 1

        Behavior on scale {
            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
        }

        // Optional editorial italic numeral badge (01, 02, ...)
        Rectangle {
            visible: root.badgeIndex > 0
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.margins: 8
            width: 24
            height: 20
            radius: 6
            color: Qt.rgba(0, 0, 0, 0.54)
            border.width: 1
            border.color: Qt.rgba(1, 1, 1, 0.14)

            Text {
                anchors.centerIn: parent
                text: String(root.badgeIndex).padStart(2, "0")
                color: "#f5f5f7"
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 11
            }
        }

        Rectangle {
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 10
            width: 34
            height: 34
            radius: 17
            color: Theme.accent
            border.width: 1
            border.color: Theme.glassHighlightSoft
            opacity: pointer.containsMouse || root.activeFocus ? 1 : 0
            scale: pointer.containsMouse || root.activeFocus ? 1 : 0.86
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
            Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutBack } }

            AppIcon {
                anchors.centerIn: parent
                width: 14
                height: 14
                name: "play"
                filled: true
                color: Theme.accentText
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.playAlbum()
            }
        }
    }

    Text {
        id: titleText
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: cover.bottom
        anchors.topMargin: 9
        text: album ? album.title : ""
        color: Theme.text
        font.family: Theme.font
        font.pixelSize: 14
        font.weight: 600
        elide: Text.ElideRight
    }

    Text {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: titleText.bottom
        anchors.topMargin: 2
        text: album ? (album.artists && album.artists.length > 0 ? album.artists.join(", ") : "") : ""
        color: Theme.muted
        font.family: Theme.font
        font.pixelSize: 12
        elide: Text.ElideRight
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -6
        radius: Theme.radiusMd
        color: "transparent"
        border.width: 1
        border.color: Theme.accentRing
        visible: root.activeFocus
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.forceActiveFocus();
            root.activate();
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.activate();
            event.accepted = true;
        }
    }
}
