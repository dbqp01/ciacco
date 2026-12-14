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
    scale: !Theme.motion ? 1 : pointer.pressed ? 0.985 : 1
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
        color: hover.hovered ? Theme.glassCardHover : "transparent"
        border.width: 1
        border.color: hover.hovered ? Theme.glassBorder : "transparent"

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
        scale: Theme.motion && hover.hovered ? 1.015 : 1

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

    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }

    MouseArea {
        id: pointer
        anchors.fill: parent
        onClicked: {
            root.forceActiveFocus();
            root.activate();
        }
        // A play-only card already played on the first click.
        onDoubleClicked: if (root.openOnClick) root.playAlbum()
    }

    // Keep Play above the card's hit area. Selecting a sleeve must not
    // restart playback; playing from the button must not change selection.
    Button {
        id: playButton
        objectName: "albumPlay"
        anchors.right: cover.right
        anchors.bottom: cover.bottom
        anchors.margins: 8
        width: 38
        height: 38
        padding: 11
        horizontalPadding: 11
        focusPolicy: Qt.StrongFocus
        hoverEnabled: true
        enabled: !!root.album && !!root.store
        Accessible.name: qsTr("Reproducir %1").arg(root.album?.title || qsTr("Álbum desconocido"))
        readonly property bool revealed: hover.hovered || hovered || root.activeFocus || activeFocus
        opacity: revealed ? 1 : 0
        // Animate paint only; the play target stays 38 px even on the first frame.
        property real visualScale: !Theme.motion ? 1 : down ? 0.92 : hovered ? 1.08 : revealed ? 1 : 0.86
        Behavior on opacity { NumberAnimation { duration: Theme.motion ? 160 : 0 } }
        Behavior on visualScale { NumberAnimation { duration: Theme.motion ? 240 : 0; easing.type: Easing.OutBack } }
        background: Rectangle {
            scale: playButton.visualScale
            radius: width / 2
            color: Theme.accent
            border.width: playButton.visualFocus ? 2 : 1
            border.color: playButton.visualFocus ? Theme.accentText : Theme.glassHighlightSoft
        }
        contentItem: AppIcon {
            scale: playButton.visualScale
            name: "play"
            filled: true
            color: Theme.accentText
        }
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        onClicked: root.playAlbum()
    }

    Keys.onShortcutOverride: function (event) {
        if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
    }
    Keys.onPressed: function (event) {
        if (root.activeFocus && (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) {
            root.activate();
            event.accepted = true;
        }
    }
}
