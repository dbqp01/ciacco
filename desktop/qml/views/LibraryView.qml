import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import Ciacco.Desktop

Item {
    id: root

    required property var store

    readonly property bool albumSelected: store.selectedAlbumKey.length > 0 && store.selectedAlbum !== null
    readonly property bool albumSplit: width >= 950 && albumSelected
    readonly property int albumInspectorWidth: Math.min(400, Math.max(332, Math.round(width * 0.32)))
    readonly property var visibleSongContext: store.libraryTab === "favorites" ? store.favoriteTracks : store.sortedTracks

    readonly property var allPlaylists: {
        const list = [];
        for (let i = 0; i < store.customPlaylists.length; ++i) {
            const playlist = store.customPlaylists[i];
            list.push({
                id: playlist.id,
                name: playlist.name,
                trackCount: (playlist.trackPaths || []).length,
                folder: "",
                custom: true
            });
        }
        for (let j = 0; j < store.playlists.length; ++j) {
            const playlist = store.playlists[j];
            list.push({
                id: playlist.path,
                name: playlist.name,
                trackCount: playlist.trackCount,
                folder: playlist.folderName,
                custom: false
            });
        }
        return list;
    }

    readonly property var tabModel: [
        { id: "songs", label: qsTr("Canciones") },
        { id: "albums", label: qsTr("Álbumes") },
        { id: "favorites", label: qsTr("Favoritas") },
        { id: "playlists", label: qsTr("Listas") },
        { id: "folders", label: qsTr("Carpetas") }
    ]

    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 128

        Text {
            x: Theme.pagePadding - 1
            y: 15
            text: qsTr("Biblioteca")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 30
            font.weight: 700
            font.letterSpacing: -0.7
        }

        Text {
            anchors.left: parent.left
            anchors.leftMargin: Theme.pagePadding
            anchors.top: parent.top
            anchors.topMargin: 56
            text: store.librarySummary + (store.busy ? qsTr("   /   Trabajando") : "")
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: 12
        }

        Row {
            anchors.right: parent.right
            anchors.rightMargin: Theme.pagePadding
            anchors.top: parent.top
            anchors.topMargin: 30
            spacing: 8

            ActionButton {
                visible: store.libraryTab === "folders"
                text: qsTr("Añadir carpeta")
                icon: "plus"
                primary: true
                onClicked: folderDialog.open()
            }

            ActionButton {
                visible: store.libraryTab === "playlists"
                text: qsTr("Nueva lista")
                icon: "plus"
                primary: true
                onClicked: {
                    newPlaylistName.text = "";
                    newPlaylistDialog.open();
                }
            }

            ActionButton {
                visible: trackList.count > 0 && (store.libraryTab === "songs" || store.libraryTab === "favorites")
                text: qsTr("Reproducir")
                icon: "play"
                primary: true
                onClicked: store.playTracksList(root.visibleSongContext, 0)
            }

            ActionButton {
                visible: trackList.count > 0 && (store.libraryTab === "songs" || store.libraryTab === "favorites")
                text: qsTr("Aleatorio")
                icon: "shuffle"
                onClicked: store.shuffleTracksList(root.visibleSongContext)
            }
        }

        Row {
            id: tabs
            anchors.left: parent.left
            anchors.leftMargin: Theme.pagePadding
            anchors.bottom: parent.bottom
            spacing: 2

            Repeater {
                model: root.tabModel

                Item {
                    id: tabButton
                    required property var modelData
                    width: tabLabel.implicitWidth + 24
                    height: 34
                    activeFocusOnTab: true
                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData.label
                    Accessible.selected: root.store.libraryTab === modelData.id
                    Accessible.onPressAction: root.store.setLibraryTab(modelData.id)

                    Rectangle {
                        anchors.fill: parent
                        radius: Theme.radiusSm
                        color: root.store.libraryTab === modelData.id
                               ? Theme.hover
                               : (tabMouse.containsMouse ? Theme.hover : "transparent")
                    }

                    Text {
                        id: tabLabel
                        anchors.centerIn: parent
                        text: modelData.label
                        color: root.store.libraryTab === modelData.id ? Theme.text : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        font.weight: root.store.libraryTab === modelData.id ? 600 : 500
                    }

                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.margins: 4
                        height: 2
                        color: Theme.accent
                        scale: root.store.libraryTab === modelData.id ? 1 : 0
                        Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: Theme.radiusSm
                        color: "transparent"
                        border.width: 1
                        border.color: Theme.accentRing
                        visible: tabButton.activeFocus
                    }

                    MouseArea {
                        id: tabMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            tabButton.forceActiveFocus();
                            root.store.setLibraryTab(modelData.id);
                        }
                    }

                    Keys.onPressed: function (event) {
                        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            root.store.setLibraryTab(modelData.id);
                            event.accepted = true;
                        }
                    }
                }
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.border
        }
    }

    Item {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom

        // ----- Song / favorite list -----
        Item {
            id: songsView
            anchors.fill: parent
            visible: trackList.count > 0 && (store.libraryTab === "songs" || store.libraryTab === "favorites")

            Row {
                id: songToolbar
            visible: trackList.count > 0
                x: Theme.pagePadding + 8
                y: 12
                spacing: 8

                ActionButton {
                    id: sortButton
                    text: {
                        switch (root.store.trackSort) {
                        case "artist": return qsTr("Artista");
                        case "album": return qsTr("Álbum");
                        case "added": return qsTr("Añadido");
                        case "duration": return qsTr("Duración");
                        case "plays": return qsTr("Reproducciones");
                        default: return qsTr("Título");
                        }
                    }
                    icon: "chevron-down"
                    small: true
                    onClicked: sortMenu.popup(sortButton, 0, sortButton.height + 4)
                }

                IconButton {
                    icon: "chevron-right"
                    tooltip: root.store.sortAscending ? qsTr("Orden ascendente") : qsTr("Orden descendente")
                    buttonSize: 26
                    iconSize: 13
                    rotation: root.store.sortAscending ? -90 : 90
                    onClicked: root.store.sortAscending = !root.store.sortAscending
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: (root.store.libraryTab === "favorites" ? root.store.favoriteTracks.length
                                                                 : root.store.tracks.length)
                          + (root.store.libraryTab === "favorites" ? qsTr(" favoritas") : qsTr(" canciones"))
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                }

                Item { width: 12; height: 1 }
            }

            Menu {
                id: sortMenu
                width: 180

                MenuItem {
                    text: qsTr("Título")
                    checkable: true
                    checked: root.store.trackSort === "title"
                    onTriggered: root.store.trackSort = "title"
                }
                MenuItem {
                    text: qsTr("Artista")
                    checkable: true
                    checked: root.store.trackSort === "artist"
                    onTriggered: root.store.trackSort = "artist"
                }
                MenuItem {
                    text: qsTr("Álbum")
                    checkable: true
                    checked: root.store.trackSort === "album"
                    onTriggered: root.store.trackSort = "album"
                }
                MenuItem {
                    text: qsTr("Añadido")
                    checkable: true
                    checked: root.store.trackSort === "added"
                    onTriggered: root.store.trackSort = "added"
                }
                MenuItem {
                    text: qsTr("Duración")
                    checkable: true
                    checked: root.store.trackSort === "duration"
                    onTriggered: root.store.trackSort = "duration"
                }
                MenuItem {
                    text: qsTr("Reproducciones")
                    checkable: true
                    checked: root.store.trackSort === "plays"
                    onTriggered: root.store.trackSort = "plays"
                }
            }

            Item {
                id: trackHeader
            visible: trackList.count > 0
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: songToolbar.bottom
                anchors.topMargin: 6
                anchors.leftMargin: Theme.pagePadding
                anchors.rightMargin: Theme.pagePadding
                height: 24

                Text {
                    x: 10
                    anchors.verticalCenter: parent.verticalCenter
                    text: "#"
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Text {
                    x: 86
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Título")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Text {
                    anchors.right: parent.right
                    anchors.rightMargin: 250
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Álbum")
                    visible: trackHeader.width > 760
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Text {
                    anchors.right: parent.right
                    anchors.rightMargin: 140
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Duración")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: Theme.border
                }
            }

            ListView {
                id: trackList
                populate: Transition {
                    NumberAnimation { properties: "opacity"; from: 0; to: 1; duration: Theme.durMed; easing.type: Easing.OutCubic }
                }
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: trackHeader.bottom
                anchors.bottom: parent.bottom
                anchors.leftMargin: Theme.pagePadding
                anchors.rightMargin: Theme.pagePadding
                clip: true
                model: root.store.libraryTab === "favorites" ? root.store.favoriteTracks : root.store.sortedTracks
                cacheBuffer: 600
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {
                    policy: trackList.contentHeight > trackList.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
                }

                delegate: Item {
                    id: trackDelegate
                    required property var modelData
                    required property int index
                    width: ListView.view.width
                    height: 54

                    TrackRow {
                        width: parent.width
                        store: root.store
                        track: trackDelegate.modelData
                        index: trackDelegate.index
                        externalPlayback: true
                        onPlayRequested: root.store.playTracksList(root.visibleSongContext, trackDelegate.index)
                        showAlbum: true
                    }
                }

                footer: Item { width: 1; height: 18 }
            }

            EmptyState {
                visible: trackList.count === 0
                width: parent.width - Theme.pagePadding * 2
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                icon: root.store.libraryTab === "favorites" ? "heart" : "music"
                title: root.store.libraryTab === "favorites" ? qsTr("Todavía no hay favoritas")
                                                             : qsTr("La biblioteca está vacía")
                body: root.store.libraryTab === "favorites"
                      ? qsTr("Marca una canción con el corazón y aparecerá aquí.")
                      : qsTr("Añade una carpeta con música. Ciacco indexa títulos, portadas y metadatos sin mover tus archivos.")
                actionText: root.store.libraryTab === "favorites" ? qsTr("Ver canciones") : qsTr("Añadir carpeta")
                onAction: {
                    if (root.store.libraryTab === "favorites") {
                        root.store.setLibraryTab("songs");
                    } else {
                        root.store.setLibraryTab("folders");
                        folderDialog.open();
                    }
                }
            }
        }

        // ----- Albums grid -----
        Item {
            id: albumsView
            anchors.fill: parent
            anchors.rightMargin: root.albumSplit ? root.albumInspectorWidth : 0
            visible: store.libraryTab === "albums" && (!root.albumSelected || root.albumSplit)

            Row {
                x: Theme.pagePadding + 8
                y: 12
                spacing: 8

                ActionButton {
                    id: albumSortButton
                    text: root.store.albumSort === "year" ? qsTr("Año")
                                                          : (root.store.albumSort === "added" ? qsTr("Añadido") : qsTr("Título"))
                    icon: "chevron-down"
                    small: true
                    onClicked: albumSortMenu.popup(albumSortButton, 0, albumSortButton.height + 4)
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.store.albumCount + (root.store.albumCount === 1 ? qsTr(" álbum") : qsTr(" álbumes"))
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                }
            }

            Menu {
                id: albumSortMenu
                width: 170

                MenuItem {
                    text: qsTr("Título")
                    checkable: true
                    checked: root.store.albumSort === "title"
                    onTriggered: root.store.albumSort = "title"
                }
                MenuItem {
                    text: qsTr("Año")
                    checkable: true
                    checked: root.store.albumSort === "year"
                    onTriggered: root.store.albumSort = "year"
                }
                MenuItem {
                    text: qsTr("Añadido")
                    checkable: true
                    checked: root.store.albumSort === "added"
                    onTriggered: root.store.albumSort = "added"
                }
            }

            GridView {
                id: albumGrid
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.topMargin: 55
                anchors.bottom: parent.bottom
                anchors.leftMargin: Theme.pagePadding
                anchors.rightMargin: root.albumSplit ? 12 : Theme.pagePadding
                readonly property int columns: Math.max(1, Math.min(7, Math.floor((width + 14) / 160)))
                cellWidth: Math.max(1, Math.floor(width / columns))
                cellHeight: cellWidth + 58
                cacheBuffer: cellHeight
                model: root.store.sortedAlbums
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                delegate: Item {
                    id: albumCell
                    required property var modelData
                    readonly property bool selected: root.albumSelected
                                                     && root.store.selectedAlbumKey === modelData.albumKey
                    width: albumGrid.cellWidth
                    height: albumGrid.cellHeight

                    Rectangle {
                        anchors.fill: tile
                        anchors.margins: -4
                        radius: Theme.radiusMd + 4
                        color: Theme.navActive
                        border.color: Theme.accentRing
                        border.width: 1
                        visible: albumCell.selected
                    }

                    AlbumCard {
                        id: tile
                        x: 8
                        y: 8
                        store: root.store
                        album: albumCell.modelData
                        rounded: true
                        openOnClick: true
                        cardWidth: Math.max(1, Math.min(204, albumCell.width - 20))
                        onActivated: root.store.openAlbum(albumCell.modelData.albumKey)
                    }
                }
            }

            EmptyState {
                visible: root.store.albumCount === 0
                width: parent.width - Theme.pagePadding * 2
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                icon: "album"
                title: qsTr("Sin álbumes")
                body: qsTr("Cuando tu música tenga metadatos de álbum aparecerá aquí.")
            }
        }

        // On a wide stage the catalog stays visible beside the selected sleeve.
        Item {
            id: albumDetail
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.right: parent.right
            width: root.albumSplit ? root.albumInspectorWidth : parent.width
            visible: store.libraryTab === "albums" && root.albumSelected

            Rectangle {
                anchors.fill: parent
                visible: root.albumSplit
                color: Theme.glassPanel
            }

            Rectangle {
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                width: 1
                visible: root.albumSplit
                color: Theme.border
            }

            ListView {
                id: albumTrackList
                anchors.fill: parent
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: root.store.selectedAlbumTracks
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                footer: Item { width: 1; height: 16 }

                Connections {
                    target: root.store
                    function onSelectedAlbumKeyChanged() { albumTrackList.positionViewAtBeginning(); }
                }

                header: Item {
                    width: albumTrackList.width
                    height: sleeve.implicitHeight + 36

                    Column {
                        id: sleeve
                        x: root.albumSplit ? 20 : Theme.pagePadding
                        y: 16
                        width: parent.width - x * 2
                        spacing: 14

                        Row {
                            width: parent.width
                            spacing: 10

                            ActionButton {
                                text: root.albumSplit ? qsTr("Cerrar detalle") : qsTr("Todos los álbumes")
                                icon: root.albumSplit ? "close" : "chevron-left"
                                small: true
                                onClicked: root.store.selectedAlbumKey = ""
                            }
                        }

                        Row {
                            id: sleeveInfo
                            width: parent.width
                            spacing: root.albumSplit ? 14 : 24

                            CoverArt {
                                id: sleeveArt
                                width: root.albumSplit ? 92 : Math.min(172, sleeveInfo.width * 0.27)
                                height: width
                                radius: Theme.radiusMd
                                masked: true
                                title: root.store.selectedAlbum ? root.store.selectedAlbum.title : ""
                                source: root.store.selectedAlbum && root.store.selectedAlbum.artworkId
                                        ? root.store.fileUrl(root.store.selectedAlbum.artworkId) : ""
                            }

                            Column {
                                width: Math.max(1, parent.width - sleeveArt.width - sleeveInfo.spacing)
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 5

                                Text {
                                    width: parent.width
                                    text: root.store.selectedAlbum ? root.store.selectedAlbum.title : ""
                                    textFormat: Text.PlainText
                                    color: Theme.text
                                    font.family: Theme.display
                                    font.pixelSize: root.albumSplit ? 22 : 34
                                    font.weight: 700
                                    font.letterSpacing: -0.5
                                    wrapMode: Text.WordWrap
                                    maximumLineCount: 2
                                    elide: Text.ElideRight
                                }

                                Text {
                                    width: parent.width
                                    text: root.store.selectedAlbum ? (root.store.selectedAlbum.artists || []).join(", ") : ""
                                    textFormat: Text.PlainText
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 13
                                    elide: Text.ElideRight
                                }

                                Text {
                                    width: parent.width
                                    text: {
                                        const album = root.store.selectedAlbum;
                                        if (!album) return "";
                                        const record = qsTr("%1 pistas").arg(album.trackCount);
                                        return album.year > 0 ? qsTr("%1  ·  %2").arg(album.year).arg(record) : record;
                                    }
                                    color: Theme.muted
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    elide: Text.ElideRight
                                }

                                Text {
                                    text: root.store.selectedAlbum ? root.store.formatTime(root.store.selectedAlbum.durationMs) : ""
                                    color: Theme.muted
                                    font.family: Theme.mono
                                    font.pixelSize: 11
                                }
                            }
                        }

                        Row {
                            spacing: 8

                            ActionButton {
                                text: qsTr("Reproducir")
                                icon: "play"
                                primary: true
                                enabled: root.store.selectedAlbumTracks.length > 0
                                onClicked: root.store.playAlbum(root.store.selectedAlbum)
                            }

                            ActionButton {
                                text: qsTr("Aleatorio")
                                icon: "shuffle"
                                enabled: root.store.selectedAlbumTracks.length > 0
                                onClicked: root.store.shuffleTracksList(root.store.selectedAlbumTracks)
                            }
                        }

                        Rectangle {
                            width: parent.width
                            height: 1
                            color: Theme.border
                        }
                    }
                }

                delegate: Item {
                    id: albumTrackDelegate
                    required property var modelData
                    required property int index
                    width: ListView.view.width
                    height: 54

                    TrackRow {
                        x: root.albumSplit ? 8 : Theme.pagePadding
                        width: parent.width - x * 2
                        store: root.store
                        track: albumTrackDelegate.modelData
                        index: albumTrackDelegate.index
                        externalPlayback: true
                        onPlayRequested: root.store.playTracksList(root.store.selectedAlbumTracks, albumTrackDelegate.index)
                        showAlbum: false
                    }
                }
            }
        }

        // ----- Playlists -----
        Item {
            id: playlistsView
            anchors.fill: parent
            visible: store.libraryTab === "playlists" && store.selectedPlaylistPath.length === 0

            ListView {
                id: playlistList
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.topMargin: 14
                anchors.leftMargin: Theme.pagePadding
                anchors.rightMargin: Theme.pagePadding
                clip: true
                model: root.allPlaylists
                spacing: 2
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: playlistList.contentHeight > playlistList.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }

                delegate: Rectangle {
                    id: playlistRow
                    required property var modelData
                    width: ListView.view.width
                    height: 58
                    radius: Theme.radiusSm
                    color: playlistPointer.containsMouse ? Theme.hover : "transparent"

                    MouseArea {
                        id: playlistPointer
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.store.openPlaylist(modelData)
                    }

                    Rectangle {
                        x: 8
                        width: 38
                        height: 38
                        radius: Theme.radiusSm
                        anchors.verticalCenter: parent.verticalCenter
                        color: Theme.coverBg
                        border.width: 1
                        border.color: Theme.border

                        AppIcon {
                            anchors.centerIn: parent
                            width: 17
                            height: 17
                            name: "list"
                            color: Theme.textSecondary
                        }
                    }

                    Text {
                        x: 60
                        y: 10
                        width: parent.width - 220
                        text: modelData.name
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 14
                        font.weight: 600
                        elide: Text.ElideRight
                    }

                    Text {
                        x: 60
                        y: 30
                        text: modelData.trackCount + (modelData.trackCount === 1 ? qsTr(" pista") : qsTr(" pistas"))
                              + (modelData.custom ? qsTr("   /   Lista propia") : (modelData.folder.length > 0 ? "   /   " + modelData.folder : ""))
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 11
                    }

                    Row {
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 2

                        IconButton {
                            icon: "play"
                            tooltip: qsTr("Reproducir lista")
                            buttonSize: 28
                            iconSize: 13
                            onClicked: root.store.playPlaylistPath(modelData.id)
                        }

                        IconButton {
                            visible: modelData.custom
                            icon: "more"
                            tooltip: qsTr("Acciones de la lista")
                            buttonSize: 28
                            iconSize: 14
                            onClicked: playlistMenu.popup()

                            Menu {
                                id: playlistMenu
                                width: 180

                                MenuItem {
                                    text: qsTr("Abrir")
                                    onTriggered: root.store.openPlaylist(modelData)
                                }
                                MenuItem {
                                    text: qsTr("Renombrar…")
                                    onTriggered: {
                                        renameTarget = modelData;
                                        renameField.text = modelData.name;
                                        renameDialog.open();
                                    }
                                }
                                MenuItem {
                                    text: qsTr("Eliminar")
                                    onTriggered: {
                                        root.store.deletePlaylist(modelData);
                                    }
                                }
                            }
                        }
                    }

                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: 1
                        color: Theme.border
                    }
                }

                footer: Item { width: 1; height: 16 }
            }

            EmptyState {
                visible: playlistList.count === 0
                width: parent.width - Theme.pagePadding * 2
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                icon: "list"
                title: qsTr("Sin listas")
                body: qsTr("Crea una lista propia o añade archivos .m3u8 a la carpeta de listas de Ciacco.")
                actionText: qsTr("Nueva lista")
                onAction: {
                    newPlaylistName.text = "";
                    newPlaylistDialog.open();
                }
            }
        }

        // ----- Playlist detail -----
        Item {
            id: playlistDetail
            anchors.fill: parent
            visible: store.libraryTab === "playlists" && store.selectedPlaylistPath.length > 0

            Flickable {
                anchors.fill: parent
                contentWidth: width
                contentHeight: playlistDetailBody.height + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: playlistDetailBody
                    x: Theme.pagePadding
                    y: 14
                    width: parent.width - Theme.pagePadding * 2
                    spacing: 18

                    ActionButton {
                        text: qsTr("Todas las listas")
                        icon: "chevron-left"
                        small: true
                        onClicked: root.store.selectedPlaylistPath = ""
                    }

                    Row {
                        width: parent.width
                        spacing: 18

                        Rectangle {
                            width: 120
                            height: 120
                            radius: Theme.radiusLg
                            color: Theme.coverBg
                            border.width: 1
                            border.color: Theme.border

                            AppIcon {
                                anchors.centerIn: parent
                                width: 36
                                height: 36
                                name: "list"
                                color: Theme.textSecondary
                            }
                        }

                        Column {
                            width: parent.width - 138
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 5

                            Text {
                                text: qsTr("Lista")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 10
                                font.weight: 600
                                font.letterSpacing: 0
                            }

                            Text {
                                width: parent.width
                                text: root.store.selectedPlaylistName
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 32
                                font.weight: 700
                                font.letterSpacing: -0.5
                                elide: Text.ElideRight
                            }

                            Text {
                                text: root.store.playlistTracks.length
                                      + (root.store.playlistTracks.length === 1 ? qsTr(" pista") : qsTr(" pistas"))
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                            }

                            Row {
                                spacing: 8

                                ActionButton {
                                    text: qsTr("Reproducir")
                                    icon: "play"
                                    primary: true
                                    onClicked: root.store.playSelectedPlaylist()
                                }
                                ActionButton {
                                    text: qsTr("Aleatorio")
                                    icon: "shuffle"
                                    onClicked: {
                                        const list = root.store.playlistTracks.slice();
                                        for (let i = list.length - 1; i > 0; --i) {
                                            const j = Math.floor(Math.random() * (i + 1));
                                            const temp = list[i];
                                            list[i] = list[j];
                                            list[j] = temp;
                                        }
                                        root.store.playTracksList(list, 0);
                                    }
                                }
                                ActionButton {
                                    visible: root.customPlaylistSelected
                                    text: qsTr("Renombrar")
                                    icon: "edit"
                                    onClicked: {
                                        renameTarget = {
                                            id: root.store.selectedPlaylistPath,
                                            name: root.store.selectedPlaylistName
                                        };
                                        renameField.text = root.store.selectedPlaylistName;
                                        renameDialog.open();
                                    }
                                }
                                ActionButton {
                                    visible: root.customPlaylistSelected
                                    text: qsTr("Eliminar")
                                    icon: "trash"
                                    destructive: true
                                    onClicked: root.store.deletePlaylist({
                                        id: root.store.selectedPlaylistPath,
                                        name: root.store.selectedPlaylistName
                                    })
                                }
                            }
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: Theme.border
                    }

                    ListView {
                        width: parent.width
                        height: root.store.playlistTracks.length * 54 + 8
                        interactive: false
                        model: root.store.playlistTracks

                        delegate: Item {
                            id: playlistTrackDelegate
                            required property var modelData
                            required property int index
                            width: ListView.view.width
                            height: 54

                            TrackRow {
                                width: parent.width
                                store: root.store
                                track: playlistTrackDelegate.modelData
                                index: playlistTrackDelegate.index
                                externalPlayback: true
                                onPlayRequested: root.store.playTracksList(root.store.playlistTracks, playlistTrackDelegate.index)
                                showAlbum: true
                            }
                        }
                    }

                    EmptyState {
                        visible: root.store.playlistTracks.length === 0
                        width: parent.width
                        height: 180
                        icon: "list"
                        title: qsTr("Esta lista está vacía")
                        body: qsTr("Añade pistas desde el menú de cualquier canción.")
                    }
                }
            }
        }

        // ----- Folders -----
        Item {
            id: foldersView
            anchors.fill: parent
            visible: store.libraryTab === "folders"

            Flickable {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.leftMargin: Theme.pagePadding
                anchors.rightMargin: Theme.pagePadding
                contentWidth: width
                contentHeight: foldersBody.height + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: foldersBody
                    y: 14
                    width: parent.width
                    spacing: 12

                    Row {
                        width: parent.width
                        spacing: 8

                        ActionButton {
                            text: qsTr("Escanear cambios")
                            icon: "scan"
                            onClicked: root.store.scanLibrary(false)
                        }
                        ActionButton {
                            text: qsTr("Volver a escanear")
                            icon: "refresh"
                            onClicked: root.store.scanLibrary(true)
                        }
                        ActionButton {
                            text: qsTr("Analizar Mood")
                            icon: "mood"
                            onClicked: root.store.analyzeLibrary(false)
                        }
                        ActionButton {
                            text: qsTr("Reanalizar todo")
                            icon: "sparkle"
                            onClicked: root.store.analyzeLibrary(true)
                        }
                    }

                    // Scan job
                    Rectangle {
                        visible: root.store.scanJob !== null
                        width: parent.width
                        height: 52
                        radius: Theme.radiusSm
                        color: Theme.cardBg
                        border.width: 1
                        border.color: Theme.border

                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: 12
                            anchors.right: parent.right
                            anchors.rightMargin: 12
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 5

                            Row {
                                width: parent.width

                                Text {
                                    text: qsTr("Escaneo  /  ") + root.store.jobStateLabel(root.store.scanJob)
                                    color: Theme.text
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    font.weight: 600
                                }
                                Item { width: parent.width - 220; height: 1 }
                                Text {
                                    width: 180
                                    text: root.store.scanJob ? root.store.scanJob.message : ""
                                    color: Theme.muted
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                    horizontalAlignment: Text.AlignRight
                                }
                            }

                            Rectangle {
                                width: parent.width
                                height: 3
                                radius: 1
                                color: Theme.active

                                Rectangle {
                                    width: parent.width * (root.store.scanJob ? root.store.scanJob.progress : 0)
                                    height: parent.height
                                    radius: 1
                                    color: Theme.accent
                                }
                            }
                        }

                        IconButton {
                            anchors.right: parent.right
                            anchors.rightMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            visible: root.store.isActive(root.store.scanJob)
                            icon: "close"
                            tooltip: qsTr("Cancelar escaneo")
                            buttonSize: 24
                            iconSize: 11
                            onClicked: root.store.cancelJob(root.store.scanJob)
                        }
                    }

                    // Analysis job
                    Rectangle {
                        visible: root.store.analysisJob !== null
                        width: parent.width
                        height: 52
                        radius: Theme.radiusSm
                        color: Theme.cardBg
                        border.width: 1
                        border.color: Theme.border

                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: 12
                            anchors.right: parent.right
                            anchors.rightMargin: 12
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 5

                            Row {
                                width: parent.width

                                Text {
                                    text: qsTr("Mood CLAP  /  ") + root.store.jobStateLabel(root.store.analysisJob)
                                    color: Theme.text
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    font.weight: 600
                                }
                                Item { width: parent.width - 220; height: 1 }
                                Text {
                                    width: 180
                                    text: root.store.analysisJob ? root.store.analysisJob.message : ""
                                    color: Theme.muted
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                    horizontalAlignment: Text.AlignRight
                                }
                            }

                            Rectangle {
                                width: parent.width
                                height: 3
                                radius: 1
                                color: Theme.active

                                Rectangle {
                                    width: parent.width * (root.store.analysisJob ? root.store.analysisJob.progress : 0)
                                    height: parent.height
                                    radius: 1
                                    color: Theme.accent
                                }
                            }
                        }

                        IconButton {
                            anchors.right: parent.right
                            anchors.rightMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            visible: root.store.isActive(root.store.analysisJob)
                            icon: "close"
                            tooltip: qsTr("Cancelar análisis")
                            buttonSize: 24
                            iconSize: 11
                            onClicked: root.store.cancelJob(root.store.analysisJob)
                        }
                    }

                    Repeater {
                        model: root.store.folders

                        Rectangle {
                            id: folderRow
                            required property var modelData
                            width: foldersBody.width
                            height: 58
                            radius: Theme.radiusSm
                            color: folderPointer.containsMouse ? Theme.hover : "transparent"

                            MouseArea {
                                id: folderPointer
                                anchors.fill: parent
                                hoverEnabled: true
                            }

                            Rectangle {
                                x: 8
                                width: 38
                                height: 38
                                radius: Theme.radiusSm
                                anchors.verticalCenter: parent.verticalCenter
                                color: Theme.coverBg
                                border.width: 1
                                border.color: Theme.border

                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 17
                                    height: 17
                                    name: "folder"
                                    color: Theme.textSecondary
                                }
                            }

                            Text {
                                x: 60
                                y: 9
                                width: parent.width - 160
                                text: modelData.path
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                elide: Text.ElideRight
                            }

                            Text {
                                x: 60
                                y: 29
                                text: root.store.folderTrackCount(modelData)
                                      + (root.store.folderTrackCount(modelData) === 1 ? qsTr(" pista") : qsTr(" pistas"))
                                      + (modelData.showInCollection ? "" : qsTr("   /   Ocultos de la colección"))
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }

                            Row {
                                anchors.right: parent.right
                                anchors.rightMargin: 4
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 2

                                IconButton {
                                    icon: "folder"
                                    tooltip: qsTr("Abrir en el Explorador")
                                    buttonSize: 28
                                    iconSize: 14
                                    onClicked: shell.revealPath(modelData.path)
                                }
                                IconButton {
                                    icon: "trash"
                                    tooltip: qsTr("Quitar carpeta de la biblioteca")
                                    buttonSize: 28
                                    iconSize: 14
                                    onClicked: root.store.removeFolder(modelData)
                                }
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 1
                                color: Theme.border
                            }
                        }
                    }

                    EmptyState {
                        visible: root.store.folders.length === 0
                        width: parent.width
                        height: 220
                        icon: "folder"
                        title: qsTr("Sin carpetas")
                        body: qsTr("Ciacco solo indexa las carpetas que le indiques. Tus archivos no se copian ni se modifican.")
                        actionText: qsTr("Añadir carpeta")
                        onAction: folderDialog.open()
                    }
                }
            }
        }
    }

    // ----- Dialogs -----
    FolderDialog {
        id: folderDialog
        title: qsTr("Añadir carpeta de música")
        acceptLabel: qsTr("Añadir")
        rejectLabel: qsTr("Cancelar")
        onAccepted: root.store.addFolder(selectedFolder)
    }

    Popup {
        id: newPlaylistDialog
        width: 340
        modal: true
        focus: true
        padding: 16
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

        background: Rectangle {
            radius: Theme.radiusMd
            color: Theme.elevated
            border.width: 1
            border.color: Theme.borderStrong
        }

        contentItem: Column {
            spacing: 12

            Text {
                text: qsTr("Nueva lista")
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 20
                font.weight: 600
            }

            TextField {
                id: newPlaylistName
                width: parent.width
                height: 32
                placeholderText: qsTr("Nombre de la lista")
                color: Theme.text
                placeholderTextColor: Theme.muted
                selectionColor: Theme.accent
                selectedTextColor: Theme.accentText
                font.family: Theme.font
                font.pixelSize: 13
                background: Rectangle {
                    radius: Theme.radiusSm
                    color: Theme.searchBg
                    border.width: 1
                    border.color: newPlaylistName.activeFocus ? Theme.accentRing : Theme.border
                }
                onAccepted: newPlaylistDialog.createPlaylist()
            }

            Row {
                anchors.right: parent.right
                spacing: 8

                ActionButton {
                    text: qsTr("Cancelar")
                    small: true
                    onClicked: newPlaylistDialog.close()
                }
                ActionButton {
                    text: qsTr("Crear")
                    primary: true
                    small: true
                    enabled: newPlaylistName.text.trim().length > 0
                    onClicked: createPlaylist()
                }
            }
        }

        function createPlaylist() {
            const name = newPlaylistName.text.trim();
            if (name.length === 0) {
                return;
            }
            root.store.createEmptyPlaylist(name);
            newPlaylistDialog.close();
        }
    }

    property var renameTarget: null

    Popup {
        id: renameDialog
        width: 340
        modal: true
        focus: true
        padding: 16
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

        background: Rectangle {
            radius: Theme.radiusMd
            color: Theme.elevated
            border.width: 1
            border.color: Theme.borderStrong
        }

        contentItem: Column {
            spacing: 12

            Text {
                text: qsTr("Renombrar lista")
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 20
                font.weight: 600
            }

            TextField {
                id: renameField
                width: parent.width
                height: 32
                color: Theme.text
                placeholderText: qsTr("Nombre de la lista")
                placeholderTextColor: Theme.muted
                selectionColor: Theme.accent
                selectedTextColor: Theme.accentText
                font.family: Theme.font
                font.pixelSize: 13
                background: Rectangle {
                    radius: Theme.radiusSm
                    color: Theme.searchBg
                    border.width: 1
                    border.color: renameField.activeFocus ? Theme.accentRing : Theme.border
                }
                onAccepted: renameDialog.applyRename()
            }

            Row {
                anchors.right: parent.right
                spacing: 8

                ActionButton {
                    text: qsTr("Cancelar")
                    small: true
                    onClicked: renameDialog.close()
                }
                ActionButton {
                    text: qsTr("Guardar")
                    primary: true
                    small: true
                    enabled: renameField.text.trim().length > 0
                    onClicked: applyRename()
                }
            }
        }

        function applyRename() {
            const name = renameField.text.trim();
            if (!root.renameTarget || name.length === 0) {
                return;
            }
            root.store.renamePlaylist(root.renameTarget, name);
            root.store.selectedPlaylistPath = "";
            renameDialog.close();
        }
    }

    readonly property bool customPlaylistSelected: {
        for (let i = 0; i < store.customPlaylists.length; ++i) {
            if (store.customPlaylists[i].id === store.selectedPlaylistPath) {
                return true;
            }
        }
        return false;
    }
}
