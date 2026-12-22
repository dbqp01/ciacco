import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store
    property real topControlInset: 0
    property real albumChromeClearance: 0

    function rememberBrowsing() {
        return songsLoader.item?.rememberBrowsing() ?? null;
    }

    function resumeBrowsing(location) {
        songsLoader.item?.resumeBrowsing(location);
    }

    function resetSongsBrowsing() {
        const view = songsLoader.item;
        if (!view) return;
        view.sortBy = "title";
        view.ascending = true;
        view.filterOpen = false;
    }

    property bool songsVisited: false
    property bool albumsVisited: false
    property bool genresVisited: false
    readonly property bool latchesOff: typeof win !== "undefined" && win.qaDropLatches === true
        && (parent?.parent?.latchesOff === true)
    readonly property string activeTab: store.libraryTab
    Component.onCompleted: {
        lastShelf = shelfIndex;
        if (activeTab === "songs") songsVisited = true;
        if (activeTab === "albums") albumsVisited = true;
        if (activeTab === "genres") genresVisited = true;
    }
    onActiveTabChanged: {
        if (activeTab === "songs") songsVisited = true;
        if (activeTab === "albums") albumsVisited = true;
        if (activeTab === "genres") genresVisited = true;
        if (activeTab !== "favorites") accountLikesOpen = false;
    }
    onVisibleChanged: if (!visible) accountLikesOpen = false

    readonly property var favoriteContext: store.libraryTab === "favorites" ? store.favoriteTracks : []
    readonly property var accountLikesSources: typeof store.pluginAccountSources === "function"
        ? store.pluginAccountSources("likes") : []
    property bool accountLikesOpen: false

    // Move one shelf, not thousands of delegates.
    readonly property int shelfIndex: ["albums", "songs", "playlists", "favorites", "genres", "folders"].indexOf(store.libraryTab)
    property int lastShelf: -1
    property int shelfDirection: 1
    onShelfIndexChanged: {
        if (lastShelf >= 0 && shelfIndex >= 0) {
            shelfDirection = shelfIndex < lastShelf ? -1 : 1;
            shelfMotion.replay();
        }
        lastShelf = shelfIndex;
    }
    StageMotion {
        id: shelfMotion
        objectName: "libraryShelfMotion"
        enabled: root.visible
        enterMs: root.store.libraryTab === "albums" ? 230 : 185
    }

    Item {
        id: header
        visible: root.store.libraryTab === "favorites"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: root.topControlInset
        height: 82

        Column {
            x: Theme.pagePadding
            y: 12
            width: Math.max(0, parent.width - Theme.pagePadding * 2 - favActions.width - 16)
            spacing: 2

            Text {
                text: qsTr("TU MÚSICA")
                color: Theme.accentInk
                font.family: Theme.font
                font.pixelSize: 10
                font.weight: Font.DemiBold
                font.letterSpacing: 1.6
            }

            Row {
                spacing: 8
                Text {
                    text: qsTr("Favoritas")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                    font.letterSpacing: -0.5
                }
                Text {
                    y: 7
                    text: String(root.favoriteContext.length)
                    color: Theme.muted
                    font.family: Theme.editorial
                    font.italic: true
                    font.pixelSize: 14
                }
            }

            Text {
                width: parent.width
                text: root.favoriteContext.length > 0
                    ? (root.favoriteContext.length === 1
                        ? qsTr("1 canción marcada con corazón")
                        : qsTr("%1 canciones marcadas con corazón").arg(root.favoriteContext.length))
                        + (store.busy ? qsTr(" · Trabajando") : "")
                    : store.librarySummary + (store.busy ? qsTr(" · Trabajando") : "")
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
            }
        }

        Row {
            id: favActions
            anchors.right: parent.right
            anchors.rightMargin: Theme.pagePadding
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8

            ActionButton {
                visible: trackList.count > 0 && store.libraryTab === "favorites" && !root.accountLikesOpen
                text: qsTr("Reproducir")
                icon: "play"
                primary: true
                onClicked: store.playTracksList(root.favoriteContext, 0)
            }

            ActionButton {
                visible: trackList.count > 0 && store.libraryTab === "favorites" && !root.accountLikesOpen
                text: qsTr("Aleatorio")
                icon: "shuffle"
                onClicked: store.shuffleTracksList(root.favoriteContext)
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: Theme.pagePadding
            anchors.rightMargin: Theme.pagePadding
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.glassBorder
        }
    }

    Item {
        id: content
        objectName: "libraryShelf"
        // Folder routes come from the side; the other shelves follow the
        // rail vertically. Leave the active heading and scroll model alone.
        readonly property bool nested: root.store.libraryTab === "folders"
                                       || root.store.selectedFolderPath?.length > 0
        transform: Translate {
            x: content.nested ? root.shelfDirection * shelfMotion.remaining * 18 : 0
            y: content.nested ? 0 : root.shelfDirection * shelfMotion.remaining * 14
        }
        opacity: 1 - .24 * shelfMotion.remaining
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.visible ? header.bottom : parent.top
        anchors.topMargin: header.visible ? 0 : root.topControlInset
        anchors.bottom: parent.bottom

        Loader {
            id: songsLoader
            anchors.fill: parent
            active: root.store.libraryTab === "songs"
                    || (root.songsVisited && !root.latchesOff)
            visible: root.store.libraryTab === "songs"
            enabled: visible
            sourceComponent: TracksView { store: root.store; topControlInset: 0 }
        }

        // ----- Favorites -----
        Item {
            anchors.fill: parent
            visible: root.store.libraryTab === "favorites" && !root.accountLikesOpen

            Row {
                id: songToolbar
                visible: trackList.count > 0 || root.accountLikesSources.length > 0
                x: Theme.pagePadding
                y: 12
                spacing: 8

                ActionButton {
                    id: sortButton
                    visible: trackList.count > 0
                    panelOpen: sortMenu.opened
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
                    visible: trackList.count > 0
                    icon: "chevron-right"
                    tooltip: root.store.sortAscending ? qsTr("Orden ascendente") : qsTr("Orden descendente")
                    buttonSize: 26
                    iconSize: 13
                    rotation: root.store.sortAscending ? -90 : 90
                    onClicked: root.store.sortAscending = !root.store.sortAscending
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: trackList.count > 0
                    text: root.favoriteContext.length === 1
                        ? qsTr("1 favorita")
                        : qsTr("%1 favoritas").arg(root.favoriteContext.length)
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                }

                ActionButton {
                    id: sourceLikes
                    objectName: "pluginPersonalLikes"
                    visible: root.accountLikesSources.length > 0
                    readonly property string name: root.accountLikesSources.length === 1
                        ? root.accountLikesSources[0].name : ""
                    text: name && name.length < 24 ? qsTr("Me gusta de %1").arg(name) : qsTr("Me gusta de fuentes")
                    Accessible.name: name ? qsTr("Me gusta de %1").arg(name) : text
                    icon: "heart"
                    small: true
                    onClicked: root.accountLikesOpen = true
                }
            }

            Menu {
                id: sortMenu
                width: 180

                GestureMenuItem {
                    text: qsTr("Título")
                    checkable: true
                    checked: root.store.trackSort === "title"
                    onTriggered: root.store.trackSort = "title"
                }
                GestureMenuItem {
                    text: qsTr("Artista")
                    checkable: true
                    checked: root.store.trackSort === "artist"
                    onTriggered: root.store.trackSort = "artist"
                }
                GestureMenuItem {
                    text: qsTr("Álbum")
                    checkable: true
                    checked: root.store.trackSort === "album"
                    onTriggered: root.store.trackSort = "album"
                }
                GestureMenuItem {
                    text: qsTr("Añadido")
                    checkable: true
                    checked: root.store.trackSort === "added"
                    onTriggered: root.store.trackSort = "added"
                }
                GestureMenuItem {
                    text: qsTr("Duración")
                    checkable: true
                    checked: root.store.trackSort === "duration"
                    onTriggered: root.store.trackSort = "duration"
                }
                GestureMenuItem {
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
                anchors.topMargin: 10
                anchors.leftMargin: Theme.pagePadding
                anchors.rightMargin: Theme.pagePadding
                height: 28

                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radiusSm
                    color: Theme.dark ? Qt.rgba(1, 1, 1, 0.025) : Qt.rgba(0, 0, 0, 0.025)
                }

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
                    color: Theme.glassBorder
                }
            }

            ListView {
                id: trackList
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: trackHeader.bottom
                anchors.bottom: parent.bottom
                anchors.leftMargin: Theme.pagePadding
                anchors.rightMargin: Theme.pagePadding
                clip: true
                model: root.favoriteContext
                cacheBuffer: 600
                // Recycle rows while scrolling instead of rebuilding each one.
                reuseItems: true
                WheelFlow { view: trackList }
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {
                    policy: trackList.contentHeight > trackList.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
                }

                delegate: Item {
                    id: trackDelegate
                    ListView.onPooled: {
                        // Transient actions belong to the old song; retire them
                        // before Qt binds this row to a different library entry.
                        const menu = row.rowMenu;
                        const picker = row.playlistPicker;
                        row.rowMenu = null;
                        row.playlistPicker = null;
                        if (menu) { menu.close(); menu.destroy(); }
                        if (picker) { picker.close(); picker.destroy(); }
                        row.focus = false;
                    }
                    required property var modelData
                    required property int index
                    width: ListView.view.width
                    height: 54

                    TrackRow {
                        id: row
                        objectName: "libraryTrack-" + trackDelegate.index
                        width: parent.width
                        store: root.store
                        track: trackDelegate.modelData
                        index: trackDelegate.index
                        externalPlayback: true
                        onPlayRequested: replaceQueue => {
                            if (!replaceQueue && typeof root.store.playLocalRow === "function")
                                root.store.playLocalRow(root.favoriteContext, trackDelegate.index);
                            else
                                root.store.playTracksList(root.favoriteContext, trackDelegate.index);
                        }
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
                icon: "heart"
                discoveryStore: root.store
                title: qsTr("Todavía no hay favoritas")
                body: qsTr("Marca una canción con el corazón y aparecerá aquí.")
                actionText: qsTr("Ver canciones")
                onAction: root.store.setLibraryTab("songs")
            }
        }

        Loader {
            anchors.fill: parent
            active: root.visible && root.store.libraryTab === "favorites" && root.accountLikesOpen
            sourceComponent: PluginAccountCollection {
                store: root.store
                collection: "likes"
                backLabel: qsTr("Favoritas locales")
                onCloseRequested: {
                    root.accountLikesOpen = false;
                    if (sourceLikes.visible) sourceLikes.forceActiveFocus(Qt.TabFocusReason);
                }
            }
        }

        Loader {
            id: albumsLoader
            anchors.fill: parent
            active: root.store.libraryTab === "albums"
                    || (root.albumsVisited && !root.latchesOff)
            visible: root.store.libraryTab === "albums"
            enabled: visible
            sourceComponent: AlbumsView {
                store: root.store
                chromeClearance: 0
            }
        }

        Loader {
            anchors.fill: parent
            active: root.store.libraryTab === "playlists"
            sourceComponent: PlaylistsView { store: root.store }
        }

        // ----- Genres -----
        Loader {
            id: genresLoader
            anchors.fill: parent
            active: root.store.libraryTab === "genres"
                    || (root.genresVisited && !root.latchesOff)
            visible: root.store.libraryTab === "genres"
            enabled: visible
            sourceComponent: GenresView { store: root.store }
        }

        // ----- Folders -----
        Loader {
            anchors.fill: parent
            active: root.store.libraryTab === "folders"
            sourceComponent: FoldersView {
                store: root.store
                topControlInset: 0
            }
        }
    }
}
