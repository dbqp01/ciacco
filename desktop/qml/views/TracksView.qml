pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    objectName: "tracksView"
    required property var store

    // The v4 list sorted independently of Home. Apply the same folder,
    // filter and order to the rows, their menus, Play and Shuffle.
    property string sortBy: "title"
    property bool ascending: true
    property bool filterOpen: false
    readonly property string folder: store.selectedFolderPath
    readonly property string query: fold(filter.text.trim())
    readonly property bool spanish: Qt.locale().name.startsWith("es")
    readonly property var source: folder ? store.tracksInFolder(folder, store.tracks) : store.tracks
    readonly property var ordered: {
        const mode = sortBy;
        const rows = source.map((track, index) => ({ track, index, key: keyFor(track, mode) }));
        const sign = ascending ? 1 : -1;
        rows.sort((a, b) => {
            const delta = typeof a.key === "string" ? a.key.localeCompare(b.key) : a.key - b.key;
            return sign * delta || a.index - b.index;
        });
        return rows.map(row => row.track);
    }
    readonly property var songs: {
        if (!query) return ordered;
        return ordered.filter(t => fold([t.title, t.albumTitle, t.fileName,
            t.artists?.join(" "), t.genres?.join(" ")].join(" ")).includes(query));
    }
    readonly property string total: {
        let ms = 0;
        for (const t of songs) if (t.durationMs > 0) ms += t.durationMs;
        const min = Math.round(ms / 60000);
        return min < 60 ? qsTr("%1 min").arg(min)
            : qsTr("%1 h %2 min").arg(Math.floor(min / 60)).arg(min % 60);
    }

    function fold(value) {
        return value.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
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
        return {
            folder: folder,
            sortBy: sortBy,
            ascending: ascending,
            filterOpen: filterOpen,
            filter: filter.text,
            trackId: first ? songs[index]?.id : null,
            relativeY: first ? Math.max(0, list.contentY - first.y) : 0
        };
    }

    function resumeBrowsing(location) {
        if (!location || location.folder !== folder) return;
        sortBy = location.sortBy;
        ascending = location.ascending;
        filterOpen = location.filterOpen;
        filter.text = location.filter;
        const index = location.trackId != null ? songs.findIndex(song => song.id === location.trackId) : -1;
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
    }
    onQueryChanged: if (list) list.positionViewAtBeginning()

    readonly property color accent: Theme.light && Theme.accent === Theme.defaultAccent ? "#2563eb" : Theme.accent
    readonly property color muted: Theme.dark ? "#949494" : Theme.muted

    // Header and delegates share the desktop grid, including the year
    // breakpoint at the window width (not the width left by the rail).
    QtObject {
        id: columns
        readonly property color accentInk: (Theme.luminance(root.accent) > 0.2) === Theme.dark ? root.accent : Theme.text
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
        font.family: "Segoe UI"
        textFormat: Text.PlainText
        color: Theme.text
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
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

    component TrackButton: GestureButton {
        hoverEnabled: true
        padding: 0; horizontalPadding: 0
        focusPolicy: Qt.StrongFocus
        Accessible.name: text
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
        }
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        background: Rectangle {
            radius: 5
            color: parent.hovered ? Theme.hover : "transparent"
            border.color: parent.visualFocus ? Theme.focusRing : "transparent"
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
        width: sortCaption.implicitWidth
        Accessible.name: qsTr("Ordenar por %1").arg(text.toLowerCase())
        Accessible.description: chosen ? (root.ascending ? qsTr("Ascendente") : qsTr("Descendente")) : ""
        onClicked: root.order(mode)
        background: Rectangle {
            radius: 4
            color: "transparent"
            border.color: sort.visualFocus ? Theme.focusRing : "transparent"
        }
        contentItem: LabelText {
            id: sortCaption
            font.pixelSize: 10
            font.weight: Font.DemiBold
            text: sort.text + (sort.chosen ? (root.ascending ? "  ↑" : "  ↓") : "")
            horizontalAlignment: sort.alignEnd ? Text.AlignRight : Text.AlignLeft
            color: sort.chosen || sort.hovered ? Theme.text : root.muted
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
        }
    }

    Item {
        id: hero
        width: parent.width
        height: actions.y + actions.height + 20
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: !Theme.hasAmbientColor ? (Theme.light ? Theme.bg : "#1a1a1a")
                        : Qt.tint(Theme.bg, Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g,
                                                   Theme.ambientColor.b, Theme.light ? 0.07 : 0.16))
                }
                GradientStop { position: 0.55; color: Qt.rgba(Theme.ambient2Color.r, Theme.ambient2Color.g, Theme.ambient2Color.b, Theme.light ? 0.18 : 0.6) }
                GradientStop { position: 1; color: "transparent" }
            }
        }
        ActionButton {
            objectName: "catalogueFrom-songs"
            visible: (root.store.streamingSources || []).length > 0 && !root.folder
            text: qsTr("Explorar")
            Accessible.name: qsTr("Explorar canciones de tus fuentes")
            icon: "search"
            small: true
            anchors.right: parent.right
            anchors.rightMargin: 26
            y: 26
            onClicked: root.store.browseCatalogue("track")
        }
        Row {
            id: kicker
            x: 28; y: 26; spacing: 7
            transform: Rise { id: kickerRise; delay: 0 }
            opacity: kickerRise.progress
            LabelText {
                text: qsTr("Tu música").toUpperCase(); height: 17
                color: columns.accentInk
                font.pixelSize: 11; font.letterSpacing: 1.2; font.weight: Font.DemiBold
            }
            LabelText {
                text: "03"; height: 17
                color: columns.accentInk
                font.family: "Palatino Linotype"; font.pixelSize: 12; font.italic: true
            }
        }

        LabelText {
            id: title
            x: kicker.x - 1; y: kicker.y + kicker.height + 8
            height: 45
            text: qsTr("Canciones")
            font.pixelSize: 44; font.weight: Font.Bold; font.letterSpacing: -1.32
            transform: Rise { id: titleRise; delay: 40 }
            opacity: titleRise.progress
        }
        Row {
            visible: !!root.folder
            anchors.right: parent.right; anchors.rightMargin: 28
            anchors.verticalCenter: title.verticalCenter
            spacing: 8
            LabelText {
                objectName: "songFolderPath"
                width: Math.min(implicitWidth, Math.max(0, hero.width - title.width - allFolders.width - 92))
                height: 30
                text: root.folder
                color: Theme.textSecondary; font.pixelSize: 13
                elide: Text.ElideMiddle
            }
            TrackButton {
                id: allFolders
                objectName: "songAllFolders"
                text: qsTr("Ver todas")
                width: allLabel.implicitWidth + 18; height: 30
                contentItem: LabelText {
                    id: allLabel
                    text: allFolders.text; font.pixelSize: 13; font.weight: Font.DemiBold
                    horizontalAlignment: Text.AlignHCenter
                }
                onClicked: root.clearFolder()
            }
        }

        Item {
            id: actions
            x: 28; width: parent.width - x * 2
            y: title.y + title.height + 24
            height: root.songs.length || root.filterOpen ? 52 : 25
            transform: Rise { id: actionRise; delay: 80 }
            opacity: actionRise.progress

            TrackButton {
                id: play
                textCue: false
                objectName: "songPlay"
                visible: root.songs.length > 0
                text: qsTr("Reproducir todo")
                width: 52; height: 52
                contentItem: Item {
                    AppIcon {
                        anchors.centerIn: parent; anchors.horizontalCenterOffset: 1
                        name: "play"; width: 20; height: 20; filled: true
                        gesture: play.gesture
                        color: Theme.readableInk(root.accent)
                    }
                }
                background: Rectangle {
                    radius: width / 2
                    color: play.hovered ? Qt.lighter(root.accent, 1.08) : root.accent
                    border.width: play.visualFocus ? 2 : 0
                    border.color: Theme.readableInk(root.accent)
                    Behavior on color { ColorAnimation { duration: Theme.durFast } }
                }
                onClicked: root.store.playTracksList(root.songs, 0)
            }
            TrackButton {
                id: shuffle
                textCue: false
                objectName: "songShuffle"
                visible: play.visible
                text: qsTr("Aleatorio")
                x: play.width + 12; y: 6
                height: 40; width: shuffleText.implicitWidth + 58
                background: Rectangle {
                    radius: Theme.radiusSm
                    color: shuffle.hovered ? Theme.active : Theme.glassCard
                    border.color: shuffle.visualFocus ? Theme.focusRing : shuffle.hovered ? Theme.borderStrong : Theme.border
                    Behavior on color { ColorAnimation { duration: Theme.durFast } }
                }
                contentItem: Item {
                    Row {
                        spacing: 8
                        anchors.centerIn: parent
                        AppIcon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: "shuffle"; width: 16; height: 16; color: Theme.text
                            gesture: shuffle.gesture
                        }
                        LabelText {
                            id: shuffleText
                            text: shuffle.text
                            font.pixelSize: 14; font.weight: Font.DemiBold
                        }
                    }
                }
                onClicked: root.store.shuffleTracksList(root.songs)
            }

            Row {
                id: meta
                objectName: "songSummary"
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6
                LabelText {
                    id: count
                    text: root.songs.length.toLocaleString(Qt.locale(), "f", 0)
                    font.family: "Palatino Linotype"; font.italic: true; font.pixelSize: 24
                }
                LabelText {
                    anchors.baseline: count.baseline
                    text: (root.songs.length === 1 ? qsTr("Canción") : qsTr("Canciones")).toUpperCase()
                    font.pixelSize: 10; font.weight: Font.DemiBold; font.letterSpacing: 0.8
                    color: root.muted
                }
                Item { width: 2; height: 1; visible: play.visible }
                LabelText {
                    visible: play.visible
                    anchors.baseline: count.baseline
                    text: root.total.toUpperCase()
                    font.pixelSize: 10; font.weight: Font.DemiBold; font.letterSpacing: 0.8
                    color: root.muted
                }
            }

            TextField {
                id: filter
                objectName: "songFilter"
                visible: root.filterOpen
                anchors.verticalCenter: parent.verticalCenter
                x: shuffle.x + shuffle.width + 16
                width: Math.max(0, Math.min(256, meta.x - x - 12))
                height: 34
                leftPadding: 12; rightPadding: 34
                placeholderText: qsTr("Filtrar canciones")
                Accessible.name: placeholderText
                color: Theme.text; placeholderTextColor: root.muted
                selectionColor: root.accent; selectedTextColor: Theme.readableInk(root.accent)
                font.family: "Segoe UI"; font.pixelSize: 13
                background: Rectangle {
                    radius: Theme.radiusSm; color: Theme.searchBg
                    border.color: filter.activeFocus ? Theme.focusRing : Theme.border
                }
                Keys.onShortcutOverride: function (event) {
                    if (event.key === Qt.Key_Escape || event.key === Qt.Key_Space
                            || (event.modifiers === Qt.ControlModifier
                                && (event.key === Qt.Key_Left || event.key === Qt.Key_Right)))
                        event.accepted = true;
                }
                Keys.onEscapePressed: root.closeFilter()
                IconButton {
                    anchors.right: parent.right; anchors.rightMargin: 3
                    anchors.verticalCenter: parent.verticalCenter
                    buttonSize: 28; iconSize: 14; circular: true
                    icon: "close"; tooltip: qsTr("Quitar filtro")
                    Keys.onShortcutOverride: function(event) { if (event.key === Qt.Key_Space) event.accepted = true; }
                    onClicked: root.closeFilter()
                }
            }
        }
    }

    Item {
        id: table
        objectName: "songHeading"
        x: 16; y: hero.height
        width: parent.width - 2 * x
        height: 36

        LabelText {
            x: 12; width: columns.numberWidth; height: parent.height
            text: "#"; color: root.muted
            font.family: "Palatino Linotype"; font.pixelSize: 14; font.italic: true
            horizontalAlignment: Text.AlignRight
        }
        SortButton { id: byTitle; x: columns.titleStart; mode: "title"; text: qsTr("Título") }
        SortButton { x: byTitle.x + byTitle.width + 12; mode: "artist"; text: qsTr("Artista") }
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
            visible: root.source.length > 0 || root.filterOpen
            IconButton {
                id: filterButton
                panelOpen: root.filterOpen
                objectName: "songFilterButton"
                buttonSize: 30; iconSize: 14; circular: true
                icon: "search"; baseColor: root.muted
                active: root.filterOpen
                tooltip: root.filterOpen ? qsTr("Quitar filtro") : qsTr("Filtrar canciones")
                Keys.onShortcutOverride: function(event) { if (event.key === Qt.Key_Space) event.accepted = true; }
                onClicked: {
                    if (root.filterOpen) root.closeFilter();
                    else {
                        root.filterOpen = true;
                        filter.forceActiveFocus(Qt.TabFocusReason);
                    }
                }
            }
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
            height: 2 * padding + byDate.height + byPlays.height + byYear.height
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
            onClosed: extra.forceActiveFocus(Qt.TabFocusReason)
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
    }

    ListView {
        id: list
        objectName: "songList"
        x: table.x; width: table.width
        anchors.top: table.bottom; anchors.topMargin: 8
        anchors.bottom: parent.bottom
        clip: true
        cacheBuffer: 6 * 56
        WheelFlow { view: list }
        boundsBehavior: Flickable.StopAtBounds
        model: root.songs.length
        ScrollBar.vertical: ScrollBar { policy: list.contentHeight > list.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
        delegate: Item {
            id: line
            required property int index
            width: ListView.view.width
            height: song.height
            TrackRow {
                id: song
                objectName: "libraryTrack-" + line.index
                width: parent.width
                songColumns: columns
                store: root.store
                index: line.index
                track: root.songs[line.index] || null
                currentBackground: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, Theme.light ? 0.09 : 0.11)
                externalPlayback: true
                onPlayRequested: root.store.playTracksList(root.songs, line.index)
            }
        }
    }

    Column {
        id: empty
        visible: root.songs.length === 0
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
                : root.folder ? "" : root.store.folderFeedback
                  || qsTr("Agrega una carpeta de música para escanear e indexar tu colección.")
            ToolTip.visible: truncated && help.hovered
            ToolTip.text: text
            HoverHandler { id: help }
        }
        TrackButton {
            id: addFolder
            textCue: false
            objectName: !root.query && !root.folder ? "songAddFolder" : "songClearFilter"
            visible: !!root.query || !!root.folder || !root.store.scanning
            anchors.horizontalCenter: parent.horizontalCenter
            width: addLabel.implicitWidth + 50; height: 32
            text: root.query ? qsTr("Quitar filtro")
                : root.folder ? qsTr("Ver canciones") : qsTr("Agregar carpeta de música")
            contentItem: Item {
                Row {
                    anchors.centerIn: parent; spacing: 7
                    AppIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 14; height: 14
                        name: root.query || root.folder ? "close" : "folder"
                        gesture: addFolder.gesture
                        color: addLabel.color
                    }
                    LabelText {
                        id: addLabel; text: addFolder.text; font.pixelSize: 13; font.weight: Font.Medium
                        color: Theme.readableInk(root.accent)
                    }
                }
            }
            background: Rectangle {
                radius: Theme.radiusSm; color: addFolder.hovered ? Qt.lighter(root.accent, 1.08) : root.accent
                border.width: addFolder.visualFocus ? 2 : 0; border.color: addLabel.color
            }
            onClicked: {
                if (root.query) root.closeFilter();
                else if (root.folder) root.clearFolder();
                else root.store.requestMusicFolder();
            }
        }
    }
}
