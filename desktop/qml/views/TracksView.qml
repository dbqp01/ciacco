pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    objectName: "tracksView"
    required property var store
    property real topControlInset: 0

    // The v4 list sorted independently of Home. Apply the same folder,
    // filter and order to the rows, their menus, Play and Shuffle.
    property string sortBy: "title"
    property bool ascending: true
    property bool filterOpen: false
    property string providerFilter: ""
    readonly property string folder: store.selectedFolderPath
    readonly property string query: fold(filter.text.trim())
    readonly property bool spanish: Qt.locale().name.startsWith("es")
    readonly property var providers: typeof store.unifiedLibraryProviders === "function"
        ? store.unifiedLibraryProviders() : []
    readonly property bool unified: !folder
        && ((store.streamingSources || []).length > 0 || providers.length > 1)
    readonly property var providerChoices: unified
        ? [{ id: "", name: qsTr("Todo"), lossless: false }].concat(providers) : []
    // The hybrid resolver already owns JS records, including exact-provider identity
    // and labels. Keep them in JS rather than copying every record back to QVariant.
    readonly property bool merged: !!folder || unified
    readonly property var mergedSource: !merged ? [] : folder ? store.tracksInFolder(folder, store.tracks)
        : typeof store.unifiedLibraryTracks === "function" ? store.unifiedLibraryTracks(providerFilter) : store.tracks
    readonly property var mergedOrdered: {
        if (!merged) return [];
        const mode = sortBy;
        const rows = mergedSource.map((track, index) => ({ track, index, key: keyFor(track, mode) }));
        const sign = ascending ? 1 : -1;
        rows.sort((a, b) => {
            const delta = typeof a.key === "string" ? a.key.localeCompare(b.key) : a.key - b.key;
            return sign * delta || a.index - b.index;
        });
        return rows.map(row => row.track);
    }
    readonly property var mergedSongs: {
        if (!merged) return [];
        if (!query) return mergedOrdered;
        return mergedOrdered.filter(t => fold([t.title, t.albumTitle, t.fileName,
            t.artists?.join(" "), t.genres?.join(" "), t._metaLabel || ""].join(" ")).includes(query));
    }
    TrackListingModel {
        id: listing
        catalog: root.merged ? null : root.store.trackCatalog ?? null
        suppliedRows: root.merged || catalog ? [] : root.store.tracks
        sortMode: root.sortBy
        ascending: root.ascending
        filter: root.query
        unknownArtist: qsTr("Artista desconocido")
    }
    readonly property int songCount: merged ? mergedSongs.length : listing.count
    readonly property int sourceCount: merged ? mergedSource.length : listing.sourceCount
    function songAt(index) { return merged ? mergedSongs[index] : listing.at(index); }
    // Materialize the native projection only for explicit transport actions.
    function shownTracks() { return merged ? mergedSongs : listing.snapshot(); }
    readonly property string total: {
        const ms = merged ? mergedSongs.reduce((sum, row) => sum + Math.max(0, row.durationMs || 0), 0)
                          : listing.durationMs;
        const min = Math.round(ms / 60000);
        return min < 60 ? qsTr("%1 min").arg(min)
            : qsTr("%1 h %2 min").arg(Math.floor(min / 60)).arg(min % 60);
    }

    function fold(value) {
        return value.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
    }

    function isRemoteTrack(track) {
        return !!track && String(track.path || "").startsWith("plugin://");
    }

    function playFrom(index, replaceQueue = false) {
        if (!merged && !replaceQueue && typeof store.tryPlayLocalListing === "function"
                && store.tryPlayLocalListing(listing, index)) return;
        const songs = shownTracks();
        const track = songs[index];
        if (!track) return;
        if (!replaceQueue && !root.isRemoteTrack(track) && typeof root.store.playLocalRow === "function"
                && songs.every(row => !root.isRemoteTrack(row))) {
            root.store.playLocalRow(songs, index);
            return;
        }
        if (root.store && typeof root.store.playUnifiedTracks === "function") {
            root.store.playUnifiedTracks(songs, index);
            return;
        }
        if (root.isRemoteTrack(track)) {
            const group = songs.filter(row => root.isRemoteTrack(row)
                && row._pluginId === track._pluginId);
            const remoteIndex = Math.max(0, group.findIndex(row => row.path === track.path));
            root.store.playPluginTracks(track._pluginId,
                group.map(row => row._remote), remoteIndex);
            return;
        }
        const locals = songs.filter(row => !root.isRemoteTrack(row));
        const localIndex = Math.max(0, locals.findIndex(row => row.path === track.path
            && row.id === track.id));
        root.store.playTracksList(locals, localIndex);
    }

    function playAllShown() {
        const songs = shownTracks();
        if (!songs.length) return;
        if (root.store && typeof root.store.playUnifiedTracks === "function") {
            root.store.playUnifiedTracks(songs, 0);
            return;
        }
        const localSongs = songs.filter(t => !isRemoteTrack(t));
        if (localSongs.length > 0) {
            root.store.playTracksList(localSongs, 0);
            return;
        }
        const remote = songs.filter(isRemoteTrack);
        if (!remote.length) return;
        const first = remote[0];
        const group = remote.filter(row => row._pluginId === first._pluginId);
        root.store.playPluginTracks(first._pluginId, group.map(row => row._remote), 0);
    }

    function shuffleShown() {
        const songs = shownTracks();
        if (!songs.length) return;
        if (root.store && typeof root.store.playUnifiedTracks === "function") {
            const list = songs.slice();
            for (let i = list.length - 1; i > 0; --i) {
                const j = Math.floor(Math.random() * (i + 1));
                const swap = list[i]; list[i] = list[j]; list[j] = swap;
            }
            root.store.playUnifiedTracks(list, 0);
            return;
        }
        const localSongs = songs.filter(t => !isRemoteTrack(t));
        if (localSongs.length > 0) {
            root.store.shuffleTracksList(localSongs);
            return;
        }
        const remote = songs.filter(isRemoteTrack);
        if (!remote.length) return;
        const first = remote[0];
        const group = remote.filter(row => row._pluginId === first._pluginId)
            .map(row => row._remote);
        for (let i = group.length - 1; i > 0; --i) {
            const j = Math.floor(Math.random() * (i + 1));
            const swap = group[i]; group[i] = group[j]; group[j] = swap;
        }
        root.store.playPluginTracks(first._pluginId, group, 0);
    }

    function keyFor(track, mode) {
        switch (mode) {
        case "year": return track.year || 0;
        case "duration": return track.durationMs || 0;
        case "added": return track.dateAdded || 0;
        case "plays": return track.playCount || 0;
        }
        const text = mode === "artist" ? (track.artists?.join(", ") || track.albumArtists?.join(", ")
                                            || qsTr("Artista desconocido"))
                   : mode === "album" ? track.albumTitle : track.title || track.fileName;
        // QV4 ignores the numeric and sensitivity options of localeCompare.
        let key = String(text || "").toLocaleLowerCase().normalize("NFD");
        if (spanish) key = key.replace(/n\u0303/g, "ñ");
        return key.replace(/[\u0300-\u036f]/g, "").replace(/\d+/g, run => {
            const digits = run.replace(/^0+(?=\d)/, "");
            return String(digits.length).padStart(10, "0") + digits;
        });
    }

    function order(key) {
        ascending = sortBy === key ? !ascending : true;
        sortBy = key;
    }

    // The global search temporarily unloads this view. Keep the visible
    // track identity, not just a pixel or row number that could now be wrong.
    function rememberBrowsing() {
        const index = list.indexAt(list.contentX + list.width / 2, list.contentY + 1);
        const first = index >= 0 ? list.itemAtIndex(index) : null;
        const firstTrack = first ? songAt(index) : null;
        return {
            folder: folder,
            sortBy: sortBy,
            ascending: ascending,
            filterOpen: filterOpen,
            filter: filter.text,
            providerFilter: providerFilter,
            trackId: firstTrack ? firstTrack.id : null,
            trackPath: firstTrack ? firstTrack.path : "",
            relativeY: first ? Math.max(0, list.contentY - first.y) : 0
        };
    }

    function resumeBrowsing(location) {
        if (!location || location.folder !== folder) return;
        sortBy = location.sortBy;
        ascending = location.ascending;
        filterOpen = location.filterOpen;
        const savedProvider = location.providerFilter || "";
        providerFilter = providerChoices.some(p => p.id === savedProvider) ? savedProvider : "";
        filter.text = location.filter;
        let index = -1;
        if (merged) {
            if (location.trackPath) index = mergedSongs.findIndex(row => row.path === location.trackPath);
            if (index < 0 && location.trackId != null) index = mergedSongs.findIndex(row => row.id === location.trackId);
        } else {
            index = listing.indexOf(location.trackPath || "", location.trackId);
        }
        list.forceLayout();
        if (index < 0) {
            list.positionViewAtBeginning();
            return;
        }
        list.positionViewAtIndex(index, ListView.Beginning);
        const first = list.itemAtIndex(index);
        if (first) {
            const top = list.originY;
            const bottom = top + Math.max(0, list.contentHeight - list.height);
            list.contentY = Math.max(top, Math.min(bottom, first.y + Math.min(location.relativeY, first.height - 1)));
        }
    }

    function closeFilter() {
        filter.clear();
        filterOpen = false;
        filterButton.forceActiveFocus(Qt.TabFocusReason);
    }

    function clearFolder() {
        filter.clear();
        filterOpen = false;
        store.setLibraryTab("songs");
        play.forceActiveFocus(Qt.TabFocusReason);
    }

    onFolderChanged: {
        if (filter) filter.clear();
        filterOpen = false;
        providerFilter = "";
    }
    onQueryChanged: if (list) list.positionViewAtBeginning()
    onProviderFilterChanged: if (list) list.positionViewAtBeginning()
    onProvidersChanged: if (providerFilter && providerFilter !== "local"
                           && !providers.some(provider => provider.id === providerFilter))
        providerFilter = ""

    readonly property color accent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color muted: Theme.muted

    // Header and delegates share the desktop grid, including the year
    // breakpoint at the window width (not the width left by the rail).
    QtObject {
        id: columns
        readonly property color accentInk: Theme.accentInk
        readonly property bool showYear: (root.Window.window?.width || root.width) > 1000
        readonly property int numberWidth: showYear ? 36 : 32
        readonly property int durationMargin: 12 + 96 + 12
        readonly property int albumGap: showYear ? 12 + 52 + 12 : 12
        readonly property int albumEnd: table.width - durationMargin - 60 - albumGap
        readonly property int titleStart: 12 + numberWidth + 12
        readonly property int albumWidth: Math.round(Math.max(0, albumEnd - titleStart - 12)
                                                   * (showYear ? 1.4 / 3.8 : 1 / 3))
    }

    component LabelText: Text {
        font.family: Theme.font
        textFormat: Text.PlainText
        color: Theme.text
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    component TrackButton: GestureButton {
        id: btn
        property bool pointerFocus: false
        readonly property bool showKeyFocus: visualFocus && !pointerFocus
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        PointHandler { onActiveChanged: if (active) btn.pointerFocus = true }
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        hoverEnabled: true
        padding: 0; horizontalPadding: 0
        focusPolicy: Qt.StrongFocus
        Accessible.name: text
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier && !btn.pointerFocus) event.accepted = true;
        }
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        background: Rectangle {
            radius: 5
            color: parent.hovered ? Theme.hover : "transparent"
            border.color: parent.showKeyFocus ? Theme.focusRing : "transparent"
        }
    }

    component SortButton: TrackButton {
        id: sort
        required property string mode
        property bool alignEnd: false
        readonly property bool chosen: root.sortBy === mode
        objectName: visible ? "songOrder-" + mode : ""
        height: 28
        anchors.verticalCenter: parent.verticalCenter
        width: sortCaption.implicitWidth + (sort.chosen ? 14 : 0)
        Accessible.name: qsTr("Ordenar por %1").arg(text.toLowerCase())
        Accessible.description: chosen ? (root.ascending ? qsTr("Ascendente") : qsTr("Descendente")) : ""
        onClicked: root.order(mode)
        background: Rectangle {
            radius: 4
            color: "transparent"
            border.color: sort.showKeyFocus ? Theme.focusRing : "transparent"
        }
        contentItem: Row {
            spacing: 4
            layoutDirection: sort.alignEnd ? Qt.RightToLeft : Qt.LeftToRight
            LabelText {
                id: sortCaption
                anchors.verticalCenter: parent.verticalCenter
                font.pixelSize: 11
                font.weight: Font.DemiBold
                text: sort.text
                color: sort.chosen || sort.hovered ? Theme.text : root.muted
                Behavior on color { ColorAnimation { duration: Theme.durFast } }
            }
            AppIcon {
                anchors.verticalCenter: parent.verticalCenter
                visible: sort.chosen
                width: 10; height: 10
                name: "chevron-down"
                color: sort.chosen ? columns.accentInk : root.muted
                rotation: root.ascending ? 180 : 0
                Behavior on rotation {
                    NumberAnimation { duration: Theme.motion ? 220 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.4 }
                }
            }
        }
    }

    Item {
        id: header
        objectName: "songToolbar"
        x: table.x
        width: table.width
        height: root.topControlInset + 104

        Row {
            id: titleRow
            x: 8
            y: root.topControlInset + 12
            spacing: 12
            LabelText {
                id: title
                height: 34
                text: qsTr("Canciones")
                font.family: Theme.display
                font.pixelSize: 28
                font.weight: Font.Bold
                font.letterSpacing: -0.65
                verticalAlignment: Text.AlignBottom
            }
            LabelText {
                height: 34
                bottomPadding: 4
                text: (root.songCount === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(root.songCount.toLocaleString(Qt.locale(), "f", 0)))
                      + (root.songCount ? " · " + root.total : "")
                color: Theme.textSecondary
                font.pixelSize: 13
                verticalAlignment: Text.AlignBottom
            }
        }
        ActionButton {
            objectName: "catalogueFrom-songs"
            visible: (root.store.streamingSources || []).length > 0 && !root.folder
            text: qsTr("Explorar catálogo")
            Accessible.name: qsTr("Explorar canciones de tus plugins")
            small: true
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: titleRow.verticalCenter
            onClicked: root.store.browseCatalogue("track")
        }
        Row {
            visible: !!root.folder
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: titleRow.verticalCenter
            spacing: 8
            LabelText {
                objectName: "songFolderPath"
                width: Math.min(implicitWidth, Math.max(0, header.width - titleRow.width - allFolders.width - 40))
                height: 29
                text: root.folder
                color: Theme.textSecondary; font.pixelSize: 12
                elide: Text.ElideMiddle
                ToolTip.visible: truncated && pathHover.hovered
                ToolTip.text: text
                HoverHandler { id: pathHover }
            }
            ActionButton {
                id: allFolders
                objectName: "songAllFolders"
                text: qsTr("Ver todas")
                small: true
                onClicked: root.clearFolder()
            }
        }

        Row {
            id: transport
            x: 8
            y: root.topControlInset + 56
            spacing: 8
            ActionButton {
                id: play
                objectName: "songPlay"
                visible: root.sourceCount > 0 || root.unified
                enabled: root.songCount > 0
                text: qsTr("Reproducir")
                Accessible.name: qsTr("Reproducir las canciones que se muestran")
                icon: "play"; primary: true; height: 34
                onClicked: root.playAllShown()
            }
            ActionButton {
                objectName: "songShuffle"
                visible: play.visible
                enabled: play.enabled
                text: qsTr("Aleatorio")
                Accessible.name: qsTr("Reproducir en aleatorio las canciones que se muestran")
                icon: "shuffle"; height: 34
                onClicked: root.shuffleShown()
            }
        }

        FontMetrics {
            id: providerFont
            font.family: Theme.font
            font.pixelSize: 12
            font.weight: Font.Medium
        }

        TrackButton {
            id: providerButton
            objectName: "songSourceMenuButton"
            visible: root.unified && root.providerChoices.length > 1
            text: qsTr("Origen: %1").arg(root.providerChoices.find(p => p.id === root.providerFilter)?.name || qsTr("Todo"))
            anchors.right: parent.right
            anchors.rightMargin: 8
            y: transport.y
            width: Math.min(240, Math.max(148, Math.ceil(providerFont.advanceWidth(text)) + 44))
            height: 34
            onClicked: providerMenu.popup(providerButton, providerButton.width - providerMenu.width, providerButton.height + 4)
            background: Rectangle {
                radius: 17
                color: root.providerFilter ? Theme.accentSoft : providerButton.hovered ? Theme.glassCardHover : Theme.glassCard
                border.width: providerButton.showKeyFocus ? 2 : 1
                border.color: providerButton.showKeyFocus ? Theme.focusRing
                    : root.providerFilter ? Theme.accentRing : Theme.glassBorderStrong
            }
            contentItem: LabelText {
                leftPadding: 13; rightPadding: 24
                text: providerButton.text; font.pixelSize: 12; font.weight: Font.Medium
                color: root.providerFilter ? columns.accentInk : Theme.text
            }
            AppIcon {
                anchors.right: parent.right; anchors.rightMargin: 11; anchors.verticalCenter: parent.verticalCenter
                width: 11; height: width; name: "chevron-down"; color: root.muted
            }
            ToolTip.visible: hovered
            ToolTip.text: text
        }
        Menu {
            id: providerMenu
            objectName: "songSourceMenu"
            width: 214; padding: 4
            height: Math.min(310, implicitHeight)
            background: Rectangle { radius: Theme.radiusMd; color: Theme.elevated; border.color: Theme.borderStrong }
            Instantiator {
                model: root.providerChoices
                onObjectAdded: (index, entry) => providerMenu.insertItem(index, entry)
                onObjectRemoved: (index, entry) => providerMenu.removeItem(entry)
                delegate: GestureMenuItem {
                    id: provider
                    required property var modelData
                    readonly property bool selected: root.providerFilter === modelData.id
                    objectName: "libraryProvider-" + (modelData.id || "all")
                    text: modelData.name + (modelData.lossless ? " · Lossless" : "")
                    height: 33
                    Accessible.name: text
                    Accessible.selected: selected
                    onTriggered: root.providerFilter = modelData.id
                    background: Rectangle {
                        radius: 5
                        color: provider.highlighted ? Theme.hover : provider.selected ? Theme.accentSoft : "transparent"
                    }
                    contentItem: LabelText { text: provider.text; leftPadding: 6; rightPadding: 6; font.pixelSize: 13 }
                }
            }
            onClosed: if (providerButton.visible) providerButton.forceActiveFocus(Qt.TabFocusReason)
        }

        TextField {
            id: filter
            objectName: "songFilter"
            y: transport.y
            x: transport.x + transport.width + (transport.width > 0 ? 12 : 0)
            width: Math.min(360, Math.max(0, (providerButton.visible ? providerButton.x - 12 : header.width - 8) - x))
            height: 34
            leftPadding: 36; rightPadding: 32
            placeholderText: qsTr("Buscar en estas canciones")
            Accessible.name: placeholderText
            color: Theme.text; placeholderTextColor: root.muted
            selectionColor: root.accent; selectedTextColor: Theme.readableInk(root.accent)
            font.family: Theme.font; font.pixelSize: 13
            onActiveFocusChanged: if (activeFocus) root.filterOpen = true
            background: Rectangle {
                radius: 17; color: Theme.searchBg
                border.width: filter.activeFocus ? 2 : 1
                border.color: filter.activeFocus ? Theme.focusRing : Theme.glassBorderStrong
            }
            Keys.onShortcutOverride: function (event) {
                if (event.key === Qt.Key_Escape || event.key === Qt.Key_Space
                        || (event.modifiers === Qt.ControlModifier
                            && (event.key === Qt.Key_Left || event.key === Qt.Key_Right)))
                    event.accepted = true;
            }
            Keys.onEscapePressed: root.closeFilter()
            IconButton {
                id: filterButton
                objectName: "songFilterButton"
                x: 5; anchors.verticalCenter: parent.verticalCenter
                buttonSize: 26; iconSize: 14; circular: true
                icon: "search"; tooltip: qsTr("Buscar en estas canciones")
                onClicked: filter.forceActiveFocus(Qt.TabFocusReason)
            }
            IconButton {
                visible: !!filter.text
                anchors.right: parent.right; anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 26; iconSize: 14; circular: true
                icon: "close"; tooltip: qsTr("Borrar filtro")
                onClicked: { filter.clear(); filter.forceActiveFocus(Qt.TabFocusReason); }
            }
        }
    }

    Item {
        id: table
        objectName: "songHeading"
        x: 20; y: header.height
        width: parent.width - 2 * x
        height: 36

        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusMd
            color: Theme.glassCard
            border.width: 1
            border.color: Theme.glassBorder
        }

        LabelText {
            x: 12; width: columns.numberWidth; height: parent.height
            text: "#"; color: root.muted
            font.family: Theme.mono; font.pixelSize: 11
            horizontalAlignment: Text.AlignRight
        }
        SortButton { x: columns.titleStart; mode: "title"; text: qsTr("Título") }
        SortButton {
            visible: root.sortBy === "added" || root.sortBy === "plays"
                     || (!columns.showYear && root.sortBy === "year")
            x: columns.albumEnd - columns.albumWidth - width - 12
            mode: root.sortBy
            text: mode === "added" ? qsTr("Añadido") : mode === "plays" ? qsTr("Reproducciones") : qsTr("Año")
        }
        SortButton {
            x: columns.albumEnd - columns.albumWidth
            mode: "album"; text: qsTr("Álbum")
        }
        SortButton {
            visible: columns.showYear
            x: byDuration.x - 12 - width; width: 52
            alignEnd: true; mode: "year"; text: qsTr("Año")
        }
        SortButton {
            id: byDuration
            x: parent.width - columns.durationMargin - width; width: 60
            alignEnd: true; mode: "duration"; text: qsTr("Duración")
        }

        Row {
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right; anchors.rightMargin: 12
            spacing: 2
            visible: root.sourceCount > 0
            IconButton {
                id: extra
                panelOpen: extraOrders.opened
                objectName: "songSortExtra"
                buttonSize: 30; iconSize: 16; circular: true
                icon: "more"; baseColor: root.muted
                tooltip: qsTr("Más opciones de orden")
                Keys.onShortcutOverride: function(event) { if (event.key === Qt.Key_Space) event.accepted = true; }
                onClicked: extraOrders.popup(extra, extra.width - extraOrders.width, extra.height + 3)
            }
        }

        // Qt's implicit menu height can lag the third entry by a frame
        // when the rail collapses. Keep the initial hit area in sync.
        Menu {
            id: extraOrders
            objectName: "songSortMenu"
            width: 196
            padding: 4
            height: 2 * padding + byDate.height + byPlays.height + byYear.height + byArtist.height
            background: Rectangle { radius: Theme.radiusSm; color: Theme.elevated; border.color: Theme.borderStrong }
            component OrderItem: GestureMenuItem {
                id: choice
                required property string mode
                height: 34
                onTriggered: root.order(mode)
                Accessible.name: text
                Accessible.description: root.sortBy !== mode ? "" : root.ascending ? qsTr("Ascendente") : qsTr("Descendente")
                background: Rectangle {
                    radius: 5
                    color: choice.highlighted ? Theme.hover : "transparent"
                }
                contentItem: LabelText {
                    leftPadding: 6; rightPadding: 22
                    text: choice.text; font.pixelSize: 13
                    AppIcon {
                        visible: choice.mode === root.sortBy
                        anchors.right: parent.right; anchors.rightMargin: 6
                        anchors.verticalCenter: parent.verticalCenter
                        width: 14; height: 14; color: columns.accentInk; name: "check"
                        gesture: choice.gesture
                    }
                }
            }
            OrderItem { id: byDate; text: qsTr("Añadido"); mode: "added" }
            OrderItem { id: byPlays; text: qsTr("Reproducciones"); mode: "plays" }
            OrderItem {
                id: byYear
                text: qsTr("Año"); mode: "year"
                visible: !columns.showYear
                enabled: !columns.showYear
                height: columns.showYear ? 0 : 34
            }
            OrderItem { id: byArtist; text: qsTr("Artista"); mode: "artist" }
            onClosed: extra.forceActiveFocus(Qt.TabFocusReason)
        }
    }

    ListView {
        id: list
        objectName: "songList"
        x: table.x; width: table.width
        anchors.top: table.bottom; anchors.topMargin: 8
        anchors.bottom: parent.bottom
        clip: true
        cacheBuffer: 6 * 48
        // Recycle the row's glyphs, cover surface and handlers rather than
        // rebuilding the whole delegate as it enters the viewport.
        reuseItems: true
        WheelFlow { view: list }
        boundsBehavior: Flickable.StopAtBounds
        model: root.merged ? root.mergedSongs.length : listing
        ScrollBar.vertical: ScrollBar { policy: list.contentHeight > list.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
        delegate: Item {
            id: line
            ListView.onPooled: {
                // Transient actions belong to the old song. Retire them
                // before Qt rebinds this row to a different library entry.
                const menu = song.rowMenu;
                const picker = song.playlistPicker;
                song.rowMenu = null;
                song.playlistPicker = null;
                if (menu) { menu.close(); menu.destroy(); }
                if (picker) { picker.close(); picker.destroy(); }
                song.focus = false;
            }
            required property int index
            required property var model
            width: ListView.view.width
            height: song.height
            TrackRow {
                id: song
                objectName: "libraryTrack-" + line.index
                width: parent.width
                songColumns: columns
                store: root.store
                index: line.index
                track: (root.merged ? root.mergedSongs[line.index] : line.model.trackData) || null
                metaLabel: root.unified && !root.providerFilter && remoteTrack ? (track?._providerLabel || "") : ""
                currentBackground: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, Theme.light ? 0.09 : 0.11)
                externalPlayback: true
                onPlayRequested: replaceQueue => root.playFrom(line.index, replaceQueue)
            }
        }
    }

    Column {
        id: empty
        visible: root.songCount === 0
        anchors.centerIn: list
        anchors.verticalCenterOffset: -4
        width: Math.min(320, list.width - 24)
        spacing: 10

        AppIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 34; height: 34; name: root.query ? "search" : "music"
            strokeWidth: 1.3; color: root.muted
        }
        LabelText {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 16; font.weight: Font.DemiBold
            text: root.query ? qsTr("No se encontraron canciones")
                : root.providerFilter ? qsTr("No hay canciones de este origen")
                : root.folder ? qsTr("Esta carpeta no tiene canciones")
                : root.store.scanning ? qsTr("Buscando música…") : qsTr("No hay canciones en tu biblioteca")
        }
        LabelText {
            visible: !!text
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            maximumLineCount: 3
            font.pixelSize: 13; color: Theme.textSecondary
            text: root.query ? qsTr("Prueba con otro título, artista, álbum o género.")
                : root.providerFilter ? qsTr("Prueba con otro origen para ver más canciones.")
                : root.folder ? "" : root.store.folderFeedback
                  || (discovery.visible ? qsTr("Busca una canción en tus fuentes o añade música de tu equipo.")
                      : qsTr("Añade una carpeta con canciones de tu equipo."))
            ToolTip.visible: truncated && help.hovered
            ToolTip.text: text
            HoverHandler { id: help }
        }
        CollectionDiscoveryButton {
            id: discovery
            store: root.store
            allowed: !root.query && !root.folder && !root.providerFilter
            anchors.horizontalCenter: parent.horizontalCenter
        }

        TrackButton {
            id: addFolder
            textCue: false
            objectName: !root.query && !root.folder && !root.providerFilter ? "songAddFolder" : "songClearFilter"
            visible: !!root.query || !!root.folder || !!root.providerFilter || !root.store.scanning
            anchors.horizontalCenter: parent.horizontalCenter
            width: addLabel.implicitWidth + 50; height: 32
            text: root.query ? qsTr("Quitar filtro")
                : root.providerFilter ? qsTr("Ver todos los orígenes")
                : root.folder ? qsTr("Ver canciones") : qsTr("Agregar carpeta de música")
            contentItem: Item {
                Row {
                    anchors.centerIn: parent; spacing: 7
                    AppIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 14; height: 14
                        name: root.query || root.folder || root.providerFilter ? "close" : "folder"
                        gesture: addFolder.gesture
                        color: addLabel.color
                    }
                    LabelText {
                        id: addLabel; text: addFolder.text; font.pixelSize: 13; font.weight: Font.Medium
                        color: discovery.visible ? Theme.text : Theme.readableInk(root.accent)
                    }
                }
            }
            background: Rectangle {
                radius: Theme.radiusSm
                color: discovery.visible ? (addFolder.hovered ? Theme.glassCardHover : Theme.glassCard)
                    : (addFolder.hovered ? Qt.lighter(root.accent, 1.08) : root.accent)
                border.width: addFolder.showKeyFocus ? 2 : 0; border.color: addLabel.color
            }
            onClicked: {
                if (root.query) root.closeFilter();
                else if (root.providerFilter) { root.providerFilter = ""; providerButton.forceActiveFocus(Qt.TabFocusReason); }
                else if (root.folder) root.clearFolder();
                else root.store.requestMusicFolder();
            }
        }
    }
}
