pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    objectName: "genresView"
    required property var store

    // Only the genre survives navigation. Searching narrows each of the
    // three source collections independently, as in the original browser.
    property string albumKey: ""
    property bool filterOpen: false
    onVisibleChanged: if (!visible) {
        albumKey = "";
        filterOpen = false;
        filter.clear();
    }
    readonly property string query: fold(filter.text.trim())
    readonly property string untaggedLabel: qsTr("Sin género")
    readonly property var untagged: {
        const albums = new Set();
        let trackCount = 0;
        for (const track of (startedModels ? store.tracks : [])) {
            if (!hasGenre(track)) {
                ++trackCount;
                if (track.albumKey) albums.add(track.albumKey);
            }
        }
        return { albums, trackCount };
    }
    readonly property var genres: {
        const rows = store.genres.filter(g => g.name?.trim() && (!query || fold(g.name).includes(query)));
        if (untagged.trackCount && (!query || matchesUntaggedLabel(query)))
            rows.push({ name: null, trackCount: untagged.trackCount });
        return rows;
    }
    readonly property var genre: genres.some(g => g.name === store.selectedGenre) ? store.selectedGenre : ""
    readonly property string tag: genre === null ? "" : genre.toLowerCase()
    readonly property var albums: store.albums.filter(a => {
        const hasUntaggedTracks = untagged.albums.has(a.albumKey);
        if (genre === null ? !hasUntaggedTracks : tag && !matchesTag(a)) return false;
        return !query || (matchesUntaggedLabel(query) && hasUntaggedTracks)
            || [a.title, ...(a.albumArtists || []), ...(a.artists || []), ...(a.genres || [])]
               .some(text => fold(text).includes(query));
    })
    onAlbumsChanged: if (albumKey && !albums.some(a => a.albumKey === albumKey)) albumKey = ""

    function matchesUntaggedLabel(q) {
        return !!q && fold(untaggedLabel).includes(q);
    }

    function hasGenre(item) {
        return !!item.genres?.some(g => g?.trim());
    }

    function matchesTag(item) {
        return !!item.genres?.some(g => g?.toLowerCase() === tag);
    }

    function matchesSelection(item) {
        return genre === null ? !hasGenre(item) : !tag || matchesTag(item);
    }

    function fold(text) {
        return String(text || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
    }

    // QV4's localeCompare does not honor numeric/base options. Generate the
    // keys once per library snapshot, not for every filter keystroke.
    readonly property bool spanish: Qt.locale().name.startsWith("es")
    function sortKey(text) {
        let key = String(text || "").toLocaleLowerCase().normalize("NFD");
        if (spanish) key = key.replace(/n\u0303/g, "ñ");
        return key.replace(/[\u0300-\u036f]/g, "").replace(/\d+/g, run => {
            const digits = run.replace(/^0+(?=\d)/, "");
            return String(digits.length).padStart(10, "0") + digits;
        });
    }

    function inRecordOrder(source, singleAlbum) {
        const rows = source.map((t, index) => ({
            t, index, album: singleAlbum ? "" : sortKey(t.albumTitle), title: sortKey(t.title)
        }));
        rows.sort((a, b) => (a.album < b.album ? -1 : a.album > b.album ? 1 : 0)
            || (a.t.discNumber || 0) - (b.t.discNumber || 0)
            || (a.t.trackNumber || 0) - (b.t.trackNumber || 0)
            || (a.title < b.title ? -1 : a.title > b.title ? 1 : 0) || a.index - b.index);
        return rows.map(r => r.t);
    }
    property bool startedModels: false
    readonly property bool genreContentReady: albumLoader.status === Loader.Ready && songLoader.status === Loader.Ready
    // Delay the expensive song model until the incubated ListView needs it.
    readonly property var ordered: startedModels ? inRecordOrder(store.tracks, false) : []
    Component.onCompleted: Qt.callLater(() => { root.startedModels = true; })
    readonly property var songs: {
        if (!albumKey && genre === "" && !query) return ordered;
        // A stray album-title tag must not split one record's disc sequence.
        if (albumKey && !query)
            return inRecordOrder(store.tracks.filter(t => t.albumKey === albumKey && matchesSelection(t)), true);
        return ordered.filter(t => {
            if ((albumKey && t.albumKey !== albumKey) || !matchesSelection(t)) return false;
            return !query || (matchesUntaggedLabel(query) && !hasGenre(t))
                || fold([t.title, t.albumTitle, t.fileName, t.artists?.join(" "),
                         t.genres?.join(" ")].join(" ")).includes(query);
        });
    }

    function selectGenre(name) {
        albumKey = "";
        store.selectedGenre = name;
    }

    function closeFilter() {
        filter.clear();
        filterOpen = false;
        filterButton.forceActiveFocus(Qt.TabFocusReason);
    }

    onGenreChanged: {
        if (albumLoader.item) albumLoader.item.positionViewAtBeginning();
        if (songLoader.item) songLoader.item.positionViewAtBeginning();
    }
    onAlbumKeyChanged: if (songLoader.item) songLoader.item.positionViewAtBeginning()
    onQueryChanged: {
        if (indexList) indexList.positionViewAtBeginning();
        if (albumLoader.item) albumLoader.item.positionViewAtBeginning();
        if (songLoader.item) songLoader.item.positionViewAtBeginning();
    }

    readonly property color accent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color ink: Theme.accentInk
    readonly property color tint: accent
    readonly property color muted: Theme.muted
    readonly property color selected: Theme.accentSoft
    readonly property color soft: Qt.rgba(tint.r, tint.g, tint.b, Theme.dark ? 0.11 : 0.085)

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
    component Rule: Rectangle {
        x: 16; y: 67
        width: parent.width - 32; height: 1; color: Theme.glassBorder
    }
    component Heading: Row {
        required property string label
        required property int count
        x: 16; y: 36; spacing: 8
        LabelText {
            text: parent.label
            height: 22
            font.pixelSize: 16; font.weight: Font.Bold; font.letterSpacing: -0.32
        }
        Count { text: parent.count; height: 22 }
    }
    component Quiet: LabelText {
        x: 16; y: 96
        width: parent.width - 32
        color: root.muted
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
    }
    component Action: GestureButton {
        id: actionBtn
        property bool pointerFocus: false
        padding: 0; horizontalPadding: 0
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Accessible.name: text
        onPressed: pointerFocus = true
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && !actionBtn.pointerFocus && event.modifiers === Qt.NoModifier)
                event.accepted = true;
        }
        Keys.onReturnPressed: { pointerFocus = false; clicked(); }
        Keys.onEnterPressed: { pointerFocus = false; clicked(); }
        background: Rectangle {
            radius: 4
            color: actionBtn.hovered ? Theme.hover : "transparent"
            border.color: (!actionBtn.pointerFocus && actionBtn.visualFocus) ? Theme.focusRing : "transparent"
        }
    }
    component Solid: Action {
        id: solid
        textCue: false
        required property string glyph
        property bool iconOnly: false
        property int size: 12
        width: iconOnly ? height : caption.implicitWidth + size + (size === 13 ? 28 : 23)
        contentItem: Item {
            scale: 1 - 0.04 * solid.gesture.press
            Row {
                anchors.centerIn: parent; spacing: 5
                AppIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    width: solid.size; height: solid.size
                    name: solid.glyph; filled: name === "play"
                    gesture: solid.gesture
                    color: caption.color
                }
                LabelText {
                    id: caption
                    visible: !solid.iconOnly
                    text: solid.text
                    font.pixelSize: solid.size; font.weight: Font.Medium
                    color: Theme.readableInk(root.accent)
                }
            }
        }
        background: Rectangle {
            radius: Theme.radiusSm
            color: solid.hovered ? Qt.lighter(root.accent, 1.08) : root.accent
            border.width: (!solid.pointerFocus && solid.visualFocus) ? 2 : 0; border.color: caption.color
        }
    }

    Rectangle {
        id: directory
        objectName: "genreIndex"
        width: Math.min(240, Math.max(180, root.width - 520))
        height: parent.height; color: Theme.side
        Row {
            visible: !root.filterOpen
            x: 16; y: 13; spacing: 7
            LabelText {
                text: qsTr("TU MÚSICA"); color: root.ink
                font.pixelSize: 10; font.weight: Font.DemiBold; font.letterSpacing: 1.6
            }
            Count {
                text: "04"; color: root.ink; font.pixelSize: 12; font.weight: Font.DemiBold
            }
        }
        Row {
            visible: !root.filterOpen
            x: 16; y: 30; spacing: 8
            LabelText {
                text: qsTr("Géneros")
                height: 26
                font.pixelSize: 21; font.weight: Font.Bold; font.letterSpacing: -0.59
            }
            Count { text: root.genres.length; height: 26 }
        }
        IconButton {
            id: filterButton
            panelOpen: root.filterOpen
            objectName: "genreFilterButton"
            anchors.right: parent.right; anchors.rightMargin: 12
            y: 28
            buttonSize: 30; iconSize: 14; circular: true
            visible: root.store.tracks.length > 0 || root.filterOpen
            icon: root.filterOpen ? "close" : "search"
            baseColor: root.muted
            tooltip: root.filterOpen ? qsTr("Quitar filtro") : qsTr("Filtrar géneros, álbumes y canciones")
            Keys.onShortcutOverride: function(event) { if (event.key === Qt.Key_Space) event.accepted = true; }
            onClicked: {
                if (root.filterOpen) root.closeFilter();
                else {
                    root.filterOpen = true;
                    filter.forceActiveFocus(Qt.TabFocusReason);
                }
            }
        }
        TextField {
            id: filter
            objectName: "genreFilter"
            visible: root.filterOpen
            x: 12; y: 26
            width: filterButton.x - x - 4; height: 34
            leftPadding: 12; rightPadding: 10
            placeholderText: qsTr("Filtrar música")
            Accessible.name: placeholderText
            color: Theme.text; placeholderTextColor: root.muted
            selectionColor: root.accent; selectedTextColor: Theme.readableInk(root.accent)
            font.family: Theme.font; font.pixelSize: 13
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
        }
        Rule { y: 68 }
        LabelText {
            id: metadataNote
            objectName: "genreTagExplanation"
            x: 16; y: 75; width: parent.width - 32
            text: qsTr("Según las etiquetas de tus archivos, no por análisis.")
            wrapMode: Text.WordWrap
            color: root.muted
            font.pixelSize: 12
        }

        ListView {
            id: indexList
            WheelFlow { view: indexList }
            objectName: "genreList"
            x: 8; y: metadataNote.y + metadataNote.implicitHeight + 6
            width: parent.width - 16; height: parent.height - y
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            bottomMargin: 14
            model: root.genres.length ? root.genres.length + 1 : 0
            ScrollBar.vertical: ScrollBar {}
            delegate: Action {
                id: entry
                required property int index
                readonly property var record: index > 0 ? root.genres[index - 1] : null
                readonly property var name: record ? record.name : ""
                readonly property bool chosen: root.genre === name
                objectName: "genreItem-" + index
                width: indexList.width; height: 30.8
                text: name === null ? root.untaggedLabel : !name ? qsTr("Todos los géneros")
                      : root.fold(name) === root.fold(root.untaggedLabel) ? qsTr("%1 (etiqueta)").arg(name) : name
                Accessible.selected: chosen
                Accessible.name: text + ", " + countLabel.text
                background: Rectangle {
                    radius: 4
                    color: entry.chosen ? root.selected : entry.hovered ? Theme.hover : "transparent"
                    border.color: (!entry.pointerFocus && entry.visualFocus) ? Theme.focusRing : "transparent"
                }
                contentItem: Item {
                    LabelText {
                        x: 8; width: countLabel.x - 16; height: parent.height
                        text: entry.text
                        font.weight: entry.chosen ? Font.Bold : Font.Normal
                        color: entry.chosen ? root.ink : Theme.text
                        font.letterSpacing: -0.1
                        transform: Translate {
                            x: entry.hovered && Theme.motion ? 2 : 0
                            Behavior on x {
                                NumberAnimation { duration: Theme.motion ? 130 : 0; easing.type: Easing.OutCubic }
                            }
                        }
                    }
                    Count {
                        id: countLabel
                        anchors.right: parent.right; anchors.rightMargin: 8
                        height: parent.height
                        font.pixelSize: 13
                        text: entry.record?.trackCount ?? root.genres.length
                    }
                }
                onActiveFocusChanged: if (activeFocus) indexList.positionViewAtIndex(index, ListView.Contain)
                onClicked: root.selectGenre(name)
                onDoubleClicked: if (record) {
                    root.selectGenre(name);
                    if (name === null) root.store.playTracksList(root.songs, 0);
                    else root.store.playGenre(name);
                }
            }
        }
        Column {
            id: emptyGenres
            readonly property bool hasSongs: root.store.tracks.length > 0
            visible: indexList.count === 0
            y: indexList.y + 26; width: parent.width; spacing: 10
            AppIcon {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 30; height: 30; name: "genres"
                color: root.muted; strokeWidth: 1.3
            }
            LabelText {
                anchors.horizontalCenter: parent.horizontalCenter
                width: root.query || root.store.scanning ? 160 : 100; horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap; lineHeight: 1.1
                font.pixelSize: 16; font.weight: Font.DemiBold
                text: root.query ? qsTr("Ningún género coincide")
                    : root.store.scanning ? qsTr("Buscando música…") : qsTr("Todavía no hay géneros")
            }
            LabelText {
                objectName: "genreEmptyExplanation"
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width - 30; lineHeight: 1.1; horizontalAlignment: Text.AlignHCenter
                color: Theme.textSecondary; wrapMode: Text.WordWrap
                text: root.query ? qsTr("Prueba con otro género.")
                    : root.store.folderFeedback || (emptyGenres.hasSongs
                        ? qsTr("Tus canciones no tienen una etiqueta de género. Puedes escucharlas en Canciones.")
                        : qsTr("Agrega una carpeta para ver los géneros de las etiquetas de tus canciones."))
                ToolTip.visible: truncated && help.hovered
                ToolTip.text: text
                HoverHandler { id: help }
            }
            Solid {
                objectName: root.query ? "genreClearFilter" : emptyGenres.hasSongs ? "genreShowSongs" : "genreAddFolder"
                anchors.horizontalCenter: parent.horizontalCenter
                height: 32; size: 13
                visible: !!root.query || emptyGenres.hasSongs || !root.store.scanning
                glyph: root.query ? "close" : emptyGenres.hasSongs ? "music" : "folder"
                text: root.query ? qsTr("Quitar filtro")
                    : emptyGenres.hasSongs ? qsTr("Ver canciones") : qsTr("Agregar carpeta de música")
                onClicked: {
                    if (root.query) root.closeFilter();
                    else if (emptyGenres.hasSongs) root.store.setLibraryTab("songs");
                    else root.store.requestMusicFolder();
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
        id: shelves
        objectName: "genreShelves"
        x: directory.width; height: parent.height
        // 1.05fr : 1.35fr. At 1001 px the expanded rail leaves only 785 px:
        // keep the first two widths and fit the last column without cropping.
        width: Math.max(260, (root.width - x) * 7 / 16)
        Heading { label: qsTr("Álbumes"); count: root.albums.length }
        Action {
            id: clearAlbum
            objectName: "genreClearAlbum"
            visible: !!root.albumKey
            anchors.right: parent.right; anchors.rightMargin: 16
            y: 34; height: 24; width: clearText.implicitWidth + 12
            text: qsTr("Mostrar todo")
            contentItem: LabelText {
                id: clearText
                text: clearAlbum.text; font.pixelSize: 12
                color: root.ink; horizontalAlignment: Text.AlignHCenter
            }
            onClicked: {
                root.albumKey = "";
                albumLoader.item?.forceActiveFocus(Qt.TabFocusReason);
            }
        }
        Rule {}
        Quiet {
            visible: albumLoader.status !== Loader.Ready || !albumLoader.item?.count
            text: albumLoader.status === Loader.Ready ? qsTr("No hay álbumes en este género.") : qsTr("Cargando álbumes…")
        }

        Loader {
            id: albumLoader
            x: 16; y: 72
            width: parent.width - 32 + 14; height: parent.height - y
            asynchronous: true
            property bool populated: false
            active: root.startedModels && (root.visible || populated)
            onLoaded: populated = true
            sourceComponent: GridView {
                id: grid
                WheelFlow { view: grid }
                objectName: "genreAlbums"
                readonly property int gap: 14
                readonly property int columns: Math.max(1, Math.floor(width / (122 + gap)))
                cellWidth: width / columns
                cellHeight: cellWidth - gap + 47.75 + 16
                clip: true
                model: root.albums.length
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                delegate: Item {
                    id: cell
                    required property int index
                    readonly property var sleeve: root.albums[index]
                    readonly property bool chosen: !!root.albumKey && root.albumKey === sleeve?.albumKey
                    width: grid.cellWidth; height: grid.cellHeight
                    Rectangle {
                        visible: cell.chosen
                        anchors.fill: tile; anchors.margins: -7
                        color: root.soft; radius: 8
                        border.color: tile.activeFocus ? "transparent" : Qt.rgba(root.tint.r, root.tint.g, root.tint.b, 0.5)
                    }
                    AlbumCard {
                        id: tile
                        objectName: "genreTile-" + cell.index
                        x: 7; y: 7
                        store: root.store
                        album: cell.sleeve
                        credit: album?.albumArtists?.join(", ") || album?.artists?.join(", ") || qsTr("Artista desconocido")
                        albumBrowser: true; rounded: true
                        openOnClick: true
                        cardWidth: Math.max(1, grid.cellWidth - grid.gap - 14)
                        Accessible.selected: cell.chosen
                        onActivated: if (album) root.albumKey = cell.chosen ? "" : album.albumKey
                        onActiveFocusChanged: if (activeFocus) grid.positionViewAtIndex(cell.index, GridView.Contain)
                    }
                }
            }
        }
    }

    Rectangle {
        id: pane
        objectName: "genreSongs"
        x: shelves.x + shelves.width
        width: Math.max(0, parent.width - x); height: parent.height
        color: Theme.side
        Rectangle {
            anchors.left: parent.left
            width: 1
            height: parent.height
            color: Theme.glassBorder
        }
        Heading { id: songHead; label: qsTr("Canciones"); count: root.songs.length }
        Row {
            visible: root.songs.length > 0
            anchors.right: parent.right; anchors.rightMargin: 16
            y: 31; spacing: 4
            Solid {
                objectName: "genrePlay"
                height: 25; y: 0.5; glyph: "play"; text: qsTr("Reproducir")
                iconOnly: songHead.implicitWidth + 170 > pane.width
                onClicked: root.store.playTracksList(root.songs, 0)
            }
            IconButton {
                objectName: "genreShuffle"
                icon: "shuffle"; motion: "shuffle"; tooltip: qsTr("Aleatorio")
                buttonSize: 26; iconSize: 13; circular: true
                Keys.onShortcutOverride: function(event) { if (event.key === Qt.Key_Space) event.accepted = true; }
                onClicked: root.store.shuffleTracksList(root.songs)
            }
        }
        Rule {}
        Quiet {
            visible: songLoader.status !== Loader.Ready || !songLoader.item?.count
            text: songLoader.status === Loader.Ready ? qsTr("No se encontraron canciones.") : qsTr("Cargando canciones…")
        }

        Loader {
            id: songLoader
            x: 8; y: 68
            width: parent.width - 16; height: parent.height - y
            asynchronous: true
            property bool populated: false
            active: root.startedModels && (root.visible || populated)
            onLoaded: populated = true
            sourceComponent: ListView {
                id: tracks
                WheelFlow { view: tracks }
                objectName: "genreTracks"
                clip: true; bottomMargin: 14; cacheBuffer: 264
                reuseItems: true
                boundsBehavior: Flickable.StopAtBounds
                model: root.songs.length
                ScrollBar.vertical: ScrollBar {}
                delegate: TrackRow {
                    required index
                    ListView.onPooled: {
                        // Transient actions belong to the old song; retire them
                        // before Qt binds this row to a different genre entry.
                        const menu = rowMenu;
                        const picker = playlistPicker;
                        rowMenu = null;
                        playlistPicker = null;
                        if (menu) { menu.close(); menu.destroy(); }
                        if (picker) { picker.close(); picker.destroy(); }
                        focus = false;
                    }
                    objectName: "genreTrack-" + index
                    width: tracks.width; height: 44
                    store: root.store
                    track: root.songs[index]
                    artistDetail: true; showAlbum: false
                    currentBackground: root.soft
                    externalPlayback: true
                    onPlayRequested: root.store.playTracksList(root.songs, index)
                    onActiveFocusChanged: if (activeFocus) tracks.positionViewAtIndex(index, ListView.Contain)
                }
            }
        }
    }
}
