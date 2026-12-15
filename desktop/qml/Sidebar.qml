pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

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
    readonly property real navWidth: compact ? 44 : width - 25
    readonly property real navInset: compact ? (width - navWidth - 1) / 2 : 12
    readonly property color secondary: Theme.dark ? Qt.rgba(1, 1, 1, 0.58) : Theme.textSecondary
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

    function reveal(entry) {
        if (!entry || !entry.visible) return;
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

    readonly property color washTop: Theme.hasAmbientColor
              ? Qt.rgba(Theme.ambientColor.r * 0.28 + (Theme.dark ? 0.02 : 0.72),
                        Theme.ambientColor.g * 0.28 + (Theme.dark ? 0.02 : 0.72),
                        Theme.ambientColor.b * 0.28 + (Theme.dark ? 0.02 : 0.72),
                        Theme.dark ? 0.88 : 0.90)
              : Theme.dark ? Qt.rgba(0.09, 0.09, 0.09, 0.9) : Theme.glassRailTop
    readonly property color washBottom: Theme.hasAmbientColor
                 ? Qt.rgba(Theme.ambientColor.r * 0.10 + (Theme.dark ? 0.015 : 0.86),
                           Theme.ambientColor.g * 0.10 + (Theme.dark ? 0.015 : 0.86),
                           Theme.ambientColor.b * 0.10 + (Theme.dark ? 0.015 : 0.86),
                           Theme.dark ? 0.94 : 0.90)
                 : Theme.glassRailBottom

    // Keep the rail tint as-is. Bound the live backdrop by black and white
    // beneath both tint stops, so no contrast binding samples animation or
    // depends on scroll position. Include the pill's shadow/hover in flight.
    readonly property var backingRange: [Qt.rgba(0, 0, 0, 1), Qt.rgba(1, 1, 1, 1)]
    readonly property var railRange: Theme.uniteSurfaces(
        Theme.surfaceOver(washTop, backingRange), Theme.surfaceOver(washBottom, backingRange))
    property bool preferHighContrast: Qt.HighContrast !== undefined
        && Application.styleHints.accessibility?.contrastPreference === Qt.HighContrast
    readonly property color highlightPaint: Theme.dark
        ? Theme.accentWash(Theme.side, Theme.accent, 0.46, 0.16) : Theme.navPill
    readonly property color shadowPaint: Theme.dark
        ? Theme.accentWash(Theme.side, Theme.accent, 0.35, Theme.shadowGlow.a)
        : Qt.rgba(0.07, 0.08, 0.13, 0.12)
    readonly property color shadowFill: Theme.dark ? "#0b0b0d" : Theme.navPill
    readonly property var shadowRange: Theme.uniteSurfaces(railRange, Theme.uniteSurfaces(
        Theme.surfaceOver(shadowPaint, railRange), [shadowFill, shadowFill]))
    readonly property var highlightRange: Theme.surfaceOver(highlightPaint, shadowRange)
    readonly property var travelingRange: Theme.uniteSurfaces(shadowRange, highlightRange)
    readonly property var navRange: Theme.uniteSurfaces(travelingRange, Theme.surfaceOver(Theme.hover, travelingRange))
    readonly property color badgePaint: Theme.accentWash(Theme.dark ? Theme.side : Theme.elevated,
                                                        Theme.accent, 0.52, Theme.dark ? 0.18 : 0.14)
    readonly property real controlTarget: preferHighContrast ? 4.65 : 3.16
    readonly property real typeTarget: preferHighContrast ? 7.12 : 4.68
    readonly property var navInk: ({
        activeGlyph: Theme.foregroundOn(Theme.accent, travelingRange, controlTarget, Theme.text),
        glyph: Theme.foregroundOn(Theme.textSecondary, navRange, controlTarget, Theme.text),
        hoveredGlyph: Theme.foregroundOn(Theme.text, navRange, controlTarget, Theme.text),
        title: Theme.foregroundOn(Theme.text, navRange, typeTarget, Theme.text),
        mutedTitle: Theme.foregroundOn(Theme.textSecondary, navRange, typeTarget, Theme.text),
        dot: Theme.foregroundOn(Theme.success, navRange, controlTarget, Theme.text),
        badge: Theme.foregroundOn(Theme.accent, Theme.surfaceOver(badgePaint, travelingRange), typeTarget, Theme.text),
        mutedBadge: Theme.foregroundOn(Theme.textSecondary, Theme.surfaceOver(Theme.hover, navRange), typeTarget, Theme.text),
        badgeFill: badgePaint,
        focus: Theme.foregroundOn(Theme.focusRing, navRange, controlTarget, Theme.text),
        focusWidth: preferHighContrast ? 3 : 2
    })
    readonly property color markerInk: Theme.foregroundOn(Theme.accent, travelingRange, controlTarget, Theme.text)

    GlassSurface {
        anchors.fill: parent
        backdropSource: root.backdropSource
        backdropX: root.x
        backdropY: root.y
        tint: root.washTop
        tintEnd: root.washBottom
        borderColor: Theme.glassBorder
        rightBorder: true
        topHighlight: true
    }

    Item {
        id: brand
        width: parent.width
        height: 62

        BrandMark {
            x: root.compact ? (parent.width - width - 1) / 2 : 24
            y: root.compact ? 16 : 18
            size: 30
            live: root.store.playing
            level: root.store.meters.level
            scale: Theme.controlMotion && brandHover.hovered ? 1.08 : 1
            rotation: Theme.controlMotion && brandHover.hovered ? -8 : 0
            Behavior on scale { NumberAnimation { duration: Theme.controlMotion ? 260 : 0; easing.type: Easing.OutBack } }
            Behavior on rotation { NumberAnimation { duration: Theme.controlMotion ? 260 : 0; easing.type: Easing.OutBack } }
        }
        HoverHandler { id: brandHover }

        Text {
            x: 52
            y: 33 - height / 2
            visible: !root.compact
            text: "iacco"
            color: Theme.text
            font.family: "Segoe UI"
            font.pixelSize: 21
            font.weight: 800
            font.letterSpacing: -0.63
        }
    }

    Button {
        id: searchLauncher
        objectName: "railSearchButton"
        x: root.navInset
        y: brand.height + 4
        width: 44
        height: 40
        padding: 0
        visible: root.compact
        Accessible.name: qsTr("Buscar en la biblioteca")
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
                anchors.centerIn: parent
                name: "search"
                width: 18
                height: 18
                color: searchLauncher.hovered ? Theme.text : Theme.textSecondary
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
        color: searchField.activeFocus || searchHover.hovered ? Theme.glassCardHover : Theme.glassInput
        border.color: searchField.activeFocus ? Theme.accentRing : Theme.glassBorder
        Behavior on color { ColorAnimation { duration: Theme.controlFade } }
        Behavior on border.color { ColorAnimation { duration: Theme.controlFade } }

        HoverHandler { id: searchHover }
        AppIcon {
            x: root.compact ? 15 : 13
            anchors.verticalCenter: parent.verticalCenter
            width: root.compact ? 17 : 14
            height: width
            name: "search"
            color: root.secondary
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
                font.family: "Segoe UI"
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
            Accessible.name: qsTr("Buscar en la biblioteca")
            color: Theme.text
            placeholderTextColor: root.secondary
            selectionColor: Theme.accent
            selectedTextColor: Theme.accentText
            font.family: "Segoe UI"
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
        }

        Button {
            id: clearButton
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
                    color: Theme.textSecondary
                }
            }
        }
    }

    Button {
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
            font.family: "Segoe UI"
            font.pixelSize: 14
            font.weight: 600
            verticalAlignment: Text.AlignVCenter
        }
    }

    component Heading: Text {
        property bool first: false
        visible: !root.compact || !first
        topPadding: first ? 0 : root.compact ? 6 : Math.max(6, Math.min(14, root.height - 525))
        height: topPadding + (root.compact ? 0 : 21.4)
        width: root.navWidth
        leftPadding: 12
        font.family: "Segoe UI"
        font.pixelSize: 12
        font.weight: 600
        color: root.compact ? "transparent" : root.secondary
    }

    component Destination: NavItem {
        id: entry
        property string route: ""
        railInk: root.navInk
        objectName: "rail-" + route
        width: root.navWidth
        compact: root.compact
        // Qt's software Shape path can paint outside a Flickable at 100% DPI.
        // Cull the glyph only, so Tab still reaches an offscreen destination.
        readonly property real glyphY: (entry === settingsNav ? 0 : navigation.y)
                                       + y + (height - 18) / 2 - viewport.contentY
        glyphVisible: glyphY >= 0 && glyphY + 18 <= viewport.height
        active: route !== "" && route === root.currentRoute
        onActiveChanged: if (active) root.activeEntry = entry
        Component.onCompleted: if (active) root.activeEntry = entry
        onActiveFocusChanged: if (activeFocus) root.reveal(entry)
    }

    Flickable {
        id: viewport
        objectName: "railScroll"
        x: 0
        y: root.compact ? searchLauncher.y + searchLauncher.height + 4 : searchBox.y + searchBox.height + 16
        width: parent.width
        height: Math.max(0, parent.height - y)
        clip: true
        WheelFlow { view: viewport }
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: settingsNav.y + settingsNav.height + 10
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        // Only one highlight moves; scrolling carries it with the selected row.
        SoftShadow {
            x: pill.x
            y: pill.y
            width: pill.width
            height: pill.height
            radius: pill.radius
            visible: pill.selected
            active: pill.selected
            opacity: pill.opacity
            color: root.shadowPaint
            fillColor: root.shadowFill
            blur: 0.75
            verticalOffset: 3
            blurMax: 16
        }

        Rectangle {
            id: pill
            objectName: "railIndicator"
            readonly property bool selected: !!root.activeEntry && root.activeEntry.active
            x: root.navInset
            y: root.activeEntry ? root.activeEntry.y + (root.activeEntry === settingsNav ? 0 : navigation.y) : 0
            width: root.navWidth
            height: root.compact ? 44 : 38
            radius: 8
            opacity: selected ? 1 : 0
            color: root.highlightPaint
            border.color: Theme.navPillBorder

            Behavior on y {
                enabled: Theme.controlMotion && pill.selected
                NumberAnimation { duration: 380; easing.type: Easing.OutQuart }
            }
            Behavior on opacity { NumberAnimation { duration: Theme.controlMotion ? 160 : 0 } }

            Rectangle {
                objectName: "railSelectionMark"
                x: 4
                y: 9
                width: 2.5
                height: parent.height - 18
                color: root.markerInk
                radius: 1.25
            }
        }

        Column {
            id: navigation
            x: root.navInset
            y: 2
            width: root.navWidth
            spacing: 2

            Heading { first: true; text: qsTr("Explorar") }

            Destination {
                route: "home"
                text: qsTr("Inicio")
                glyph: "home"
                onClicked: root.store.go("home")
            }

            Destination {
                route: "highlights"
                text: qsTr("Destacados")
                glyph: "sparkle"
                onClicked: root.store.go("highlights")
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
                route: "genres"
                text: qsTr("Géneros")
                glyph: "genres"
                onClicked: root.store.go("genres")
            }

            Destination {
                route: "folders"
                text: qsTr("Carpetas")
                glyph: "folder"
                onClicked: root.store.setLibraryTab("folders")
            }

            Destination {
                route: "playlists"
                text: qsTr("Listas")
                glyph: "list"
                onClicked: root.store.setLibraryTab("playlists")
            }

            Destination {
                route: "lyrics"
                text: qsTr("Letras")
                glyph: "lyrics"
                badge: "IA"
                showDot: root.store.lyricsAligning || root.store.analyzing || root.store.installingMood
                onClicked: root.store.go("lyrics")
            }

            Destination {
                route: "favorites"
                text: qsTr("Favoritas")
                glyph: "heart"
                onClicked: root.store.setLibraryTab("favorites")
            }

            Destination {
                route: "sources"
                text: qsTr("Fuentes")
                glyph: "radio"
                onClicked: root.store.go("sources")
            }

            Heading {
                visible: root.store.streamingSources.length > 0 || root.store.likesImportSources.length > 0
                text: qsTr("Streaming")
            }
            Repeater {
                model: root.store.streamingSources
                Destination {
                    required property var modelData
                    route: "stream-" + modelData.id
                    text: modelData.name || modelData.id
                    glyph: "radio"
                    showDot: true
                    active: root.store.searchOpen && root.store.pluginSearchPluginId === modelData.id
                    onClicked: root.store.openPluginSource(modelData.id)
                }
            }

            Repeater {
                model: root.store.likesImportSources
                Destination {
                    required property var modelData
                    route: "import-" + modelData.id
                    text: qsTr("Importar de %1").arg(modelData.name || modelData.id)
                    glyph: "download"
                    onClicked: root.store.importPluginLikes(modelData.id)
                }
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

        Destination {
            id: settingsNav
            x: root.navInset
            y: Math.max(navigation.y + navigation.height + 10, viewport.height - height - 10)
            route: "settings"
            text: qsTr("Ajustes")
            glyph: "settings"
            showDot: !!root.store.syncInfo.running
            onClicked: root.store.toggleSettings()
        }
    }
}
