pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    objectName: "playlistsView"
    required property var store

    // Custom .m3u8 files are editable. Library playlists are opened on demand
    // and remain read-only, including when we import a copy.
    readonly property var own: store.customPlaylists
    readonly property var disk: store.playlists
    property string providerFilter: ""
    readonly property var providers: typeof store.unifiedLibraryProviders === "function"
        ? store.unifiedLibraryProviders() : []
    readonly property bool unified: providers.length > 1
        || (store.streamingSources || []).length > 0
    readonly property var providerChoices: unified
        ? [{ id: "", name: qsTr("Todo"), lossless: false }].concat(providers) : []
    readonly property bool showLocalLists: !providerFilter || providerFilter === "local"
    readonly property bool showRemoteLists: providerFilter !== "local"
    readonly property var unifiedPlaylists: typeof store.unifiedLibraryCollections === "function"
        ? store.unifiedLibraryCollections("playlist", providerFilter) : []
    readonly property var remotePlaylists: unifiedPlaylists.filter(item => item && item.local === false)
    readonly property string chosenId: store.selectedPlaylistPath
    readonly property var external: showLocalLists
        ? (disk.find(p => p.path === chosenId) || null) : null
    readonly property var custom: !showLocalLists ? null
        : (!chosenId ? own[0] || null : own.find(p => p.id === chosenId) || null)
    readonly property var current: external || custom
    readonly property string currentKey: external?.path || custom?.id || ""
    property bool picking: false
    property var renameTarget: null
    property var deleteTarget: null

    // As in v4 playlist-match.ts, preserve playlist order and repeated entries.
    // Derive visible counts from the index without rewriting missing paths.
    function pathKey(path) {
        const parts = [];
        for (const part of String(path || "").replace(/\\/g, "/").normalize("NFC").split("/")) {
            if (!part || part === ".") continue;
            if (part === ".." && parts.length && parts[parts.length - 1] !== "..") parts.pop();
            else parts.push(part);
        }
        return parts.join("/").toLowerCase();
    }
    readonly property var byPath: {
        const index = new Map();
        for (const t of store.tracks) index.set(pathKey(t.path), t);
        return index;
    }
    function resolve(list) {
        return (list?.trackPaths || []).map(p => byPath.get(pathKey(p))).filter(t => !!t);
    }
    readonly property var songs: external ? store.playlistTracks : resolve(custom)
    readonly property var entries: {
        const rows = [];
        if (showLocalLists) {
            for (const list of own)
                rows.push({list, key:list.id,
                    count:(list.trackPaths || []).filter(p => byPath.has(pathKey(p))).length});
            for (const list of disk)
                rows.push({list, key:list.path, count:list.trackCount, external:true});
        }
        if (showRemoteLists) for (const list of remotePlaylists) {
            rows.push({
                list, key: "plugin:" + (list.source?.id || "") + ":" + (list.remoteId || ""),
                count: list.trackCount || 0, remote: true
            });
        }
        return rows;
    }
    readonly property real providerBarSpace: unified && providerChoices.length > 1 ? 38 : 0
    function countText(n) {
        return n === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(n);
    }
    function countLabel(n, group) {
        return countText(n) + (group ? ", " + group : "");
    }
    function entryMeta(row) {
        if (!row?.list) return "";
        const counts = root.countLabel(row.count, row.list.folderName);
        return row.remote && row.list._metaLabel ? row.list._metaLabel + " · " + counts : counts;
    }
    function artist(t) {
        return t.artists?.join(", ") || t.albumArtists?.join(", ") || qsTr("Artista desconocido");
    }

    property string query: ""
    onQueryChanged: if (options) options.positionViewAtBeginning()
    Timer {
        id: debounce
        interval: 120
        onTriggered: root.query = search.text.trim().toLowerCase()
    }
    readonly property var candidates: {
        if (!picking || !custom) return [];
        const used = new Set((custom.trackPaths || []).map(p => pathKey(p)));
        const found = [];
        for (const t of store.tracks) {
            if (used.has(pathKey(t.path))) continue;
            if (query && ![t.title, artist(t), t.albumTitle].some(s => (s || "").toLowerCase().includes(query)))
                continue;
            found.push(t);
            if (found.length === 60) break;
        }
        return found;
    }
    onCurrentKeyChanged: {
        picking = false;
        renameTarget = null;
        if (tracks) tracks.positionViewAtBeginning();
    }
    function choose(list) {
        picking = false;
        if (list?.remote && list.source?.id) {
            store.openPluginHomeDetail(list.source.id, list);
            return;
        }
        store.openPlaylist(list);
    }
    function create() {
        const name = input.text.trim();
        if (!name) return;
        if (store.createEmptyPlaylist(name) && input && input.text.trim() === name) input.clear();
    }
    function beginRename() {
        if (!custom) return;
        rename.text = custom.name;
        renameTarget = custom;
        rename.forceActiveFocus(Qt.TabFocusReason);
        rename.selectAll();
    }
    function finishRename(save) {
        if (!renameTarget) return;
        const item = renameTarget;
        const name = rename.text.trim();
        renameTarget = null;
        if (!save || !name || name === item.name || item.id !== currentKey) return;
        store.renamePlaylist(item, name);
    }
    function removeSong(choice) {
        const origin = store.playlistOrigin();
        const song = songs[choice.index];
        if (origin === null || !custom || choice.list !== currentKey || !song
                || choice.id !== song.id || choice.path !== song.path) return;
        // The same song can occur more than once. Anchor focus to the
        // surviving neighbour, not to a row number that may have shifted.
        const next = songs.slice(0, choice.index).filter(t => t.path !== song.path).length;
        if (!store.removeFromPlaylist(choice.list, song)) return;
        if (!visible || origin !== store.playlistOrigin() || choice.list !== currentKey) return;
        if (!songs.length) {
            toggle.forceActiveFocus(Qt.TabFocusReason);
            return;
        }
        tracks.currentIndex = Math.min(next, songs.length - 1);
        tracks.positionViewAtIndex(tracks.currentIndex, ListView.Contain);
        tracks.forceLayout();
        if (tracks.currentItem) tracks.currentItem.forceActiveFocus(Qt.TabFocusReason);
    }
    function togglePicker() {
        picking = !picking;
        if (picking) search.forceActiveFocus(Qt.TabFocusReason);
        else toggle.forceActiveFocus(Qt.TabFocusReason);
    }

    readonly property color accent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color ink: Theme.accentInk
    readonly property color tint: accent
    readonly property color muted: Theme.muted
    readonly property color selected: Theme.accentSoft
    readonly property color soft: Qt.rgba(tint.r, tint.g, tint.b, Theme.dark ? 0.11 : 0.085)
    readonly property bool audioActive: root.visible && root.store.playing && Theme.motion
                                        && !(root.store.settings?.liteMode ?? false)
    readonly property string playingPathKey: root.store.currentTrack?.path
        ? pathKey(root.store.currentTrack.path) : ""
    function isPlayingList(row) {
        if (!playingPathKey || !row?.list || row.remote) return false;
        const paths = row.list.trackPaths;
        if (!paths?.length) return false;
        return paths.some(p => pathKey(p) === playingPathKey);
    }

    component LabelText: Text {
        font.family: Theme.font
        font.pixelSize: 13
        textFormat: Text.PlainText
        color: Theme.text
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }
    component Count: LabelText {
        font.family: Theme.editorial
        font.italic: true; font.pixelSize: 14
        font.features: { "tnum": 1 }
        color: root.muted
    }
    component Action: GestureButton {
        id: control
        property bool pointerFocus: false
        padding: 0; horizontalPadding: 0
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Accessible.name: text
        onPressed: pointerFocus = true
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && !control.pointerFocus && event.modifiers === Qt.NoModifier)
                event.accepted = true;
        }
        Keys.onReturnPressed: { pointerFocus = false; clicked(); }
        Keys.onEnterPressed: { pointerFocus = false; clicked(); }
        background: Rectangle {
            radius: 4
            color: control.hovered ? Theme.hover : "transparent"
            border.color: (!control.pointerFocus && control.visualFocus) ? Theme.focusRing : "transparent"
        }
    }
    component Tool: IconButton {
        buttonSize: 28; iconSize: 14; baseColor: Theme.textSecondary
        Keys.onShortcutOverride: function(event) { if (event.key === Qt.Key_Space) event.accepted = true; }
    }
    component Field: TextField {
        id: field
        leftPadding: 10; rightPadding: 10
        topPadding: 0; bottomPadding: 0
        color: Theme.text; placeholderTextColor: root.muted
        selectionColor: root.accent; selectedTextColor: Theme.readableInk(root.accent)
        font.family: Theme.font; font.pixelSize: 13
        background: Rectangle {
            radius: 4; color: Theme.bg
            border.color: field.activeFocus ? root.ink : Theme.border
        }
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space || event.key === Qt.Key_Escape
                    || (event.modifiers === Qt.ControlModifier
                        && (event.key === Qt.Key_Left || event.key === Qt.Key_Right)))
                event.accepted = true;
        }
    }
    component Pill: Action {
        id: pill
        textCue: false
        property bool play: false
        property bool small: false
        height: small ? 25 : play ? 28 : 29
        width: caption.implicitWidth + (small ? 36 : play ? 47 : 44)
        contentItem: Item {
            scale: 1 - 0.04 * pill.gesture.press
            Row {
                spacing: pill.small ? 4 : 6; anchors.centerIn: parent
                AppIcon {
                    width: pill.small ? 12 : 13; height: width
                    anchors.verticalCenter: parent.verticalCenter
                    name: pill.play ? "play" : "plus"; filled: pill.play; color: caption.color
                    gesture: pill.gesture
                }
                LabelText {
                    id: caption
                    text: pill.text; font.pixelSize: 12; font.weight: pill.play ? Font.Medium : Font.DemiBold; font.letterSpacing: pill.play ? 0 : -0.12
                    color: pill.play ? Theme.readableInk(root.accent) : pill.small ? root.ink : Theme.text
                }
            }
        }
        background: Rectangle {
            radius: Theme.radiusSm
            color: pill.play ? pill.hovered ? Qt.lighter(root.accent, 1.08) : root.accent
                     : pill.hovered ? Theme.hover : pill.small ? root.selected : Theme.side
            border.width: (!pill.pointerFocus && pill.visualFocus) ? 2 : 1
            border.color: (!pill.pointerFocus && pill.visualFocus) ? Theme.focusRing : pill.play || pill.small ? "transparent"
                : pill.hovered ? root.ink : Theme.border
        }
    }
    component Chip: Action {
        id: chip
        textCue: false
        property bool selected: false
        property string providerId: ""
        height: 28
        width: caption.implicitWidth + 20
        Accessible.role: Accessible.Button
        Accessible.name: text
        Accessible.selected: selected
        onClicked: root.providerFilter = chip.providerId
        transform: Scale {
            origin.x: chip.width / 2
            origin.y: chip.height / 2
            xScale: chip.selected ? 1.03 : 1.0
            yScale: xScale
            Behavior on xScale {
                NumberAnimation { duration: Theme.motion ? 190 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.4 }
            }
        }
        contentItem: LabelText {
            id: caption
            text: chip.text
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 12; font.weight: chip.selected ? Font.DemiBold : Font.Medium
            color: chip.selected ? root.ink : Theme.textSecondary
        }
        background: Rectangle {
            radius: 14
            color: chip.selected ? root.selected
                : chip.hovered ? Theme.hover : "transparent"
            border.width: (!chip.pointerFocus && chip.visualFocus) ? 1 : 0
            border.color: Theme.focusRing
        }
    }

    component Rise: Translate {
        id: rise
        required property int delay
        property real progress: 1
        readonly property bool enabled: Theme.motion
        y: 8 * (1 - progress)
        property SequentialAnimation animation: SequentialAnimation {
            PauseAnimation { duration: rise.delay }
            NumberAnimation { target: rise; property: "progress"; to: 1; duration: 420; easing.type: Easing.OutQuart }
        }
        Component.onCompleted: if (enabled) { progress = 0; animation.start(); }
        onEnabledChanged: if (!enabled && animation) { animation.stop(); progress = 1; }
    }

    Rectangle {
        id: pane
        objectName: "playlistBrowser"
        width: 260; height: root.height
        color: Theme.side

        Row {
            x: 16; y: 13; spacing: 7
            LabelText {
                text: qsTr("TU MÚSICA"); color: root.ink
                font.pixelSize: 10; font.weight: Font.DemiBold; font.letterSpacing: 1.6
            }
            Count { text: "06"; color: root.ink; font.pixelSize: 12; font.weight: Font.DemiBold }
        }
        Row {
            x: 16; y: 30; spacing: 8
            LabelText {
                text: qsTr("Listas"); height: 26
                font.pixelSize: 21; font.weight: Font.Bold; font.letterSpacing: -0.59
            }
            Count { text: root.entries.length; height: 26 }
        }
        ActionButton {
            objectName: "catalogueFrom-playlists"
            visible: (root.store.streamingSources || []).length > 0
            text: qsTr("Buscar listas")
            Accessible.name: qsTr("Buscar listas en tus fuentes")
            icon: "search"
            small: true
            anchors.right: parent.right
            anchors.rightMargin: 16
            y: 27
            onClicked: root.store.browseCatalogue("playlist")
        }
        Flickable {
            id: providerScroll
            objectName: "playlistProviders"
            visible: root.unified && root.providerChoices.length > 1
            x: 14; y: 68; width: pane.width - 28; height: 28
            contentWidth: providerRow.width; contentHeight: height
            clip: true; boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.HorizontalFlick
            Row {
                id: providerRow
                spacing: 6
                Repeater {
                    model: root.providerChoices
                    Chip {
                        required property var modelData
                        selected: root.providerFilter === modelData.id
                        providerId: modelData.id
                        objectName: "playlistProvider-" + (modelData.id || "all")
                        text: (modelData.name || qsTr("Plugin"))
                            + (modelData.lossless ? "  Lossless" : "")
                    }
                }
            }
        }
        Rectangle { x: 10; y: 68 + root.providerBarSpace; width: pane.width - 20; height: 1; color: Theme.border }
        Field {
            id: input
            objectName: "playlistCreateName"
            x: 14; y: 79 + root.providerBarSpace; width: createButton.x - x - 6; height: 32
            placeholderText: qsTr("Nombre de la lista…")
            Accessible.name: qsTr("Nombre de la nueva lista")
            onAccepted: root.create()
        }
        Action {
            id: createButton
            textCue: false
            objectName: "playlistCreate"
            x: pane.width - 46; y: input.y; width: 32; height: 32
            text: qsTr("Crear lista")
            enabled: input.text.trim().length > 0
            opacity: enabled ? 1 : 0.4
            contentItem: Item {
                AppIcon {
                    anchors.centerIn: parent
                    width: 15; height: 15
                    name: "plus"; color: Theme.readableInk(root.accent)
                    gesture: createButton.gesture
                }
            }
            background: Rectangle {
                radius: 4
                color: createButton.hovered ? Qt.lighter(root.accent, 1.08) : root.accent
                border.color: createButton.visualFocus ? Theme.focusRing : "transparent"
            }
            ToolTip.text: text; ToolTip.visible: hovered; ToolTip.delay: 650
            onClicked: root.create()
        }

        ListView {
            id: lists
            objectName: "playlistIndex"
            x: 10; y: 121 + root.providerBarSpace
            width: pane.width - 20; height: Math.max(0, pane.height - y - 14)
            boundsBehavior: Flickable.StopAtBounds
            clip: true; spacing: 2
            model: root.entries.length
            currentIndex: root.entries.findIndex(e => e.key === root.currentKey)
            highlightMoveDuration: Theme.motion ? 160 : 0
            ScrollBar.vertical: ScrollBar {}
            delegate: Item {
                id: entry
                required property int index
                readonly property var dataRow: root.entries[index]
                readonly property bool selected: !!dataRow?.key && dataRow.key === root.currentKey
                width: lists.width; height: 51.7
                function reveal() { lists.positionViewAtIndex(index, ListView.Contain); }
                HoverHandler { id: over }

                Action {
                    id: choice
                    textCue: false
                    objectName: "playlistEntry-" + entry.index
                    anchors.fill: parent
                    visible: !!entry.dataRow?.list
                    text: entry.dataRow?.list?.name || ""
                    Accessible.selected: entry.selected
                    Accessible.description: subtitle.text
                    ToolTip.text: text; ToolTip.visible: hovered && title.truncated; ToolTip.delay: 650
                    background: Rectangle {
                        radius: 4
                        color: entry.selected ? root.selected : over.hovered ? Theme.hover : "transparent"
                        border.color: (!choice.pointerFocus && choice.visualFocus) ? Theme.focusRing : "transparent"
                    }
                    contentItem: Item {
                        transform: Rise { delay: Math.min(entry.index, 9) * 32 }
                        AppIcon {
                            x: 10; anchors.verticalCenter: parent.verticalCenter
                            name: "list"; width: 15; height: 15
                            gesture: choice.gesture
                            color: entry.selected ? root.ink : Theme.textSecondary
                        }
                        LabelText {
                            id: title
                            x: 35; y: 6; height: 20
                            width: parent.width - x - (erase.visible ? 43 : 10) - (quickPlay.opacity ? 28 : 0) - (playlistBars.visible ? 22 : 0)
                            text: entry.dataRow?.list?.name || entry.dataRow?.list?.title || ""
                            font.weight: Font.Bold; font.letterSpacing: -0.14
                            color: entry.selected ? root.ink : over.hovered ? Theme.text : Theme.textSecondary
                            transform: Translate {
                                x: over.hovered && Theme.motion ? 2 : 0
                                Behavior on x {
                                    NumberAnimation { duration: Theme.motion ? 130 : 0; easing.type: Easing.OutCubic }
                                }
                            }
                        }
                        LabelText {
                            id: subtitle
                            x: title.x; y: 25; width: title.width; height: 20
                            text: root.entryMeta(entry.dataRow)
                            font.features: { "tnum": 1 }
                            color: Theme.textSecondary
                        }
                        Row {
                            id: playlistBars
                            visible: root.isPlayingList(entry.dataRow) && quickPlay.opacity === 0
                            anchors.right: parent.right; anchors.rightMargin: erase.visible ? 40 : 12
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2; height: 12
                            Repeater {
                                model: playlistBars.visible ? 3 : 0
                                Rectangle {
                                    required property int index
                                    width: 2.5; height: 12; radius: 1.25
                                    color: root.accent
                                    readonly property real level: root.audioActive
                                        ? (index === 0 ? Number(root.store.meters?.low ?? 0)
                                           : index === 1 ? Number(root.store.meters?.mid ?? 0)
                                           : Number(root.store.meters?.high ?? 0))
                                        : (index === 0 ? 0.35 : index === 1 ? 0.62 : 0.44)
                                    transform: Scale {
                                        origin.y: 12
                                        yScale: Math.max(0.24, Math.min(1, isFinite(level) ? level : 0.24))
                                    }
                                }
                            }
                        }
                    }
                    onClicked: if (entry.dataRow?.list) root.choose(entry.dataRow.list)
                    onDoubleClicked: {
                        if (!entry.dataRow?.list || entry.dataRow.external || entry.dataRow.remote) return;
                        const tracks = root.resolve(entry.dataRow.list);
                        if (tracks.length) root.store.playTracksList(tracks, 0);
                    }
                    onActiveFocusChanged: if (activeFocus) entry.reveal()
                }
                Tool {
                    id: quickPlay
                    objectName: "playlistQuickPlay-" + entry.index
                    anchors.right: parent.right; anchors.rightMargin: erase.visible ? 38 : 10
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !!entry.dataRow?.count
                    opacity: visible && (over.hovered || choice.activeFocus || activeFocus) ? 1 : 0
                    icon: "play"; buttonSize: 24
                    tooltip: qsTr("Reproducir %1").arg(choice.text)
                    onActiveFocusChanged: if (activeFocus) entry.reveal()
                    onClicked: {
                        const row = entry.dataRow;
                        if (row.external) root.store.playPlaylistPath(row.key);
                        else if (row.remote) root.choose(row.list);
                        else root.store.playTracksList(root.resolve(row.list), 0);
                    }
                }
                Tool {
                    id: erase
                    panelOpen: confirmDelete.opened && root.deleteTarget === entry.dataRow?.list
                    objectName: "playlistDelete-" + entry.index
                    anchors.right: parent.right; anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !!entry.dataRow?.list && !entry.dataRow.external && !entry.dataRow.remote
                    opacity: over.hovered || choice.activeFocus || activeFocus ? 1 : 0
                    icon: "trash"; buttonSize: 24; baseColor: Theme.danger
                    tooltip: qsTr("Eliminar %1").arg(choice.text)
                    onActiveFocusChanged: if (activeFocus) entry.reveal()
                    onClicked: {
                        root.deleteTarget = entry.dataRow.list;
                        confirmDelete.open();
                    }
                }
            }
        }
    }

    Item {
        id: detail
        objectName: "playlistDetail"
        x: pane.width + 20; y: 14
        width: Math.max(0, root.width - x - 20)
        height: Math.max(0, root.height - y - 16)

        Item {
            id: head
            objectName: "playlistHeader"
            visible: !!root.current
            width: detail.width
            readonly property bool stackedActions: width - actions.width < 168
            height: Math.max(label.height, actions.y + actions.height) + 11
            Item {
                id: label
                width: head.stackedActions ? head.width : Math.max(0, actions.x - 12)
                height: 61 + (root.renameTarget ? 12.6 : Math.max(0, heading.lineCount - 1) * 25.3)
                LabelText {
                    text: qsTr("LISTA"); color: root.ink
                    font.pixelSize: 10; font.weight: Font.DemiBold; font.letterSpacing: 1.6
                }
                LabelText {
                    id: heading
                    objectName: "playlistHeading"
                    visible: !root.renameTarget
                    y: 16.5; width: label.width
                    text: root.current?.name || ""
                    font.pixelSize: 22; font.weight: Font.Bold; font.letterSpacing: -0.53
                    wrapMode: Text.WordWrap; maximumLineCount: 2
                    lineHeightMode: Text.FixedHeight; lineHeight: 25.3
                    HoverHandler { id: titleHover }
                    ToolTip.text: text; ToolTip.visible: titleHover.hovered && truncated; ToolTip.delay: 650
                }
                Field {
                    id: rename
                    objectName: "playlistRenameInput"
                    visible: !!root.renameTarget
                    y: 16.5; width: Math.min(306, label.width); height: 38
                    font.pixelSize: 22; font.weight: Font.Bold; font.letterSpacing: -0.53
                    Accessible.name: qsTr("Nombre de la lista")
                    onAccepted: root.finishRename(true)
                    Keys.onEscapePressed: {
                        root.finishRename(false);
                        renameButton.forceActiveFocus(Qt.TabFocusReason);
                    }
                    onActiveFocusChanged: if (!activeFocus && root.renameTarget) root.finishRename(true)
                }
                LabelText {
                    objectName: "playlistSummary"
                    anchors.bottom: parent.bottom
                    width: label.width; height: 15
                    text: root.countLabel(root.songs.length, root.external?.folderName).toUpperCase()
                    font.pixelSize: 11; font.weight: Font.DemiBold; font.letterSpacing: 0.94
                    color: root.muted
                }
            }

            Row {
                id: actions
                objectName: "playlistActions"
                anchors.right: parent.right
                y: head.stackedActions ? label.height + 10 : Math.round((label.height - height) / 2)
                spacing: 8
                Tool {
                    id: renameButton
                    panelOpen: !!root.renameTarget
                    objectName: "playlistRename"
                    visible: !!root.custom
                    icon: "edit"; tooltip: qsTr("Renombrar lista")
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: root.beginRename()
                }
                Pill {
                    id: toggle
                    panelOpen: root.picking
                    objectName: "playlistPickerToggle"
                    visible: !!root.custom && (root.picking || root.store.tracks.length > 0)
                    text: root.picking ? qsTr("Listo") : qsTr("Agregar canciones")
                    onClicked: root.togglePicker()
                }
                Pill {
                    objectName: "playlistImport"
                    visible: !!root.external && root.songs.length > 0
                    text: qsTr("Importar")
                    onClicked: root.store.createPlaylistWithTracks(root.external.name, root.songs, true)
                }
                Pill {
                    objectName: "playlistPlay"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: root.songs.length > 0
                    play: true; text: qsTr("Reproducir")
                    onClicked: root.store.playTracksList(root.songs, 0)
                }
                Tool {
                    objectName: "playlistShuffle"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: root.songs.length > 0
                    icon: "shuffle"; tooltip: qsTr("Aleatorio")
                    onClicked: root.store.shuffleTracksList(root.songs)
                }
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
        }

        Rectangle {
            id: picker
            objectName: "playlistPicker"
            visible: root.picking && !!root.custom
            width: detail.width; y: head.height + 12
            readonly property real fullHeight: root.candidates.length ? root.candidates.length * 47.1 - 3 : 50
            height: Math.min(230, 60 + fullHeight)
            radius: 8; color: Theme.side; border.color: Theme.border
            Field {
                id: search
                objectName: "playlistSearch"
                x: 11; y: 11; width: picker.width - 22
                height: Math.max(18, Math.min(30, (picker.height - 30) * 30 / (30 + picker.fullHeight)))
                placeholderText: qsTr("Filtra canciones de tu biblioteca para agregar…")
                Accessible.name: qsTr("Buscar canciones para agregar")
                onTextChanged: debounce.restart()
                Keys.onEscapePressed: root.togglePicker()
            }
            ListView {
                id: options
                objectName: "playlistCandidates"
                x: 11; y: search.y + search.height + 8
                width: search.width; height: Math.max(0, picker.height - y - 11)
                clip: true; spacing: 3
                boundsBehavior: Flickable.StopAtBounds
                model: root.candidates.length
                ScrollBar.vertical: ScrollBar {}
                delegate: Rectangle {
                    id: option
                    required property int index
                    readonly property var song: root.candidates[index]
                    width: options.width; height: 44.1
                    color: hover.hovered ? Theme.hover : "transparent"
                    radius: 4
                    HoverHandler { id: hover }
                    CoverArt {
                        x: 6; anchors.verticalCenter: parent.verticalCenter
                        width: 30; height: 30; radius: 5
                        source: typeof root.store.coverUrlForTrack === "function"
                            ? root.store.coverUrlForTrack(option.song) : ""
                        title: trackName.text
                    }
                    LabelText {
                        id: trackName
                        x: 46; y: 5; height: 18; width: Math.max(0, add.x - x - 10)
                        text: option.song?.title || option.song?.fileName || ""
                    }
                    LabelText {
                        x: trackName.x; y: 23; height: 16; width: trackName.width
                        text: option.song ? root.artist(option.song) + " · " + (option.song.albumTitle || "") : ""
                        color: root.muted; font.pixelSize: 11
                    }
                    Pill {
                        id: add
                        objectName: "playlistAdd-" + option.index
                        anchors.right: parent.right; anchors.rightMargin: 6
                        anchors.verticalCenter: parent.verticalCenter
                        small: true; text: qsTr("Agregar")
                        Accessible.name: qsTr("Agregar %1").arg(trackName.text)
                        onActiveFocusChanged: if (activeFocus) options.positionViewAtIndex(option.index, ListView.Contain)
                        onClicked: if (root.custom && option.song) root.store.addToPlaylist(root.custom.id, option.song)
                    }
                }
            }
            LabelText {
                visible: options.count === 0
                anchors.fill: options
                horizontalAlignment: Text.AlignHCenter
                color: root.muted; font.pixelSize: 12
                text: qsTr("No hay canciones que coincidan para agregar.")
            }
        }
        ListView {
            id: tracks
            objectName: "playlistTracks"
            y: !head.visible ? 0 : picker.visible ? picker.y + picker.height + 12 : head.height + 12
            width: detail.width; height: Math.max(0, detail.height - y)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.songs.length
            ScrollBar.vertical: ScrollBar {}
            delegate: TrackRow {
                id: line
                required index
                objectName: "playlistTrack-" + index
                width: tracks.width
                store: root.store
                track: root.songs[index]
                playlistDetail: true; showAlbum: false
                playlistAction: root.custom && !root.external ? removeControl : null
                Component {
                    id: removeControl
                    Action {
                        id: remove
                        textCue: false
                        objectName: "playlistRemove-" + line.index
                        width: 24; height: 24
                        text: qsTr("Quitar de la lista")
                        ToolTip.visible: hovered
                        ToolTip.text: text
                        ToolTip.delay: 450
                        contentItem: Item {
                            AppIcon {
                                id: removeIcon
                                anchors.centerIn: parent
                                width: 13; height: 13; name: "close"
                                gesture: remove.gesture
                                color: remove.hovered ? Theme.danger : root.muted
                                transform: Scale {
                                    origin.x: removeIcon.width / 2
                                    origin.y: removeIcon.height / 2
                                    xScale: remove.hovered ? 1.16 : 1.0
                                    yScale: xScale
                                    Behavior on xScale {
                                        NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.3 }
                                    }
                                }
                            }
                        }
                        // A live refresh can recycle a row between press and release.
                        property var pending: null
                        function target() {
                            return {list: root.currentKey, index: line.index,
                                    id: line.track?.id, path: line.track?.path};
                        }
                        onPressed: pending = target()
                        onCanceled: pending = null
                        onClicked: {
                            const choice = pending || target();
                            pending = null;
                            root.removeSong(choice);
                        }
                    }
                }
                currentBackground: root.soft
                externalPlayback: true
                onPlayRequested: root.store.playTracksList(root.songs, index)
                onActiveFocusChanged: if (activeFocus) tracks.positionViewAtIndex(index, ListView.Contain)
            }
        }
        EmptyState {
            objectName: "playlistEmpty"
            visible: !tracks.count && !root.picking
            anchors.centerIn: tracks
            width: Math.max(0, tracks.width - 40)
            icon: "list"

            readonly property bool missingSongs: !!root.external
                || (root.custom?.trackPaths || []).length > 0
            title: !root.current ? (root.entries.length ? qsTr("Elige una lista") : qsTr("No hay listas aquí"))
                : missingSongs ? qsTr("No se encontraron las canciones") : qsTr("Esta lista está vacía")
            body: !root.current ? (root.entries.length ? qsTr("Selecciona una lista para abrirla.")
                : root.providerFilter && root.providerFilter !== "local"
                    ? qsTr("Esta fuente no muestra listas. Puedes volver a ver todas.")
                    : qsTr("Ponle nombre a tu lista y añade canciones de tu equipo."))
                : missingSongs ? qsTr("Añade la carpeta donde guardas las canciones de esta lista.")
                : root.store.tracks.length === 0 ? qsTr("Añade una carpeta con música para llenar esta lista.")
                : qsTr("Elige las canciones que quieras agregar.")
            actionObjectName: "playlistEmptyAction"
            actionText: !root.current ? (root.entries.length ? ""
                : root.providerFilter && root.providerFilter !== "local" ? qsTr("Ver todas las listas")
                : qsTr("Crear lista"))
                : missingSongs || root.store.tracks.length === 0 ? qsTr("Añadir carpeta de música")
                : qsTr("Agregar canciones")
            onAction: {
                if (!root.current) {
                    if (root.providerFilter && root.providerFilter !== "local") root.providerFilter = "";
                    else input.forceActiveFocus(Qt.TabFocusReason);
                } else if (missingSongs || root.store.tracks.length === 0) {
                    root.store.requestMusicFolder();
                } else {
                    root.togglePicker();
                }
            }
        }
    }

    Popup {
        id: confirmDelete
        objectName: "playlistConfirmDelete"
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 360; height: 150; padding: 18
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: Rectangle { radius: 12; color: Theme.elevated; border.color: Theme.border }
        onOpened: cancelDelete.forceActiveFocus(Qt.TabFocusReason)
        onClosed: root.deleteTarget = null
        contentItem: Item {
            LabelText {
                width: parent.width
                font.pixelSize: 16; font.weight: Font.DemiBold
                text: qsTr("¿Eliminar «%1»?").arg(root.deleteTarget?.name || "")
            }
            LabelText {
                y: 32; width: parent.width; wrapMode: Text.WordWrap
                color: Theme.textSecondary
                text: qsTr("Se eliminará el archivo de la lista, no las canciones. No se puede deshacer.")
            }
            Row {
                spacing: 8
                anchors.right: parent.right; anchors.bottom: parent.bottom
                ActionButton {
                    id: cancelDelete
                    objectName: "cancelDeletePlaylist"
                    text: qsTr("Cancelar")
                    onClicked: confirmDelete.close()
                }
                ActionButton {
                    objectName: "confirmDeletePlaylist"
                    destructive: true; text: qsTr("Eliminar lista")
                    onClicked: {
                        const item = root.deleteTarget;
                        confirmDelete.close();
                        if (item && root.own.some(p => p.id === item.id)) root.store.deletePlaylist(item);
                    }
                }
            }
        }
    }
}
