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
    readonly property bool hasCatalogue: store.internetEnabled !== false
        && ((store.searchSources || []).length > 0 || (store.homeSources || []).length > 0)
    readonly property bool hasAccountLists: typeof store.pluginAccountSources === "function"
        && store.pluginAccountSources("playlists").length > 0
    property bool accountListsOpen: false
    onVisibleChanged: if (!visible) accountListsOpen = false
    readonly property string chosenId: store.selectedPlaylistPath
    readonly property var external: disk.find(p => p.path === chosenId) || null
    readonly property var custom: !chosenId ? own[0] || null : own.find(p => p.id === chosenId) || null
    readonly property var current: external || custom
    readonly property string currentKey: external?.path || custom?.id || ""
    property bool picking: false
    property var renameTarget: null
    property var deleteTarget: null

    // Match local paths by normalized spelling; provider IDs are case-sensitive.
    // Use the keys for lookup, not to rewrite or deduplicate the saved list.
    function pathKey(path) {
        if (String(path || "").startsWith("plugin://")) return String(path);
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
        const paths = list?.trackPaths || [];
        if (paths.some(p => String(p).startsWith("plugin://")))
            return Array.from(core.playlistEntries(list.id || list.path));
        return paths.map(path => byPath.get(pathKey(path))).filter(Boolean);
    }
    readonly property var songs: external ? store.playlistTracks : resolve(custom)
    readonly property int playableCount: songs.filter(track => store.playlistTrackPlayable(track)).length
    readonly property bool hasOnlineSources: store.internetEnabled && (store.searchSources || []).length > 0
    function playList(rows, requested, shuffle) {
        const first = requested >= 0 ? requested : rows.findIndex(track => store.playlistTrackPlayable(track));
        if (first >= 0) store.playPlaylistEntries(rows, first, shuffle);
    }

    readonly property var entries: {
        const rows = [];
        for (const list of own)
            rows.push({list, key:list.id,
                count:(list.trackPaths || []).filter(p =>
                    String(p).startsWith("plugin://") || byPath.has(pathKey(p))).length});
        for (const list of disk)
            rows.push({list, key:list.path, count:list.trackCount, external:true});
        return rows;
    }
    function countText(n) {
        return n === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(n);
    }
    function countLabel(n, group) {
        return countText(n) + (group ? ", " + group : "");
    }
    function entryMeta(row) {
        if (!row?.list) return "";
        return root.countLabel(row.count, row.list.folderName);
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
        if (!playingPathKey || !row?.list) return false;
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
        leftPadding: 12; rightPadding: 12
        topPadding: 0; bottomPadding: 0
        color: Theme.text; placeholderTextColor: root.muted
        selectionColor: root.accent; selectedTextColor: Theme.readableInk(root.accent)
        font.family: Theme.font; font.pixelSize: 13
        background: Rectangle {
            radius: Theme.radiusSm; color: Theme.searchBg
            border.width: field.activeFocus ? 2 : 1
            border.color: field.activeFocus ? Theme.focusRing : Theme.glassBorderStrong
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
        property string glyph: ""
        height: small ? 28 : 34
        width: caption.implicitWidth + (small ? 36 : play ? 48 : 46)
        contentItem: Item {
            scale: 1 - 0.04 * pill.gesture.press
            Row {
                spacing: pill.small ? 4 : 6; anchors.centerIn: parent
                AppIcon {
                    width: pill.small ? 12 : 13; height: width
                    anchors.verticalCenter: parent.verticalCenter
                    name: pill.glyph || (pill.play ? "play" : "plus"); filled: pill.play; color: caption.color
                    gesture: pill.gesture
                }
                LabelText {
                    id: caption
                    text: pill.text; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: pill.play ? 0 : -0.12
                    color: pill.play ? Theme.readableInk(root.accent) : pill.small ? root.ink : Theme.text
                }
            }
        }
        background: Rectangle {
            radius: Theme.radiusSm
            color: pill.play ? (pill.hovered ? Qt.lighter(root.accent, 1.08) : root.accent)
                     : pill.hovered ? Theme.glassCardHover : pill.small ? root.selected : Theme.glassCard
            border.width: (!pill.pointerFocus && pill.visualFocus) ? 2 : 1
            border.color: (!pill.pointerFocus && pill.visualFocus) ? Theme.focusRing : pill.play || pill.small ? "transparent"
                : pill.hovered ? root.ink : Theme.glassBorderStrong
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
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
        visible: !root.accountListsOpen
        width: root.width < 760 ? Math.max(220, Math.round(root.width * 0.34)) : 272
        height: root.height
        color: Theme.side

        Column {
            id: paneHeader
            z: 2
            x: 16; y: 18
            width: pane.width - 32
            height: 30 + 12 + (sourceActions.visible ? Math.max(28, sourceActions.implicitHeight) + 12 : 0) + 36 + 12 + 1
            spacing: 12

            Row {
                spacing: 8
                LabelText {
                    objectName: "localPlaylistsTitle"
                    text: qsTr("Listas locales"); height: 30
                    font.family: Theme.display
                    font.pixelSize: 24; font.weight: Font.Bold; font.letterSpacing: -0.6
                    verticalAlignment: Text.AlignBottom
                }
                Count { text: root.entries.length; height: 30; bottomPadding: 2; font.pixelSize: 15; verticalAlignment: Text.AlignBottom }
            }

            Flow {
                id: sourceActions
                width: parent.width
                spacing: 6
                visible: root.hasCatalogue || root.hasAccountLists
                ActionButton {
                    objectName: "catalogueFrom-playlists"
                    visible: root.hasCatalogue
                    text: qsTr("Listas del catálogo")
                    ToolTip.visible: hovered
                    ToolTip.delay: 420
                    ToolTip.text: qsTr("Explora listas públicas sin modificar tu biblioteca local")
                    icon: "search"
                    small: true
                    onClicked: root.store.browseCatalogue("playlist")
                }
                ActionButton {
                    id: myLists
                    objectName: "pluginPersonalPlaylists"
                    visible: root.hasAccountLists
                    text: qsTr("Mis listas")
                    ToolTip.visible: hovered
                    ToolTip.delay: 420
                    ToolTip.text: qsTr("Listas de tu cuenta conectada (solo lectura)")
                    small: true
                    onClicked: root.accountListsOpen = true
                }
            }

            Item {
                width: parent.width
                height: 36
                Field {
                    id: input
                    objectName: "playlistCreateName"
                    width: createButton.x - 6; height: 36
                    placeholderText: qsTr("Nombre de la lista…")
                    Accessible.name: qsTr("Nombre de la nueva lista")
                    onAccepted: root.create()
                }
                Action {
                    id: createButton
                    textCue: false
                    objectName: "playlistCreate"
                    anchors.right: parent.right
                    width: 36; height: 36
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
                        radius: Theme.radiusSm
                        color: createButton.hovered ? Qt.lighter(root.accent, 1.08) : root.accent
                        border.width: createButton.visualFocus ? 2 : 0
                        border.color: createButton.visualFocus ? Theme.focusRing : "transparent"
                    }
                    ToolTip.text: text; ToolTip.visible: hovered; ToolTip.delay: 650
                    onClicked: root.create()
                }
            }

            Rectangle { width: parent.width; height: 1; color: Theme.glassBorder }
        }

        ListView {
            id: lists
            objectName: "playlistIndex"
            x: 10; y: paneHeader.y + paneHeader.height + 8
            width: pane.width - 20; height: Math.max(0, pane.height - y - 14)
            boundsBehavior: Flickable.StopAtBounds
            clip: true; spacing: 4
            model: root.entries.length
            currentIndex: root.entries.findIndex(e => e.key === root.currentKey)
            highlightMoveDuration: Theme.motion ? 160 : 0
            ScrollBar.vertical: ScrollBar {}
            delegate: Item {
                id: entry
                required property int index
                readonly property var dataRow: root.entries[index]
                readonly property bool selected: !!dataRow?.key && dataRow.key === root.currentKey
                width: lists.width; height: 56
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
                        radius: Theme.radiusMd
                        color: entry.selected ? root.selected : over.hovered ? Theme.hover : "transparent"
                        border.width: (!choice.pointerFocus && choice.visualFocus) ? 2 : entry.selected ? 1 : 0
                        border.color: (!choice.pointerFocus && choice.visualFocus) ? Theme.focusRing
                            : entry.selected ? Theme.accentRing : "transparent"
                        Behavior on color { ColorAnimation { duration: Theme.durFast } }
                    }
                    contentItem: Item {
                        transform: Rise { delay: Math.min(entry.index, 9) * 32 }
                        Rectangle {
                            id: entryIconTile
                            x: 10; anchors.verticalCenter: parent.verticalCenter
                            width: 34; height: 34
                            radius: Theme.radiusSm
                            color: entry.selected ? Theme.accentSoft : Theme.glassCard
                            border.width: 1
                            border.color: entry.selected ? Theme.accentRing : Theme.glassBorder
                            AppIcon {
                                anchors.centerIn: parent
                                name: "list"; width: 15; height: 15
                                gesture: choice.gesture
                                color: entry.selected ? root.ink : Theme.textSecondary
                            }
                        }
                        LabelText {
                            id: title
                            x: 54; y: 8; height: 20
                            width: parent.width - x - (erase.visible ? 43 : 10) - (quickPlay.opacity ? 28 : 0) - (playlistBars.visible ? 22 : 0)
                            text: entry.dataRow?.list?.name || entry.dataRow?.list?.title || ""
                            font.pixelSize: 13; font.weight: Font.DemiBold; font.letterSpacing: -0.14
                            color: entry.selected ? root.ink : over.hovered ? Theme.text : Theme.text
                            transform: Translate {
                                x: over.hovered && Theme.motion ? 2 : 0
                                Behavior on x {
                                    NumberAnimation { duration: Theme.motion ? 130 : 0; easing.type: Easing.OutCubic }
                                }
                            }
                        }
                        LabelText {
                            id: subtitle
                            x: title.x; y: 29; width: title.width; height: 18
                            text: root.entryMeta(entry.dataRow)
                            font.pixelSize: 12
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
                        if (!entry.dataRow?.list || entry.dataRow.external) return;
                        const tracks = root.resolve(entry.dataRow.list);
                        root.playList(tracks, -1, false);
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
                        else root.playList(root.resolve(row.list), -1, false);
                    }
                }
                Tool {
                    id: erase
                    panelOpen: confirmDelete.opened && root.deleteTarget === entry.dataRow?.list
                    objectName: "playlistDelete-" + entry.index
                    anchors.right: parent.right; anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !!entry.dataRow?.list && !entry.dataRow.external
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
        Rectangle {
            anchors.right: parent.right
            width: 1
            height: parent.height
            color: Theme.glassBorder
        }
    }

    Item {
        id: detail
        objectName: "playlistDetail"
        visible: !root.accountListsOpen
        x: pane.width + 24; y: 18
        width: Math.max(0, root.width - x - 24)
        height: Math.max(0, root.height - y - 16)

        Item {
            id: head
            objectName: "playlistHeader"
            visible: !!root.current
            width: detail.width
            readonly property bool stackedActions: width - actions.width - 88 < 180
            readonly property string firstCover: root.songs.length > 0 && typeof root.store.coverUrlForTrack === "function"
                ? root.store.coverUrlForTrack(root.songs[0]) : ""
            height: Math.max(Math.max(72, label.height), actions.y + actions.height) + 16

            Rectangle {
                id: playlistCover
                width: 72; height: 72
                radius: Theme.radiusMd
                color: Theme.accentSoft
                border.width: 1
                border.color: Theme.accentRing
                CoverArt {
                    anchors.fill: parent
                    radius: Theme.radiusMd
                    masked: true
                    visible: head.firstCover.length > 0
                    source: head.firstCover
                    title: root.current?.name || ""
                }
                AppIcon {
                    anchors.centerIn: parent
                    visible: head.firstCover.length === 0
                    width: 26; height: 26
                    name: "list"
                    color: root.ink
                }
            }

            Item {
                id: label
                x: playlistCover.width + 16
                width: head.stackedActions ? Math.max(0, head.width - x) : Math.max(0, actions.x - x - 14)
                height: Math.max(72, 66 + (root.renameTarget ? 12 : Math.max(0, heading.lineCount - 1) * 28))
                LabelText {
                    text: root.external ? qsTr("LISTA EXTERNA") : qsTr("LISTA LOCAL")
                    color: root.ink
                    font.pixelSize: 10; font.weight: Font.DemiBold; font.letterSpacing: 1.5
                }
                LabelText {
                    id: heading
                    objectName: "playlistHeading"
                    visible: !root.renameTarget
                    y: 17; width: label.width
                    text: root.current?.name || ""
                    font.family: Theme.display
                    font.pixelSize: 25; font.weight: Font.Bold; font.letterSpacing: -0.55
                    wrapMode: Text.WordWrap; maximumLineCount: 2
                    lineHeightMode: Text.FixedHeight; lineHeight: 28
                    HoverHandler { id: titleHover }
                    ToolTip.text: text; ToolTip.visible: titleHover.hovered && truncated; ToolTip.delay: 650
                }
                Field {
                    id: rename
                    objectName: "playlistRenameInput"
                    visible: !!root.renameTarget
                    y: 17; width: Math.min(320, label.width); height: 38
                    font.family: Theme.display
                    font.pixelSize: 22; font.weight: Font.Bold; font.letterSpacing: -0.5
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
                    anchors.bottomMargin: 2
                    width: label.width; height: 16
                    text: root.countLabel(root.songs.length, root.external?.folderName).toUpperCase()
                    font.family: Theme.mono
                    font.pixelSize: 11; font.weight: Font.DemiBold; font.letterSpacing: 0.8
                    color: root.muted
                }
            }

            Row {
                id: actions
                objectName: "playlistActions"
                anchors.right: parent.right
                y: head.stackedActions ? Math.max(playlistCover.height, label.height) + 12 : Math.round((Math.max(playlistCover.height, label.height) - height) / 2)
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
                    glyph: root.picking ? "check" : "plus"
                    text: root.picking ? qsTr("Listo") : qsTr("Agregar canciones")
                    onClicked: root.togglePicker()
                }
                Pill {
                    objectName: "playlistImport"
                    visible: !!root.external && root.songs.length > 0 && root.songs.every(track => track.id > 0)
                    text: qsTr("Importar")
                    onClicked: root.store.createPlaylistWithTracks(root.external.name, root.songs, true)
                }
                Pill {
                    objectName: "playlistPlay"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: root.playableCount > 0
                    play: true; text: qsTr("Reproducir")
                    onClicked: root.playList(root.songs, -1, false)
                }
                Tool {
                    objectName: "playlistShuffle"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: root.playableCount > 0
                    icon: "shuffle"; tooltip: qsTr("Aleatorio")
                    onClicked: root.playList(root.songs, -1, true)
                }
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.glassBorder }
        }

        Rectangle {
            id: picker
            objectName: "playlistPicker"
            visible: root.picking && !!root.custom
            width: detail.width; y: head.height + 14
            readonly property real fullHeight: root.candidates.length ? root.candidates.length * 48 - 3 : 54
            height: Math.min(254, 66 + fullHeight)
            radius: Theme.radiusLg; color: Theme.glassPanel; border.width: 1; border.color: Theme.glassBorderStrong
            Field {
                id: search
                objectName: "playlistSearch"
                x: 12; y: 12; width: picker.width - 24
                height: Math.max(20, Math.min(34, (picker.height - 32) * 34 / (34 + picker.fullHeight)))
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
                        text: option.song ? [root.artist(option.song), option.song.albumTitle].filter(Boolean).join(" · ") : ""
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
            reuseItems: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.songs.length
            ScrollBar.vertical: ScrollBar {}
            delegate: TrackRow {
                id: line
                required index
                ListView.onPooled: {
                    // Transient actions belong to the old song; retire them
                    // before Qt binds this row to a different playlist entry.
                    const menu = rowMenu;
                    const picker = playlistPicker;
                    rowMenu = null;
                    playlistPicker = null;
                    if (menu) { menu.close(); menu.destroy(); }
                    if (picker) { picker.close(); picker.destroy(); }
                    focus = false;
                }
                objectName: "playlistTrack-" + index
                width: tracks.width
                store: root.store
                track: root.songs[index]
                playlistDetail: true; showAlbum: false
                metaLabel: remoteTrack && !root.store.playlistTrackPlayable(track) ? qsTr("Fuente no disponible") : ""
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
                onPlayRequested: root.playList(root.songs, index, false)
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
            body: !root.current ? (root.entries.length ? qsTr("Selecciona una lista local para abrirla. Tus listas de Ciacco nunca modifican cuentas externas.")
                : qsTr("Las listas que crees aquí se guardan localmente en Ciacco, sin modificar tus cuentas externas."))
                : missingSongs ? qsTr("Añade la carpeta donde guardas las canciones de esta lista.")
                : root.store.tracks.length === 0 ? (root.hasOnlineSources
                    ? qsTr("Busca música y usa Guardar en lista. No necesitas descargarla.")
                    : qsTr("Añade una carpeta con música para llenar esta lista."))
                : qsTr("Elige las canciones que quieras agregar.")
            actionObjectName: "playlistEmptyAction"
            actionText: !root.current ? (root.entries.length ? "" : qsTr("Crear lista"))
                : missingSongs || root.store.tracks.length === 0
                    ? (root.hasOnlineSources ? qsTr("Buscar música") : qsTr("Añadir carpeta de música"))
                    : qsTr("Agregar canciones")
            onAction: {
                if (!root.current) {
                    input.forceActiveFocus(Qt.TabFocusReason);
                } else if (missingSongs || root.store.tracks.length === 0) {
                    if (root.hasOnlineSources) root.store.openSearch();
                    else root.store.requestMusicFolder();
                } else {
                    root.togglePicker();
                }
            }
        }
    }

    Loader {
        anchors.fill: parent
        active: root.visible && root.accountListsOpen
        sourceComponent: PluginAccountCollection {
            store: root.store
            collection: "playlists"
            backLabel: qsTr("Listas locales")
            onCloseRequested: {
                root.accountListsOpen = false;
                if (myLists.visible) myLists.forceActiveFocus(Qt.TabFocusReason);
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
