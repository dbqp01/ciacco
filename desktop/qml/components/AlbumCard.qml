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
    // Only the collection browser uses the 4.6 sleeve treatment.
    property bool albumBrowser: false
    property string credit: album ? (album.artists || []).join(", ") : ""
    readonly property bool blankSleeve: albumBrowser && !album?.artworkId

    signal activated()

    width: cardWidth
    height: cardWidth + (albumBrowser ? 48 : 54)
    activeFocusOnTab: true
    ControlPress { id: press; control: root; held: pointer.pressed && pointer.containsMouse }
    property real hoverScale: press.available && hover.hovered ? 1.035 : 1
    Behavior on hoverScale { enabled: press.available; NumberAnimation { duration: 200; easing.type: Easing.OutQuart } }
    // Animate the sleeve, never the button placed over it or the card target.
    readonly property real sleeveScale: press.scaleFor(0.97, hoverScale)
    Accessible.role: Accessible.Button
    Accessible.name: album ? (album.title + " — " + credit) : ""
    Accessible.onPressAction: activate()

    function playAlbum() {
        if (store && album) {
            store.playAlbum(album);
        }
    }

    function activate() {
        if (!enabled) return;
        press.tap();
        if (openOnClick) {
            root.activated();
        } else {
            playAlbum();
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: root.albumBrowser ? -7 : -8
        radius: root.albumBrowser ? 8 : Theme.radiusMd
        color: hover.hovered ? Theme.glassCardHover : "transparent"
        border.width: 1
        border.color: hover.hovered ? Theme.glassBorder : "transparent"

        Behavior on color {
            ColorAnimation { duration: Theme.controlFade }
        }
        Behavior on border.color {
            ColorAnimation { duration: Theme.controlFade }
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
        visible: !root.blankSleeve
        radius: root.albumBrowser ? 5 : Theme.coverRadius
        masked: root.rounded
        scale: root.sleeveScale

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

    Rectangle {
        anchors.fill: cover
        visible: root.blankSleeve
        scale: root.sleeveScale
        radius: 5
        color: Theme.coverBg
        AppIcon {
            anchors.centerIn: parent
            name: "album"
            width: 30
            height: 30
            strokeWidth: 1.35
            color: Theme.muted
        }
    }

    Rectangle {
        id: playingBadge
        objectName: "albumPlaying"
        visible: root.albumBrowser && !!root.album && root.store?.currentTrack?.albumKey === root.album.albumKey
        x: 8; y: 8
        width: 32; height: 22
        radius: 5
        color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.8)
        border.color: Theme.borderStrong
        Row {
            anchors.centerIn: parent
            height: 12
            spacing: 2
            Repeater {
                model: playingBadge.visible ? 3 : 0
                Rectangle {
                    required property int index
                    anchors.bottom: parent.bottom
                    width: 3
                    height: root.store?.playing && Theme.motion
                            ? 3 + 9 * ([root.store.meters.low, root.store.meters.mid, root.store.meters.high][index] || 0) : 3
                    color: Theme.textSecondary
                }
            }
        }
    }

    Text {
        id: titleText
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: cover.bottom
        anchors.topMargin: root.albumBrowser ? 6 : 9
        text: root.albumBrowser ? (album?.title || qsTr("Álbum desconocido")) : (album ? album.title : "")
        textFormat: root.albumBrowser ? Text.PlainText : Text.AutoText
        color: Theme.text
        font.family: root.albumBrowser ? "Segoe UI" : Theme.font
        font.pixelSize: 14
        font.weight: root.albumBrowser ? Font.DemiBold : 600
        elide: Text.ElideRight
    }

    Text {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: titleText.bottom
        anchors.topMargin: root.albumBrowser ? 6 : 2
        text: root.credit
        textFormat: root.albumBrowser ? Text.PlainText : Text.AutoText
        color: root.albumBrowser ? Theme.textSecondary : Theme.muted
        font.family: root.albumBrowser ? "Segoe UI" : Theme.font
        font.pixelSize: root.albumBrowser ? 13 : 12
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
        property real visualScale: !Theme.controlMotion ? 1 : down ? 0.92 : hovered ? 1.08 : revealed ? 1 : 0.86
        Behavior on opacity { NumberAnimation { duration: Theme.controlMotion ? 160 : 0 } }
        Behavior on visualScale { NumberAnimation { duration: Theme.controlMotion ? 240 : 0; easing.type: Easing.OutBack } }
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
