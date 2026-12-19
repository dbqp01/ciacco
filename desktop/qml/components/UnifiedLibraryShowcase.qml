import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Column {
    id: root

    required property var store
    property string providerFilter: ""
    property bool showHeading: true

    readonly property var albums: typeof store.unifiedLibraryCollections === "function"
        ? store.unifiedLibraryCollections("album", providerFilter).slice(0, 8) : []
    readonly property var artists: typeof store.unifiedLibraryCollections === "function"
        ? store.unifiedLibraryCollections("artist", providerFilter).slice(0, 8) : []
    readonly property var playlists: typeof store.unifiedLibraryCollections === "function"
        ? store.unifiedLibraryCollections("playlist", providerFilter).slice(0, 8) : []
    readonly property var items: albums.concat(artists).concat(playlists)
    readonly property int count: items.length
    readonly property color rule: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b,
                                          Theme.dark ? 0.065 : 0.09)

    objectName: "unifiedCollections"
    visible: count > 0
    spacing: 9

    function titleFor(item) {
        return item.kind === "artist" ? (item.name || "") : (item.title || item.name || "")
    }

    function subtitleFor(item) {
        if (item.kind === "album") {
            const years = item.year > 0 ? String(item.year) : "";
            return [item._metaLabel || "", years].filter(Boolean).join(" · ");
        }
        if (item.kind === "artist") {
            return [item._metaLabel || "",
                    item.trackCount > 0 ? qsTr("%1 pistas").arg(item.trackCount) : ""]
                .filter(Boolean).join(" · ");
        }
        return [item._metaLabel || "",
                item.trackCount > 0 ? qsTr("%1 pistas").arg(item.trackCount) : ""]
            .filter(Boolean).join(" · ");
    }

    function openItem(item) {
        if (!item) return;
        if (item.kind === "album") {
            if (item.local) store.openAlbum(item.albumKey);
            else if (item.source?.id) store.openPluginHomeDetail(item.source.id, item);
        } else if (item.kind === "artist") {
            if (item.local) store.openArtist(item.name);
            else if (item.source?.id) store.openPluginHomeDetail(item.source.id,
                { kind: "artist", remoteId: item.remoteId, name: item.name });
        } else if (item.kind === "playlist") {
            if (item.local) store.openPlaylist(item);
            else if (item.source?.id) store.openPluginHomeDetail(item.source.id,
                { kind: "playlist", remoteId: item.remoteId, title: item.title });
        }
    }

    Item {
        visible: root.showHeading
        width: parent.width
        height: visible ? 30 : 0

        Text {
            id: headingTitle
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            text: qsTr("Colecciones")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 18
            font.weight: 650
        }
        Text {
            anchors.right: parent.right
            anchors.baseline: headingTitle.baseline
            text: qsTr("Biblioteca y plugins conectados")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 12
        }
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 1
            color: root.rule
        }
    }

    Flickable {
        id: rail
        objectName: "unifiedCollectionsRail"
        width: parent.width
        height: 184
        contentWidth: cards.width + 4
        contentHeight: height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: Flickable.HorizontalFlick
        WheelFlow { view: rail }

        Row {
            id: cards
            x: 2
            y: 2
            spacing: 14

            Repeater {
                model: root.items

                Item {
                    id: card
                    required property var modelData
                    required property int index
                    objectName: "unifiedCollection-" + index
                    width: 132
                    height: 180
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: root.titleFor(modelData) + " · " + root.subtitleFor(modelData)
                    Accessible.onPressAction: root.openItem(modelData)
                    Keys.onReturnPressed: root.openItem(modelData)
                    Keys.onEnterPressed: root.openItem(modelData)
                    Keys.onSpacePressed: root.openItem(modelData)

                    Rectangle {
                        id: coverFrame
                        width: parent.width
                        height: width
                        radius: modelData.kind === "artist" ? width / 2 : 10
                        color: Theme.coverBg
                        border.width: 1
                        border.color: card.activeFocus ? Theme.focusRing : root.rule
                        scale: pointer.containsMouse ? 1.015 : 1
                        Behavior on scale { NumberAnimation { duration: Theme.durFast } }

                        CoverArt {
                            anchors.fill: parent
                            radius: parent.radius
                            masked: true
                            title: root.titleFor(card.modelData)
                            source: typeof root.store.coverUrlForTrack === "function"
                                ? root.store.coverUrlForTrack(card.modelData)
                                : (card.modelData.artworkUrl || "")
                        }

                        Rectangle {
                            x: 8
                            y: 8
                            width: kindText.implicitWidth + 12
                            height: 18
                            radius: 5
                            color: Qt.rgba(0, 0, 0, 0.52)
                            Text {
                                id: kindText
                                anchors.centerIn: parent
                                text: card.modelData.kind === "album" ? qsTr("ÁLBUM")
                                    : card.modelData.kind === "artist" ? qsTr("ARTISTA")
                                    : qsTr("LISTA")
                                color: "#f4f4f4"
                                font.family: Theme.font
                                font.pixelSize: 9
                                font.weight: 700
                                font.letterSpacing: 0.7
                            }
                        }
                    }

                    Text {
                        y: parent.width + 8
                        width: parent.width
                        height: 22
                        text: root.titleFor(card.modelData)
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 14
                        font.weight: 600
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        verticalAlignment: Text.AlignVCenter
                    }
                    Text {
                        y: parent.width + 30
                        width: parent.width
                        height: 18
                        text: root.subtitleFor(card.modelData)
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        verticalAlignment: Text.AlignVCenter
                    }

                    MouseArea {
                        id: pointer
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.openItem(card.modelData)
                    }
                }
            }
        }
    }
}
