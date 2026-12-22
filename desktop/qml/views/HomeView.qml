pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    property real windowWidth: width + Theme.sidebarWidth
    property real chromeClearance: 0
    readonly property color hairline: Theme.dark ? Qt.rgba(1, 1, 1, 0.065) : Qt.rgba(0, 0, 0, 0.08)
    readonly property var recent: store.recentTracks.length ? store.recentTracks : store.recentlyAdded
    // Same compact labels as the WebView shelves, not the full library row.
    function compactTitle(track) {
        const raw = (track?.title || track?.fileName || "").trim();
        if (!raw) return qsTr("Sin título");
        const clean = raw.replace(/\s*[(\[]\s*(?:feat\.?|ft\.?|with|featuring|remaster(?:ed)?|deluxe|bonus|explicit|radio edit|version)[^)\]]*[)\]]/gi, "")
                         .replace(/\s+(?:feat\.?|ft\.?)\s+.+$/i, "").trim() || raw;
        return clean.length > 38 ? clean.slice(0, 37).trim() + "…" : clean;
    }

    function artistLabel(track, compact) {
        const list = track?.artists?.length ? track.artists : (track?.albumArtists || []);
        if (!list.length) return qsTr("Artista desconocido");
        if (!compact) return list.join(", ");
        const names = list.join(", ").split(/\s*(?:,|&|;|\bfeat\.?|\bft\.?|\bx\b)\s*/i)
                          .map(s => s.trim()).filter(Boolean);
        if (names.length <= 1) return names[0] || qsTr("Artista desconocido");
        if (names.length === 2 && names[0].length + names[1].length <= 28) return names.join(", ");
        return names[0] + qsTr(" · +%1 más").arg(names.length - 1);
    }

    function showArtists() {
        store.selectedArtist = "";
        store.go("artists");
    }

    component LibraryFilterChip: GestureButton {
        id: chip
        required property string captionText
        property bool selected: false
        property bool pointerFocus: false
        readonly property bool keyboardCue: visualFocus && !pointerFocus
        PointHandler { onActiveChanged: if (active) chip.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && !chip.pointerFocus) event.accepted = true;
        }
        width: caption.implicitWidth + 28
        height: 32
        padding: 0
        textCue: false
        hoverEnabled: true
        Accessible.role: Accessible.Button
        Accessible.name: captionText
        Accessible.selected: selected
        Keys.onReturnPressed: clicked()
        scale: !Theme.motion ? 1 : chip.down ? 0.96 : chip.hovered ? 1.015 : 1
        Behavior on scale {
            NumberAnimation {
                duration: Theme.durFast
                easing.type: Easing.OutCubic
            }
        }
        background: Rectangle {
            radius: 16
            color: chip.selected ? Theme.accentSoft
                : chip.hovered ? Theme.glassCardHover : Theme.glassCard
            border.width: chip.keyboardCue ? 2 : 1
            border.color: chip.keyboardCue ? Theme.focusRing
                : chip.selected ? Theme.accentRing : Theme.glassBorder
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
            Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
        }
        contentItem: Text {
            id: caption
            text: chip.captionText
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.family: Theme.font
            font.pixelSize: 12
            font.weight: chip.selected ? 650 : 500
            color: chip.selected ? Theme.accentInk : Theme.textSecondary
            elide: Text.ElideRight
        }
    }

    readonly property bool empty: store.trackCount === 0
    readonly property bool canSearchMusic: store.internetEnabled !== false && store.canFindStreamableMusic === true
    readonly property bool canBrowseMusic: store.internetEnabled !== false && store.canBrowseStreamableMusic === true
    readonly property var remoteHomeSources: store.internetEnabled === false ? [] : (store.homeSources || [])
    readonly property bool hasMultipleRemoteSources: remoteHomeSources.length > 1
    // A Home filter can promise a shelf only if the source actually provides
    // one. Search-only services remain available in the global search.
    readonly property var libraryProviders: {
        if (!hasMultipleRemoteSources) return [];
        const local = root.empty ? [] : [{ id: "local", name: qsTr("Local") }];
        return local.concat(remoteHomeSources);
    }
    readonly property bool unifiedLibrary: libraryProviders.length > 0
    readonly property var libraryProviderChoices: unifiedLibrary
        ? [{ id: "", name: qsTr("Todo") }].concat(libraryProviders) : []
    property string libraryFilter: ""
    readonly property bool showLocalCollections: !root.libraryFilter || root.libraryFilter === "local"
    readonly property string pluginHomeSourceId: (root.store && root.store.pluginHomeSourceId) || ""
    readonly property var homePluginIds: typeof store.pluginHomeFor === "function"
        ? remoteHomeSources.map(source => source.id) : pluginHomeSourceId ? [pluginHomeSourceId] : []
    readonly property bool showPluginHome: store.internetEnabled !== false && homePluginIds.length > 0
    readonly property bool showRemoteHome: showPluginHome && root.libraryFilter !== "local"
    readonly property bool showLibraryOverview: !root.empty && root.showLocalCollections
        && !root.showRemoteHome
        && (root.store.favoriteTracks || []).length === 0
        && (root.store.mostPlayedTracks || []).length === 0
    readonly property string librarySummary: {
        const tracks = Number(root.store.trackCount || 0);
        const albums = Number(root.store.albumCount || 0);
        const artists = Number(root.store.artistCount || 0);
        const parts = [];
        if (tracks > 0) parts.push(tracks === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(tracks));
        if (albums > 0) parts.push(albums === 1 ? qsTr("1 álbum") : qsTr("%1 álbumes").arg(albums));
        if (artists > 0) parts.push(artists === 1 ? qsTr("1 artista") : qsTr("%1 artistas").arg(artists));
        return parts.join(" · ");
    }
    readonly property var installedPlugins: store.plugins || []
    readonly property bool hasActivePlugin: installedPlugins.some(plugin => plugin && plugin.enabled === true)
    readonly property bool pluginNudgeSupported: typeof store.setSetting === "function"
    readonly property double pluginNudgeIntervalMs: 7 * 24 * 60 * 60 * 1000
    property bool pluginNudgeVisible: false

    function refreshPluginNudge() {
        if (!pluginNudgeSupported || hasActivePlugin || root.store.onboardingOpen === true
                || root.empty || root.store.internetEnabled === false) {
            pluginNudgeVisible = false;
            return;
        }
        if (pluginNudgeVisible) return;
        const now = Date.now();
        const last = Number(root.store.settings?.pluginNudgeLastShownMs || 0);
        if (last > 0 && now - last < pluginNudgeIntervalMs) {
            pluginNudgeVisible = false;
            return;
        }
        if (root.store.setSetting("pluginNudgeLastShownMs", now) === false) {
            pluginNudgeVisible = false;
            return;
        }
        pluginNudgeVisible = true;
    }

    function dismissPluginNudge() {
        pluginNudgeVisible = false;
        if (pluginNudgeSupported)
            root.store.setSetting("pluginNudgeLastShownMs", Date.now());
    }

    function openPlugins() {
        pluginNudgeVisible = false;
        root.store.go("sources");
    }

    onEmptyChanged: {
        if (scroller) scroller.contentY = 0;
        refreshPluginNudge();
    }
    onHasActivePluginChanged: refreshPluginNudge()
    onVisibleChanged: if (visible) {
        Qt.callLater(refreshPluginNudge);
        Qt.callLater(resumeSource);
    }
    Component.onCompleted: {
        Qt.callLater(refreshPluginNudge);
        Qt.callLater(resumeSource);
    }
    onLibraryProvidersChanged: {
        if (root.libraryFilter
                && !root.libraryProviders.some(provider => provider.id === root.libraryFilter))
            root.libraryFilter = "";
    }
    onHasMultipleRemoteSourcesChanged: {
        if (!root.hasMultipleRemoteSources && root.libraryFilter)
            root.libraryFilter = "";
    }

    Connections {
        target: root.store && root.store.onboardingOpen !== undefined ? root.store : null
        function onOnboardingOpenChanged() {
            if (!root.store.onboardingOpen) Qt.callLater(root.refreshPluginNudge);
        }
    }

    // Main loads a fresh page after closing Search. Return to the exact shelf
    // once, without persisting coordinates or URLs in the user's settings.
    function resumeSource() {
        if (!visible || !store?.pluginHomeBookmark) return;
        const location = store.pluginHomeBookmark;
        if (!root.homePluginIds.includes(location.pluginId)) {
            store.pluginHomeBookmark = null;
            return;
        }
        const feed = unifiedHomeFeed;
        if (!feed) return; // Repeater will try again when the source view exists.
        const restoreY = function () {
            // The Repeater height is not always final at Loader completion.
            // Lay out inner columns before clamping the saved outer offset.
            feed.forceLayout();
            shelves.forceLayout();
            pageColumn.forceLayout();
            scroller.contentY = Math.max(0, Math.min(location.y || 0, scroller.contentHeight - scroller.height));
        };
        store.pluginHomeBookmark = null;
        scroller.cancelFlick();
        restoreY();
        feed.restore(location);
        Qt.callLater(function () {
            if (root.visible && !scroller.moving) restoreY();
        });
    }
    // Soften ambient/Rorschach canvas wash behind Home so cards and type stay calm.
    Rectangle {
        anchors.fill: parent
        visible: root.store.settings?.bloomIntensity !== "off"
        color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, Theme.dark ? 0.42 : 0.34)
        Accessible.ignored: true
    }

    Flickable {
        id: scroller
        objectName: "homeScroll"
        WheelFlow { view: scroller; pixelsPerLine: 40 }
        anchors.fill: parent
        contentWidth: width
        contentHeight: pageColumn.y + pageColumn.height + (root.empty ? 40 : 24)
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: pageColumn
            x: (parent.width - width) / 2
            y: Math.max(24, root.chromeClearance + (root.windowWidth <= 1000 ? 8 : 14))
            width: Math.max(0, Math.min(1260, parent.width - (root.windowWidth <= 1000 ? 36 : 72)))
            spacing: 28

            // A quiet introduction leaves the first screen to music choices.
            // Search belongs to the sidebar and keeps its Todo scope.
            Item {
                id: masthead
                objectName: "homeMasthead"
                width: parent.width
                readonly property int utilityWidth: utilities.visible ? utilities.width + 24 : 0
                height: Math.max(heading.height, utilities.visible ? utilities.height : 0) + 8
                Column {
                    id: heading
                    width: Math.max(0, parent.width - masthead.utilityWidth)
                    spacing: 5
                    Text {
                        objectName: "homeGreeting"
                        width: parent.width
                        text: root.store.greeting
                        color: Theme.text
                        font.family: Theme.display
                        readonly property int px: Math.round(Math.min(36, Math.max(26, root.windowWidth * 0.028)))
                        font.pixelSize: px
                        font.weight: 700
                        font.letterSpacing: -0.032 * px
                        wrapMode: Text.WordWrap
                        lineHeightMode: Text.FixedHeight
                        lineHeight: px * 1.08
                        height: lineCount * lineHeight
                        verticalAlignment: Text.AlignVCenter
                    }
                    Text {
                        objectName: "homeLibrarySummary"
                        visible: !root.empty && root.librarySummary.length > 0
                        width: parent.width
                        text: root.librarySummary
                        textFormat: Text.PlainText
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }
                }

                Row {
                    id: utilities
                    visible: !root.empty || root.windowWidth <= 1000 || root.showPluginHome
                    anchors.right: parent.right
                    anchors.verticalCenter: heading.verticalCenter
                    spacing: 8

                    ActionButton {
                        objectName: "homeShuffle"
                        visible: !root.empty && root.showLocalCollections
                        text: qsTr("Mezclar mi música")
                        icon: "shuffle"
                        small: true
                        onClicked: root.store.shuffleAll()
                    }
                    ActionButton {
                        objectName: "homeSetupPlugins"
                        visible: root.empty && root.showPluginHome && !root.canSearchMusic && !root.canBrowseMusic
                        text: qsTr("Ver plugins")
                        icon: "radio"
                        small: true
                        onClicked: root.openPlugins()
                    }
                    ActionButton {
                        objectName: "homeAddLocalFolder"
                        visible: root.empty && root.showPluginHome
                        text: root.store.scanning ? qsTr("Escaneando…") : qsTr("Añadir carpeta")
                        icon: "folder"
                        small: true
                        enabled: !root.store.scanning
                        onClicked: root.store.requestMusicFolder()
                    }
                    IconButton {
                        objectName: "homeSettings"
                        visible: root.windowWidth <= 1000
                        circular: true
                        buttonSize: 40
                        iconSize: 19
                        icon: "settings"
                        tooltip: qsTr("Ajustes")
                        onClicked: root.store.openSettings(0)
                    }
                }
            }

            // With no catalog shelves yet, discovery comes before local imports.
            Loader {
                active: root.empty && !root.showPluginHome
                visible: active
                width: parent.width
                sourceComponent: Column {
                    id: emptyHome
                    objectName: "homeEmpty"
                    readonly property bool online: root.store.internetEnabled !== false
                    topPadding: 8
                    spacing: 18

                    Column {
                        objectName: "homeEmptyCopy"
                        width: Math.min(560, emptyHome.width)
                        spacing: 12

                        Text {
                            width: parent.width
                            text: emptyHome.online ? qsTr("Encuentra algo para escuchar")
                                                   : qsTr("Escucha tu música sin conexión")
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 32
                            font.weight: 700
                            font.letterSpacing: -0.8
                            wrapMode: Text.WordWrap
                        }

                        Text {
                            width: parent.width
                            objectName: "homeEmptyHint"
                            text: root.canSearchMusic ? qsTr("Usa Buscar para escuchar desde tus plugins sin importar archivos.")
                                : emptyHome.online ? qsTr("Elige un plugin para escuchar en línea.")
                                : qsTr("Internet está desactivado. Puedes añadir música de tu equipo.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 15
                            wrapMode: Text.WordWrap
                        }

                        ActionButton {
                            objectName: "homeDiscoverMusic"
                            visible: emptyHome.online && !root.canSearchMusic
                            primary: true
                            height: 44
                            icon: "radio"
                            text: qsTr("Ver plugins")
                            onClicked: root.openPlugins()
                        }
                    }

                    Column {
                        objectName: "homeLocalMusic"
                        width: Math.min(560, emptyHome.width)
                        spacing: 8

                        Rectangle {
                            visible: emptyHome.online
                            width: parent.width
                            height: 1
                            color: root.hairline
                        }
                        Text {
                            width: parent.width
                            visible: emptyHome.online
                            text: qsTr("Música de tu equipo")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            wrapMode: Text.WordWrap
                        }

                        Flow {
                            width: parent.width
                            spacing: 8
                            ActionButton {
                                objectName: "homeAddFolder"
                                primary: !emptyHome.online
                                small: emptyHome.online
                                icon: "folder"
                                text: root.store.scanning ? qsTr("Escaneando…") : qsTr("Agregar carpeta de música")
                                enabled: !root.store.scanning
                                height: emptyHome.online ? 32 : 44
                                onClicked: root.store.requestMusicFolder()
                            }
                            ActionButton {
                                objectName: "homeRetry"
                                visible: root.store.canRetryScan
                                enabled: !root.store.scanning
                                small: emptyHome.online
                                height: emptyHome.online ? 32 : 44
                                icon: "refresh"
                                text: qsTr("Volver a escanear")
                                Keys.onShortcutOverride: function(event) {
                                    if (event.key === Qt.Key_Space) event.accepted = true;
                                }
                                onClicked: root.store.scanLibrary(false)
                            }
                        }

                        Text {
                            objectName: "homeFolderFeedback"
                            width: parent.width
                            visible: text.length > 0
                            text: root.store.folderFeedback
                            textFormat: Text.PlainText
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 14
                            wrapMode: Text.Wrap
                        }
                    }
                }
            }
            Column {
                id: shelves
                visible: !root.empty || root.showPluginHome
                width: parent.width
                spacing: 16

                Flow {
                    id: providerFilters
                    objectName: "homeLibraryProviders"
                    // "Todo" and a single online catalogue would show the
                    // same content. Keep the feed but omit duplicate choices.
                    visible: root.libraryProviders.length > 1
                    width: parent.width
                    spacing: 6
                    Repeater {
                        model: providerFilters.visible ? root.libraryProviderChoices : []
                        LibraryFilterChip {
                            required property var modelData
                            captionText: modelData.name || qsTr("Plugin")
                            selected: root.libraryFilter === modelData.id
                            objectName: "homeLibraryProvider-" + (modelData.id || "all")
                            onClicked: root.libraryFilter = modelData.id
                        }
                    }
                }

                HomeShelves {
                    id: collections
                    localVisible: !root.empty && root.showLocalCollections
                    objectName: localVisible ? "homeCollections" : "homeStreamSurface"
                    width: parent.width
                    store: root.store
                    recent: localVisible ? root.recent : []
                    compactTitle: root.compactTitle
                    artistLabel: root.artistLabel
                    discovery: Column {
                        width: parent ? parent.width : 0
                        visible: root.showRemoteHome
                        spacing: 14

                        Rectangle {
                            width: parent.width
                            height: 1
                            visible: !root.empty && root.showLocalCollections
                            color: root.hairline
                        }

                        PluginHomeFeed {
                            id: unifiedHomeFeed
                            objectName: "homePluginFeed"
                            visible: root.showRemoteHome
                            height: visible ? implicitHeight : 0
                            width: parent.width
                            store: root.store
                            catalogueId: ""
                            combinedSources: typeof root.store.pluginHomeFor === "function"
                            externallyFiltered: root.hasMultipleRemoteSources
                            combinedSourceFilter: root.libraryFilter === "local" ? "__local__" : root.libraryFilter
                            onSourceFilterRequested: sourceId => { root.libraryFilter = sourceId }
                            compactLoading: true
                            showExplore: false
                            onShelvesChanged: Qt.callLater(root.resumeSource)
                            onLeaving: location => {
                                if (root.store.pluginHomeBookmark !== undefined)
                                    root.store.pluginHomeBookmark = Object.assign({ y: scroller.contentY }, location);
                            }
                        }
                    }
                    context: HomeContext {
                        id: homeContext
                        objectName: "homeContext"
                        photoViewport: scroller
                        width: parent ? parent.width : 0
                        store: root.store
                        compactTitle: root.compactTitle
                        artistLabel: root.artistLabel
                        onShowArtists: root.showArtists()
                    }
                }

                // When Home only has a small local collection and no online feed yet,
                // offer calm quick-jump tiles so wide screens feel intentionally balanced.
                Column {
                    id: libraryOverview
                    objectName: "homeLibraryOverview"
                    visible: root.showLibraryOverview
                    width: parent.width
                    spacing: 12

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: root.hairline
                    }

                    Text {
                        width: parent.width
                        text: qsTr("Tu biblioteca")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 20
                        font.weight: 670
                        font.letterSpacing: -0.35
                    }

                    Grid {
                        id: quickJumpGrid
                        width: parent.width
                        columnSpacing: 12
                        rowSpacing: 12
                        columns: width >= 680 ? 4 : 2

                        Repeater {
                            model: [
                                { key: "albums", tab: "albums", label: qsTr("Álbumes"), icon: "album", count: Number(root.store.albumCount || 0) },
                                { key: "artists", tab: "", label: qsTr("Artistas"), icon: "artists", count: Number(root.store.artistCount || 0) },
                                { key: "tracks", tab: "songs", label: qsTr("Canciones"), icon: "music", count: Number(root.store.trackCount || 0) },
                                { key: "playlists", tab: "playlists", label: qsTr("Listas"), icon: "list", count: (root.store.customPlaylists || []).length + (root.store.playlists || []).length }
                            ]

                            GestureButton {
                                id: jumpTile
                                required property var modelData
                                objectName: "homeQuickJump-" + modelData.key
                                width: Math.floor((quickJumpGrid.width - (quickJumpGrid.columns - 1) * quickJumpGrid.columnSpacing) / quickJumpGrid.columns)
                                height: 68
                                padding: 0
                                hoverEnabled: true
                                textCue: false
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("%1: %2").arg(modelData.label).arg(modelData.count)
                                Keys.onReturnPressed: clicked()
                                onClicked: modelData.tab ? root.store.setLibraryTab(modelData.tab) : root.store.go(modelData.key)
                                background: Rectangle {
                                    radius: Theme.radiusMd
                                    color: jumpTile.hovered ? Theme.hover : Theme.glassCard
                                    border.width: jumpTile.visualFocus ? 2 : 1
                                    border.color: jumpTile.visualFocus ? Theme.focusRing : Theme.glassBorder
                                    Behavior on color { ColorAnimation { duration: Theme.durFast } }
                                }
                                contentItem: Row {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.leftMargin: 14
                                    anchors.rightMargin: 14
                                    spacing: 12

                                    Rectangle {
                                        width: 34
                                        height: 34
                                        radius: 9
                                        anchors.verticalCenter: parent.verticalCenter
                                        color: Theme.accentSoft
                                        border.width: 1
                                        border.color: Theme.accentRing
                                        AppIcon {
                                            anchors.centerIn: parent
                                            width: 16
                                            height: 16
                                            name: jumpTile.modelData.icon
                                            color: Theme.accentInk
                                        }
                                    }

                                    Column {
                                        width: Math.max(0, parent.width - 46)
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 1
                                        Text {
                                            width: parent.width
                                            text: jumpTile.modelData.label
                                            textFormat: Text.PlainText
                                            color: Theme.text
                                            font.family: Theme.font
                                            font.pixelSize: 14
                                            font.weight: 600
                                            elide: Text.ElideRight
                                        }
                                        Text {
                                            width: parent.width
                                            text: String(jumpTile.modelData.count)
                                            color: Theme.textSecondary
                                            font.family: Theme.mono
                                            font.features: ({ "tnum": 1 })
                                            font.pixelSize: 12
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                Rectangle {
                    id: pluginsNudge
                    objectName: "homePluginsNudge"
                    visible: root.pluginNudgeVisible
                    width: parent.width
                    height: visible ? Math.max(64, nudgeCopy.implicitHeight + 24) : 0
                    radius: Theme.radiusLg
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder

                    Row {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.leftMargin: 16
                        anchors.rightMargin: 14
                        spacing: 12

                        Rectangle {
                            id: nudgeIcon
                            anchors.verticalCenter: parent.verticalCenter
                            width: 38
                            height: 38
                            radius: 10
                            color: Theme.accentSoft
                            border.width: 1
                            border.color: Theme.accentRing
                            AppIcon {
                                anchors.centerIn: parent
                                width: 18
                                height: 18
                                name: "radio"
                                color: Theme.accent
                            }
                        }

                        Column {
                            id: nudgeCopy
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(120, parent.width - nudgeIcon.width - nudgeActions.width - 36)
                            spacing: 2

                            Text {
                                width: parent.width
                                text: qsTr("Conecta más música")
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 15
                                font.weight: 700
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: qsTr("Agrega plugins para buscar y escuchar música de tus servicios.")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }

                        Row {
                            id: nudgeActions
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8

                            ActionButton {
                                objectName: "homePluginsNudgeOpen"
                                text: qsTr("Ver plugins")
                                icon: "radio"
                                primary: true
                                small: true
                                onClicked: root.openPlugins()
                            }
                            ActionButton {
                                objectName: "homePluginsNudgeDismiss"
                                text: qsTr("Ahora no")
                                small: true
                                onClicked: root.dismissPluginNudge()
                            }
                        }
                    }
                }

            }
        }
    }
}
