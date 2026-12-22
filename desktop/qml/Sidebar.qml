pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    property bool cornerBackVisible: false

    required property var store
    objectName: "collectionRail"
    property Item backdropSource: null
    readonly property bool searchFocused: searchField.activeFocus || clearButton.activeFocus || cancel.activeFocus
    signal openSearchRequested()
    signal closeSearchRequested()
    signal searchResultsRequested()

    function focusSearch(selectExisting) {
        searchField.forceActiveFocus();
        if (selectExisting) searchField.selectAll();
    }

    readonly property bool compact: width <= 64
    readonly property real searchInset: compact && store.searchOpen ? 65 : 0
    readonly property real navWidth: compact ? width - 4 : width - 25
    readonly property real navInset: compact ? (width - navWidth - 1) / 2 : 12
    readonly property color secondary: Theme.muted
    property NavItem activeEntry: null
    readonly property string currentRoute: {
        if (store.searchOpen) return "";
        if (store.section !== "library") return store.section;
        if (store.libraryTab === "songs" && store.selectedFolderPath) return "folders";
        if (!compact && store.libraryTab === "playlists" && store.selectedPlaylistPath
                && sidebarPlaylists.some(item => item.path === store.selectedPlaylistPath))
            return "playlist-" + store.selectedPlaylistPath;
        return store.libraryTab;
    }

    readonly property bool hasConnectedPlugin: {
        if (!store) return false;
        if (typeof store.pluginServiceConnected === "function" && Array.isArray(store.plugins)) {
            for (let i = 0; i < store.plugins.length; ++i) {
                if (store.pluginServiceConnected(store.plugins[i])) return true;
            }
        }
        return (store.streamingSources || []).length > 0
            || (store.searchSources || []).length > 0
            || (store.homeSources || []).length > 0;
    }

    function reveal(entry) {
        if (!entry || !entry.visible || entry.pinned) return;
        const y = entry.mapToItem(viewport.contentItem, 0, 0).y;
        if (y < viewport.contentY) viewport.contentY = y;
        else if (y + entry.height > viewport.contentY + viewport.height)
            viewport.contentY = y + entry.height - viewport.height;
    }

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
    implicitWidth: 216
    property bool preferHighContrast: Qt.HighContrast !== undefined
        && Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
    readonly property var railInk: Theme.railColors(preferHighContrast, backdropSource !== null && Theme.glassBlur)

    GlassSurface {
        objectName: "collectionRailGlass"
        anchors.fill: parent
        blurEnabled: !root.preferHighContrast
        backdropSource: root.backdropSource
        backdropX: root.x
        backdropY: root.y
        tint: root.railInk.washTop
        tintEnd: root.railInk.washBottom
        borderColor: Theme.glassBorder
        rightBorder: true
        topHighlight: true
    }

    Item {
        id: brand
        width: parent.width
        height: 62

        BrandMark {
            id: brandMark
            visible: !root.compact || !root.cornerBackVisible
            x: root.compact ? (parent.width - width - 1) / 2 : root.cornerBackVisible ? 48 : 24
            y: root.compact ? 16 : 18
            size: 30
            live: root.store.playing
            level: root.store.meters.level
            scale: Theme.motion && brandHover.hovered ? 1.08 : 1
            rotation: Theme.motion && brandHover.hovered ? -8 : 0
            Behavior on scale { NumberAnimation { duration: Theme.motion ? 260 : 0; easing.type: Easing.OutBack } }
            Behavior on rotation { NumberAnimation { duration: Theme.motion ? 260 : 0; easing.type: Easing.OutBack } }
        }
        HoverHandler { id: brandHover }
        TapHandler {
            enabled: !root.compact || !root.cornerBackVisible
            onTapped: {
                brandMark.pulse();
                root.store.go("home");
            }
        }

        Text {
            x: root.cornerBackVisible ? 76 : 52
            y: 33 - height / 2
            visible: !root.compact
            text: "iacco"
            color: Theme.text
            font.family: Theme.font
            font.pixelSize: 21
            font.weight: 800
            font.letterSpacing: -0.63
        }
    }

    GestureButton {
        id: searchLauncher
        textCue: false
        panelOpen: root.store.searchOpen
        objectName: "railSearchButton"
        x: root.navInset
        y: brand.height + 4
        width: root.navWidth
        height: 40
        padding: 0
        visible: root.compact
        Accessible.name: qsTr("Buscar música")
        ToolTip.visible: hovered || visualFocus
        ToolTip.text: qsTr("Buscar (Ctrl+K)")
        ToolTip.delay: 420
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space) event.accepted = true;
        }
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        onClicked: root.openSearchRequested()
        background: Rectangle {
            radius: 4
            color: searchLauncher.hovered ? Theme.hover : "transparent"
            border.color: searchLauncher.visualFocus ? Theme.focusRing : "transparent"
        }
        contentItem: Item {
            AppIcon {
                anchors.horizontalCenter: parent.horizontalCenter
                y: 3
                name: "search"
                width: 17
                height: 17
                color: searchLauncher.hovered ? Theme.text : root.secondary
                gesture: searchLauncher.gesture
            }
            Text {
                objectName: "compactSearchTitle"
                anchors.horizontalCenter: parent.horizontalCenter
                y: 22
                text: qsTr("Buscar")
                font.family: Theme.font
                font.pixelSize: 11
                color: searchLauncher.hovered ? Theme.text : root.secondary
            }
        }
    }

    // Keep the same editor and selection on both sides of the 1000 px breakpoint.
    Rectangle {
        id: searchBox
        objectName: "railSearchBox"
        x: root.compact ? root.width + 12 : 12
        y: root.compact ? Theme.titlebarHeight + 10 : brand.height + 4
        width: root.compact ? Math.max(0, (root.parent ? root.parent.width : 0) - root.width - cancel.width - 32) : root.navWidth
        height: root.compact ? 44 : 36
        visible: !root.compact || root.searchInset > 0
        radius: Theme.radiusSm
        color: searchField.activeFocus || searchHover.hovered || root.store.searchOpen ? Theme.glassCardHover : Theme.glassInput
        border.color: searchField.activeFocus || root.store.searchOpen ? Theme.accentRing : Theme.glassBorder
        Behavior on color { ColorAnimation { duration: Theme.durFast } }
        Behavior on border.color { ColorAnimation { duration: Theme.durFast } }

        HoverHandler { id: searchHover }
        AppIcon {
            x: root.compact ? 15 : 13
            anchors.verticalCenter: parent.verticalCenter
            width: root.compact ? 17 : 14
            height: width
            name: "search"
            color: searchField.activeFocus || root.store.searchOpen ? Theme.vividAccent(Theme.accent, Theme.dark) : root.secondary
            scale: Theme.motion && searchField.activeFocus ? 1.14 : (Theme.motion && searchHover.hovered ? 1.06 : 1.0)
            Behavior on scale {
                NumberAnimation { duration: Theme.motion ? 200 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.5 }
            }
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
        }
        Rectangle {
            id: keycap
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            visible: !root.compact && !searchField.text.length
            width: ctrlKText.implicitWidth + 14
            height: 20
            radius: 5
            color: Theme.hover
            border.color: Theme.border

            Text {
                id: ctrlKText
                anchors.centerIn: parent
                text: "Ctrl K"
                color: root.secondary
                font.family: Theme.font
                font.pixelSize: 11
                font.weight: 500
            }
        }

        TextField {
            id: searchField
            objectName: "railSearchField"
            anchors.left: parent.left
            anchors.leftMargin: root.compact ? 41 : 35
            anchors.right: parent.right
            anchors.rightMargin: keycap.visible ? 53 : clearButton.visible ? clearButton.width + 6 : 8
            anchors.verticalCenter: parent.verticalCenter
            height: parent.height
            placeholderText: root.compact ? qsTr("Buscar canciones, álbumes, artistas…") : qsTr("Buscar")
            Accessible.name: qsTr("Buscar música")
            color: Theme.text
            placeholderTextColor: root.secondary
            selectionColor: Theme.accent
            selectedTextColor: Theme.accentText
            font.family: Theme.font
            font.pixelSize: root.compact ? 15 : 14
            background: null
            leftPadding: 0
            rightPadding: 4

            onTextEdited: {
                root.store.searchQuery = text;
                if (!root.store.searchOpen) root.store.openSearch();
            }
            onAccepted: root.searchResultsRequested()
            Keys.onEscapePressed: function(event) {
                if (root.store.searchOpen) {
                    root.closeSearchRequested();
                    event.accepted = true;
                }
            }
        }

        Connections {
            target: root.store
            function onSearchQueryChanged() {
                if (searchField.text !== root.store.searchQuery)
                    searchField.text = root.store.searchQuery;
            }
            function onSearchOpenChanged() {
                if (!root.store.searchOpen && root.store.searchQuery.length > 0)
                    root.store.searchQuery = "";
                else if (root.store.searchOpen && searchField.text !== root.store.searchQuery)
                    searchField.text = root.store.searchQuery;
            }
        }

        GestureButton {
            id: clearButton
            textCue: false
            objectName: "railClearSearch"
            anchors.right: parent.right
            anchors.rightMargin: root.compact ? 0 : 6
            anchors.verticalCenter: parent.verticalCenter
            width: root.compact ? 44 : 24
            height: width
            padding: 0
            visible: searchField.text.length > 0
            Accessible.name: qsTr("Borrar búsqueda")
            Keys.onReturnPressed: clicked()
            Keys.onEnterPressed: clicked()
            onClicked: {
                root.store.searchQuery = "";
                root.focusSearch(false);
            }
            background: Rectangle {
                radius: width / 2
                color: clearButton.hovered ? Theme.hover : "transparent"
                border.color: clearButton.visualFocus ? Theme.focusRing : "transparent"
            }
            contentItem: Item {
                AppIcon {
                    anchors.centerIn: parent
                    width: root.compact ? 16 : 12
                    height: width
                    name: "close"
                    gesture: clearButton.gesture
                    color: Theme.textSecondary
                }
            }
        }
    }

    GestureButton {
        id: cancel
        objectName: "railCancelSearch"
        visible: root.searchInset > 0
        x: searchBox.x + searchBox.width + 8
        y: searchBox.y
        height: 44
        padding: 8
        text: qsTr("Cancelar")
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        onClicked: root.closeSearchRequested()
        background: Rectangle {
            color: cancel.hovered ? Theme.hover : "transparent"
            border.color: cancel.visualFocus ? Theme.focusRing : "transparent"
            radius: 8
        }
        contentItem: Text {
            text: cancel.text
            color: Theme.text
            font.family: Theme.font
            font.pixelSize: 14
            font.weight: 600
            verticalAlignment: Text.AlignVCenter
        }
    }

    component Heading: Text {
        property bool first: false
        visible: !root.compact || !first
        topPadding: first || root.compact ? 0 : Math.max(6, Math.min(14, root.height - 525))
        height: root.compact ? 1 : topPadding + 21.4
        width: root.navWidth
        leftPadding: 12
        font.family: Theme.font
        font.pixelSize: 12
        font.weight: 600
        color: root.compact ? "transparent" : root.secondary
        Rectangle {
            visible: root.compact
            anchors.centerIn: parent
            width: 24; height: 1
            color: Theme.glassBorder
        }
    }

    component Destination: NavItem {
        id: entry
        railInk: root.railInk
        property string route: ""
        property bool pinned: false
        objectName: "rail-" + route
        width: root.navWidth
        compact: root.compact
        // Qt's software Shape path can paint outside a Flickable at 100% DPI.
        // Cull the glyph only, so Tab still reaches an offscreen destination.
        readonly property real glyphY: navigation.y + y + (compact ? 4 : (height - 18) / 2) - viewport.contentY
        glyphVisible: pinned || (glyphY >= 0 && glyphY + 18 <= viewport.height)
        active: route !== "" && route === root.currentRoute
        onActiveChanged: if (active) root.activeEntry = entry
        Component.onCompleted: if (active) root.activeEntry = entry
        onActiveFocusChanged: if (activeFocus) root.reveal(entry)
    }

    // The same marker follows collection routes and sits behind pinned Ajustes.
    // Only the marker for the active destination is ever visible.
    component RouteMarker: Item {
        id: marker
        required property bool selected
        readonly property real curve: 8
        objectName: "railIndicator"
        enabled: false
        visible: selected
        width: root.navWidth
        height: root.compact ? 44 : 38
        opacity: selected ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.motion ? 150 : 0 } }

        SoftShadow {
            anchors.fill: parent
            radius: marker.curve
            active: marker.selected
            color: root.railInk.glow
            fillColor: root.railInk.shadowFill
            blur: 0.75
            verticalOffset: 3
            blurMax: 16
        }
        Rectangle {
            anchors.fill: parent
            radius: marker.curve
            color: root.railInk.pill
            border.color: Theme.navPillBorder

            Rectangle {
                id: selectionMark
                objectName: "railSelectionMark"
                x: 4
                y: 9
                width: 2.5
                height: parent.height - 18
                color: root.railInk.marker
                radius: 1.25
                readonly property bool reactive: marker.selected && marker.visible && root.visible
                                                 && root.store.playing && Theme.motion
                                                 && Window.window !== null && Window.window.active
                                                 && Window.window.visible
                                                 && Window.window.visibility !== Window.Minimized
                                                 && !(root.store.settings?.liteMode ?? false)
                readonly property real beat: reactive && Number.isFinite(root.store.meters?.level)
                                             ? Math.max(0, Math.min(1, root.store.meters.level * 2.2)) : 0
                transform: Scale {
                    origin.x: selectionMark.width / 2
                    origin.y: selectionMark.height / 2
                    yScale: 1 + selectionMark.beat * 0.28
                    Behavior on yScale {
                        enabled: selectionMark.reactive
                        NumberAnimation { duration: Theme.durPress; easing.type: Easing.OutQuad }
                    }
                }
            }
        }
    }

    Flickable {
        id: viewport
        objectName: "railScroll"
        x: 0
        y: root.compact ? searchLauncher.y + searchLauncher.height + 4 : searchBox.y + searchBox.height + 16
        width: parent.width
        height: Math.max(0, fixedFooter.y - y)
        clip: true
        WheelFlow { id: railWheel; view: viewport }
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: navigation.y + navigation.height + 8
        ScrollBar.vertical: ScrollBar {
            id: railScrollbar
            objectName: "railScrollbar"
            width: 8
            topPadding: 4
            bottomPadding: 4
            leftPadding: 3
            rightPadding: 3
            minimumSize: 0.08
            policy: viewport.contentHeight > viewport.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
            background: null
            contentItem: Rectangle {
                radius: 1
                color: Theme.textSecondary
                opacity: railScrollbar.hovered || railScrollbar.pressed || viewport.moving || railWheel.flight.running ? .74 : .33
                Behavior on opacity { NumberAnimation { duration: Theme.motion ? 130 : 0 } }
            }
        }

        RouteMarker {
            id: pill
            selected: !!root.activeEntry && root.activeEntry.active && !root.activeEntry.pinned
            x: root.navInset
            // When the pinned destination is active, don't send the marker
            // racing down the whole scrollable collection.
            y: root.activeEntry && !root.activeEntry.pinned ? root.activeEntry.y + navigation.y : navigation.y
            Behavior on y {
                enabled: Theme.motion && pill.selected
                NumberAnimation { duration: 300; easing.type: Easing.OutQuart }
            }
        }

        Column {
            id: navigation
            x: root.navInset
            y: 2
            width: root.navWidth
            spacing: root.compact ? 1 : 2

            Heading { first: true; text: qsTr("Explorar") }

            Destination {
                route: "home"
                text: qsTr("Inicio")
                glyph: "home"
                onClicked: root.store.go("home")
            }

            Heading { text: qsTr("Tu música") }

            Destination {
                route: "albums"
                text: qsTr("Álbumes")
                glyph: "album"
                onClicked: root.store.setLibraryTab("albums")
            }

            Destination {
                route: "artists"
                text: qsTr("Artistas")
                glyph: "artists"
                onClicked: root.store.go("artists")
            }

            Destination {
                route: "songs"
                text: qsTr("Canciones")
                glyph: "music"
                onClicked: root.store.setLibraryTab("songs")
            }

            Destination {
                route: "playlists"
                text: qsTr("Listas")
                glyph: "list"
                onClicked: root.store.setLibraryTab("playlists")
            }

            Destination {
                route: "favorites"
                text: qsTr("Favoritas")
                glyph: "heart"
                onClicked: root.store.setLibraryTab("favorites")
            }

            Destination {
                route: "genres"
                text: qsTr("Géneros")
                glyph: "genres"
                onClicked: root.store.setLibraryTab("genres")
            }

            Destination {
                route: "folders"
                text: qsTr("Carpetas")
                glyph: "folder"
                onClicked: root.store.setLibraryTab("folders")
            }

            // In compact mode the Listas destination still exposes the full collection.
            Heading {
                text: qsTr("Mis listas")
                visible: !root.compact && root.sidebarPlaylists.length > 0
            }
            Repeater {
                model: root.compact ? [] : root.sidebarPlaylists
                Destination {
                    required property var modelData
                    route: "playlist-" + modelData.path
                    text: modelData.name
                    glyph: "list"
                    onClicked: root.store.openPlaylist(modelData)
                }
            }
        }

    }

    // Services and Settings belong to the application, not to the scrolling collection.
    Item {
        id: fixedFooter
        objectName: "railFixedFooter"
        anchors.bottom: parent.bottom
        width: parent.width
        height: sourcesNav.height + settingsNav.height + (root.compact ? 1 : 2) + 14

        Rectangle {
            x: root.navInset + 4
            width: root.navWidth - 8
            height: 1
            color: Theme.glassBorder
        }

        RouteMarker {
            selected: sourcesNav.active
            x: sourcesNav.x
            y: sourcesNav.y
        }

        RouteMarker {
            selected: settingsNav.active
            x: settingsNav.x
            y: settingsNav.y
        }

        Destination {
            id: sourcesNav
            x: root.navInset
            y: 6
            route: "sources"
            pinned: true
            text: qsTr("Plugins")
            Accessible.description: root.hasConnectedPlugin ? qsTr("Servicio conectado") : ""
            glyph: "radio"
            showDot: root.hasConnectedPlugin
            onClicked: root.store.go("sources")
        }

        Destination {
            id: settingsNav
            x: root.navInset
            y: sourcesNav.y + sourcesNav.height + (root.compact ? 1 : 2)
            route: "settings"
            pinned: true
            text: qsTr("Ajustes")
            glyph: "settings"
            showDot: !!root.store.syncInfo.running
            onClicked: root.store.toggleSettings()
        }
    }
}
