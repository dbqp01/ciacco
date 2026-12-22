pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    required property var store
    required property string artist
    required property var albums
    required property string selectedKey
    required property color selection
    property bool featured: false
    signal toggle(string key)

    readonly property int inset: width <= 560 ? 20 : 36
    readonly property int cell: width <= 560 ? 124 : 156
    readonly property int limit: 40
    readonly property color muted: Theme.muted
    objectName: featured ? "artistGuestShelf" : "artistAlbumShelf"
    visible: albums.length > 0
    height: cell + 128
    onArtistChanged: if (rail) rail.contentX = 0

    Text {
        id: caption
        x: root.inset; y: 24
        height: 30
        verticalAlignment: Text.AlignVCenter
        text: root.featured ? qsTr("Aparece en") : qsTr("Álbumes")
        font.family: Theme.display; font.pixelSize: 21
        font.bold: true; font.letterSpacing: -0.45
        color: Theme.text
    }
    Rectangle {
        id: count
        anchors.verticalCenter: caption.verticalCenter
        x: caption.x + caption.width + 10
        width: countText.implicitWidth + 14
        height: 22
        radius: 11
        color: Theme.glassCard
        border.width: 1
        border.color: Theme.glassBorder
        Text {
            id: countText
            anchors.centerIn: parent
            text: root.albums.length
            color: Theme.textSecondary
            font.family: Theme.font; font.pixelSize: 11; font.weight: Font.DemiBold
            font.features: { "tnum": 1 }
        }
    }
    Text {
        visible: root.featured
        anchors.verticalCenter: caption.verticalCenter
        x: count.x + count.width + 10
        width: parent.width - x - root.inset
        text: qsTr("Álbumes de otros artistas")
        color: root.muted
        font.family: Theme.font; font.pixelSize: 13; elide: Text.ElideRight
    }
    Rectangle { x: root.inset; y: 64; width: parent.width - 2 * x; height: 1; color: Theme.glassBorder; Accessible.ignored: true }

    Flickable {
        id: rail
        y: 68
        width: parent.width
        height: parent.height - y
        contentWidth: strip.width + 2 * root.inset
        contentHeight: height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: Flickable.HorizontalFlick
        onContentWidthChanged: returnToBounds()
        ScrollBar.horizontal: ScrollBar {}
        function ensureVisible(item) {
            if (item.x < contentX) contentX = item.x;
            else if (item.x + item.width + 2 * root.inset > contentX + width)
                contentX = item.x + item.width + 2 * root.inset - width;
        }
        Row {
            id: strip
            x: root.inset; y: 4; spacing: 16
            Repeater {
                model: root.albums.slice(0, root.limit)
                Rectangle {
                    id: tile
                    required property var modelData
                    required property int index
                    readonly property bool selected: root.selectedKey === modelData.albumKey
                    width: root.cell; height: width + 50
                    radius: Theme.radiusMd
                    color: selected ? root.selection : tileHover.hovered ? Theme.glassCardHover : "transparent"
                    border.width: selected || tileHover.hovered ? 1 : 0
                    border.color: selected ? Theme.accentRing : tileHover.hovered ? Theme.glassBorder : "transparent"
                    HoverHandler { id: tileHover }
                    transform: Translate {
                        y: tileHover.hovered && Theme.motion ? -3 : 0
                        Behavior on y {
                            NumberAnimation { duration: Theme.motion ? 180 : 0; easing.type: Easing.OutCubic }
                        }
                    }
                    Behavior on color { ColorAnimation { duration: Theme.durFast } }
                    Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: { card.forceActiveFocus(); card.activate(); }
                        onDoubleClicked: card.playAlbum()
                    }
                    AlbumCard {
                        id: card
                        objectName: root.objectName + "-" + tile.index
                        x: 7; y: 7
                        cardWidth: tile.width - 14
                        album: tile.modelData
                        store: root.store
                        rounded: true; albumBrowser: true; openOnClick: true
                        Accessible.selected: tile.selected
                        credit: {
                            if (!root.featured) return album.year > 0 ? String(album.year) : "";
                            if (album.albumArtists?.length) return album.albumArtists.join(", ");
                            if (album.artists?.length) return album.artists.join(", ");
                            return qsTr("Artista desconocido");
                        }
                        onActiveFocusChanged: if (activeFocus) rail.ensureVisible(tile)
                        onActivated: {
                            root.toggle(album.albumKey);
                            card.forceActiveFocus();
                        }
                    }
                }
            }
            GestureButton {
                id: more
                objectName: root.objectName + "-more"
                visible: root.albums.length > root.limit
                width: root.cell; height: width + 48
                text: qsTr("Ver en Álbumes")
                hoverEnabled: true
                focusPolicy: Qt.StrongFocus
                onActiveFocusChanged: if (activeFocus) rail.ensureVisible(more)
                Keys.onReturnPressed: clicked()
                Keys.onEnterPressed: clicked()
                Keys.onShortcutOverride: function(event) {
                    if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
                }
                onClicked: root.store.setLibraryTab("albums")
                background: Rectangle {
                    radius: 8
                    color: more.hovered ? Theme.hover : "transparent"
                    border.color: more.visualFocus ? Theme.focusRing : "transparent"
                }
                contentItem: Column {
                    spacing: 10
                    Rectangle {
                        width: parent.width; height: width; radius: 8
                        color: "transparent"; border.color: Theme.borderStrong
                        Text {
                            anchors.centerIn: parent
                            text: "+" + (root.albums.length - root.limit)
                            color: root.muted; font.pixelSize: 20; font.bold: true
                        }
                    }
                    Text {
                        width: parent.width; text: more.text
                        font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                        color: Theme.text; wrapMode: Text.WordWrap
                        horizontalAlignment: Text.AlignHCenter
                    }
                }
            }
        }
    }
}
