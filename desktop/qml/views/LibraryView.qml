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
    readonly property bool latchesOff: typeof win !== "undefined" && win.qaDropLatches === true
        && (parent?.parent?.latchesOff === true)
    readonly property string activeTab: store.libraryTab
    Component.onCompleted: {
        lastShelf = shelfIndex;
        if (activeTab === "songs") songsVisited = true;
        if (activeTab === "albums") albumsVisited = true;
    }
    onActiveTabChanged: {
        if (activeTab === "songs") songsVisited = true;
        if (activeTab === "albums") albumsVisited = true;
        if (activeTab !== "favorites") accountLikesOpen = false;
    }
    onVisibleChanged: if (!visible) accountLikesOpen = false

    readonly property var favoriteContext: store.libraryTab === "favorites" ? store.favoriteTracks : []
    readonly property var accountLikesSources: typeof store.pluginAccountSources === "function"
        ? store.pluginAccountSources("likes") : []
    property bool accountLikesOpen: false

    // Move one shelf, not thousands of delegates. The rail order is not
    // the same as the compact tab strip (albums precede songs there).
    readonly property int shelfIndex: ["albums", "songs", "folders", "playlists", "favorites"].indexOf(store.libraryTab)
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

    readonly property var tabModel: [
        { id: "songs", label: qsTr("Canciones") },
        { id: "albums", label: qsTr("Álbumes") },
        { id: "favorites", label: qsTr("Favoritas") },
        { id: "playlists", label: qsTr("Listas") },
        { id: "folders", label: qsTr("Archivos locales") }
    ]

    Item {
        id: header
        visible: root.store.libraryTab !== "albums" && root.store.libraryTab !== "songs"
                 && root.store.libraryTab !== "folders" && root.store.libraryTab !== "playlists"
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
            width: parent.width - Theme.pagePadding * 2 - 300
            text: store.librarySummary + (store.busy ? qsTr("   /   Trabajando") : "")
            textFormat: Text.PlainText
            elide: Text.ElideMiddle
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
                    Accessible.onPressAction: selectTab()
                    function selectTab() {
                        tabScore.activate();
                        root.store.setLibraryTab(modelData.id);
                    }

                    ButtonGesture {
                        id: tabScore
                        hovered: tabMouse.containsMouse
                        held: tabMouse.pressed
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: Theme.radiusSm
                        color: root.store.libraryTab === modelData.id
                               ? Theme.hover
                               : (tabMouse.containsMouse ? Theme.hover : "transparent")
                    }

                    Text {
                        id: tabLabel
                        transform: Translate { y: 1.5 * tabScore.press - 1.8 * tabScore.approach }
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
                            tabButton.selectTab();
                        }
                    }

                    Keys.onPressed: function (event) {
                        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            tabButton.selectTab();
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
        anchors.bottom: parent.bottom

        Loader {
            id: songsLoader
            anchors.fill: parent
            active: root.store.libraryTab === "songs"
                    || (root.songsVisited && !root.latchesOff)
            visible: root.store.libraryTab === "songs"
            enabled: visible
            sourceComponent: TracksView { store: root.store; topControlInset: root.topControlInset }
        }

        // ----- Favorites -----
        Item {
            anchors.fill: parent
            visible: root.store.libraryTab === "favorites" && !root.accountLikesOpen

            Row {
                id: songToolbar
                visible: trackList.count > 0 || root.accountLikesSources.length > 0
                x: Theme.pagePadding + 8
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
                    text: root.favoriteContext.length + qsTr(" favoritas")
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
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: trackHeader.bottom
                anchors.bottom: parent.bottom
                anchors.leftMargin: Theme.pagePadding
                anchors.rightMargin: Theme.pagePadding
                clip: true
                model: root.favoriteContext
                cacheBuffer: 600
                WheelFlow { view: trackList }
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
                chromeClearance: root.albumChromeClearance
            }
        }

        Loader {
            anchors.fill: parent
            active: root.store.libraryTab === "playlists"
            sourceComponent: PlaylistsView { store: root.store }
        }

        // ----- Folders -----
        Loader {
            anchors.fill: parent
            active: root.store.libraryTab === "folders"
            sourceComponent: FoldersView {
                store: root.store
                topControlInset: root.topControlInset
            }
        }
    }
}
