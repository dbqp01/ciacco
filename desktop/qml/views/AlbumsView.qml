pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    objectName: "albumsView"
    required property var store
    property real chromeClearance: 0

    // Sorting or exploring dated releases here must not change the Home collection.
    property string sortBy: "title"
    property string providerFilter: ""
    readonly property bool remoteFilter: providerFilter !== "" && providerFilter !== "local"
    readonly property var providers: typeof store.unifiedLibraryProviders === "function"
        ? store.unifiedLibraryProviders() : []
    readonly property bool unified: (store.streamingSources || []).length > 0
        || providers.length > 1
    readonly property var providerChoices: unified
        ? [{ id: "", name: qsTr("Todo"), lossless: false }].concat(providers) : []
    readonly property var unifiedAlbums: typeof store.unifiedLibraryCollections === "function"
        ? store.unifiedLibraryCollections("album", providerFilter, sortBy === "releaseYear") : store.albums
    readonly property bool spanishCollation: Qt.locale().name.startsWith("es")
    readonly property var orderedAlbums: {
        const mode = sortBy;
        const rows = unifiedAlbums.map((item, index) => ({
            item, index,
            key: mode === "dateAdded" ? "" : sortKey(mode === "artist" ? artist(item) : item.title)
        }));
        rows.sort((a, b) => {
            if (mode === "dateAdded")
                return (b.item.dateAdded || 0) - (a.item.dateAdded || 0) || a.index - b.index;
            const year = (mode === "year" || mode === "releaseYear") ? (b.item.year || 0) - (a.item.year || 0) : 0;
            return year || a.key.localeCompare(b.key) || a.index - b.index;
        });
        return rows.map(row => row.item);
    }

    // QV4 ignores the numeric and sensitivity options of localeCompare. Build
    // the base key once per album, retaining Spanish ñ and significant digits.
    function sortKey(text) {
        let key = String(text || "").toLocaleLowerCase().normalize("NFD");
        if (spanishCollation) key = key.replace(/n\u0303/g, "ñ");
        return key.replace(/[\u0300-\u036f]/g, "").replace(/\d+/g, run => {
            const digits = run.replace(/^0+(?=\d)/, "");
            return String(digits.length).padStart(10, "0") + digits;
        });
    }

    // Show the first ordered sleeve without manufacturing a user selection.
    readonly property var album: store.selectedAlbum || orderedAlbums[0] || null
    readonly property var tracks: !album ? [] : album === store.selectedAlbum
                                  ? store.selectedAlbumTracks : store.albumTracks(album.albumKey)
    readonly property string selectedKey: album?.albumKey || ""
    readonly property var linkedRemoteSource: album
        ? (album.remoteSource || album.source || null) : null
    readonly property bool remoteAlbum: !!album && !!linkedRemoteSource?.id
        && !!album.remoteId
    readonly property var albumDownload: remoteAlbum
        ? store.albumDownloadState(linkedRemoteSource.id, album.remoteId) : null
    readonly property string albumArtwork: {
        if (!album) return "";
        if (typeof store.coverUrlForTrack === "function") return store.coverUrlForTrack(album);
        return album.artworkId ? store.fileUrl(album.artworkId) : (album.artworkUrl || "");
    }
    // A sleeve pulled out of the stack, then laid flat. Drive the two
    // backing layers, artwork and tracklist from one clock per inspector.
    StageMotion {
        id: sleeveTurn
        objectName: "albumSleeveTurn"
        enabled: root.visible && !!root.album
        enterMs: 355
        curve: Easing.OutCubic
        readonly property real spread: Math.sin(Math.PI * progress)
    }
    Component.onCompleted: sleeveTurn.replay()
    onSelectedKeyChanged: if (sleeveTurn) sleeveTurn.replay()

    readonly property string by: artist(album)
    readonly property color accentInk: Theme.accentInk
    function artist(item) {
        if (item?.albumArtists?.length) return item.albumArtists.join(", ");
        if (item?.artists?.length) return item.artists.join(", ");
        return qsTr("Artista desconocido");
    }
    function credit(item) {
        const base = artist(item);
        return item?.local === false && item?._metaLabel ? base + " · " + item._metaLabel : base;
    }

    component LabelText: Text {
        font.family: Theme.font
        color: Theme.text
        textFormat: Text.PlainText
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    component AlbumAction: GestureButton {
        textCue: false
        id: action
        required property string glyph
        property bool primary: false
        readonly property color primarySurface: Theme.vividAccent(Theme.accent, Theme.dark)
        property bool pointerFocus: false
        readonly property bool showKeyFocus: visualFocus && !pointerFocus
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        PointHandler { onActiveChanged: if (active) action.pointerFocus = true }
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        height: 28
        padding: 0
        horizontalPadding: 0
        enabled: root.tracks.length > 0
        opacity: enabled ? 1 : 0.45
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Accessible.name: text
        ToolTip.visible: (hovered || showKeyFocus) && caption.truncated
        ToolTip.text: text
        background: Rectangle {
            radius: Theme.radiusSm
            color: action.primary ? action.primarySurface : action.hovered ? Theme.active : Theme.elevated
            border.width: action.showKeyFocus ? 2 : 0
            border.color: action.primary ? Theme.readableInk(action.primarySurface) : Theme.focusRing
        }
        contentItem: Item {
            Row {
                anchors.centerIn: parent
                spacing: 5
                AppIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: action.glyph
                    gesture: action.gesture
                    filled: action.primary
                    width: 13
                    height: 13
                    color: caption.color
                }
                LabelText {
                    id: caption
                    width: Math.min(implicitWidth, action.width - 24)
                    text: action ? action.text : ""
                    font.pixelSize: 12
                    font.weight: action.primary ? Font.DemiBold : Font.Medium
                    color: action.primary ? Theme.readableInk(action.primarySurface) : Theme.textSecondary
                }
            }
        }
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && !action.pointerFocus) event.accepted = true;
        }
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
    }

    Item {
        id: collection
        width: parent.width - detail.width
        height: parent.height

        Row {
            x: 20; y: 13
            spacing: 7
            LabelText {
                height: 17
                text: qsTr("Tu música").toUpperCase()
                font.pixelSize: 10
                font.letterSpacing: 1.6
                font.weight: Font.DemiBold
                color: root.accentInk
            }
            LabelText {
                height: 17
                text: "01"
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 12
                color: root.accentInk
            }
        }

        Row {
            x: 20; y: 31
            spacing: 8
            LabelText {
                height: 26
                text: qsTr("Álbumes")
                font.pixelSize: 22
                font.weight: Font.Bold
                font.letterSpacing: -0.6
            }
            LabelText {
                y: 5
                height: 22
                text: String(grid.count)
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 14
                color: Theme.muted
            }
        }

        ActionButton {
            objectName: "catalogueFrom-albums"
            visible: (root.store.streamingSources || []).length > 0 && collection.width > sort.width + 190
            text: qsTr("Explorar")
            Accessible.name: qsTr("Explorar álbumes de tus plugins")
            icon: "search"
            small: true
            anchors.right: sort.left
            anchors.rightMargin: 8
            anchors.verticalCenter: sort.verticalCenter
            onClicked: root.store.browseCatalogue("album")
        }

        Flow {
            id: providerBar
            objectName: "albumProviders"
            visible: root.unified && root.providerChoices.length > 1
            x: 20
            y: 66
            width: Math.max(0, parent.width - 40 - (sort.width + 12))
            height: visible ? 28 : 0
            spacing: 6

            Repeater {
                model: root.providerChoices

                GestureButton {
                    id: providerChip
                    required property var modelData
                    readonly property bool selected: root.providerFilter === modelData.id
                    objectName: "albumProvider-" + (modelData.id || "all")
                    text: (modelData.name || qsTr("Plugin")) + (modelData.lossless ? "  Lossless" : "")
                    width: Math.min(implicitWidth + 22, providerBar.width)
                    height: 28
                    hoverEnabled: true
                    focusPolicy: Qt.StrongFocus
                    textCue: false
                    padding: 0
                    horizontalPadding: 11
                    Accessible.role: Accessible.Button
                    Accessible.name: text
                    Accessible.selected: selected
                    property bool pointerFocus: false
                    readonly property bool showKeyFocus: visualFocus && !pointerFocus
                    onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                    PointHandler { onActiveChanged: if (active) providerChip.pointerFocus = true }
                    Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
                    Keys.onReturnPressed: clicked()
                    onClicked: root.providerFilter = modelData.id
                    background: Rectangle {
                        radius: 14
                        color: providerChip.selected ? Theme.hover
                            : providerChip.hovered ? Theme.glassCardHover : "transparent"
                        border.width: 1
                        border.color: providerChip.showKeyFocus ? Theme.focusRing
                            : providerChip.selected ? Theme.glassBorderStrong : Theme.glassBorder
                    }
                    contentItem: LabelText {
                        text: providerChip ? providerChip.text : ""
                        font.pixelSize: 12
                        font.weight: providerChip.selected ? Font.DemiBold : Font.Normal
                        color: providerChip.selected ? Theme.text : Theme.muted
                        horizontalAlignment: Text.AlignHCenter
                    }
                }
            }
        }

        ComboBox {
            id: sort
            objectName: "albumSort"
            anchors.right: parent.right
            anchors.rightMargin: 20
            y: 29
            width: Math.min(240, Math.max(128, Math.ceil(menuFont.boundingRect(displayText).width) + 48))
            height: 30
            model: [
                { key: "title", label: qsTr("Por título") },
                { key: "artist", label: qsTr("Por artista") },
                { key: "year", label: qsTr("Por año") },
                { key: "dateAdded", label: qsTr("Agregado recientemente") }
            ].concat(root.store.librarySources?.length
                ? [{ key: "releaseYear", label: qsTr("Lanzamientos por año") }] : [])
            textRole: "label"
            valueRole: "key"
            currentIndex: Math.max(0, model.findIndex(item => item.key === root.sortBy))
            Accessible.name: qsTr("Ordenar álbumes")
            Keys.onShortcutOverride: function(event) {
                if (event.modifiers === Qt.NoModifier && (event.key === Qt.Key_Space
                        || (event.key === Qt.Key_Escape && popup.visible)))
                    event.accepted = true;
            }
            onActivated: {
                if (root.sortBy === currentValue) return;
                root.sortBy = currentValue;
                grid.positionViewAtBeginning();
            }
            FontMetrics {
                id: menuFont
                font.family: Theme.font
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            delegate: ItemDelegate {
                id: choice
                required property int index
                required property var model
                readonly property bool current: sort.currentIndex === index
                text: model[sort.textRole]
                width: ListView.view?.width || 0
                height: 30
                leftPadding: 10; rightPadding: 31
                highlighted: sort.highlightedIndex === index
                hoverEnabled: true
                Accessible.selected: current
                ButtonGesture {
                    anchors.fill: parent
                    cue: true
                    hovered: choice.hovered || choice.highlighted
                    held: choice.down
                }
                contentItem: LabelText {
                    text: choice ? choice.text : ""
                    font.pixelSize: 12
                    font.weight: choice.current ? Font.Medium : Font.Normal
                    color: choice.current || choice.highlighted ? root.accentInk : Theme.text
                }
                AppIcon {
                    anchors.right: parent.right; anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    width: 13; height: 13
                    visible: choice.current
                    name: "check"
                    color: root.accentInk
                }
                background: Rectangle {
                    radius: 4
                    color: choice.highlighted || choice.hovered ? Theme.accentSoft : "transparent"
                }
            }
            popup: Popup {
                x: sort.width - width
                y: sort.height + 4
                readonly property real longest: Math.max(...sort.model.map(item => Math.max(menuFont.advanceWidth(item.label), menuFont.boundingRect(item.label).width)))
                width: Math.min(240, collection.width - 40, Math.max(164, Math.ceil(longest) + 61))
                padding: 5
                contentItem: ListView {
                    implicitHeight: contentHeight
                    model: sort.delegateModel
                    currentIndex: sort.highlightedIndex
                    highlightMoveDuration: 0
                    clip: true
                }
                background: Rectangle {
                    radius: 8
                    color: Theme.elevated
                    border.color: Theme.border
                }
            }
            leftPadding: 12; rightPadding: 30
            contentItem: LabelText { text: sort.displayText; font.pixelSize: 12 }
            indicator: AppIcon {
                gesture: ButtonGesture {
                    hovered: sort.hovered
                    held: sort.pressed
                    panelOpen: sort.popup.opened
                }
                name: "chevron-down"
                anchors.right: parent.right
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                width: 13; height: 13
                color: Theme.textSecondary
            }
            background: Rectangle {
                radius: 4
                color: sort.hovered ? Theme.active : Theme.hover
                border.color: sort.visualFocus ? Theme.focusRing : "transparent"
            }
        }

        Rectangle {
            x: 20; y: providerBar.visible ? 102 : 69
            width: parent.width - 40
            height: 1
            color: Theme.glassBorder
        }

        GridView {
            id: grid
            objectName: "albumGrid"
            x: 24; y: providerBar.visible ? 110 : 74
            width: parent.width - 48 + gap
            height: parent.height - y
            readonly property int gap: 20
            readonly property int columns: Math.max(1, Math.floor(width / (156 + gap)))
            cellWidth: width / columns
            cellHeight: cellWidth - gap + 52 + 24
            // A stats update replaces the arrays, not the controls being used.
            model: root.orderedAlbums.length
            WheelFlow { view: grid }
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            // Qt's software Shape renderer can paint transformed glyph paths past
            // GridView's clip onto PlaybackBar. Composite only on software API.
            layer.enabled: root.visible && GraphicsInfo.api === GraphicsInfo.Software
            bottomMargin: 26
            ScrollBar.vertical: ScrollBar {}
            delegate: Item {
                id: cell
                required property int index
                readonly property var sleeve: root.orderedAlbums[index]
                width: grid.cellWidth
                height: grid.cellHeight
                readonly property bool selected: root.selectedKey === cell.sleeve?.albumKey

                Rectangle {
                    anchors.fill: tile
                    anchors.margins: -7
                    radius: 8
                    color: Theme.accentSoft
                    border.color: Theme.accentRing
                    visible: cell.selected
                }
                AlbumCard {
                    id: tile
                    objectName: "albumTile-" + cell.index
                    x: 7; y: 7
                    store: root.store
                    album: cell.sleeve
                    credit: root.credit(album)
                    albumBrowser: true
                    rounded: true
                    openOnClick: true
                    cardWidth: Math.max(1, grid.cellWidth - grid.gap - 14)
                    Accessible.selected: cell.selected
                    onActivated: if (album) {
                        if (album.local === false && album.source?.id)
                            root.store.openPluginHomeDetail(album.source.id, album);
                        else
                            root.store.openAlbum(album.albumKey);
                    }
                    onActiveFocusChanged: if (activeFocus) grid.positionViewAtIndex(cell.index, GridView.Contain)
                }
            }
        }

        Column {
            visible: grid.count === 0
            x: 24
            width: parent.width - 48
            y: 70 + (parent.height - 70 - height) / 2
            spacing: 10
            AppIcon {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 34; height: 34
                name: "album"; strokeWidth: 1.3; color: Theme.muted
            }
            LabelText {
                anchors.horizontalCenter: parent.horizontalCenter
                text: root.remoteFilter ? qsTr("Sin álbumes en este plugin")
                      : root.store.scanning ? qsTr("Buscando música…") : qsTr("Todavía no hay álbumes")
                font.pixelSize: 16; font.weight: Font.DemiBold
            }
            LabelText {
                visible: !root.store.scanning || discovery.visible
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.pixelSize: 13
                color: Theme.textSecondary
                text: root.remoteFilter ? qsTr("Guarda un álbum desde esta fuente o revisa si requiere una cuenta.")
                    : discovery.visible ? qsTr("Busca un álbum en tus fuentes o añade música de tu equipo.")
                    : qsTr("Agrega una carpeta de música para explorar tus álbumes.")
            }
            CollectionDiscoveryButton {
                id: discovery
                store: root.store
                allowed: !root.remoteFilter
                anchors.horizontalCenter: parent.horizontalCenter
            }
            AlbumAction {
                objectName: "albumAddFolder"
                anchors.horizontalCenter: parent.horizontalCenter
                visible: !root.store.scanning && !root.remoteFilter
                enabled: visible
                primary: !discovery.visible
                glyph: "folder"
                width: 202; height: 34
                text: qsTr("Agregar carpeta de música")
                onClicked: root.store.requestMusicFolder()
            }
        }
    }

    Rectangle {
        id: detail
        objectName: "albumInspector"
        anchors.right: parent.right
        width: Math.max(320, parent.width * 0.4)
        height: parent.height
        color: Theme.accentWash(Theme.side, Theme.ambientColor, Theme.dark ? 0.22 : 0.14, 0.9)

        Rectangle {
            anchors.left: parent.left
            width: 1
            height: parent.height
            color: Theme.glassBorder
        }

        LabelText {
            anchors.centerIn: parent
            visible: !root.album
            font.pixelSize: 13
            color: Theme.muted
            text: qsTr("Elige un álbum para ver sus canciones.")
        }

        Item {
            id: hero
            // The right-hand inspector shares the window controls' columns.
            y: root.chromeClearance
            visible: !!root.album
            width: parent.width; height: root.remoteAlbum ? 176 : 142

            Item {
                id: sleeve
                objectName: "albumSleeve"
                x: 18; y: 24
                width: 96; height: 96
                transformOrigin: Item.BottomLeft
                rotation: -4.2 * sleeveTurn.remaining + 1.5 * sleeveTurn.spread
                scale: 1 - .11 * sleeveTurn.remaining + .025 * sleeveTurn.spread
                transform: Translate { y: 7 * sleeveTurn.remaining - 5 * sleeveTurn.spread }
                Rectangle {
                    x: 6; y: 7; width: parent.width; height: parent.height
                    radius: 5; rotation: 1.8 + 6 * sleeveTurn.spread
                    color: Theme.accentGlow
                }
                Rectangle {
                    x: -4; y: 9; width: parent.width; height: parent.height
                    radius: 5; rotation: -1.4 - 5 * sleeveTurn.spread
                    color: "transparent"; border.color: Theme.borderStrong
                }
                CoverArt {
                    anchors.fill: parent
                    radius: 5
                    masked: true
                    animateReveal: !sleeveTurn.running
                    visible: !!source.toString()
                    source: root.albumArtwork
                }
                Rectangle {
                    anchors.fill: parent
                    visible: !root.albumArtwork
                    radius: 5; color: Theme.coverBg
                    AppIcon { anchors.centerIn: parent; width: 30; height: 30; name: "album"; color: Theme.muted }
                }
            }

            Item {
                x: sleeve.x + sleeve.width + 18
                width: parent.width - x - 18
                height: parent.height
                LabelText {
                    objectName: "albumTitle"
                    transform: Translate { x: -8 * sleeveTurn.remaining }
                    opacity: 1 - .32 * sleeveTurn.remaining
                    y: 19
                    width: parent.width; height: 24
                    text: root.album?.title || qsTr("Álbum desconocido")
                    font.pixelSize: 20
                    font.weight: Font.Bold
                    font.letterSpacing: -0.48
                }
                LabelText {
                    y: 46
                    height: 18; width: parent.width
                    text: root.by
                    font.pixelSize: 13
                    font.weight: Font.Medium
                    color: Theme.textSecondary
                }
                LabelText {
                    y: 68
                    height: 16; width: parent.width
                    font.family: Theme.mono
                    font.features: ({ "tnum": 1 })
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                    font.letterSpacing: 0.9
                    color: Theme.muted
                    text: {
                        const parts = [];
                        if (root.album?.year > 0) parts.push(root.album.year);
                        parts.push(root.tracks.length === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(root.tracks.length));
                        if (root.album?.durationMs > 0) parts.push(root.store.formatTime(root.album.durationMs));
                        return parts.join("  ·  ").toUpperCase();
                    }
                }
                Row {
                    y: 97
                    spacing: width < 200 ? 5 : 8
                    width: Math.min(parent.width + (parent.width < 194 ? 10 : 0), 207)
                    AlbumAction {
                        objectName: "albumPlayAll"
                        primary: true
                        glyph: "play"
                        width: Math.ceil((parent.width - parent.spacing) * 0.54)
                        text: qsTr("Reproducir")
                        onClicked: {
                            if (root.album?.local === false && root.album?.source?.id)
                                root.store.openPluginHomeDetail(root.album.source.id, root.album);
                            else
                                root.store.playAlbum(root.album);
                        }
                    }
                    AlbumAction {
                        objectName: "albumShuffle"
                        glyph: "shuffle"
                        width: Math.floor((parent.width - parent.spacing) * 0.46)
                        text: qsTr("Aleatorio")
                        onClicked: root.store.shuffleTracksList(root.tracks)
                    }
                }

                IconButton {
                    id: albumAddPlaylist
                    objectName: "albumAddToPlaylist"
                    visible: root.tracks.length > 0 && (root.store.customPlaylists || []).length > 0
                        && parent.width >= 242
                    x: Math.min(parent.width - width, 215)
                    y: 97
                    buttonSize: 28
                    iconSize: 14
                    icon: "plus"
                    panelOpen: albumPlaylistMenu.opened
                    tooltip: qsTr("Añadir álbum a una lista")
                    onClicked: albumPlaylistMenu.popup(albumAddPlaylist, albumAddPlaylist.width - albumPlaylistMenu.width, albumAddPlaylist.height + 4)
                }

                Menu {
                    id: albumPlaylistMenu
                    width: 210
                    padding: 4
                    background: Rectangle { radius: Theme.radiusSm; color: Theme.elevated; border.color: Theme.borderStrong }
                    Instantiator {
                        model: root.store.customPlaylists || []
                        onObjectAdded: (index, item) => albumPlaylistMenu.insertItem(index, item)
                        onObjectRemoved: (index, item) => albumPlaylistMenu.removeItem(item)
                        delegate: GestureMenuItem {
                            required property var modelData
                            text: modelData.name || ""
                            onTriggered: {
                                for (const track of root.tracks)
                                    root.store.addToPlaylist(modelData.id, track);
                            }
                        }
                    }
                }

                AlbumAction {
                    objectName: "albumSave"
                    visible: root.remoteAlbum
                    enabled: visible && root.albumDownload?.state !== "running"
                    y: 132
                    width: Math.min(parent.width, 207)
                    glyph: root.albumDownload?.state === "done" ? "check" : "download"
                    text: root.albumDownload?.state === "running" ? qsTr("Guardando…")
                        : root.albumDownload?.state === "done" ? qsTr("Guardado") : qsTr("Guardar")
                    onClicked: root.store.savePluginAlbum(
                        root.linkedRemoteSource.id, root.album.remoteId, root.album.title || "")
                }
            }
        }

        Rectangle {
            visible: !!root.album
            x: 18
            y: hero.y + hero.height + 2
            width: parent.width - 36
            height: 1
            color: Theme.glassBorder
        }

        ListView {
            id: songs
            objectName: "albumTrackList"
            transform: Translate { y: 8 * sleeveTurn.remaining }
            opacity: 1 - .14 * sleeveTurn.remaining
            x: 10; y: hero.y + hero.height + 10
            width: parent.width - 20
            height: parent.height - y
            bottomMargin: 16
            // Keep the focused row and its open menu alive when a play or skip
            // arrives for this same track list. Bind the row data separately.
            model: root.tracks.length
            WheelFlow { view: songs }
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            // Qt's software Shape renderer can paint transformed glyph paths past
            // GridView's clip onto PlaybackBar. Composite only on software API.
            layer.enabled: root.visible && GraphicsInfo.api === GraphicsInfo.Software
            ScrollBar.vertical: ScrollBar {}
            Connections {
                target: root
                function onSelectedKeyChanged() { songs.positionViewAtBeginning(); }
            }
            delegate: TrackRow {
                id: row
                required index
                objectName: "albumTrack-" + index
                width: songs.width
                store: root.store
                track: root.tracks[index]
                albumDetail: true
                albumCredit: root.by
                showAlbum: false
                externalPlayback: true
                onPlayRequested: root.store.playTracksList(root.tracks, index)
            }
        }
    }
}
