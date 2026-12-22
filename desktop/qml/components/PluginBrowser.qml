pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import Ciacco.Desktop

// Search, the Home feed and collection details share the same native rail.
// Keep one scroll surface: even a very large playlist only creates its
// visible rows, not one QML tree (and image request) per song.
ListView {
    id: browser

    required property var store
    required property var source
    required property var capabilities
    required property bool busy
    signal playRequested(var item, Item origin, var tracks, int index)
    signal detailEntered(bool keyboard)

    readonly property string sourceId: source?.id || ""
    readonly property var detail: store.pluginDetail || null
    readonly property var playingRef: store.pluginLyricRef || null
    readonly property bool homeSource: !!sourceId && capabilities.includes("home")
    readonly property var homeState: typeof store.pluginHomeFor === "function" ? store.pluginHomeFor(sourceId) : ({
        feed: store.pluginHomeFeed, loading: store.pluginHomeLoading, error: store.pluginHomeError
    })
    readonly property bool discovery: homeSource && !detail && !store.trimmedQuery
    readonly property bool submitted: !!sourceId && store.activeSource?.id === sourceId
    readonly property bool typing: !detail && !submitted && !!store.trimmedQuery
    readonly property var shelves: homeSource && homeState.feed?.pluginId === sourceId
        ? homeState.feed.shelves || [] : []
    readonly property bool loading: detail ? !!store.pluginDetailLoading : discovery
        ? !!homeState.loading : !!store.pluginSearching
    readonly property string problem: detail ? store.pluginDetailError || ""
        : discovery ? homeState.error || "" : submitted ? store.pluginSearchError || "" : ""
    readonly property bool album: detail?.kind === "album"
    readonly property bool artist: detail?.kind === "artist"
    property string artistSection: "songs"
    readonly property string artistIdentity: artist ? JSON.stringify([sourceId, detail.remoteId]) : ""
    onArtistIdentityChanged: artistSection = "songs"
    readonly property var artistProvider: artist && visible && sourceId && detail?.remoteId && !loading && !problem
        ? ({providerId: sourceId, media: {remoteId: detail.remoteId}, source: {capabilities: capabilities}}) : null
    ArtistTrackPages {
        id: artistPages
        providers: browser.artistProvider ? [browser.artistProvider] : []
    }
    readonly property var artistPage: artistProvider ? artistPages.record(artistProvider) : ({})
    readonly property var tracks: {
        const primary = Array.from(detail?.tracks || []);
        if (!artist || !artistPage.tracks?.length) return primary;
        const seen = new Set(primary.map(row => row.remoteId));
        for (const row of artistPage.tracks) {
            if (!row?.remoteId || seen.has(row.remoteId) || primary.length >= 4000) continue;
            seen.add(row.remoteId);
            primary.push(row);
        }
        return primary;
    }
    readonly property int playingIndex: {
        if (!detail || !sourceId || playingRef?.pluginId !== sourceId) return -1;
        const index = store.currentQueueIndex;
        if (tracks[index]?.remoteId === playingRef.remoteId) return index;
        return tracks.findIndex(row => row.remoteId === playingRef.remoteId);
    }
    readonly property int columns: Math.min(4, Math.max(1, Math.floor((width + 12) / 265)))
    readonly property string route: JSON.stringify([sourceId, store.trimmedQuery, store.pluginSearchKind,
        detail?.requestKind || "", detail?.remoteId || "", store.pluginDetailBack?.length || 0])
    readonly property string kindTitle: {
        switch (detail?.kind) {
        case "album": return qsTr("Álbum");
        case "playlist": return qsTr("Lista");
        case "artist": return qsTr("Artista");
        case "radio": return qsTr("Radio");
        case "related": return qsTr("También te puede gustar");
        default: return "";
        }
    }
    readonly property bool canPlay: !!detail && tracks.length > 0 && tracks.length <= 4000 && capabilities.includes("stream")
        && typeof store.playPluginTracks === "function"
    readonly property var albumDownload: album && detail?.remoteId
        ? store.albumDownloadState(sourceId, detail.remoteId) : null
    readonly property string localEdition: album && !loading && !problem && !detail.incomplete
        && typeof store.catalogLocalAlbumKey === "function" ? store.catalogLocalAlbumKey(sourceId, detail) : ""
    readonly property bool canSaveAlbum: album && !detail.incomplete && tracks.length > 0 && !!detail?.remoteId
        && capabilities.includes("download") && typeof store.savePluginAlbum === "function"
    readonly property string detailInfo: {
        if (!detail) return "";
        let fields = [detail.subtitle];
        if (tracks.length > 0 && album) {
            fields.push(tracks.length === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(tracks.length));
            let total = 0;
            for (const track of tracks) {
                if (!(track.durationMs > 0)) { total = 0; break; }
                total += track.durationMs;
            }
            if (total > 0) fields.push(store.formatTime(total));
        }
        return fields.filter(Boolean).join("  ·  ");
    }

    property var history: []
    property bool firstOnReply: false

    function rows() {
        if (!source || !visible) return [];
        const rows = [];
        function group(items, label, kind, tiles, numbered, subtitle) {
            const stride = tiles ? columns : 1;
            for (let i = 0; i < (items || []).length; i += stride) {
                rows.push({ heading: i === 0 ? label : "", sub: i === 0 ? subtitle || "" : "",
                    cells: Array.prototype.slice.call(items, i, i + stride), start: i,
                    kind: kind, tiles: tiles, numbered: numbered });
            }
        }
        if (detail) {
            const groupTitle = artist && artistPage.coverage !== "published" ? qsTr("Canciones populares")
                : detail.kind === "radio" ? qsTr("En la radio") : qsTr("Canciones");
            if (!artist || artistSection === "songs") {
                group(tracks, groupTitle, "track", false, true);
                group(detail.otherVersions, qsTr("Otras versiones"), "track", false, false);
            }
            if (!artist || artistSection === "albums")
                group(detail.albums, qsTr("Álbumes"), "album", true, false);
            group(detail.playlists, qsTr("Listas"), "playlist", true, false);
            group(detail.artists, qsTr("Artistas"), "artist", true, false);
            group(detail.similarArtists, qsTr("Artistas similares"), "artist", true, false);
        } else if (discovery) {
            for (const shelf of shelves)
                group(shelf.items, shelf.title, "", true, false, shelf.subtitle);
        } else if (submitted) {
            group(store.pluginSearchResults, "", "", false, false);
        }
        return rows;
    }

    function remember(line, col, keyboard) {
        const stack = history.slice(-15);
        const row = model[line];
        const item = row?.cells[col];
        stack.push({ route, line, col, keyboard, y: contentY - originY,
            remoteId: item?.remoteId, kind: row?.kind || item?.kind });
        history = stack;
    }

    function focusCell(line, col, location) {
        // Cards can move to a different row if the window was resized
        // while the user was inside an album. Focus the same recording.
        if (location?.remoteId) {
            const matches = (row, cell) => cell?.remoteId === location.remoteId
                && (row.kind || cell.kind) === location.kind;
            if (!matches(model[line], model[line]?.cells[col])) {
                line = model.findIndex(row => row.cells.some(cell => matches(row, cell)));
                if (line < 0) return;
                col = model[line].cells.findIndex(cell => matches(model[line], cell));
            }
            if (!itemAtIndex(line)) {
                positionViewAtIndex(line, ListView.Contain);
                forceLayout();
            }
        }
        const target = line < 0 ? headerItem?.radioAction : itemAtIndex(line)?.actionAt(col);
        if (!target?.visible || !target.enabled) return;
        target.forceActiveFocus(Qt.TabFocusReason);
    }

    function first() {
        if (!count) return;
        positionViewAtBeginning();
        Qt.callLater(focusCell, 0, 0);
    }

    function restoreLocation() {
        if (!visible) return;
        forceLayout();
        const last = history[history.length - 1];
        if (last && last.route === route) {
            history = history.slice(0, -1);
            contentY = originY + Math.min(last.y, Math.max(0, contentHeight - height));
            if (last.keyboard) Qt.callLater(focusCell, last.line, last.col, last);
        } else {
            if (!detail) history = [];
            positionViewAtBeginning();
        }
    }

    function collection() {
        // A source can return one sleeve for the entire release. Carry it to
        // the player without turning its URL into a local artwork identifier.
        if (!album) return tracks;
        return tracks.map(row => Object.assign({}, row, {
            album: row.album || detail.title || "",
            artworkUrl: row.artworkUrl || detail.artworkUrl || ""
        }));
    }

    function openItem(line, col, item, kind, origin, numbered, offset) {
        if (!sourceId || !item.remoteId) return;
        if (kind === "track") {
            playRequested(item, origin, numbered && canPlay ? collection() : null, offset + col);
            return;
        }
        if (loading && detail || !capabilities.includes("search")) return;
        if (kind === "artist" && typeof store.openUnifiedArtist === "function"
                && store.openUnifiedArtist(item.name || item.title || "",
                    sourceId, item.remoteId || "", item.artworkUrl || "", true)) {
            return;
        }
        const keyboard = origin.showGlyphKeyFocus;
        remember(line, col, keyboard);
        store.openPluginDetail(sourceId, kind, item.remoteId, item.title || item.name || "");
        detailEntered(keyboard);
    }

    function retry() {
        if (detail) store.retryPluginDetail();
        else if (discovery) store.refreshPluginHome(true, false, sourceId);
        else store.searchPlugin(sourceId, store.pluginSearchQuery || store.trimmedQuery,
                                store.pluginSearchKind, store.pluginSearchPage || 0);
    }

    objectName: "pluginBrowser"
    clip: true
    cacheBuffer: 200
    // Recycle whole rows (and their cover surfaces) while scrolling.
    reuseItems: true
    currentIndex: -1
    boundsBehavior: Flickable.StopAtBounds
    model: rows()
    onRouteChanged: Qt.callLater(restoreLocation)
    onCountChanged: if (count && firstOnReply && !detail && submitted) {
        firstOnReply = false;
        Qt.callLater(first);
    }
    // Keep the sleeve pinned only if we were at the top. As the source
    // supplies the full title and actions, the header can outgrow its
    // placeholder. ListView otherwise leaves the first line under the bar.
    property real previousOrigin: 0
    onOriginYChanged: {
        const atTop = Math.abs(contentY - previousOrigin) < 1;
        previousOrigin = originY;
        if (detail && atTop && !moving) contentY = originY;
    }
    onLoadingChanged: if (!loading && !count) Qt.callLater(function () {
        if (browser && !browser.loading && !browser.count) browser.firstOnReply = false;
    })
    onVisibleChanged: if (!visible) {
        history = [];
        firstOnReply = false;
    }
    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

    component Notice: Item {
        id: notice
        required property string label
        required property string action
        signal tap()
        width: browser.width - 8
        height: Math.max(message.implicitHeight, action ? again.height : 0)
        Text {
            id: message
            anchors.left: parent.left
            anchors.right: notice.action ? again.left : parent.right
            anchors.rightMargin: notice.action ? 12 : 0
            anchors.verticalCenter: parent.verticalCenter
            text: notice.label
            color: Theme.textSecondary
            textFormat: Text.PlainText
            font.family: Theme.font
            font.pixelSize: 14
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
        }
        ActionButton {
            id: again
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            objectName: notice.objectName + "-action"
            visible: !!notice.action
            small: true
            text: notice.action
            onClicked: notice.tap()
        }
    }

    header: Column {
        readonly property alias radioAction: radio
        width: browser.width - 8
        spacing: 12
        Item { width: 1; height: 1 }
        Notice {
            objectName: "pluginStale"
            visible: browser.discovery && browser.shelves.length > 0 && !!browser.problem
            label: browser.problem + " " + qsTr("Estás viendo la última selección.")
            action: ""
        }

        Column {
            id: info
            objectName: "pluginDetail"
            visible: !!browser.detail
            width: parent.width
            spacing: 15

            Item {
                id: jacket
                width: parent.width
                readonly property bool slim: width < 525
                readonly property int size: Math.round(Math.min(browser.height < 480 ? 132 : 198, Math.max(74, width * 0.24)))
                readonly property int gap: slim ? 14 : browser.album ? Math.round(size * .23) + 24 : 26
                height: Math.max(size, description.height)
                readonly property real corner: browser.detail?.kind === "artist" ? size / 2 : Theme.radiusMd

                // Pull a little vinyl out of the sleeve on approach. It stays
                // still at rest; loading or hovering never starts playback.
                Rectangle {
                    id: record
                    visible: browser.album && !jacket.slim
                    anchors.verticalCenter: parent.verticalCenter
                    width: jacket.size * .94
                    height: width
                    radius: width / 2
                    color: Theme.dark ? Theme.side : Theme.text
                    border.color: Theme.dark ? Theme.borderStrong : Theme.textSecondary
                    transform: Translate {
                        x: jacket.size * (Theme.motion && (sleeveHover.hovered || playHover.hovered)
                                         ? .28 : .19)
                        Behavior on x { NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutQuart } }
                    }
                    Repeater {
                        model: record.visible ? 6 : 0
                        Rectangle {
                            required property int index
                            anchors.centerIn: parent
                            width: parent.width * (.965 - index * .055)
                            height: width
                            radius: width / 2
                            color: "transparent"
                            border.color: Qt.rgba(1, 1, 1, index === 2 ? .19 : .09)
                        }
                    }
                }
                CoverArt {
                    visible: browser.detail?.kind !== "artist"
                    width: jacket.size
                    height: width
                    anchors.verticalCenter: parent.verticalCenter
                    masked: true
                    radius: jacket.corner
                    title: browser.detail?.title || ""
                    source: browser.store.internetEnabled === false ? "" : browser.detail?.artworkUrl || browser.tracks[0]?.artworkUrl || ""
                    animateReveal: true
                    HoverHandler { id: sleeveHover }
                }
                // Remote-only artist hero portrait: full-bleed circular framing
                // (no PreserveAspectFit horizontal strip on wide banners).
                Item {
                    id: artistHeroArt
                    visible: browser.detail?.kind === "artist"
                    width: jacket.size
                    height: width
                    anchors.verticalCenter: parent.verticalCenter
                    readonly property string artUrl: browser.store.internetEnabled === false ? "" : browser.detail?.artworkUrl || browser.tracks[0]?.artworkUrl || ""
                    readonly property real naturalRatio: heroFg.status === Image.Ready && heroFg.implicitHeight > 0
                        ? heroFg.implicitWidth / heroFg.implicitHeight : 1.0
                    readonly property bool isTallPortrait: naturalRatio < 0.78
                    readonly property bool useEffect: Theme.glassBlur && GraphicsInfo.api !== GraphicsInfo.Software

                    Rectangle {
                        anchors.fill: parent
                        radius: width / 2
                        color: Theme.coverBg
                        border.width: 1
                        border.color: Theme.glassBorder
                        visible: heroFg.status !== Image.Ready
                    }
                    Item {
                        anchors.fill: parent
                        visible: heroFg.status === Image.Ready
                        layer.enabled: artistHeroArt.useEffect
                        layer.effect: MultiEffect {
                            maskEnabled: true
                            maskSource: heroCircleMask
                        }
                        Image {
                            id: heroFg
                            anchors.fill: parent
                            source: artistHeroArt.visible ? artistHeroArt.artUrl : ""
                            fillMode: Image.PreserveAspectCrop
                            verticalAlignment: artistHeroArt.isTallPortrait ? Image.AlignTop : Image.AlignVCenter
                            asynchronous: true
                            sourceSize: Qt.size(Math.max(128, Math.round(artistHeroArt.width * 2)),
                                                Math.max(128, Math.round(artistHeroArt.height * 2)))
                        }
                    }
                    Item {
                        id: heroCircleMask
                        z: -1
                        anchors.fill: parent
                        visible: artistHeroArt.useEffect
                        layer.enabled: artistHeroArt.useEffect
                        Rectangle {
                            anchors.fill: parent
                            radius: width / 2
                            color: "black"
                        }
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: width / 2
                        color: "transparent"
                        border.width: 1
                        border.color: Theme.dark ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(0, 0, 0, 0.08)
                        visible: heroFg.status === Image.Ready
                    }
                }
                Column {
                    id: description
                    x: jacket.size + jacket.gap
                    width: Math.max(1, parent.width - x)
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: jacket.slim ? 4 : 8
                    Text {
                        width: parent.width
                        text: browser.kindTitle
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.weight: 600
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }
                    Text {
                        objectName: "pluginDetailTitle"
                        width: parent.width
                        text: browser.detail?.title || ""
                        textFormat: Text.PlainText
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: Math.min(46, Math.max(23, Math.round(jacket.width * .049)))
                        font.letterSpacing: jacket.slim ? -0.45 : -1.15
                        font.weight: 720
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
                    Text {
                        visible: text.length > 0
                        width: parent.width
                        text: browser.detailInfo
                        textFormat: Text.PlainText
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: jacket.slim ? 12 : 14
                        maximumLineCount: 2
                        wrapMode: Text.Wrap
                        elide: Text.ElideRight
                    }
                    Flow {
                        width: parent.width
                        spacing: 8
                        topPadding: jacket.slim ? 3 : 8
                        ActionButton {
                            id: playAll
                            objectName: "pluginPlayCollection"
                            visible: browser.canPlay && (!browser.artist || browser.artistSection === "songs")
                            enabled: !browser.busy
                            icon: "play"
                            text: browser.album && browser.detail.incomplete
                                ? qsTr("Reproducir pistas disponibles") : qsTr("Reproducir")
                            Accessible.name: browser.album && browser.detail.incomplete
                                ? qsTr("Reproducir pistas disponibles de %1").arg(browser.detail.title)
                                : qsTr("Reproducir %1").arg(browser.detail?.title || "")
                            primary: enabled
                            opacity: enabled ? 1 : .65
                            small: jacket.slim
                            HoverHandler { id: playHover }
                            onClicked: browser.playRequested(browser.tracks[0], playAll, browser.collection(), 0)
                        }
                        ActionButton {
                            objectName: "pluginSaveAlbum"
                            visible: browser.canSaveAlbum
                            enabled: browser.albumDownload?.state !== "running"
                            icon: browser.albumDownload?.state === "done" ? "check" : "download"
                            text: browser.albumDownload?.state === "running" ? qsTr("Guardando…")
                                : browser.albumDownload?.state === "done" ? qsTr("Guardado")
                                : qsTr("Guardar")
                            small: jacket.slim
                            onClicked: browser.store.savePluginAlbum(
                                browser.sourceId, browser.detail.remoteId, browser.detail.title || "")
                        }
                        ActionButton {
                            objectName: "pluginOpenLocalAlbum"
                            visible: !!browser.localEdition
                            text: qsTr("Ver en mi biblioteca")
                            icon: "album"
                            small: true
                            onClicked: if (browser.localEdition) browser.store.openAlbum(browser.localEdition)
                        }
                        ActionButton {
                            objectName: "pluginArtistSave"
                            visible: browser.artist && !!browser.detail.remoteId && !browser.loading && !browser.problem
                                && typeof browser.store.toggleSavedArtist === "function"
                                && typeof browser.store.artistIsSaved === "function"
                            readonly property bool saved: visible && browser.store.artistIsSaved(
                                browser.detail.title, browser.sourceId, browser.detail.remoteId)
                            icon: "heart"
                            text: saved ? qsTr("Guardado") : qsTr("Guardar artista")
                            small: jacket.slim
                            onClicked: browser.store.toggleSavedArtist(
                                browser.detail.title, browser.sourceId, browser.detail.remoteId)
                        }
                        GestureButton {
                            id: artistDislike
                            objectName: "pluginArtistDislike"
                            readonly property bool disliked: visible && browser.store.isArtistDisliked(
                                browser.detail.title, browser.sourceId, browser.detail.remoteId)
                            property string pressedIdentity: ""
                            visible: browser.artist && !!browser.detail.remoteId && !browser.loading && !browser.problem
                                && browser.sourceId === browser.store.pluginSearchPluginId
                                && typeof browser.store.setArtistDisliked === "function"
                                && typeof browser.store.isArtistDisliked === "function"
                            text: qsTr("No me gusta")
                            height: jacket.slim ? 28 : 35
                            horizontalPadding: jacket.slim ? 8 : 12
                            focusPolicy: Qt.NoFocus
                            activeFocusOnTab: false
                            Accessible.name: text
                            Accessible.checkable: true
                            Accessible.checked: disliked
                            Accessible.description: qsTr("Solo afecta a las próximas recomendaciones.")
                            Accessible.onPressAction: changeDislike(browser.artistIdentity)
                            ToolTip.visible: hovered
                            ToolTip.text: disliked ? qsTr("Quitar «No me gusta»") : Accessible.description
                            ToolTip.delay: 420
                            function changeDislike(expected) {
                                if (visible && enabled && expected === browser.artistIdentity)
                                    browser.store.setArtistDisliked(browser.detail.title,
                                        browser.sourceId, browser.detail.remoteId, !disliked);
                            }
                            onPressed: pressedIdentity = browser.artistIdentity
                            onClicked: changeDislike(pressedIdentity)
                            contentItem: Row {
                                spacing: 6
                                AppIcon {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 13; height: width
                                    name: "check"
                                    opacity: artistDislike.disliked ? 1 : 0
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: artistDislike.text
                                    font.family: Theme.font
                                    font.pixelSize: jacket.slim ? 12 : 13
                                    font.weight: 600
                                    color: Theme.text
                                }
                            }
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: artistDislike.disliked ? Theme.accentSoft
                                    : artistDislike.hovered ? Theme.glassCardHover : Theme.glassCard
                                border.width: 1
                                border.color: Theme.glassBorderStrong
                            }
                        }
                        ActionButton {
                            objectName: "pluginDetailLyrics"
                            visible: browser.playingIndex >= 0 && browser.store.pluginLyricsSupported === true
                            icon: "lyrics"
                            text: qsTr("Ver letra")
                            small: jacket.slim
                            onClicked: browser.store.openNowPlayingLyrics()
                        }
                        ActionButton {
                            objectName: "pluginImportPlaylist"
                            visible: browser.detail?.kind === "playlist" && !!browser.detail.remoteId
                                && !browser.loading && !browser.problem && browser.capabilities.includes("import_playlists")
                            text: qsTr("Importar lista")
                            small: true
                            enabled: typeof browser.store.pluginLibraryImportAvailable !== "function"
                                || browser.store.pluginLibraryImportAvailable(browser.sourceId)
                            onClicked: browser.store.importPluginPlaylist(browser.sourceId, browser.detail.remoteId)
                        }
                        ActionButton {
                            id: radio
                            objectName: "pluginRadio"
                            visible: browser.capabilities.includes("search") &&
                                (browser.detail?.kind === "artist" && !!browser.detail.radioId
                                    || browser.detail?.kind === "related" && !!browser.detail.remoteId)
                            icon: "radio"
                            text: qsTr("Radio")
                            small: jacket.slim
                            onClicked: {
                                const artist = browser.detail.kind === "artist";
                                browser.remember(-1, 0, visualFocus);
                                browser.store.openPluginRadio(browser.sourceId, artist ? "artist" : "track",
                                    artist ? browser.detail.radioId : browser.detail.remoteId,
                                    browser.detail.title || "");
                                browser.detailEntered(visualFocus);
                            }
                        }
                    }
                }
            }
            Flow {
                width: parent.width
                spacing: 8
                visible: browser.artist && !browser.loading && !browser.problem
                ActionButton {
                    objectName: "pluginArtistSongs"
                    text: qsTr("Canciones")
                    primary: browser.artistSection === "songs"
                    small: true
                    onClicked: browser.artistSection = "songs"
                }
                ActionButton {
                    objectName: "pluginArtistAlbums"
                    text: browser.detail?.albums?.length > 0
                        ? qsTr("Álbumes · %1").arg(browser.detail.albums.length) : qsTr("Álbumes")
                    primary: browser.artistSection === "albums"
                    small: true
                    onClicked: browser.artistSection = "albums"
                }
            }
            Text {
                width: parent.width
                visible: browser.artist && !browser.loading && !browser.problem
                    && (browser.artistSection === "albums" ? !browser.detail?.albums?.length
                        : !browser.tracks.length && !browser.artistPage.loading && !browser.artistPage.failed)
                text: browser.artistSection === "albums" ? qsTr("La fuente no devolvió álbumes de este artista.")
                    : qsTr("La fuente no devolvió canciones de este artista.")
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
            Text {
                width: Math.min(parent.width, 710)
                visible: !!text
                text: browser.detail?.description || ""
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 14
                wrapMode: Text.Wrap
                lineHeight: 1.32
            }
            Text {
                width: parent.width
                visible: browser.detail?.incomplete === true
                text: browser.album ? qsTr("La fuente solo devolvió parte del álbum.")
                                    : qsTr("El plugin solo devolvió una parte de la lista.")
                color: Theme.warning
                font.family: Theme.font
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
        }
    }

    delegate: Column {
        id: line
        required property int index
        required property var modelData
        width: browser.width - 8
        spacing: modelData.tiles ? 10 : 0
        function actionAt(slot) { return cells.itemAt(slot)?.action; }

        Item {
            visible: !!line.modelData.heading
            width: parent.width
            height: (line.index > 0 ? 17 : 4) + labels.height + 4
            Column {
                id: labels
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 4
                width: parent.width
                spacing: 2
                Text {
                    width: parent.width
                    text: line.modelData.heading
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 20
                    font.weight: 670
                    font.letterSpacing: -0.36
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    visible: !!text
                    text: line.modelData.sub
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }
        }
        Row {
            width: parent.width
            spacing: 12
            Repeater {
                id: cells
                model: line.modelData.cells
                PluginEntry {
                    id: cell
                    required property int index
                    required property var modelData
                    store: browser.store
                    sourceId: browser.sourceId
                    objectName: "pluginEntry-" + line.index + "-" + index
                    width: tile ? Math.floor((line.width - 12 * (browser.columns - 1)) / browser.columns) : line.width
                    media: modelData
                    kind: line.modelData.kind || media.kind || "track"
                    tile: line.modelData.tiles
                    albumTrack: numbered && browser.album
                    badge: browser.album && kind === "track"
                        && typeof browser.store.localMatchForRemote === "function"
                        && browser.store.localMatchForRemote(browser.sourceId, media) ? qsTr("En este dispositivo") : ""
                    replaceQueueOnPlay: browser.canPlay && line?.modelData?.numbered === true
                    capabilities: browser.capabilities
                    busy: browser.busy
                    number: line.modelData.numbered ? line.modelData.start + index + 1 : 0
                    current: number > 0 ? browser.playingIndex === number - 1
                        : kind === "track" && browser.playingRef?.pluginId === browser.sourceId
                            && browser.playingRef.remoteId === media.remoteId
                    onActivated: (item, mediaKind, origin) => browser.openItem(line.index, index, item,
                        mediaKind, origin, line.modelData.numbered, line.modelData.start)
                    onDownload: item => browser.store.downloadPluginTrack(browser.sourceId, item)
                    onReceivedFocus: browser.positionViewAtIndex(line.index, ListView.Contain)
                }
            }
        }
        Rectangle { visible: !line.modelData.tiles; width: parent.width; height: 1; color: Theme.border }
        Item { visible: line.modelData.tiles; width: 1; height: 1 }
    }

    footer: Column {
        width: browser.width - 8
        spacing: 12
        Item { width: 1; height: 5 }
        Notice {
            objectName: "pluginFeedback"
            visible: browser.loading || (browser.count === 0 && !browser.artist) || !!browser.problem && !browser.discovery
            label: {
                if (browser.loading) return browser.detail ? qsTr("Abriendo…") : qsTr("Cargando…");
                if (browser.problem) return browser.problem;
                if (browser.detail) return qsTr("No hay contenido disponible en esta ficha.");
                if (browser.discovery) return qsTr("Este plugin aún no ha publicado selecciones.");
                if (!browser.store.trimmedQuery) return qsTr("Escribe un título o un artista para buscar aquí.");
                return browser.typing ? qsTr("Pulsa Intro para consultar el plugin.") : qsTr("No hay coincidencias en este plugin.");
            }
            action: browser.loading || browser.discovery ? "" : browser.problem ? qsTr("Reintentar")
                : browser.discovery ? qsTr("Actualizar") : ""
            onTap: browser.retry()
        }
        ActionButton {
            objectName: "pluginArtistTrackNext"
            visible: browser.artist && browser.artistSection === "songs" && !!browser.artistProvider
                && (browser.artistPage.loading || browser.artistPage.failed
                    || Number.isInteger(browser.artistPage.next))
            enabled: !browser.artistPage.loading
            text: browser.artistPage.loading ? qsTr("Cargando canciones…")
                : browser.artistPage.failed ? qsTr("Reintentar canciones") : qsTr("Cargar más canciones")
            small: true
            onClicked: artistPages.more(browser.artistProvider)
        }
        ActionButton {
            objectName: "pluginNextPage"
            visible: !browser.detail && browser.submitted && !browser.loading && !browser.problem
                && browser.store.pluginSearchNextPage > 0
            small: true
            text: qsTr("Ver más resultados")
            onClicked: browser.store.loadMorePluginSearch()
        }
        Item { width: 1; height: 12 }
    }
}
