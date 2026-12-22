pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store
    required property var compactTitle
    required property var artistLabel
    property Flickable photoViewport: null
    readonly property bool mayPrefetch: !!photoViewport && visible
        && store.internetEnabled === true && store.settings?.downloadArtistInformation === true
        && (store.section === undefined || store.section === "home")
        && typeof store.prefetchArtistPhotos === "function"
    property string photoWindow: ""
    function schedulePhotos() {
        if (mayPrefetch && photoTimer) photoTimer.restart();
        else if (photoWindow) {
            photoWindow = "";
            store.prefetchArtistPhotos([]);
        }
    }
    function submitVisiblePhotos() {
        if (!mayPrefetch) return;
        const names = [];
        for (let i = 0; i < artistTiles.count; ++i) {
            const tile = artistTiles.itemAt(i);
            if (!tile?.visible || !tile.width || !tile.height) continue;
            const pos = tile.mapToItem(photoViewport, 0, 0);
            if (pos.y < photoViewport.height && pos.y + tile.height > 0
                    && pos.x < photoViewport.width && pos.x + tile.width > 0)
                names.push(tile.text);
        }
        const key = JSON.stringify(names);
        if (key !== photoWindow && (names.length || photoWindow)) {
            photoWindow = key;
            store.prefetchArtistPhotos(names);
        }
    }
    onMayPrefetchChanged: schedulePhotos()
    onArtistsChanged: schedulePhotos()
    onWidthChanged: schedulePhotos()
    onYChanged: schedulePhotos()
    Component.onCompleted: schedulePhotos()
    Timer { id: photoTimer; interval: 180; onTriggered: root.submitVisiblePhotos() }
    Connections {
        target: root.photoViewport
        function onContentYChanged() { root.schedulePhotos() }
        function onContentHeightChanged() { root.schedulePhotos() }
        function onHeightChanged() { root.schedulePhotos() }
    }
    signal showArtists()
    readonly property var artists: store.homeArtists.slice(0, 4)
    readonly property var upcoming: {
        const next = store.currentQueueIndex + 1;
        return next > 0 ? store.queue.slice(next, next + 3) : [];
    }

    readonly property int groupCount: Number(artists.length > 0) + Number(upcoming.length > 0)
    visible: groupCount > 0
    height: column.implicitHeight

    component GroupTitle: Item {
        id: group
        required property string heading
        required property string action
        required property string key
        signal activated()
        width: parent.width
        height: 36
        Text {
            anchors.left: parent.left
            anchors.right: all.left
            anchors.rightMargin: 10
            elide: Text.ElideRight
            text: group.heading
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 19
            font.weight: 670
            font.letterSpacing: -0.32
            anchors.verticalCenter: parent.verticalCenter
        }
        GestureButton {
            id: all
            objectName: group.key
            property bool pointerFocus: false
            readonly property bool keyboardCue: visualFocus && !pointerFocus
            PointHandler { onActiveChanged: if (active) all.pointerFocus = true }
            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
            Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
            Keys.onShortcutOverride: event => {
                if (event.key === Qt.Key_Space && !all.pointerFocus) event.accepted = true;
            }
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: 28
            horizontalPadding: 10
            verticalPadding: 0
            text: group.action
            hoverEnabled: true
            Keys.onReturnPressed: clicked()
            background: Rectangle {
                color: all.hovered ? Theme.glassCardHover : Theme.glassCard
                radius: Theme.radiusSm
                border.width: all.keyboardCue ? 2 : 1
                border.color: all.keyboardCue ? Theme.focusRing : Theme.glassBorderStrong
            }
            contentItem: Text {
                text: all.text
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 12
                font.weight: 600
                verticalAlignment: Text.AlignVCenter
            }
            onClicked: group.activated()
        }
    }

    component ContextRow: GestureButton {
        id: entry
        required property int index
        required property var modelData
        readonly property string title: root.compactTitle(modelData)
        readonly property string imageSource: typeof root.store.coverUrlForTrack === "function"
            ? root.store.coverUrlForTrack(modelData) : ""
        width: parent.width
        height: 48
        hoverEnabled: true
        padding: 0
        text: title
        property bool pointerFocus: false
        readonly property bool keyboardCue: visualFocus && !pointerFocus
        PointHandler { onActiveChanged: if (active) entry.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && !entry.pointerFocus) event.accepted = true;
        }
        Keys.onReturnPressed: clicked()
        background: Rectangle {
            radius: Theme.radiusSm
            color: entry.hovered ? Theme.hover : "transparent"
            border.width: entry.keyboardCue ? 2 : 0
            border.color: entry.keyboardCue ? Theme.focusRing : "transparent"
        }
        contentItem: Item {
            Item {
                id: portrait
                x: 8
                width: 36
                height: 36
                anchors.verticalCenter: parent.verticalCenter
                CoverArt {
                    anchors.fill: parent
                    source: entry.imageSource
                    title: entry.title
                    masked: true
                    radius: 5
                    scale: Theme.motion && entry.hovered ? 1.05 : 1
                    Behavior on scale {
                        NumberAnimation {
                            duration: Theme.durMed
                            easing.type: Easing.OutBack
                            easing.overshoot: 1.35
                        }
                    }
                }
            }
            Column {
                anchors.left: portrait.right
                anchors.leftMargin: 10
                anchors.right: parent.right
                anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1
                Text {
                    width: parent.width
                    text: entry.title
                    font.pixelSize: 13
                    font.weight: 600
                    font.family: Theme.font
                    color: Theme.text
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                }
                Text {
                    width: parent.width
                    text: entry.modelData.artist || root.artistLabel(entry.modelData, true)
                    font.pixelSize: 11
                    font.family: Theme.font
                    color: Theme.muted
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                }
            }
        }
    }

    // Groups share only their own band; they never reserve the side of
    // the entire page, and one real group can use the available width.
    Grid {
        id: column
        width: root.width
        columns: Math.max(1, Math.min(root.groupCount, Math.floor((width + 24) / 308)))
        columnSpacing: 24
        rowSpacing: 18
        readonly property real groupWidth: Math.max(0, (width - (columns - 1) * columnSpacing) / columns)
        Column {
            width: column.groupWidth
            visible: root.artists.length > 0
            spacing: 12
            GroupTitle {
                heading: qsTr("Tus artistas")
                action: qsTr("Ver todos")
                key: "homeAllArtists"
                onActivated: root.showArtists()
            }
            Rectangle {
                width: parent.width
                height: artistGrid.implicitHeight + 24
                radius: Theme.radiusLg
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder
                Grid {
                    id: artistGrid
                    x: 12
                    y: 12
                    width: Math.max(0, parent.width - 24)
                    columns: Math.max(1, Math.min(root.artists.length, Math.floor((width + 10) / 106)))
                    columnSpacing: 10
                    rowSpacing: 8
                    Repeater {
                        id: artistTiles
                        model: root.artists
                        GestureButton {
                            id: tile
                            required property int index
                            required property var modelData
                            objectName: "homeArtist" + index
                            text: modelData.name
                            hoverEnabled: true
                            padding: 0
                            width: (artistGrid.width - (artistGrid.columns - 1) * artistGrid.columnSpacing) / artistGrid.columns
                            height: face.width + 56
                            onClicked: root.store.openArtist(text)
                            background: Rectangle {
                                radius: Theme.radiusMd
                                color: tile.hovered ? Theme.hover : "transparent"
                                border.width: tile.visualFocus ? 2 : 0
                                border.color: Theme.focusRing
                                Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            }
                            contentItem: Item {
                                ArtistPortrait {
                                    id: face
                                    objectName: "homeArtistPortrait"
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    y: 6
                                    width: Math.max(1, Math.min(tile.width - 14, 92))
                                    height: width
                                    artist: tile.text
                                    store: root.store
                                    accent: Theme.accent
                                    libraryArtwork: tile.modelData.artworkId || ""
                                }
                                Column {
                                    y: face.y + face.height + 8
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    width: Math.max(1, parent.width - 8)
                                    spacing: 2
                                    Text {
                                        font.family: Theme.font
                                        textFormat: Text.PlainText
                                        text: tile.text
                                        width: parent.width
                                        horizontalAlignment: Text.AlignHCenter
                                        font.pixelSize: 13; font.weight: Font.DemiBold
                                        color: Theme.text
                                        elide: Text.ElideRight
                                    }
                                    Text {
                                        font.family: Theme.font
                                        textFormat: Text.PlainText
                                        text: tile.modelData.trackCount === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(tile.modelData.trackCount)
                                        width: parent.width
                                        horizontalAlignment: Text.AlignHCenter
                                        font.pixelSize: 11
                                        color: Theme.textSecondary
                                        elide: Text.ElideRight
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Column {
            visible: root.upcoming.length > 0
            width: column.groupWidth
            spacing: 12
            GroupTitle {
                heading: qsTr("A continuación")
                action: qsTr("Ver todo")
                key: "homeAllQueue"
                onActivated: root.store.queueOpen = true
            }
            Rectangle {
                width: parent.width
                height: queueColumn.implicitHeight + 16
                radius: Theme.radiusLg
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder
                Column {
                    id: queueColumn
                    x: 8
                    y: 8
                    width: Math.max(0, parent.width - 16)
                    spacing: 4
                    Repeater {
                        model: root.upcoming
                        ContextRow {
                            objectName: "homeQueued" + index
                            onClicked: root.store.playQueueIndex(root.store.currentQueueIndex + 1 + index)
                        }
                    }
                }
            }
        }
    }
}
