pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import Ciacco.Desktop

Item {
    id: root
    objectName: "artistsView"
    clip: true
    required property var store
    property string providerFilter: ""
    property string detailTab: "library"
    property var onlineContext: null
    property int onlineVisibleCount: 5
    signal findOnline(string name)
    signal openArtistSource(var row)

    // All identity decisions belong to ciacco-core. The view owns only the
    // lifetime of the selection; candidate names are never authorization.
    readonly property var availableArtistSources: providerFilter === "local" ? []
        : (store.eligibleArtistSources || [])
    readonly property bool activeSelection: visible && !!artist && store.section === "artists" && !store.searchOpen
    readonly property string hybridKey: !activeSelection ? "" : JSON.stringify([
        artist, store.internetEnabled, providerFilter, store.artistSourceRevision,
        availableArtistSources.map(s => [s.id, store.pluginAuthStates?.[s.id]?.state || "",
            store.pluginAuthStates?.[s.id]?.authenticated === true]),
        songs.main.concat(songs.guest).map(t => [t.id,t.title,t.albumTitle,t.artists,t.albumArtists]),
        store.library?.savedPluginTracks || {}
    ])
    property int viewGeneration: 0
    function retryHybridSources() {
        if (typeof store?.beginArtistSources !== "function") return;
        viewGeneration = store.beginArtistSources(activeSelection ? artist : "");
        onlineVisibleCount = 5;
        if (hybridDebounce && activeSelection) hybridDebounce.restart();
    }
    onHybridKeyChanged: retryHybridSources()
    Component.onCompleted: {
        retryHybridSources();
        Qt.callLater(consumePendingArtistPrime);
    }
    Component.onDestruction: {
        if (store && viewGeneration === store.artistSourceGeneration
                && typeof store.beginArtistSources === "function") store.beginArtistSources("");
    }
    Timer {
        id: hybridDebounce
        interval: 120
        onTriggered: {
            if (root.activeSelection && root.viewGeneration === root.store.artistSourceGeneration)
                root.store.loadArtistSources(root.availableArtistSources.map(s => s.id));
        }
    }
    readonly property var onlineSources: {
        if (!activeSelection || viewGeneration !== store.artistSourceGeneration
                || store.artistSourceName !== artist) return [];
        const rows = [];
        for (const source of availableArtistSources) {
            const result = store.artistSourceCatalogs?.["@" + source.id];
            if (!result?.detail || !result.remoteArtistId
                    || result.detail.artist?.remoteId !== result.remoteArtistId) continue;
            rows.push({ providerId: source.id, providerLabel: source.name || source.id, source,
                media: Object.assign({kind:"artist"}, result.detail.artist), catalog: result });
        }
        return rows;
    }
    readonly property bool hasCatalogTab: onlineSources.length > 0
        || (store.internetEnabled !== false && availableArtistSources.length > 0)
    onHasCatalogTabChanged: if (!hasCatalogTab && detailTab !== "library") detailTab = "library"
    readonly property bool checkingArtistSources: activeSelection && (hybridDebounce.running
        || Object.keys(store.artistSourcePending || {}).length > 0)
    readonly property bool unverifiedArtistSources: activeSelection && !checkingArtistSources
        && store.internetEnabled && availableArtistSources.some(s => !store.artistSourceCatalogs?.["@" + s.id]?.detail)
    ArtistTrackPages {
        id: onlinePages
        generation: root.viewGeneration
        autoFirstPage: false
        availableSlots: root.store.artistSourceQueue?.length ? 0
            : 2 - Object.keys(root.store.artistSourcePending || {}).length
        providers: root.store.internetEnabled ? root.onlineSources : []
    }
    function verifiedArtistDetail(provider) {
        return provider.catalog?.detail || {};
    }
    readonly property var onlineSongs: {
        const rows = [], seen = new Set();
        const localIds = new Set(songs.main.concat(songs.guest).map(track => track.id));
        for (const provider of onlineSources) {
            const add = media => {
                if (!media?.remoteId) return;
                const key = JSON.stringify([provider.providerId, media.remoteId]);
                if (seen.has(key)) return;
                seen.add(key);
                const mapped = provider.catalog.localTrackIds?.[media.remoteId];
                if (mapped && localIds.has(mapped)) return;
                const local = typeof store.downloadedPluginTrack === "function"
                    ? store.downloadedPluginTrack(provider.providerId, media.remoteId) : null;
                if (local && credited(local.artists, artist.toLowerCase())) return;
                rows.push({ provider, media: Object.assign({}, media, { kind: "track" }) });
            };
            for (const media of (verifiedArtistDetail(provider).tracks || [])) add(media);
            for (const media of (onlinePages.record(provider).tracks || [])) add(media);
        }
        return rows;
    }
    readonly property string verifiedArtistArtwork: {
        if (!store.internetEnabled) return "";
        for (const provider of onlineSources) {
            const artwork = verifiedArtistDetail(provider).artworkUrl || provider.media?.artworkUrl || "";
            if (/^https?:\/\//i.test(artwork)) return artwork;
        }
        return "";
    }
    readonly property var recentOnlineAlbums: onlineAlbums.filter(row => Number(row.media.year) > 0)
        .sort((left, right) => Number(right.media.year) - Number(left.media.year))
    property bool sortOnlineAlbumsByYear: false
    readonly property var onlineAlbums: {
        const rows = [], seen = new Set();
        for (const provider of onlineSources) {
            for (const album of (verifiedArtistDetail(provider).albums || [])) {
                if (!album?.remoteId) continue;
                const key = JSON.stringify([provider.providerId, album.remoteId]);
                if (seen.has(key)) continue;
                seen.add(key);
                rows.push({ providerId: provider.providerId, providerLabel: provider.providerLabel,
                    source: provider.source, media: Object.assign({}, album, { kind: "album" }) });
            }
        }
        return rows;
    }
    readonly property var onlinePlaylists: {
        const rows = [], seen = new Set();
        for (const provider of onlineSources) {
            for (const playlist of (verifiedArtistDetail(provider).playlists || [])) {
                if (!playlist?.remoteId) continue;
                const key = JSON.stringify([provider.providerId, playlist.remoteId]);
                if (seen.has(key)) continue;
                seen.add(key);
                rows.push({ providerId: provider.providerId, providerLabel: provider.providerLabel,
                    source: provider.source, media: Object.assign({}, playlist, { kind: "playlist" }) });
            }
        }
        return rows;
    }
    readonly property var onlineSimilarArtists: {
        const rows = [], seen = new Set();
        for (const provider of onlineSources) {
            for (const similar of (verifiedArtistDetail(provider).similarArtists || [])) {
                if (!similar?.remoteId || !similar?.name) continue;
                const key = JSON.stringify([provider.providerId, similar.remoteId]);
                if (seen.has(key)) continue;
                seen.add(key);
                rows.push({ providerId: provider.providerId, providerLabel: provider.providerLabel,
                    source: provider.source, media: Object.assign({}, similar, { kind: "artist" }) });
            }
        }
        return rows;
    }
    readonly property string heroSubscriberLabel: {
        for (const provider of onlineSources) {
            const count = Number(provider.media.subscriberCount || 0);
            if (count >= 1000000) return qsTr("%1 M suscriptores").arg((count / 1000000).toFixed(1).replace(/\.0$/, ""));
            if (count >= 1000) return qsTr("%1 mil suscriptores").arg((count / 1000).toFixed(1).replace(/\.0$/, ""));
            if (count > 0) return qsTr("%1 suscriptores").arg(count);
        }
        return "";
    }
    readonly property string onlineProviderTitle: {
        const labels = [];
        for (const source of onlineSources) {
            const label = String(source.providerLabel || source.providerId || "").trim();
            if (label && !labels.includes(label)) labels.push(label);
        }
        return labels.length === 1 ? labels[0] : "";
    }
    readonly property string discoverProviderTitle: {
        if (availableArtistSources.length !== 1) return "";
        return String(availableArtistSources[0].name || availableArtistSources[0].id || "").trim();
    }
    readonly property string savedFilter: ":saved-artists"
    readonly property string hiddenFilter: ":hidden-artists"
    readonly property var savedEntries: typeof store.savedArtistEntries === "function"
        ? store.savedArtistEntries() : []
    readonly property var hiddenEntries: {
        if (typeof store.isArtistHidden !== "function") return [];
        return Array.from(store.artists || [])
            .filter(a => store.isArtistHidden(a.name))
            .map(a => Object.assign({}, a, { local: true, hidden: true }));
    }
    readonly property bool savedOnly: providerFilter === savedFilter
    readonly property bool hiddenOnly: providerFilter === hiddenFilter
    readonly property bool showSavedToggle: savedEntries.length > 0 || savedOnly
    readonly property bool showHiddenToggle: hiddenEntries.length > 0 || hiddenOnly
    readonly property var artistEntries: {
        if (savedOnly) return savedEntries;
        if (hiddenOnly) return hiddenEntries;
        const local = (store.artists || []).filter(a =>
            typeof store.isArtistHidden !== "function" || !store.isArtistHidden(a.name));
        // A bookmark is an exact (source, ID) reference, not a second spelling
        // of a local credit. Open it through the verified identity route.
        return local.map(a => Object.assign({}, a, {local:true})).concat(savedEntries.filter(row => row.local === false));
    }
    onShowSavedToggleChanged: if (!showSavedToggle && savedOnly) providerFilter = ""
    onShowHiddenToggleChanged: if (!showHiddenToggle && hiddenOnly) providerFilter = ""
    function collectionEntryMeta(entry) {
        if (!entry) return "";
        if (entry.local === false) return entry._metaLabel || "";
        const count = Number(entry.trackCount || 0);
        return count === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(count);
    }

    readonly property string artist: {
        const selected = String(store.selectedArtist || "").trim();
        if (!selected) return "";
        const exact = selected.toLowerCase();
        const hitExact = store.artists.find(a => a.name.toLowerCase() === exact);
        if (hitExact) return hitExact.name;
        return "";
    }
    readonly property var info: artist ? store.artistInfoFor(artist) : null
    property bool bioExpanded: false
    readonly property var reading: {
        if (!artist) return null;
        // Reuse the editorial profile's provenance checks, never a name-only record.
        const footer = detailPane?.item?.footerItem;
        if (footer?.editorialArtist === artist && footer.verifiedBiography)
            return { body: footer.verifiedBiography, title: qsTr("Biografía"), credit: "Wikipedia · CC BY-SA 4.0" };
        for (const provider of onlineSources) {
            const detail = verifiedArtistDetail(provider);
            const body = String(detail.description || provider.media?.description || "").trim();
            if (body) return { body, title: qsTr("Descripción de la fuente"), credit: provider.providerLabel };
        }
        return null;
    }
    readonly property string heroBioSummary: (reading?.body || "").replace(/\r\n?/g, "\n")
    onHeroBioSummaryChanged: bioExpanded = false
    // Use indexed credits, not Artist.artworkId (which is not a portrait).
    // Build once per library snapshot; delegates only look up their name.
    readonly property var libraryCovers: {
        const covers = new Map();
        const albumArt = new Map();
        const guestCovers = new Map();
        function add(target, names, path) {
            for (const name of names || []) {
                const key = name.toLowerCase();
                if (!target.has(key)) target.set(key, path);
            }
        }
        for (const album of store.albums) {
            if (!album.artworkId) continue;
            if (album.albumKey) albumArt.set(album.albumKey, album.artworkId);
            add(covers, primaryAlbumCredits(album), album.artworkId);
        }
        for (const track of store.tracks) {
            const path = track.artworkId || albumArt.get(track.albumKey);
            if (!path) continue;
            add(covers, track.albumArtists, path);
            add(covers, track.artists?.slice(0, 1), path);
            add(guestCovers, track.artists?.slice(1), path);
        }
        for (const [key, path] of guestCovers)
            if (!covers.has(key)) covers.set(key, path);
        return covers;
    }
    readonly property var providerPortraits: {
        const portraits = new Map();
        if (!visible || typeof store.pluginHomeFor !== "function") return portraits;
        for (const source of (store.librarySources || [])) {
            for (const shelf of (store.pluginHomeFor(source.id)?.feed?.shelves || [])) {
                for (const item of (shelf.items || [])) {
                    if (item.kind === "artist" && item.remoteId && item.artworkUrl)
                        portraits.set(JSON.stringify([source.id, String(item.remoteId)]), item.artworkUrl);
                }
            }
        }
        return portraits;
    }
    function providerPortrait(entry) {
        if (entry?.local !== false || !entry.source?.id || !entry.remoteId || !entry.artworkUrl) return "";
        // Home shelves can remain in memory after disconnecting. A saved artist
        // must not start an HTTP image request when its delegate is created offline.
        if (!store.internetEnabled && !/^(?:[a-z]:[\\/]|file:\/{3}[a-z]:\/|\/(?![\/\\]))/i.test(entry.artworkUrl)) return "";
        const original = providerPortraits.get(JSON.stringify([entry.source.id, String(entry.remoteId)]));
        // Name matches in the unified catalog can carry artwork from another provider.
        return original === entry.artworkUrl ? original : "";
    }
    readonly property bool loading: !!artist && (store.artistInfoLoading || "").toLowerCase() === artist.toLowerCase()
    readonly property color accent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color ink: Theme.accentInk
    property string albumKey: ""
    readonly property var albumGroups: {
        const main = [], guest = [];
        if (artist) {
            const key = artist.toLowerCase();
            for (const album of store.albums) {
                const owns = credited(primaryAlbumCredits(album), key);
                const appears = credited(album.artists, key);
                if (owns) main.push(album);
                else if (appears) guest.push(album);
            }
        }
        return {main, guest};
    }
    function albumForKey(key) {
        if (!key) return null;
        return albumGroups.main.find(a => a.albumKey === key)
            || albumGroups.guest.find(a => a.albumKey === key) || null;
    }
    readonly property var filteredAlbum: albumForKey(albumKey)
    onAlbumGroupsChanged: if (albumKey && !albumForKey(albumKey)) albumKey = ""

    function credited(names, key) {
        return !!names?.some(name => name.toLowerCase() === key);
    }

    function primaryAlbumCredits(album) {
        // A combined track-artist list is not a statement of album ownership.
        if (album.albumArtists?.length) return album.albumArtists;
        return album.artists?.length === 1 ? album.artists : [];
    }

    // Same numeric, accent-insensitive collation as the album browser. QV4's
    // localeCompare lacks the numeric and sensitivity options used in WebView.
    readonly property bool spanishCollation: Qt.locale().name.startsWith("es")
    function sortKey(text) {
        let key = String(text || "").toLocaleLowerCase().normalize("NFD");
        if (spanishCollation) key = key.replace(/n\u0303/g, "ñ");
        return key.replace(/[\u0300-\u036f]/g, "").replace(/\d+/g, run => {
            const digits = run.replace(/^0+(?=\d)/, "");
            return String(digits.length).padStart(10, "0") + digits;
        });
    }

    // Album and song credits are different. A lead on a guest album is
    // still one of the artist's own songs, as is a song on their record.
    readonly property var songs: {
        const main = [], guest = [], rows = [];
        if (!artist) return {main, guest, rows};
        const key = artist.toLowerCase();
        const source = filteredAlbum ? store.albumTracks(filteredAlbum.albumKey) : store.tracks;
        const available = source.filter(t => credited(t.artists, key) || credited(t.albumArtists, key));
        const tracks = filteredAlbum ? available : available.map((t, index) => ({
            t, index, album: sortKey(t.albumTitle), title: sortKey(t.title)
        })).sort((a, b) => (a.album < b.album ? -1 : a.album > b.album ? 1 : 0)
            || (a.t.discNumber || 0) - (b.t.discNumber || 0)
            || (a.t.trackNumber || 0) - (b.t.trackNumber || 0)
            || (a.title < b.title ? -1 : a.title > b.title ? 1 : 0) || a.index - b.index).map(row => row.t);
        for (const t of tracks) {
            const lead = credited(t.albumArtists, key) || t.artists?.[0]?.toLowerCase() === key;
            (lead ? main : guest).push(t);
        }
        for (const list of [main, guest]) {
            if (!list.length) continue;
            rows.push({list, featured: list === guest});
            list.forEach((track, position) => rows.push({list, track, position}));
        }
        return {main, guest, rows};
    }
    readonly property var primary: songs.main.length ? songs.main : songs.guest
    readonly property int libraryAlbumCount: store.albums ? store.albums.length : 0
    readonly property int libraryTrackCount: store.tracks ? store.tracks.length : 0
    readonly property string librarySummary: albumCount(libraryAlbumCount) + "  ·  " + songCount(libraryTrackCount)
    readonly property string collectionCountLabel: {
        const n = artistEntries.length;
        return n === 1 ? qsTr("1 artista") : qsTr("%1 artistas").arg(n);
    }
    readonly property int albums: artist ? albumGroups.main.length : libraryAlbumCount
    readonly property int tracks: artist ? songs.main.length : libraryTrackCount
    readonly property string summary: {
        if (!artist) return librarySummary;
        const parts = [];
        if (albums) parts.push(albumCount(albums));
        if (tracks) parts.push(songCount(tracks));
        if (songs.guest.length) parts.push(songs.guest.length === 1 ? qsTr("1 participación")
            : qsTr("%1 participaciones").arg(songs.guest.length));
        if (heroSubscriberLabel) parts.push(heroSubscriberLabel);
        return parts.join("  ·  ");
    }
    function albumCount(n) { return n + (n === 1 ? qsTr(" álbum") : qsTr(" álbumes")); }
    function songCount(n) { return n + (n === 1 ? qsTr(" canción") : qsTr(" canciones")); }

    function choose(name) {
        albumKey = "";
        if (name) store.openArtist(name);
        else store.selectedArtist = "";
    }

    function playArtist(name) {
        const key = name.toLowerCase();
        const list = store.tracks.filter(t => credited(t.artists, key) || credited(t.albumArtists, key));
        if (list.length) store.playTracksList(list, 0);
    }

    function scrollDetailToSection(section) {
        const details = detailPane.item;
        if (!details) return;
        if (section === "library") {
            details.positionViewAtBeginning();
            return;
        }
        details.positionViewAtEnd();
        details.forceLayout();
        if (!details.footerItem) return;
        const y = section === "notes"
            ? details.footerItem.notesY()
            : details.footerItem.onlineY(section);
        details.contentY = Math.max(details.originY,
            Math.min(details.originY + Math.max(0, details.contentHeight - details.height), y));
    }
    function consumePendingArtistPrime() {
        const pendingTab = store.pendingArtistTab;
        if (pendingTab) {
            detailTab = pendingTab === "artist" ? "artist" : "library";
            store.pendingArtistTab = "";
            if (pendingTab === "artist") {
                Qt.callLater(() => {
                    if (root && typeof root.scrollDetailToSection === "function")
                        root.scrollDetailToSection("albums");
                });
            }
        }
    }

    onArtistChanged: {
        bioExpanded = false;
        detailTab = store.pendingArtistTab === "artist" ? "artist" : "library";
        sortOnlineAlbumsByYear = false;
        albumKey = "";
        detailPane.item?.positionViewAtBeginning();
        schedulePortraitWindow();
        Qt.callLater(consumePendingArtistPrime);
    }

    // The visible grid or the selected local artist owns the single window.
    readonly property bool mayPrefetchPortraits: visible && store.section === "artists"
        && store.internetEnabled === true && store.settings?.downloadArtistInformation === true
        && typeof store.prefetchArtistPhotos === "function"
    property string photoWindow: ""
    function schedulePortraitWindow() {
        if (mayPrefetchPortraits && portraitTimer) portraitTimer.restart();
        else if (photoWindow) {
            photoWindow = "";
            store.prefetchArtistPhotos([]);
        }
    }
    onMayPrefetchPortraitsChanged: schedulePortraitWindow()
    onArtistEntriesChanged: schedulePortraitWindow()
    Timer {
        id: portraitTimer
        interval: 180
        onTriggered: {
            if (!root.mayPrefetchPortraits) return;
            const names = root.artist ? [root.artist] : (overviewPane.item?.visibleArtistNames() || []);
            const key = JSON.stringify(names);
            if (root.photoWindow !== key && (names.length || root.photoWindow)) {
                root.photoWindow = key;
                root.store.prefetchArtistPhotos(names);
            }
        }
    }

    function toggleAlbum(key) {
        const details = detailPane.item;
        if (!details) return;
        // Changing the number of rows resets a ListView. Leave the visible
        // sleeve under the pointer, as in the WebView's shared detail scroller.
        const offset = details.contentY - details.originY;
        albumKey = albumKey === key ? "" : key;
        details.headerItem.forceLayout();
        details.forceLayout();
        const end = details.contentHeight - details.height + details.bottomMargin;
        details.contentY = details.originY + Math.max(0, Math.min(offset, end));
    }

    component LabelText: Text {
        color: Theme.text
        font.family: Theme.font
        textFormat: Text.PlainText
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    // v4 staggers the four lines by 40 ms; reduced motion draws the final state.
    component Rise: Translate {
        id: enter
        required property int delay
        property real progress: 1
        readonly property bool enabled: Theme.motion
        onEnabledChanged: if (!enabled && animation) start()
        y: 8 * (1 - progress)
        property SequentialAnimation animation: SequentialAnimation {
            PauseAnimation { duration: enter.delay }
            NumberAnimation {
                target: enter; property: "progress"
                to: 1; duration: 400; easing.type: Easing.OutQuart
            }
        }
        function start() {
            animation.stop();
            progress = enabled ? 0 : 1;
            if (enabled) animation.start();
        }
    }

    component ArtistButton: GestureButton {
        id: artistBtn
        property bool pointerFocus: false
        hoverEnabled: true
        padding: 0; horizontalPadding: 0
        focusPolicy: Qt.StrongFocus
        Accessible.name: text
        onPressed: pointerFocus = true
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && !artistBtn.pointerFocus && event.modifiers === Qt.NoModifier)
                event.accepted = true;
        }
        Keys.onReturnPressed: { pointerFocus = false; clicked(); }
        Keys.onEnterPressed: { pointerFocus = false; clicked(); }
    }

    component FilterButton: ArtistButton {
        id: filterButton
        height: 34
        width: label.implicitWidth + 28
        contentItem: LabelText {
            id: label
            text: filterButton.text; font.pixelSize: 13; font.weight: Font.DemiBold
            horizontalAlignment: Text.AlignHCenter; color: root.ink
        }
        background: Rectangle {
            radius: height / 2
            color: filterButton.hovered ? Theme.accentGlow : Theme.accentSoft
            border.width: (!filterButton.pointerFocus && filterButton.visualFocus) ? 2 : 1
            border.color: (!filterButton.pointerFocus && filterButton.visualFocus) ? Theme.focusRing : Theme.accentGlow
        }
    }

    component HeroAction: ArtistButton {
        id: control
        property bool main: false
        property bool quiet: false
        required property string glyph
        height: 44
        width: quiet ? Math.max(height, caption.implicitWidth + (glyph ? 46 : 28))
                     : Math.max(main ? 148 : 132, caption.implicitWidth + 68)
        textCue: false
        transform: Translate {
            y: control.down ? 1 : (control.hovered && Theme.motion ? -1.5 : 0)
            Behavior on y {
                NumberAnimation { duration: Theme.motion ? 170 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.25 }
            }
        }
        contentItem: Item {
            scale: 1 - 0.04 * control.gesture.press
            Row {
                anchors.centerIn: parent; spacing: 8
                AppIcon {
                    visible: !!control.glyph
                    name: control.glyph
                    gesture: control.gesture
                    width: control.main ? 17 : 16; height: width
                    anchors.verticalCenter: parent.verticalCenter
                    filled: control.main; color: caption.color
                }
                LabelText {
                    id: caption
                    visible: !!control.text
                    text: control.text; font.pixelSize: control.quiet ? 13 : 14
                    font.weight: control.quiet ? Font.DemiBold : Font.Bold
                    color: control.main ? Theme.readableInk(root.accent) : Theme.text
                }
            }
        }
        background: Rectangle {
            radius: height / 2
            color: control.main ? (control.hovered ? Qt.lighter(root.accent, 1.07) : root.accent)
                : control.quiet
                    ? (control.hovered ? Theme.glassCardHover : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, Theme.dark ? 0.06 : 0.04))
                    : (control.hovered ? Theme.glassCardHover : Theme.glassCard)
            border.color: (!control.pointerFocus && control.visualFocus) ? Theme.focusRing
                : control.main ? "transparent"
                : control.quiet ? Theme.glassBorder : Theme.glassBorderStrong
            border.width: (!control.pointerFocus && control.visualFocus) ? 2 : (control.main ? 0 : 1)
        }
    }

    Keys.onEscapePressed: event => {
        if (root.artist) {
            root.choose("");
            event.accepted = true;
        }
    }

    // Keep the visible virtualized overview alive while the detail shows
    // songs. Replacing the overview's model destroyed ready image delegates
    // and flashed the initials on every return.
    Loader {
        id: overviewPane
        anchors.left: parent.left; anchors.right: parent.right
        height: parent.height
        clip: true
        property bool visited: false
        active: visible || visited
        visible: !root.artist
        enabled: visible
        onLoaded: visited = true
        sourceComponent: ArtistPane { browsing: true }
    }

    // Full-width artist detail without a side artist-list rail.
    Loader {
        id: detailPane
        anchors.left: parent.left
        anchors.right: parent.right
        height: parent.height
        clip: true
        active: !!root.artist
        visible: active
        enabled: visible
        sourceComponent: ArtistPane { browsing: false }
    }

    component ArtistPane: ListView {
        id: details
        objectName: "artistDetails"
        required property bool browsing
        readonly property string displayArtist: browsing ? "" : root.artist
        WheelFlow { view: details }
        cacheBuffer: browsing ? 0 : 320
        reuseItems: true
        readonly property bool stacked: width <= 560
        readonly property real sideInset: browsing ? (width <= 560 ? 20 : Theme.pagePadding) : 18
        readonly property real tileGap: browsing ? (width <= 560 ? 16 : 22) : 14
        readonly property int columns: Math.max(browsing ? 2 : 1, Math.floor((width - sideInset * 2 + tileGap) / ((browsing ? 136 : 124) + tileGap)))
        readonly property real cardWidth: Math.max(1, (width - sideInset * 2 - tileGap * (columns - 1)) / columns)
        readonly property int gridRows: Math.ceil(root.artistEntries.length / columns)
        model: browsing ? gridRows : root.songs.rows.length
        keyNavigationEnabled: false
        // A list normally pins the first song when its header grows. An artist
        // switch should reveal the portrait, without resetting a scrolled list.
        property bool showingHero: true
        onContentYChanged: {
            if (browsing && visible) root.schedulePortraitWindow();
            if (headerItem && headerItem.height === headerItem.lastHeight)
                showingHero = atYBeginning;
        }
        // Inspect the instantiated rows, never the full library. Remote tiles have
        // provider-scoped IDs and must not be matched to local names.
        function visibleArtistNames() {
            const rows = [];
            for (const child of contentItem.children) {
                if (!child.portraitRow || !child.visible || child.height <= 0) continue;
                const y = child.y - contentY;
                if (y < height && y + child.height > 0) rows.push(child);
            }
            const names = [], seen = new Set();
            for (const row of rows.sort((a, b) => a.index - b.index)) {
                for (let col = 0; col < columns && names.length < 20; ++col) {
                    const entry = root.artistEntries[row.offset + col];
                    const key = entry?.name?.trim().toLowerCase();
                    if (!key || entry.local === false || seen.has(key)) continue;
                    names.push(entry.name);
                    seen.add(key);
                }
                if (names.length >= 20) break;
            }
            return names;
        }
        onWidthChanged: if (browsing && visible) root.schedulePortraitWindow()
        onHeightChanged: if (browsing && visible) root.schedulePortraitWindow()
        Component.onCompleted: if (browsing) root.schedulePortraitWindow()
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        bottomMargin: 24
        ScrollBar.vertical: ScrollBar {}

        header: Column {
            width: details.width
            property real lastHeight: 0
            onHeightChanged: {
                if (lastHeight > 0 && details.showingHero) details.contentY = details.originY;
                lastHeight = height;
            }

            // Single-canvas collection header when browsing all artists.
            Item {
                id: overviewHeader
                objectName: "artistOverviewHeader"
                visible: details.browsing
                width: parent.width
                readonly property real inset: details.sideInset
                readonly property real topPad: Math.max(18, 44 - Theme.titlebarHeight * 0.5)
                height: visible ? overviewContent.height + topPad + 22 : 0

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    height: parent.height + 84
                    Accessible.ignored: true
                    gradient: Gradient {
                        GradientStop { position: 0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, Theme.light ? 0.09 : 0.12) }
                        GradientStop { position: 1; color: "transparent" }
                    }
                }

                Column {
                    id: overviewContent
                    x: overviewHeader.inset
                    y: overviewHeader.topPad
                    width: Math.max(1, overviewHeader.width - overviewHeader.inset * 2)
                    spacing: 8

                    Row {
                        spacing: 8
                        LabelText {
                            text: qsTr("Tu música").toUpperCase()
                            height: 16; font.pixelSize: 10; font.weight: Font.Bold
                            font.letterSpacing: 1.8; color: root.ink
                        }
                        LabelText {
                            text: "02"; height: 16
                            font.pixelSize: 12; font.family: Theme.editorial; font.italic: true
                            color: root.ink
                        }
                    }

                    Item {
                        width: parent.width
                        height: Math.max(overviewTitleRow.implicitHeight, savedTabs.visible ? savedTabs.implicitHeight : 0)

                        Row {
                            id: overviewTitleRow
                            anchors.left: parent.left
                            anchors.right: savedTabs.visible ? savedTabs.left : parent.right
                            anchors.rightMargin: savedTabs.visible ? 14 : 0
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 12

                            LabelText {
                                id: overviewTitle
                                objectName: "artistOverviewTitle"
                                text: root.savedOnly ? qsTr("Artistas guardados")
                                    : root.hiddenOnly ? qsTr("Artistas ocultos")
                                    : qsTr("Artistas")
                                font.family: Theme.display
                                font.pixelSize: details.stacked ? 28 : 34
                                font.bold: true
                                font.letterSpacing: -0.8
                                width: Math.min(implicitWidth, Math.max(1, parent.width))
                            }
                            Rectangle {
                                visible: overviewTitle.width + countPillText.implicitWidth + 30 <= parent.width
                                anchors.verticalCenter: overviewTitle.verticalCenter
                                width: countPillText.implicitWidth + 18
                                height: 24
                                radius: 12
                                color: Theme.glassCard
                                border.width: 1
                                border.color: Theme.glassBorder
                                LabelText {
                                    id: countPillText
                                    anchors.centerIn: parent
                                    text: root.collectionCountLabel
                                    font.family: Theme.font; font.pixelSize: 12; font.weight: Font.Medium
                                    font.features: { "tnum": 1 }
                                    color: Theme.textSecondary
                                }
                            }
                        }

                        Row {
                            id: savedTabs
                            objectName: "artistSavedTabs"
                            visible: root.showSavedToggle || root.showHiddenToggle
                                || (root.availableArtistSources.length > 0 && typeof root.store.openSearch === "function")
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6

                            Repeater {
                                model: {
                                    if (!root.showSavedToggle && !root.showHiddenToggle) return [];
                                    const tabs = [{ id: "", name: qsTr("Todos"), obj: "artistProvider-all" }];
                                    if (root.showSavedToggle)
                                        tabs.push({ id: root.savedFilter, name: qsTr("Guardados"), obj: "artistProvider-saved" });
                                    if (root.showHiddenToggle)
                                        tabs.push({ id: root.hiddenFilter, name: qsTr("Ocultos (%1)").arg(root.hiddenEntries.length), obj: "artistProvider-hidden" });
                                    return tabs;
                                }
                                ArtistButton {
                                    id: collectionTab
                                    required property var modelData
                                    readonly property bool selected: root.providerFilter === modelData.id
                                    objectName: modelData.obj
                                    text: modelData.name
                                    height: 28
                                    horizontalPadding: 12
                                    Accessible.role: Accessible.PageTab
                                    Accessible.selected: selected
                                    onClicked: root.providerFilter = modelData.id
                                    background: Rectangle {
                                        radius: 14
                                        color: collectionTab.selected ? Theme.accentSoft
                                            : collectionTab.hovered ? Theme.hover : "transparent"
                                        border.width: (!collectionTab.pointerFocus && collectionTab.visualFocus) ? 2 : 1
                                        border.color: (!collectionTab.pointerFocus && collectionTab.visualFocus) ? Theme.focusRing
                                            : collectionTab.selected ? Theme.accentGlow : Theme.border
                                    }
                                    contentItem: LabelText {
                                        text: collectionTab.text
                                        font.pixelSize: 12
                                        font.weight: collectionTab.selected ? Font.DemiBold : Font.Medium
                                        color: collectionTab.selected ? Theme.text : Theme.textSecondary
                                        horizontalAlignment: Text.AlignHCenter
                                    }
                                }
                            }
                            ArtistButton {
                                id: addArtistBtn
                                objectName: "artistAddButton"
                                visible: root.availableArtistSources.length > 0
                                    && typeof root.store.openSearch === "function"
                                text: qsTr("Añadir")
                                height: 28
                                width: addArtistRow.implicitWidth + 20
                                textCue: false
                                Accessible.name: qsTr("Buscar y añadir artista")
                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("Buscar y seguir artistas")
                                onClicked: root.store.openSearch()
                                background: Rectangle {
                                    radius: 14
                                    color: addArtistBtn.hovered ? Theme.accentGlow : Theme.accentSoft
                                    border.width: (!addArtistBtn.pointerFocus && addArtistBtn.visualFocus) ? 2 : 1
                                    border.color: (!addArtistBtn.pointerFocus && addArtistBtn.visualFocus) ? Theme.focusRing : Theme.accentGlow
                                }
                                contentItem: Item {
                                    Row {
                                        id: addArtistRow
                                        anchors.centerIn: parent
                                        spacing: 4
                                        AppIcon {
                                            name: "plus"
                                            width: 12; height: 12
                                            anchors.verticalCenter: parent.verticalCenter
                                            color: Theme.text
                                        }
                                        LabelText {
                                            text: addArtistBtn.text
                                            font.pixelSize: 12
                                            font.weight: Font.DemiBold
                                            anchors.verticalCenter: parent.verticalCenter
                                            color: Theme.text
                                        }
                                    }
                                }
                            }
                        }
                    }

                    LabelText {
                        objectName: "artistOverviewSummary"
                        width: parent.width
                        text: root.savedOnly
                            ? qsTr("Locales y seguidos en este perfil")
                            : root.librarySummary
                        font.pixelSize: 12
                        color: Theme.textSecondary
                    }

                    Item { width: 1; height: 8 }
                    Rectangle { width: parent.width; height: 1; color: Theme.border; Accessible.ignored: true }
                }
            }

            LabelText {
                objectName: "artistSavedEmpty"
                visible: details.browsing && root.savedOnly && !root.savedEntries.length
                x: details.sideInset
                width: parent.width - x * 2
                topPadding: 14
                bottomPadding: 14
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                font.pixelSize: 14
                text: qsTr("Usa el corazón de una ficha para guardar el artista aquí.")
            }
            EmptyState {
                id: emptyArtistsBlock
                objectName: "artistCollectionEmpty"
                visible: details.browsing && !root.savedOnly && !root.hiddenOnly && !root.artistEntries.length
                width: parent.width
                height: 300
                icon: "artists"
                discoveryStore: root.store
                title: root.store.scanning ? qsTr("Buscando música…") : qsTr("Todavía no hay artistas")
                body: emptyArtistsBlock.offersDiscovery ? qsTr("Busca un artista en tus fuentes o añade música de tu equipo.")
                    : root.store.scanning ? "" : qsTr("Agrega una carpeta de música para explorar tus artistas.")
                actionObjectName: "artistAddFolder"
                actionText: root.store.scanning ? "" : qsTr("Añadir música")
                onAction: root.store.requestMusicFolder()
            }

            Item {
                id: hero
                objectName: "artistHero"
                visible: !details.browsing
                readonly property real inset: details.stacked ? 20 : 36
                readonly property real topInset: (details.stacked ? 10 : 68 - Theme.titlebarHeight) + backButton.height + 14
                readonly property real base: details.stacked ? 22 : 34
                readonly property bool canBlur: GraphicsInfo.api !== GraphicsInfo.Software
                                                && GraphicsInfo.api !== GraphicsInfo.Unknown
                width: parent.width
                height: visible ? topInset + base + (details.stacked ? portrait.width + 18 + copy.height
                                                                     : Math.max(portrait.width, copy.height)) : 0
                clip: true
                HoverHandler { id: heroHover }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0; color: Theme.ambient2Color }
                        GradientStop { position: 1; color: "transparent" }
                    }
                }
                Canvas {
                    anchors.fill: parent
                    readonly property color wash: Qt.tint(Theme.ambientColor,
                        Qt.rgba(root.accent.r, root.accent.g, root.accent.b, Theme.light ? 0.24 : 0.22))
                    onWashChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.reset();
                        if (!width || !height) return;
                        ctx.scale(width * 1.2, height * 1.4);
                        const radial = ctx.createRadialGradient(0, 0, 0, 0, 0, 0.72);
                        radial.addColorStop(0, wash);
                        radial.addColorStop(1, Qt.rgba(wash.r, wash.g, wash.b, 0));
                        ctx.fillStyle = radial;
                        ctx.fillRect(0, 0, 1, 1);
                    }
                }
                // Blur a small cropped texture once; stretching a tiny image
                // straight to the hero width distorted the portrait.
                Loader {
                    id: backdrop
                    objectName: "artistHeroBackdrop"
                    anchors.centerIn: parent
                    width: 144; height: 144
                    scale: Math.max(hero.width, hero.height) / width
                    readonly property string backdropSource: portrait.photo || portrait.sleeveSource
                    active: !!backdropSource
                    visible: active
                    sourceComponent: portrait.useGpuMask ? heroTextureCrop : softwareBackdrop
                    Component {
                        id: heroTextureCrop
                        CroppedCoverTexture { source: portrait.heroTexture }
                    }
                    Component {
                        id: softwareBackdrop
                        Image {
                            source: backdrop.backdropSource
                            sourceSize: Qt.size(144, 144)
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            cache: false
                            smooth: true
                        }
                    }
                    opacity: Theme.dark ? 0.34 : 0.22
                    layer.enabled: visible && hero.canBlur
                    layer.effect: MultiEffect {
                        blurEnabled: true
                        blur: 1
                        blurMax: 52
                        saturation: Theme.dark ? 0.62 : 0.68
                        brightness: -0.04
                    }
                }
                // Soft readability scrim fading cleanly into the page background.
                Rectangle {
                    anchors.fill: parent
                    Accessible.ignored: true
                    gradient: Gradient {
                        GradientStop { position: 0; color: Theme.dark ? Qt.rgba(0, 0, 0, 0.20) : Qt.rgba(1, 1, 1, 0.24) }
                        GradientStop { position: 0.72; color: Theme.dark ? Qt.rgba(0, 0, 0, 0.48) : Qt.rgba(1, 1, 1, 0.44) }
                        GradientStop { position: 1; color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, Theme.dark ? 0.96 : 0.92) }
                    }
                }
                ArtistButton {
                    id: backButton
                    objectName: "artistBack"
                    x: hero.inset
                    y: details.stacked ? 10 : Math.max(12, 24 - Theme.titlebarHeight * 0.4)
                    height: 32
                    width: backRow.implicitWidth + 24
                    text: qsTr("Artistas")
                    textCue: false
                    Accessible.name: qsTr("Volver a todos los artistas")
                    onClicked: root.choose("")
                    background: Rectangle {
                        radius: height / 2
                        color: Theme.dark
                            ? (backButton.hovered ? Qt.rgba(0.16, 0.16, 0.19, 0.94) : Qt.rgba(0.06, 0.06, 0.08, 0.80))
                            : (backButton.hovered ? Qt.rgba(1.0, 1.0, 1.0, 0.98) : Qt.rgba(1.0, 1.0, 1.0, 0.88))
                        border.width: (!backButton.pointerFocus && backButton.visualFocus) ? 2 : 1
                        border.color: (!backButton.pointerFocus && backButton.visualFocus) ? Theme.focusRing
                            : (Theme.dark ? Qt.rgba(1, 1, 1, 0.20) : Qt.rgba(0, 0, 0, 0.14))
                    }
                    contentItem: Item {
                        Row {
                            id: backRow
                            anchors.centerIn: parent
                            spacing: 5
                            AppIcon {
                                name: "chevron-left"
                                width: 14; height: 14
                                anchors.verticalCenter: parent.verticalCenter
                                color: Theme.text
                            }
                            LabelText {
                                text: backButton.text
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                                anchors.verticalCenter: parent.verticalCenter
                                color: Theme.text
                            }
                        }
                    }
                }
                Repeater {
                    model: 2
                    Rectangle {
                        required property int index
                        readonly property bool lifted: Theme.motion && heroHover.hovered
                        x: portrait.x + (index ? -8 : 10)
                        y: portrait.y + (index ? 14 : 12)
                        width: portrait.width; height: width; radius: width / 2
                        color: index ? "transparent" : Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.22)
                        border.color: index ? Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.15) : "transparent"
                        transform: Translate {
                            x: lifted ? (index ? -3 : 3) : 0
                            y: lifted ? 4 : 0
                            Behavior on x { enabled: Theme.motion; NumberAnimation { duration: 480; easing.type: Easing.OutQuart } }
                            Behavior on y { enabled: Theme.motion; NumberAnimation { duration: 480; easing.type: Easing.OutQuart } }
                        }
                    }
                }
                Canvas {
                    x: portrait.x - 44; y: portrait.y - 26
                    width: portrait.width + 88; height: width
                    readonly property real strength: Theme.dark ? 0.5 : 0.17
                    onStrengthChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.reset();
                        const r = width / 2;
                        const shadow = ctx.createRadialGradient(r, r, r - 53, r, r, r);
                        shadow.addColorStop(0, Qt.rgba(0, 0, 0, strength));
                        shadow.addColorStop(1, "transparent");
                        ctx.fillStyle = shadow;
                        ctx.fillRect(0, 0, width, height);
                    }
                }
                // The record settles before the name rises. No individual
                // animation or texture is attached to the directory entries.
                StageMotion {
                    id: portraitArrival
                    objectName: "artistPortraitArrival"
                    enabled: root.visible && !details.browsing
                    enterMs: 410
                    curve: Easing.OutCubic
                    readonly property real crest: Math.sin(Math.PI * progress)
                }
                ArtistPortrait {
                    id: portrait
                    scale: 1 - .13 * portraitArrival.remaining + .03 * portraitArrival.crest
                    transform: Translate {
                        x: -14 * portraitArrival.remaining
                        y: 6 * portraitArrival.remaining - 4 * portraitArrival.crest
                    }
                    objectName: "artistHeroPortrait"
                    hero: true
                    allowNameKeyedPluginPhoto: false
                    verifiedProviderPhoto: root.verifiedArtistArtwork
                    libraryArtwork: root.libraryCovers.get(details.displayArtist.toLowerCase()) || ""
                    lift: portraitArrival.crest
                    store: root.store; artist: details.displayArtist; accent: root.accent
                    x: hero.inset
                    y: details.stacked ? hero.topInset : hero.height - hero.base - width
                    width: details.stacked ? 112 : details.width <= 860 ? 144 : 188
                    height: width
                }
                Column {
                    id: copy
                    visible: hero.visible
                    x: details.stacked ? hero.inset : portrait.x + portrait.width + 28
                    y: hero.height - hero.base - height
                    width: Math.max(1, hero.width - x - hero.inset)
                    spacing: 12
                    function appear() {
                        portraitArrival.replay();
                        kickerRise.start(); titleRise.start(); summaryRise.start(); actionsRise.start();
                    }
                    Connections {
                        target: details
                        function onDisplayArtistChanged() { copy.appear(); }
                    }
                    Component.onCompleted: appear()
                    Flow {
                        id: kickerFlow
                        width: parent.width
                        opacity: kickerRise.progress
                        transform: Rise { id: kickerRise; delay: 30 }
                        spacing: 10
                        LabelText {
                            text: qsTr("Artista").toUpperCase()
                            height: 20; font.pixelSize: 11; font.letterSpacing: 1.9; font.weight: Font.Bold
                            color: root.ink
                        }
                        Rectangle {
                            visible: root.onlineSources.length > 0
                            height: 20
                            width: Math.min(kickerFlow.width, sourceBadgeText.implicitWidth + 16)
                            radius: 10
                            color: Theme.glassCard
                            border.width: 1
                            border.color: Theme.glassBorder
                            LabelText {
                                id: sourceBadgeText
                                anchors.centerIn: parent
                                width: Math.min(implicitWidth, Math.max(1, parent.width - 16))
                                text: root.store.internetEnabled
                                    ? (root.onlineProviderTitle || qsTr("Catálogo conectado"))
                                    : qsTr("Sin conexión · en caché")
                                font.pixelSize: 11; font.weight: Font.DemiBold
                                color: Theme.textSecondary
                            }
                        }
                    }
                    LabelText {
                        id: title
                        opacity: titleRise.progress
                        transform: Rise { id: titleRise; delay: 70 }
                        objectName: "artistHeroName"
                        width: parent.width
                        text: details.displayArtist
                        height: Math.ceil(font.pixelSize * 1.06) * Math.max(1, lineCount)
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        readonly property int titleSize: details.stacked ? 30 : details.width <= 860 ? 40 : 54
                        font.family: Theme.display
                        font.pixelSize: titleSize; font.bold: true; font.letterSpacing: -0.032 * titleSize
                        ToolTip.visible: truncated && titleHover.hovered
                        ToolTip.text: text
                        HoverHandler { id: titleHover }
                    }
                    LabelText {
                        opacity: summaryRise.progress
                        transform: Rise { id: summaryRise; delay: 110 }
                        objectName: "artistHeroSummary"
                        width: parent.width; height: 20 * Math.max(1, lineCount)
                        text: root.summary
                        font.pixelSize: 13; font.weight: Font.Medium
                        font.features: { "tnum": 1 }
                        wrapMode: Text.WordWrap
                        color: Theme.textSecondary
                    }
                    Item {
                        opacity: actionsRise.progress
                        transform: Rise { id: actionsRise; delay: 150 }
                        visible: !details.browsing && (root.primary.length > 0 || artistDislike.available)
                        width: parent.width; height: actions.implicitHeight + 6
                        Flow {
                            id: actions
                            width: parent.width; y: 6; spacing: 10
                            Flow {
                                // Keep the transport pair together before wrapping utility actions.
                                visible: root.primary.length > 0
                                width: Math.min(actions.width, playAction.width + shuffleAction.width + spacing)
                                spacing: 8
                                HeroAction {
                                    id: playAction
                                    objectName: "artistPlay"
                                    text: qsTr("Reproducir"); glyph: "play"; main: true
                                    onClicked: root.store.playTracksList(root.primary, 0)
                                }
                                HeroAction {
                                    id: shuffleAction
                                    objectName: "artistShuffle"
                                    text: qsTr("Aleatorio"); glyph: "shuffle"
                                    onClicked: root.store.shuffleTracksList(root.primary)
                                }
                            }
                            IconButton {
                                objectName: "artistSave"
                                visible: root.primary.length > 0 && !!root.artist
                                    && typeof root.store.toggleSavedArtist === "function"
                                buttonSize: 44; iconSize: 21; icon: "heart"; circular: true
                                focusPolicy: Qt.NoFocus
                                filledIcon: typeof root.store.artistIsSaved === "function"
                                    && root.store.artistIsSaved(root.artist, "", "")
                                baseColor: filledIcon ? Theme.love : Theme.textSecondary
                                tooltip: filledIcon ? qsTr("Quitar de artistas guardados")
                                                    : qsTr("Guardar artista")
                                onClicked: root.store.toggleSavedArtist(root.artist, "", "")
                            }
                            HeroAction {
                                id: artistDislike
                                objectName: "artistDislike"
                                quiet: !disliked
                                readonly property string artistName: details.displayArtist
                                readonly property bool available: !!artistName
                                    && typeof root.store.isArtistDisliked === "function"
                                    && typeof root.store.setArtistDisliked === "function"
                                readonly property bool disliked: available
                                    && root.store.isArtistDisliked(artistName, "", "")
                                property string pressedArtist: ""
                                visible: available
                                text: qsTr("No me gusta")
                                glyph: disliked ? "check" : ""
                                focusPolicy: Qt.NoFocus
                                activeFocusOnTab: false
                                Accessible.checkable: true
                                Accessible.checked: disliked
                                Accessible.description: qsTr("Solo afecta a las próximas recomendaciones.")
                                Accessible.onPressAction: changeDislike(artistName)
                                ToolTip.visible: hovered
                                ToolTip.text: disliked ? qsTr("Quitar «No me gusta»") : Accessible.description
                                ToolTip.delay: 420
                                function changeDislike(expected) {
                                    if (visible && enabled && expected === artistName)
                                        root.store.setArtistDisliked(artistName, "", "", !disliked);
                                }
                                onPressed: pressedArtist = artistName
                                onClicked: changeDislike(pressedArtist)
                            }
                            HeroAction {
                                id: artistHide
                                objectName: "artistHide"
                                quiet: true
                                readonly property string artistName: details.displayArtist
                                readonly property bool isHidden: !!artistName
                                    && typeof root.store.isArtistHidden === "function"
                                    && root.store.isArtistHidden(artistName)
                                readonly property bool available: !!artistName
                                    && (isHidden
                                        ? typeof root.store.unhideArtist === "function"
                                        : typeof root.store.hideArtist === "function")
                                visible: available
                                text: isHidden ? qsTr("Restaurar") : qsTr("Ocultar")
                                glyph: isHidden ? "plus" : "close"
                                focusPolicy: Qt.NoFocus
                                activeFocusOnTab: false
                                Accessible.name: isHidden
                                    ? qsTr("Restaurar artista en tu lista")
                                    : qsTr("Ocultar artista de la lista")
                                Accessible.description: qsTr("No borra ningún archivo local.")
                                ToolTip.visible: hovered
                                ToolTip.text: isHidden
                                    ? qsTr("Restaurar artista en tu lista")
                                    : qsTr("Ocultar de la lista (sin borrar archivos)")
                                ToolTip.delay: 420
                                onClicked: {
                                    if (!artistName) return;
                                    if (isHidden) root.store.unhideArtist(artistName);
                                    else root.store.hideArtist(artistName);
                                }
                            }
                            HeroAction {
                                id: notes
                                objectName: "artistNotes"
                                quiet: true
                                visible: root.primary.length > 0 || root.heroBioSummary.length > 0
                                text: compact ? "" : qsTr("Ver ficha")
                                glyph: "info"
                                readonly property bool compact: actions.width < 430
                                Accessible.name: qsTr("Ver ficha del artista")
                                ToolTip.visible: compact && hovered
                                ToolTip.text: Accessible.name
                                onClicked: {
                                    // Reach the liner notes even after hundreds of virtual rows.
                                    details.positionViewAtEnd();
                                    details.forceLayout();
                                    if (!details.footerItem) return;
                                    const y = details.footerItem.notesY();
                                    details.contentY = Math.max(details.originY, Math.min(details.contentY, y));
                                    if (visualFocus) details.footerItem.focusNotes();
                                }
                            }
                        }
                    }
                }
            }
            // Editorial biography reader card: comfortable reading measure, crisp
            // surface hierarchy, and scroll-anchored expansion without resizing the hero.
            Item {
                id: reader
                objectName: "artistBioReader"
                visible: !details.browsing && !!root.heroBioSummary
                width: parent.width
                height: visible ? readerCard.y + readerCard.height + 16 : 0

                Rectangle {
                    id: readerCard
                    x: hero.inset
                    y: details.stacked ? 12 : 18
                    width: Math.max(1, Math.min(720, reader.width - 2 * x))
                    height: readingColumn.implicitHeight + (details.stacked ? 30 : 38)
                    radius: Theme.radiusLg
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder

                    Rectangle {
                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        anchors.topMargin: 18
                        anchors.bottomMargin: 18
                        width: 3
                        radius: 1.5
                        color: root.accent
                        opacity: 0.72
                        Accessible.ignored: true
                    }

                    Column {
                        id: readingColumn
                        x: details.stacked ? 18 : 24
                        y: details.stacked ? 15 : 19
                        width: Math.max(1, parent.width - x - (details.stacked ? 16 : 22))
                        spacing: 10
                        Item {
                            width: parent.width
                            height: Math.max(readingTitle.implicitHeight, bioToggle.height)
                            LabelText {
                                id: readingTitle
                                objectName: "artistBioTitle"
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - (bioToggle.visible ? bioToggle.width + 12 : 0)
                                text: root.reading?.title || ""
                                font.family: Theme.display
                                font.pixelSize: 18
                                font.weight: Font.Bold
                                font.letterSpacing: -0.3
                                wrapMode: Text.Wrap
                            }
                            ArtistButton {
                                id: bioToggle
                                objectName: "artistBioToggle"
                                visible: root.bioExpanded || heroBio.truncated
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                height: 34
                                width: Math.max(96, bioToggleLabel.implicitWidth + 28)
                                text: root.bioExpanded ? qsTr("Leer menos") : qsTr("Leer más")
                                focusPolicy: Qt.NoFocus
                                activeFocusOnTab: false
                                Accessible.description: readingTitle.text
                                onClicked: {
                                    // A ListView keeps the first track fixed when its header
                                    // resizes. Here the reader, not that track, is the anchor.
                                    const beforeY = bioToggle.mapToItem(details, 0, 0).y;
                                    root.bioExpanded = !root.bioExpanded;
                                    readingColumn.forceLayout();
                                    details.headerItem.forceLayout();
                                    details.forceLayout();
                                    details.contentY += bioToggle.mapToItem(details, 0, 0).y - beforeY;
                                }
                                contentItem: LabelText {
                                    id: bioToggleLabel
                                    text: bioToggle.text
                                    font.pixelSize: 13
                                    font.weight: Font.DemiBold
                                    horizontalAlignment: Text.AlignHCenter
                                    color: root.ink
                                }
                                background: Rectangle {
                                    radius: height / 2
                                    color: bioToggle.hovered ? Theme.accentGlow : Theme.accentSoft
                                    border.width: 1
                                    border.color: Theme.accentGlow
                                }
                            }
                        }
                        LabelText {
                            id: heroBio
                            objectName: "artistHeroBio"
                            width: Math.min(parent.width, 640)
                            text: root.heroBioSummary
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 15
                            lineHeight: 1.56
                            color: Theme.text
                            maximumLineCount: root.bioExpanded ? 2147483647 : 3
                            elide: root.bioExpanded ? Text.ElideNone : Text.ElideRight
                        }
                        LabelText {
                            objectName: "artistBioCredit"
                            width: parent.width
                            text: root.reading?.credit || ""
                            color: Theme.muted
                            font.pixelSize: 12
                            font.weight: Font.Medium
                            wrapMode: Text.Wrap
                        }
                    }
                }
            }
            // Lightweight in-page jump pills for the unified single-scroll Artist Detail
            // (neither pill hides any section — both local music and plugin catalog stay visible).
            Item {
                id: detailTabsBar
                objectName: "artistDetailTabs"
                visible: !details.browsing && !!details.displayArtist && root.hasCatalogTab
                x: hero.inset
                width: parent.width - x * 2
                height: visible ? detailTabsRow.implicitHeight + 30 : 0

                Row {
                    id: detailTabsRow
                    anchors.left: parent.left
                    y: 14
                    spacing: 8

                    ArtistButton {
                        id: tabLibraryBtn
                        objectName: "artistTabLibrary"
                        readonly property bool selected: root.detailTab === "library"
                        text: qsTr("En tu biblioteca")
                        height: 34
                        horizontalPadding: 16
                        textCue: false
                        Accessible.role: Accessible.Button
                        onClicked: {
                            root.detailTab = "library";
                            root.scrollDetailToSection("library");
                        }
                        background: Rectangle {
                            radius: height / 2
                            color: tabLibraryBtn.selected ? Theme.accentSoft
                                : tabLibraryBtn.hovered ? Theme.hover : Theme.glassCard
                            border.width: (!tabLibraryBtn.pointerFocus && tabLibraryBtn.visualFocus) ? 2 : 1
                            border.color: (!tabLibraryBtn.pointerFocus && tabLibraryBtn.visualFocus) ? Theme.focusRing
                                : tabLibraryBtn.selected ? Theme.accentGlow : Theme.glassBorder
                        }
                        contentItem: LabelText {
                            text: tabLibraryBtn.text
                            font.pixelSize: 13
                            font.weight: tabLibraryBtn.selected ? Font.Bold : Font.Medium
                            color: tabLibraryBtn.selected ? Theme.text : Theme.textSecondary
                            horizontalAlignment: Text.AlignHCenter
                        }
                    }

                    ArtistButton {
                        id: tabCatalogBtn
                        objectName: "artistTabCatalog"
                        readonly property bool selected: root.detailTab === "artist"
                        text: root.checkingArtistSources ? qsTr("Discografía…") : qsTr("Discografía")
                        height: 34
                        horizontalPadding: 16
                        textCue: false
                        Accessible.role: Accessible.Button
                        onClicked: {
                            root.detailTab = "artist";
                            root.scrollDetailToSection("albums");
                        }
                        background: Rectangle {
                            radius: height / 2
                            color: tabCatalogBtn.selected ? Theme.accentSoft
                                : tabCatalogBtn.hovered ? Theme.hover : Theme.glassCard
                            border.width: (!tabCatalogBtn.pointerFocus && tabCatalogBtn.visualFocus) ? 2 : 1
                            border.color: (!tabCatalogBtn.pointerFocus && tabCatalogBtn.visualFocus) ? Theme.focusRing
                                : tabCatalogBtn.selected ? Theme.accentGlow : Theme.glassBorder
                        }
                        contentItem: LabelText {
                            text: tabCatalogBtn.text
                            font.pixelSize: 13
                            font.weight: tabCatalogBtn.selected ? Font.Bold : Font.Medium
                            color: tabCatalogBtn.selected ? Theme.text : Theme.textSecondary
                            horizontalAlignment: Text.AlignHCenter
                        }
                    }
                }

                LabelText {
                    readonly property string provider: root.onlineProviderTitle || root.discoverProviderTitle
                    visible: !!provider && detailTabsRow.implicitWidth + implicitWidth + 16 <= parent.width
                    anchors.right: parent.right
                    anchors.verticalCenter: detailTabsRow.verticalCenter
                    text: qsTr("vía %1").arg(provider)
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    color: Theme.muted
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: Theme.border
                    Accessible.ignored: true
                }
            }
            Item {
                width: parent.width
                height: (!details.browsing && (localAlbumsShelf.visible || guestAlbumsShelf.visible)) ? 8 : 0
            }
            ArtistShelf {
                id: localAlbumsShelf
                width: parent.width
                store: root.store; artist: details.displayArtist
                albums: details.browsing ? [] : root.albumGroups.main
                selectedKey: root.albumKey; selection: Theme.accentSoft
                onToggle: key => root.toggleAlbum(key)
            }
            ArtistShelf {
                id: guestAlbumsShelf
                width: parent.width
                store: root.store; artist: details.displayArtist
                albums: details.browsing ? [] : root.albumGroups.guest; featured: true
                selectedKey: root.albumKey; selection: Theme.accentSoft
                onToggle: key => root.toggleAlbum(key)
            }
            Item {
                visible: !details.browsing
                    && (localAlbumsShelf.visible || guestAlbumsShelf.visible)
                    && root.songs.rows.length > 0 && !root.filteredAlbum
                x: details.stacked ? 20 : 32
                width: parent.width - x * 2
                height: visible ? 14 : 0
                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: Theme.border
                    Accessible.ignored: true
                }
            }
            Row {
                x: details.stacked ? 20 : 32
                width: parent.width - x * 2; height: 46
                visible: !details.browsing && !!root.filteredAlbum
                topPadding: 14; spacing: 12
                LabelText {
                    height: 32
                    width: Math.max(1, Math.min(implicitWidth, parent.width - showAll.width - goAlbum.width - 24))
                    text: qsTr("Mostrando canciones de %1").arg(root.filteredAlbum?.title || qsTr("este álbum"))
                    color: Theme.textSecondary; font.pixelSize: 14
                    ToolTip.visible: truncated && tip.hovered
                    ToolTip.text: text
                    HoverHandler { id: tip }
                }
                FilterButton {
                    id: showAll
                    objectName: "artistClearFilter"
                    text: qsTr("Mostrar todo")
                    onClicked: root.toggleAlbum("")
                }
                FilterButton {
                    id: goAlbum
                    objectName: "artistOpenAlbum"
                    text: qsTr("Ver en Álbumes")
                    onClicked: if (root.filteredAlbum) root.store.openAlbum(root.filteredAlbum.albumKey)
                }
            }
            LabelText {
                width: parent.width; height: 84
                visible: !details.browsing && root.songs.rows.length === 0
                text: qsTr("No se encontraron canciones.")
                font.pixelSize: 14; color: Theme.muted
                horizontalAlignment: Text.AlignHCenter
            }
        }

        delegate: Item {
            id: line
            required property int index
            readonly property var modelData: details.browsing ? null : root.songs.rows[index]
            readonly property bool portraitRow: details.browsing
            readonly property int offset: index * details.columns
            Component.onCompleted: if (portraitRow && details.visible) root.schedulePortraitWindow()
            // Pooled rows are rebound without rerunning onCompleted; refresh
            // the portrait window for whatever grid rows are now on screen.
            ListView.onReused: if (portraitRow && details.visible) root.schedulePortraitWindow()
            ListView.onPooled: {
                const track = trackLoader.item;
                if (track) {
                    const menu = track.rowMenu;
                    const picker = track.playlistPicker;
                    track.rowMenu = null;
                    track.playlistPicker = null;
                    if (menu) { menu.close(); menu.destroy(); }
                    if (picker) { picker.close(); picker.destroy(); }
                    track.focus = false;
                }
            }
            width: details.width
            readonly property bool songRow: !!modelData
            height: songRow ? (modelData.track ? 48 : 60) : Math.min(details.cardWidth, 168) + 66

            Row {
                x: details.sideInset; spacing: details.tileGap
                y: details.browsing ? 12 : 0
                Repeater {
                    model: details.browsing && line ? Math.max(0, Math.min(details.columns, root.artistEntries.length - line.offset)) : 0
                    ArtistButton {
                        id: tile
                        required property int index
                        readonly property var entry: line ? root.artistEntries[line.offset + index] : null
                        readonly property string providerPhoto: root.providerPortrait(entry)
                        objectName: "artistTile-" + ((line ? line.offset : 0) + index)
                        width: details.cardWidth; height: line.height - 18
                        text: entry?.name || ""
                        onClicked: {
                            if (!entry) return;
                            if (entry.savedReference && typeof root.store.openSavedArtist === "function") {
                                root.store.openSavedArtist(entry.savedReference);
                                return;
                            }
                            if (entry.local === false && entry.source?.id
                                    && typeof root.store.openPluginHomeDetail === "function")
                                root.store.openPluginHomeDetail(entry.source.id, entry);
                            else
                                root.choose(entry.name);
                        }
                        onActiveFocusChanged: if (activeFocus) details.positionViewAtIndex(line.index, ListView.Contain)
                        background: Rectangle {
                            radius: Theme.radiusMd
                            color: tile.hovered ? Theme.glassCardHover : "transparent"
                            border.width: (!tile.pointerFocus && tile.visualFocus) ? 2 : (tile.hovered ? 1 : 0)
                            border.color: (!tile.pointerFocus && tile.visualFocus) ? Theme.focusRing
                                : (tile.hovered ? Theme.glassBorder : "transparent")
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                        }
                        transform: Translate {
                            y: tile.hovered && Theme.motion ? -3 : 0
                            Behavior on y {
                                NumberAnimation { duration: Theme.motion ? 180 : 0; easing.type: Easing.OutCubic }
                            }
                        }
                        contentItem: Item {
                            readonly property real avatarEdge: Math.max(40, Math.min(parent.width - 16, 156))
                            Loader {
                                y: 8
                                width: parent.avatarEdge; height: width
                                anchors.horizontalCenter: parent.horizontalCenter
                                active: !!tile.providerPhoto
                                visible: active
                                sourceComponent: CoverArt {
                                    anchors.fill: parent
                                    radius: width / 2
                                    masked: true
                                    title: tile.text
                                    source: tile.providerPhoto
                                }
                            }
                            ArtistPortrait {
                                id: photo
                                objectName: "artistTilePortrait"
                                retainSleeve: true
                                allowNameKeyedPluginPhoto: false
                                localPhoto: tile.entry?.local !== false
                                y: 8
                                width: parent.avatarEdge; height: width
                                anchors.horizontalCenter: parent.horizontalCenter
                                store: root.store; artist: tile.text; accent: root.accent
                                libraryArtwork: root.libraryCovers.get(tile.text.toLowerCase()) || ""
                                lift: tile.gesture.approach - .6 * tile.gesture.press
                                scale: 1 + .025 * lift
                                visible: !tile.providerPhoto
                            }
                            LabelText {
                                x: 6
                                y: photo.y + photo.height + 10
                                width: parent.width - 12; height: 19
                                text: tile.text
                                horizontalAlignment: Text.AlignHCenter
                                font.pixelSize: 13; font.weight: Font.Bold
                            }
                            LabelText {
                                x: 6
                                y: photo.y + photo.height + 30
                                width: parent.width - 12; height: 17
                                text: root.collectionEntryMeta(tile.entry)
                                horizontalAlignment: Text.AlignHCenter
                                font.pixelSize: 12; color: Theme.muted
                            }
                            IconButton {
                                objectName: "artistSavedRemove-" + ((line ? line.offset : 0) + tile.index)
                                visible: !!tile.entry?.savedReference
                                anchors.top: parent.top; anchors.right: parent.right
                                focusPolicy: Qt.NoFocus
                                buttonSize: 30; iconSize: 14; icon: "heart"; circular: true
                                filledIcon: true; baseColor: Theme.love
                                tooltip: qsTr("Quitar de artistas guardados")
                                onClicked: {
                                    const ref = tile.entry.savedReference;
                                    root.store.toggleSavedArtist(ref.name, ref.providerId, ref.remoteId);
                                }
                            }
                            IconButton {
                                id: hideTileBtn
                                objectName: "artistHideTile-" + ((line ? line.offset : 0) + tile.index)
                                visible: !tile.entry?.savedReference && tile.entry?.local !== false
                                    && (root.hiddenOnly
                                        ? typeof root.store.unhideArtist === "function"
                                        : ((tile.hovered || hovered) && typeof root.store.hideArtist === "function"))
                                anchors.top: parent.top; anchors.right: parent.right
                                anchors.topMargin: 4; anchors.rightMargin: 4
                                focusPolicy: Qt.NoFocus
                                buttonSize: 28; iconSize: 13
                                icon: root.hiddenOnly ? "plus" : "close"
                                circular: true
                                baseColor: Theme.text
                                background: Rectangle {
                                    radius: width / 2
                                    color: Theme.dark
                                        ? (hideTileBtn.hovering ? Qt.rgba(0.16, 0.16, 0.19, 0.94) : Qt.rgba(0.06, 0.06, 0.08, 0.80))
                                        : (hideTileBtn.hovering ? Qt.rgba(1.0, 1.0, 1.0, 0.98) : Qt.rgba(1.0, 1.0, 1.0, 0.88))
                                    border.width: hideTileBtn.showGlyphKeyFocus ? 2 : 1
                                    border.color: hideTileBtn.showGlyphKeyFocus ? Theme.focusRing
                                        : (Theme.dark ? Qt.rgba(1, 1, 1, 0.20) : Qt.rgba(0, 0, 0, 0.14))
                                }
                                tooltip: root.hiddenOnly
                                    ? qsTr("Restaurar artista en tu lista")
                                    : qsTr("Ocultar artista de tu lista")
                                onClicked: {
                                    if (!tile.entry?.name) return;
                                    if (root.hiddenOnly) root.store.unhideArtist(tile.entry.name);
                                    else root.store.hideArtist(tile.entry.name);
                                }
                            }
                        }
                    }
                }
            }
            Loader {
                id: trackLoader
                x: 20; width: parent.width - 40
                active: line.songRow && !!line.modelData?.track
                sourceComponent: TrackRow {
                    objectName: "artistTrack-" + line.index
                    artistDetail: true
                    currentBackground: Theme.accentSoft
                    showAlbum: (root.Window.window?.width || root.width) > 1100
                    store: root.store
                    track: line.modelData?.track
                    index: line.modelData?.position ?? 0
                    externalPlayback: true
                    onPlayRequested: replaceQueue => {
                        if (!replaceQueue && typeof root.store.playLocalRow === "function")
                            root.store.playLocalRow(line.modelData.list, index);
                        else
                            root.store.playTracksList(line.modelData.list, index);
                    }
                    onActiveFocusChanged: if (activeFocus) details.positionViewAtIndex(line.index, ListView.Contain)
                }
            }
            Loader {
                x: 20; width: parent.width - 40
                active: line.songRow && !line.modelData?.track
                sourceComponent: Item {
                    id: section
                    height: 60
                    readonly property bool featured: !!line.modelData?.featured
                    objectName: featured ? "artistFeatures" : "artistSongs"
                    Rectangle {
                        width: parent.width; height: 1
                        visible: section.featured; color: Theme.border
                    }
                    LabelText {
                        id: caption
                        x: 12; y: 18; height: 36
                        text: section.featured ? qsTr("Colaboraciones") : qsTr("Canciones")
                        font.family: Theme.display
                        font.pixelSize: 21; font.bold: true; font.letterSpacing: -0.45
                    }
                    Rectangle {
                        id: count
                        x: caption.x + caption.width + 10
                        anchors.verticalCenter: caption.verticalCenter
                        width: countLabel.implicitWidth + 14
                        height: 22
                        radius: 11
                        color: Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder
                        LabelText {
                            id: countLabel
                            anchors.centerIn: parent
                            text: line.modelData?.list.length || 0
                            font.family: Theme.font; font.pixelSize: 11; font.weight: Font.DemiBold
                            font.features: { "tnum": 1 }
                            color: Theme.textSecondary
                        }
                    }
                    LabelText {
                        visible: section.featured
                        x: count.x + count.width + 10; y: 18; height: 36
                        width: Math.max(0, parent.width - x - (mini.visible ? 54 : 12))
                        text: qsTr("Participaciones en canciones de otros artistas")
                        color: Theme.muted; font.pixelSize: 14
                    }
                    ArtistButton {
                        id: mini
                        objectName: "artistPlayFeatures"
                        visible: section.featured && root.songs.main.length > 0
                        x: parent.width - 44; y: 20
                        width: 32; height: 32; padding: 9; horizontalPadding: 9
                        text: qsTr("Reproducir colaboraciones")
                        background: Rectangle {
                            radius: width / 2; color: mini.hovered ? Theme.hover : Theme.accentSoft
                            border.color: (!mini.pointerFocus && mini.visualFocus) ? Theme.focusRing : "transparent"
                        }
                        textCue: false
                        contentItem: AppIcon { gesture: mini.gesture; name: "play"; filled: true; color: root.ink }
                        onClicked: root.store.playTracksList(line.modelData.list, 0)
                    }
                }
            }
        }

        // Local albums and songs come first; connected streaming plugins
        // extend the artist natively below, right before the editorial profile.
        footer: Item {
            id: detailFooter
            readonly property alias editorialArtist: profile.artist
            readonly property alias verifiedBiography: profile.biography
            width: details.width
            height: details.browsing ? 0 : footerStack.implicitHeight + 24
            visible: !details.browsing
            clip: true
            function focusNotes() { profile.focusSource(); }
            function notesY() { return profile.mapToItem(details.contentItem, 0, 0).y; }
            function onlineY(part) {
                const target = part === "albums" && onlineAlbumsSection.visible
                    ? onlineAlbumsSection : onlineSection;
                return target.mapToItem(details.contentItem, 0, 0).y;
            }

            Column {
                id: footerStack
                x: details.stacked ? 20 : 36
                y: 22
                width: Math.max(1, parent.width - 2 * x)
                spacing: 28

                Column {
                    id: onlineSection
                    objectName: "artistOnlineSection"
                    width: parent.width
                    spacing: 20
                    visible: !details.browsing && !root.filteredAlbum
                        && (root.onlineSources.length > 0 || (root.store.internetEnabled && root.availableArtistSources.length > 0))

                    Rectangle {
                        width: parent.width; height: 1; color: Theme.border
                        visible: true
                        Accessible.ignored: true
                    }

                    // Connected plugin with corroborated artist catalog.
                    Column {
                        width: parent.width
                        spacing: 22
                        visible: root.onlineSources.length > 0
                        enabled: root.store.internetEnabled

                        Item {
                            width: parent.width
                            height: Math.max(onlineHeading.implicitHeight, singleSourceLink.visible ? singleSourceLink.height : 0)

                            Row {
                                id: onlineHeading
                                anchors.left: parent.left
                                anchors.right: singleSourceLink.visible ? singleSourceLink.left : parent.right
                                anchors.rightMargin: singleSourceLink.visible ? 12 : 0
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 10
                                LabelText {
                                    id: moreHeading
                                    text: root.store.internetEnabled ? qsTr("Del artista") : qsTr("Del artista · en caché")
                                    font.family: Theme.display
                                    font.pixelSize: 22; font.bold: true; font.letterSpacing: -0.5
                                    width: Math.min(implicitWidth, parent.width)
                                }
                                LabelText {
                                    visible: !!root.onlineProviderTitle && !root.hasCatalogTab
                                        && moreHeading.width + implicitWidth + 10 <= parent.width
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: qsTr("vía %1").arg(root.onlineProviderTitle)
                                    font.pixelSize: 12
                                    color: Theme.muted
                                }
                            }
                            ActionButton {
                                id: singleSourceLink
                                objectName: "artistOpenPrimarySource"
                                visible: root.onlineSources.length === 1
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                small: true
                                text: qsTr("Ver todo")
                                onClicked: root.openArtistSource(root.onlineSources[0])
                            }
                        }

                        Column {
                            objectName: "artistOnlineAlbums"
                            id: onlineAlbumsSection
                            width: parent.width
                            spacing: 14
                            visible: root.onlineAlbums.length > 0

                            Row {
                                width: parent.width
                                spacing: 10
                                LabelText {
                                    height: 28
                                    text: qsTr("Lanzamientos en las fuentes (%1)").arg(root.onlineAlbums.length)
                                    font.pixelSize: 15; font.weight: Font.DemiBold
                                    color: Theme.textSecondary
                                }
                                ActionButton {
                                    objectName: "artistOnlineRecentAlbums"
                                    visible: root.recentOnlineAlbums.length > 0
                                    text: root.sortOnlineAlbumsByYear ? qsTr("Ver todos") : qsTr("Más recientes")
                                    small: true
                                    onClicked: root.sortOnlineAlbumsByYear = !root.sortOnlineAlbumsByYear
                                }
                            }
                            Flow {
                                id: onlineAlbumsGrid
                                width: parent.width
                                spacing: 16
                                readonly property int targetCols: Math.max(2, Math.floor((width + spacing) / (156 + spacing)))
                                readonly property real cardEdge: Math.max(124, Math.min(192,
                                    (width - spacing * (targetCols - 1)) / targetCols))
                                Repeater {
                                    model: !onlineAlbumsSection.visible ? []
                                        : (root.sortOnlineAlbumsByYear ? root.recentOnlineAlbums : root.onlineAlbums)
                                    ArtistButton {
                                        id: albumCard
                                        required property var modelData
                                        objectName: "artistOnlineAlbum-" + modelData.providerId + "-" + modelData.media.remoteId
                                        width: onlineAlbumsGrid.cardEdge
                                        height: onlineAlbumsGrid.cardEdge + 72
                                        text: String(modelData.media?.title || "")
                                        textCue: false
                                        onClicked: root.openArtistSource(modelData)
                                        transform: Translate {
                                            y: albumCard.hovered && Theme.motion ? -3 : 0
                                            Behavior on y {
                                                NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutCubic }
                                            }
                                        }
                                        background: Rectangle {
                                            radius: Theme.radiusMd
                                            color: albumCard.hovered ? Theme.glassCardHover : "transparent"
                                            border.width: (!albumCard.pointerFocus && albumCard.visualFocus) ? 2 : (albumCard.hovered ? 1 : 0)
                                            border.color: (!albumCard.pointerFocus && albumCard.visualFocus) ? Theme.focusRing
                                                : (albumCard.hovered ? Theme.glassBorder : "transparent")
                                        }
                                        contentItem: Column {
                                            padding: 6
                                            spacing: 7
                                            CoverArt {
                                                width: albumCard.width - 12
                                                height: width
                                                radius: Theme.coverRadius
                                                masked: true
                                                title: String(albumCard.modelData.media?.title || "")
                                                source: root.store.internetEnabled ? String(albumCard.modelData.media?.artworkUrl || "") : ""
                                            }
                                            LabelText {
                                                width: albumCard.width - 12
                                                text: String(albumCard.modelData.media?.title || "")
                                                font.pixelSize: 13
                                                font.weight: Font.DemiBold
                                                maximumLineCount: 2
                                                wrapMode: Text.Wrap
                                            }
                                            LabelText {
                                                width: albumCard.width - 12
                                                readonly property string yearText: Number(albumCard.modelData.media?.year || 0) > 0
                                                    ? String(albumCard.modelData.media?.year) : ""
                                                visible: !!yearText
                                                text: yearText
                                                font.pixelSize: 12
                                                color: Theme.muted
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        Column {
                            objectName: "artistOnlineSongs"
                            id: onlineSongsSection
                            width: parent.width
                            spacing: 10

                            LabelText {
                                visible: root.onlineSongs.length > 0
                                height: 24
                                text: qsTr("Canciones populares")
                                font.pixelSize: 15; font.weight: Font.DemiBold
                                color: Theme.textSecondary
                            }
                            LabelText {
                                objectName: "artistOnlinePartial"
                                width: parent.width
                                bottomPadding: 2
                                visible: root.onlineSources.some(source => {
                                    const page = onlinePages.record(source);
                                    return page.coverage !== "published" || page.incomplete
                                        || page.failed || Number.isInteger(page.next);
                                })
                                text: qsTr("Selección parcial del catálogo. La disponibilidad depende de cada plugin.")
                                color: Theme.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                            Rectangle {
                                visible: root.onlineSongs.length > 0
                                width: parent.width
                                height: onlineSongsCol.implicitHeight + 12
                                radius: Theme.radiusMd
                                color: Theme.glassCard
                                border.width: 1
                                border.color: Theme.glassBorder

                                Column {
                                    id: onlineSongsCol
                                    x: 6; y: 6
                                    width: parent.width - 12
                                    spacing: 2
                                    Repeater {
                                        readonly property int songLimit: Math.max(8, root.onlineVisibleCount)
                                        model: onlineSongsSection.visible ? root.onlineSongs.slice(0, songLimit) : []
                                        PluginEntry {
                                            id: onlineEntry
                                            required property var modelData
                                            objectName: "artistOnlineTrack-" + modelData.provider.providerId + "-" + modelData.media.remoteId
                                            width: parent.width
                                            store: root.store
                                            sourceId: modelData.provider.providerId
                                            providerLabel: modelData.provider.providerLabel
                                            media: modelData.media
                                            kind: "track"
                                            busy: root.store.pluginPlayPending === true
                                            tile: false; number: 0
                                            capabilities: (modelData.provider.source.capabilities || []).filter(cap =>
                                                cap !== "download" || modelData.provider.source.sessionOnly !== true)
                                            onActivated: item => root.store.playPluginTrack(sourceId, item, true)
                                            onDownload: item => root.store.downloadPluginTrack(sourceId, item)
                                        }
                                    }
                                }
                            }
                            Flow {
                                width: parent.width
                                spacing: 8
                                topPadding: 4
                                ActionButton {
                                    objectName: "artistOnlineMore"
                                    visible: root.onlineSongs.length > Math.max(8, root.onlineVisibleCount)
                                    small: true; text: qsTr("Mostrar más canciones")
                                    onClicked: root.onlineVisibleCount = Math.max(root.onlineVisibleCount, 8) + 12
                                }
                                Repeater {
                                    model: onlinePages.paged
                                    ActionButton {
                                        required property var modelData
                                        readonly property var page: onlinePages.record(modelData)
                                        objectName: "artistOnlineNextPage-" + modelData.providerId
                                        visible: page.loading || page.failed || Number.isInteger(page.next)
                                        enabled: !page.loading && onlinePages.inFlight < onlinePages.availableSlots
                                        small: true
                                        text: page.loading ? qsTr("Cargando…")
                                            : page.failed ? qsTr("Reintentar")
                                            : (root.onlineSources.length > 1
                                                ? qsTr("Cargar más de %1").arg(modelData.providerLabel)
                                                : qsTr("Cargar más"))
                                        onClicked: { root.onlineVisibleCount += 12; onlinePages.more(modelData); }
                                    }
                                }
                                Repeater {
                                    model: root.onlineSources.length > 1 ? root.onlineSources : []
                                    ActionButton {
                                        required property var modelData
                                        small: true
                                        text: qsTr("Ver todo (%1)").arg(modelData.providerLabel)
                                        onClicked: root.openArtistSource(modelData)
                                    }
                                }
                            }
                        }

                        Column {
                            objectName: "artistOnlinePlaylists"
                            width: parent.width
                            spacing: 12
                            visible: root.onlinePlaylists.length > 0

                            LabelText {
                                height: 24
                                text: qsTr("Listas relacionadas")
                                font.pixelSize: 15; font.weight: Font.DemiBold
                                color: Theme.textSecondary
                            }
                            Flow {
                                id: onlinePlaylistsGrid
                                width: parent.width
                                spacing: 16
                                readonly property int targetCols: Math.max(2, Math.floor((width + spacing) / (152 + spacing)))
                                readonly property real cardEdge: Math.max(120, Math.min(176,
                                    (width - spacing * (targetCols - 1)) / targetCols))
                                Repeater {
                                    model: onlinePlaylistsGrid.visible ? root.onlinePlaylists : []
                                    ArtistButton {
                                        id: plCard
                                        required property var modelData
                                        width: onlinePlaylistsGrid.cardEdge
                                        height: onlinePlaylistsGrid.cardEdge + 46
                                        text: String(modelData.media?.title || "")
                                        textCue: false
                                        onClicked: root.openArtistSource(modelData)
                                        transform: Translate {
                                            y: plCard.hovered && Theme.motion ? -3 : 0
                                            Behavior on y {
                                                NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutCubic }
                                            }
                                        }
                                        background: Rectangle {
                                            radius: Theme.radiusMd
                                            color: plCard.hovered ? Theme.glassCardHover : "transparent"
                                            border.width: (!plCard.pointerFocus && plCard.visualFocus) ? 2 : (plCard.hovered ? 1 : 0)
                                            border.color: (!plCard.pointerFocus && plCard.visualFocus) ? Theme.focusRing
                                                : (plCard.hovered ? Theme.glassBorder : "transparent")
                                        }
                                        contentItem: Column {
                                            padding: 6
                                            spacing: 7
                                            CoverArt {
                                                width: plCard.width - 12; height: width
                                                radius: Theme.coverRadius; masked: true
                                                title: String(plCard.modelData.media?.title || "")
                                                source: root.store.internetEnabled ? String(plCard.modelData.media?.artworkUrl || "") : ""
                                            }
                                            LabelText {
                                                width: plCard.width - 12
                                                text: String(plCard.modelData.media?.title || "")
                                                font.pixelSize: 13; font.weight: Font.DemiBold
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        Column {
                            objectName: "artistOnlineSimilar"
                            width: parent.width
                            spacing: 12
                            visible: root.onlineSimilarArtists.length > 0

                            LabelText {
                                height: 24
                                text: qsTr("Artistas similares")
                                font.pixelSize: 15; font.weight: Font.DemiBold
                                color: Theme.textSecondary
                            }
                            Flow {
                                width: parent.width
                                spacing: 16
                                Repeater {
                                    model: root.onlineSimilarArtists.slice(0, 12)
                                    ArtistButton {
                                        id: simCard
                                        required property var modelData
                                        width: 118; height: 150
                                        text: String(modelData.media?.name || "")
                                        textCue: false
                                        onClicked: root.openArtistSource(modelData)
                                        transform: Translate {
                                            y: simCard.hovered && Theme.motion ? -3 : 0
                                            Behavior on y {
                                                NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutCubic }
                                            }
                                        }
                                        background: Rectangle {
                                            radius: Theme.radiusMd
                                            color: simCard.hovered ? Theme.glassCardHover : "transparent"
                                            border.width: (!simCard.pointerFocus && simCard.visualFocus) ? 2 : (simCard.hovered ? 1 : 0)
                                            border.color: (!simCard.pointerFocus && simCard.visualFocus) ? Theme.focusRing
                                                : (simCard.hovered ? Theme.glassBorder : "transparent")
                                        }
                                        contentItem: Column {
                                            padding: 6
                                            spacing: 8
                                            CoverArt {
                                                width: 102; height: 102
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                radius: width / 2; masked: true
                                                title: String(simCard.modelData.media?.name || "")
                                                source: root.store.internetEnabled ? String(simCard.modelData.media?.artworkUrl || "") : ""
                                            }
                                            LabelText {
                                                width: simCard.width - 12
                                                horizontalAlignment: Text.AlignHCenter
                                                text: String(simCard.modelData.media?.name || "")
                                                font.pixelSize: 12; font.weight: Font.DemiBold
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Active plugin not yet verified for this artist: calm, elevated discovery card.
                    Rectangle {
                        id: discoverRow
                        width: parent.width
                        visible: root.store.internetEnabled && root.onlineSources.length === 0 && root.availableArtistSources.length > 0
                        readonly property bool narrow: width < 500
                        height: visible ? (narrow
                            ? discoverCopy.implicitHeight + (discoverBtn.visible ? discoverBtn.height + 14 : 0) + 32
                            : Math.max(discoverCopy.implicitHeight, discoverBtn.visible ? discoverBtn.height : 0) + 32) : 0
                        radius: Theme.radiusMd
                        color: Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder

                        Column {
                            id: discoverCopy
                            anchors.left: parent.left
                            anchors.leftMargin: 18
                            anchors.right: (!discoverRow.narrow && discoverBtn.visible) ? discoverBtn.left : parent.right
                            anchors.rightMargin: (!discoverRow.narrow && discoverBtn.visible) ? 16 : 18
                            y: discoverRow.narrow ? 16 : (parent.height - height) / 2
                            spacing: 4

                            Row {
                                width: parent.width
                                spacing: 8
                                LabelText {
                                    id: discoverTitle
                                    text: qsTr("Del artista")
                                    font.family: Theme.display
                                    font.pixelSize: 18; font.bold: true; font.letterSpacing: -0.3
                                    width: Math.min(implicitWidth, parent.width)
                                }
                                LabelText {
                                    visible: !!root.discoverProviderTitle && !root.hasCatalogTab
                                        && discoverTitle.width + implicitWidth + 8 <= parent.width
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: qsTr("vía %1").arg(root.discoverProviderTitle)
                                    font.pixelSize: 12
                                    color: Theme.muted
                                }
                            }
                            LabelText {
                                objectName: "artistOnlineLinkStatus"
                                width: parent.width
                                wrapMode: Text.WordWrap
                                font.pixelSize: 13
                                lineHeight: 1.35
                                color: Theme.textSecondary
                                text: root.checkingArtistSources
                                    ? qsTr("Buscando lanzamientos y canciones…")
                                        : root.unverifiedArtistSources
                                            ? qsTr("No se pudo vincular automáticamente este artista. Puedes reintentar o explorar el catálogo.")
                                            : qsTr("Explora lanzamientos adicionales sin mezclar tu biblioteca.")
                            }
                        }

                        Row {
                            id: discoverBtn
                            visible: root.primary.length > 0 || root.unverifiedArtistSources
                            x: discoverRow.narrow ? 18 : Math.max(18, parent.width - width - 18)
                            y: discoverRow.narrow ? discoverCopy.y + discoverCopy.implicitHeight + 12
                                                  : (parent.height - height) / 2
                            spacing: 8

                            ActionButton {
                                objectName: "artistRetryOnline"
                                visible: !root.checkingArtistSources && root.unverifiedArtistSources
                                small: true
                                icon: "refresh"
                                text: qsTr("Reintentar")
                                onClicked: root.retryHybridSources()
                            }
                            ActionButton {
                                objectName: "artistFindOnline"
                                visible: root.primary.length > 0
                                small: true
                                icon: "search"
                                text: qsTr("Explorar catálogo")
                                onClicked: root.findOnline(root.artist)
                            }
                        }
                    }
                }

                ArtistProfile {
                    id: profile
                    objectName: "artistNotesBody"
                    width: parent.width
                    viewport: details
                    store: root.store
                    allowNameKeyedPluginPhoto: false
                    biographyShownAbove: !!root.heroBioSummary
                    verifiedProviderPhoto: root.verifiedArtistArtwork
                    artist: details.displayArtist
                    info: details.browsing ? null : root.info
                    onChoose: name => root.choose(name)
                }
            }
        }
    }
}
