import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    property var store
    property Item backdropSource: null

    readonly property bool compact: height < 608
    readonly property var sidebarPlaylists: {
        const list = [];
        const custom = store ? (store.customPlaylists || []) : [];
        for (let i = 0; i < custom.length; ++i) {
            list.push({ id: custom[i].id, path: custom[i].id, name: custom[i].name, custom: true });
        }
        const disk = store ? (store.playlists || []) : [];
        for (let j = 0; j < disk.length; ++j) {
            list.push({ id: disk[j].path, path: disk[j].path, name: disk[j].name, custom: false });
        }
        return list;
    }
    width: Theme.sidebarWidth

    GlassSurface {
        anchors.fill: parent
        backdropSource: root.backdropSource
        backdropX: root.x
        backdropY: root.y
        tint: Theme.hasAmbientColor
              ? Qt.rgba(Theme.ambientColor.r * 0.28 + (Theme.dark ? 0.02 : 0.72),
                        Theme.ambientColor.g * 0.28 + (Theme.dark ? 0.02 : 0.72),
                        Theme.ambientColor.b * 0.28 + (Theme.dark ? 0.02 : 0.72),
                        Theme.dark ? 0.88 : 0.90)
              : Theme.glassRailTop
        tintEnd: Theme.hasAmbientColor
                 ? Qt.rgba(Theme.ambientColor.r * 0.10 + (Theme.dark ? 0.015 : 0.86),
                           Theme.ambientColor.g * 0.10 + (Theme.dark ? 0.015 : 0.86),
                           Theme.ambientColor.b * 0.10 + (Theme.dark ? 0.015 : 0.86),
                           Theme.dark ? 0.94 : 0.90)
                 : Theme.glassRailBottom
        borderColor: Theme.glassBorder
        rightBorder: true
        topHighlight: true
    }

    Row {
        id: brand
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: 12
        anchors.leftMargin: 18
        anchors.rightMargin: 12
        height: 56
        spacing: 1

        BrandMark {
            anchors.verticalCenter: parent.verticalCenter
            size: 28
            live: store ? store.playing : false
            level: store ? store.meters.level : 0
            scale: brandHover.hovered ? 1.07 : 1

            Behavior on scale { NumberAnimation { duration: 220; easing.type: Easing.OutBack } }
        }

        HoverHandler { id: brandHover }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "iacco"
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 23
            font.weight: 800
            font.letterSpacing: -0.6
        }

    }

    Rectangle {
        id: searchBox
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: brand.bottom
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        height: 36
        radius: 18
        color: searchField.activeFocus ? Theme.glassCardHover : Theme.glassInput
        border.width: 1
        border.color: searchField.activeFocus ? Theme.accentRing : Theme.glassBorder

        Behavior on color { ColorAnimation { duration: Theme.durFast } }
        Behavior on border.color { ColorAnimation { duration: Theme.durFast } }

        AppIcon {
            x: 13
            anchors.verticalCenter: parent.verticalCenter
            width: 14
            height: 14
            name: "search"
            color: Theme.muted
        }

        Rectangle {
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            visible: !searchField.activeFocus && !searchField.text.length
            width: ctrlKText.implicitWidth + 10
            height: 20
            radius: 6
            color: Theme.hover
            border.width: 1
            border.color: Theme.border

            Text {
                id: ctrlKText
                anchors.centerIn: parent
                text: "Ctrl K"
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 10
                font.weight: 500
            }
        }

        TextField {
            id: searchField
            anchors.left: parent.left
            anchors.leftMargin: 34
            anchors.right: clearButton.left
            anchors.verticalCenter: parent.verticalCenter
            height: parent.height
            placeholderText: qsTr("Buscar")
            color: Theme.text
            placeholderTextColor: Theme.muted
            selectionColor: Theme.accent
            selectedTextColor: Theme.accentText
            font.family: Theme.font
            font.pixelSize: 13
            background: null
            leftPadding: 0
            rightPadding: 4

            onTextEdited: {
                store.searchQuery = text;
                if (text.trim().length > 0) {
                    store.openSearch();
                } else if (store.section === "search") {
                    store.closeSearch();
                }
            }
            Keys.onEscapePressed: {
                text = "";
                store.searchQuery = "";
                if (store.section === "search") {
                    store.closeSearch();
                }
                event.accepted = true;
            }
        }

        Connections {
            target: store
            function onSearchQueryChanged() {
                if (searchField.text !== store.searchQuery) {
                    searchField.text = store.searchQuery;
                }
            }
        }

        Item {
            id: clearButton
            anchors.right: parent.right
            anchors.rightMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            width: visible ? 22 : 0
            height: 22
            visible: searchField.text.length > 0

            AppIcon {
                anchors.centerIn: parent
                width: 11
                height: 11
                name: "close"
                color: Theme.muted
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    searchField.text = "";
                    store.searchQuery = "";
                    if (store.section === "search") {
                        store.closeSearch();
                    }
                    searchField.forceActiveFocus();
                }
            }
        }

        Shortcut {
            sequence: "Ctrl+K"
            context: Qt.WindowShortcut
            onActivated: {
                searchField.forceActiveFocus();
                searchField.selectAll();
            }
        }
    }

    Flickable {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: searchBox.bottom
        anchors.topMargin: 16
        anchors.bottom: syncStatus.top
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentHeight: navigation.height + 12
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Column {
        id: navigation
        width: parent.width
        spacing: root.compact ? 8 : 18

        Column {
            width: parent.width
            spacing: 2

            SectionLabel {
                visible: !root.compact
                x: 20
                color: Theme.muted
                font.pixelSize: 11
                font.letterSpacing: 1
                font.capitalization: Font.AllUppercase
                height: 22
                caption: qsTr("Explorar")
            }

            NavItem {
                height: root.compact ? 32 : 36
                width: parent.width
                label: qsTr("Inicio")
                icon: "home"
                active: store.section === "home" && !store.searchOpen
                onActivated: store.go("home")
            }

            NavItem {
                height: root.compact ? 32 : 36
                width: parent.width
                label: qsTr("Biblioteca")
                icon: "library"
                active: store.section === "library" && (store.libraryTab === "songs" || store.libraryTab === "albums")
                onActivated: {
                    store.libraryTab = "songs";
                    store.selectedAlbumKey = "";
                    store.go("library");
                }
            }

            NavItem {
                height: root.compact ? 32 : 36
                width: parent.width
                label: qsTr("Artistas")
                icon: "artists"
                active: store.section === "artists"
                onActivated: {
                    store.selectedArtist = "";
                    store.go("artists");
                }
            }

            NavItem {
                height: root.compact ? 32 : 36
                width: parent.width
                label: qsTr("Géneros")
                icon: "genres"
                active: store.section === "genres"
                onActivated: {
                    store.selectedGenre = "";
                    store.go("genres");
                }
            }
        }

        Column {
            width: parent.width
            spacing: 2

            SectionLabel {
                visible: !root.compact
                x: 20
                color: Theme.muted
                font.pixelSize: 11
                font.letterSpacing: 1
                font.capitalization: Font.AllUppercase
                height: 22
                caption: qsTr("Tu música")
            }

            NavItem {
                height: root.compact ? 32 : 36
                width: parent.width
                label: qsTr("Favoritas")
                icon: "heart"
                active: store.section === "library" && store.libraryTab === "favorites"
                onActivated: {
                    store.libraryTab = "favorites";
                    store.selectedAlbumKey = "";
                    store.go("library");
                }
            }

            Item {
                width: parent.width
                height: root.compact ? 32 : 36

                NavItem {
                    anchors.fill: parent
                    label: qsTr("Listas")
                    icon: "list"
                    active: store.section === "library" && store.libraryTab === "playlists" && !store.selectedPlaylistPath
                    onActivated: {
                        store.libraryTab = "playlists";
                        store.selectedPlaylistPath = "";
                        store.go("library");
                    }
                }

                IconButton {
                    anchors.right: parent.right
                    anchors.rightMargin: 16
                    anchors.verticalCenter: parent.verticalCenter
                    icon: "plus"
                    tooltip: qsTr("Nueva lista")
                    buttonSize: 22
                    iconSize: 12
                    onClicked: {
                        store.libraryTab = "playlists";
                        store.selectedPlaylistPath = "";
                        store.go("library");
                    }
                }
            }

            NavItem {
                height: root.compact ? 32 : 36
                width: parent.width
                label: qsTr("Carpetas")
                icon: "folder"
                active: store.section === "library" && store.libraryTab === "folders"
                onActivated: {
                    store.libraryTab = "folders";
                    store.go("library");
                }
            }

            NavItem {
                height: root.compact ? 32 : 36
                width: parent.width
                label: qsTr("Letras e IA")
                icon: "lyrics"
                badge: "IA"
                showDot: store ? (store.lyricsAligning || store.analyzing || store.installingMood) : false
                active: store.section === "lyrics" && !store.searchOpen
                onActivated: store.go("lyrics")
            }
        }

        // Dynamic Streaming / Plugins section (appears automatically when streaming plugins are connected)
        Column {
            width: parent.width
            spacing: 2
            visible: store && store.streamingSources && store.streamingSources.length > 0

            SectionLabel {
                visible: !root.compact
                x: 20
                color: Theme.muted
                font.pixelSize: 11
                font.letterSpacing: 1
                font.capitalization: Font.AllUppercase
                height: 22
                caption: qsTr("Streaming")
            }

            Repeater {
                model: store ? store.streamingSources : []

                NavItem {
                    required property var modelData
                    height: root.compact ? 32 : 36
                    width: parent.width
                    label: modelData.name || modelData.id
                    icon: "radio"
                    showDot: true
                    active: store.searchOpen && store.pluginSearchPluginId === modelData.id
                    onActivated: store.openPluginSource(modelData.id)
                }
            }

            Repeater {
                model: store ? store.likesImportSources : []

                NavItem {
                    required property var modelData
                    height: root.compact ? 30 : 34
                    width: parent.width
                    label: qsTr("Importar de %1").arg(modelData.name || modelData.id)
                    icon: "download"
                    active: false
                    onActivated: store.importPluginLikes(modelData.id)
                }
            }
        }

        Rectangle {
            width: parent.width - 32
            x: 16
            height: 1
            color: Theme.border
        }

        Column {
            width: parent.width
            spacing: 2

            SectionLabel {
                x: 20
                color: Theme.muted
                font.pixelSize: 11
                font.letterSpacing: 1
                font.capitalization: Font.AllUppercase
                height: 22
                caption: qsTr("Mis playlists")
            }

            Repeater {
                model: root.sidebarPlaylists

                Rectangle {
                    required property var modelData
                    width: parent.width - 20
                    x: 10
                    height: 30
                    radius: Theme.radiusSm
                    color: (store.section === "library" && store.libraryTab === "playlists" && store.selectedPlaylistPath === modelData.path)
                           ? Theme.navActive
                           : (plHover.containsMouse ? Theme.hover : "transparent")

                    Text {
                        anchors.left: parent.left
                        anchors.leftMargin: 12
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.name
                        color: (store.section === "library" && store.libraryTab === "playlists" && store.selectedPlaylistPath === modelData.path)
                               ? Theme.text : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        font.weight: (store.section === "library" && store.libraryTab === "playlists" && store.selectedPlaylistPath === modelData.path) ? 600 : 400
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        id: plHover
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            store.libraryTab = "playlists";
                            store.go("library");
                            store.openPlaylist(modelData);
                        }
                    }
                }
            }

            Text {
                visible: root.sidebarPlaylists.length === 0
                x: 20
                width: parent.width - 40
                text: qsTr("Tus listas aparecerán aquí")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
                elide: Text.ElideRight
            }
        }
    }
    }
    Item {
        id: syncStatus
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: settingsNav.top
        height: visible ? 32 : 0
        visible: !root.compact && !!store.syncInfo.running

        Row {
            anchors.left: parent.left
            anchors.leftMargin: 18
            anchors.verticalCenter: parent.verticalCenter
            spacing: 7


            Text {
                text: store.syncInfo.running ? qsTr("Sincronización activa") : qsTr("Sincronización inactiva")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 11
            }
        }
    }

    NavItem {
        id: settingsNav
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 10
        label: qsTr("Ajustes")
        icon: "settings"
        active: store.section === "settings"
        onActivated: store.openSettings(0)
    }
}
