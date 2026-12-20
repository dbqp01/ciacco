pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import Ciacco.Desktop

Item {
    id: root
    objectName: "artistsView"
    required property var store
    property string providerFilter: ""
    property var onlineContext: null
    property var onlineReplies: ({})
    property int onlineVisibleCount: 3
    signal findOnline(string name)
    signal openArtistSource(var row)
    function sourceIdentity(row) {
        return JSON.stringify([row.providerId, row.media.remoteId || ""]);
    }
    readonly property var onlineSources: store.internetEnabled === false ? []
        : (onlineContext?.providers || []).filter(row =>
            store.searchSources.some(source => source.id === row.providerId))
    ArtistTrackPages {
        id: onlinePages
        providers: root.onlineSources
    }
    onOnlineContextChanged: {
        onlineReplies = {};
        onlineVisibleCount = 3;
        if (onlineContext) Qt.callLater(requestOnlineArtist);
    }
    function requestOnlineArtist() {
        for (const row of onlineSources) {
            if (row.media.remoteId && !onlineContext?.requested[sourceIdentity(row)])
                core.openPluginArtist(row.providerId, row.media.remoteId);
        }
    }
    function onlineCreditKey(value) {
        return String(value || "").normalize("NFD").toLowerCase()
            .replace(/([a-z])[\u0300-\u036f]+/g, "$1").trim();
    }
    Connections {
        target: core
        function onPluginArtistReady(pluginId, result) {
            const row = root.onlineSources.find(candidate => candidate.providerId === pluginId
                && candidate.media.remoteId === result.artist?.remoteId);
            if (!row) return;
            const replies = Object.assign({}, root.onlineReplies);
            replies[root.sourceIdentity(row)] = Array.from(result.tracks || []).slice(0, 120);
            root.onlineReplies = replies;
        }
    }
    readonly property var onlineSongs: {
        const rows = [], seen = new Set();
        for (const provider of onlineSources) {
            const name = onlineCreditKey(provider.media.name || provider.media.title);
            const add = media => {
                if (!media?.remoteId || !media.artists?.some(credit => onlineCreditKey(credit) === name)) return;
                const key = JSON.stringify([provider.providerId, media.remoteId]);
                if (seen.has(key)) return;
                seen.add(key);
                const local = store.localMatchForRemote(media);
                if (local && onlineCreditKey(local.title) === onlineCreditKey(media.title)
                        && (!media.album || !local.albumTitle
                            || onlineCreditKey(local.albumTitle) === onlineCreditKey(media.album))) return;
                rows.push({ provider, media: Object.assign({}, media, { kind: "track" }) });
            };
            for (const track of (onlineContext?.tracks || [])) {
                if (track.providerId === provider.providerId) add(track.media);
            }
            for (const media of (onlineReplies[sourceIdentity(provider)] || [])) add(media);
            for (const media of (onlinePages.record(provider).tracks || [])) add(media);
        }
        return rows;
    }
    readonly property var providers: typeof store.unifiedLibraryProviders === "function"
        ? store.unifiedLibraryProviders() : []
    readonly property bool unified: (store.streamingSources || []).length > 0
        || providers.length > 1
    readonly property var providerChoices: unified
        ? [{ id: "", name: qsTr("Todo"), lossless: false }].concat(providers) : []
    readonly property var artistEntries: typeof store.unifiedLibraryCollections === "function"
        ? store.unifiedLibraryCollections("artist", providerFilter) : store.artists

    readonly property string artist: {
        const key = (store.selectedArtist || "").toLowerCase();
        return key ? store.artists.find(a => a.name.toLowerCase() === key)?.name || "" : "";
    }
    readonly property var info: artist ? store.artistInfoFor(artist) : null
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
    readonly property int libraryAlbumCount: typeof store.unifiedLibraryCollections === "function"
        ? store.unifiedLibraryCollections("album", "").length : store.albums.length
    readonly property int libraryTrackCount: typeof store.unifiedLibraryTracks === "function"
        ? store.unifiedLibraryTracks("").length : store.tracks.length
    readonly property string librarySummary: albumCount(libraryAlbumCount) + "  ·  " + songCount(libraryTrackCount)
    readonly property int albums: artist ? albumGroups.main.length : libraryAlbumCount
    readonly property int tracks: artist ? songs.main.length : libraryTrackCount
    readonly property string summary: {
        if (!artist) return librarySummary;
        const parts = [];
        if (albums) parts.push(albumCount(albums));
        if (tracks) parts.push(songCount(tracks));
        if (songs.guest.length) parts.push(songs.guest.length === 1 ? qsTr("1 participación")
            : qsTr("%1 participaciones").arg(songs.guest.length));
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

    onArtistChanged: {
        albumKey = "";
        detailPane.item?.positionViewAtBeginning();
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
        height: 32
        width: label.implicitWidth + 24
        contentItem: LabelText {
            id: label
            text: filterButton.text; font.pixelSize: 14; font.weight: Font.DemiBold
            horizontalAlignment: Text.AlignHCenter; color: root.ink
        }
        background: Rectangle {
            radius: Theme.radiusSm
            color: filterButton.hovered ? Theme.hover : directory.selected
            border.color: (!filterButton.pointerFocus && filterButton.visualFocus) ? Theme.focusRing : "transparent"
        }
    }

    component HeroAction: ArtistButton {
        id: control
        property bool main: false
        required property string glyph
        height: 44
        width: Math.max(main ? 145 : 132, caption.implicitWidth + 70)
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
                    name: control.glyph
                    gesture: control.gesture
                    width: control.main ? 18 : 17; height: width
                    anchors.verticalCenter: parent.verticalCenter
                    filled: control.main; color: caption.color
                }
                LabelText {
                    id: caption
                    visible: !!control.text
                    text: control.text; font.pixelSize: 15; font.weight: Font.Bold
                    color: control.main ? Theme.readableInk(root.accent) : Theme.text
                }
            }
        }
        background: Rectangle {
            radius: Theme.radiusSm
            color: control.main ? (control.hovered ? Qt.lighter(root.accent, 1.07) : root.accent)
                : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, control.hovered ? 0.18 : 0.12)
            border.color: (!control.pointerFocus && control.visualFocus) ? Theme.focusRing : "transparent"
            border.width: (!control.pointerFocus && control.visualFocus) ? 2 : 0
        }
    }

    ArtistIndex {
        id: directory
        width: 300
        height: parent.height
        store: root.store; artist: root.artist
        artists: root.artistEntries
        libraryCovers: root.libraryCovers
        providerPortrait: root.providerPortrait
        accent: root.accent; ink: root.ink
        onChoose: name => root.choose(name)
        onPlay: name => root.playArtist(name)
    }

    // Keep the visible virtualized overview alive while the detail shows
    // songs. Replacing the overview's model destroyed ready image delegates
    // and flashed the initials on every return.
    Loader {
        anchors.left: directory.right; anchors.right: parent.right
        height: parent.height
        property bool visited: false
        active: visible || visited
        visible: !root.artist
        enabled: visible
        onLoaded: visited = true
        sourceComponent: ArtistPane { browsing: true }
    }

    Loader {
        id: detailPane
        anchors.left: directory.right; anchors.right: parent.right
        height: parent.height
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
        readonly property bool stacked: width <= 560
        readonly property int columns: Math.max(1, Math.floor((width - 36 + 14) / (124 + 14)))
        readonly property real cardWidth: Math.max(1, (width - 36 - 14 * (columns - 1)) / columns)
        readonly property int gridRows: Math.ceil(root.artistEntries.length / columns)
        model: browsing ? gridRows : root.songs.rows.length
        keyNavigationEnabled: false
        // A list normally pins the first song when its header grows. An artist
        // switch should reveal the portrait, without resetting a scrolled list.
        property bool showingHero: true
        onContentYChanged: {
            schedulePortraitWindow();
            if (headerItem && headerItem.height === headerItem.lastHeight)
                showingHero = atYBeginning;
        }
        // Inspect the instantiated rows, never the full library. Remote tiles have
        // provider-scoped IDs and must not be matched to local names.
        readonly property bool mayPrefetch: browsing && visible && root.visible
            && root.store.section === "artists" && root.store.internetEnabled === true
            && root.store.settings?.downloadArtistInformation === true
            && typeof root.store.prefetchArtistPhotos === "function"
        property string photoWindow: ""
        function schedulePortraitWindow() {
            if (mayPrefetch && portraitTimer) portraitTimer.restart();
            else if (photoWindow) {
                photoWindow = "";
                root.store.prefetchArtistPhotos([]);
            }
        }
        function submitPortraitWindow() {
            if (!mayPrefetch) return;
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
            const key = JSON.stringify(names);
            if (photoWindow !== key && (names.length || photoWindow)) {
                photoWindow = key;
                root.store.prefetchArtistPhotos(names);
            }
        }
        Timer { id: portraitTimer; interval: 180; onTriggered: details.submitPortraitWindow() }
        onMayPrefetchChanged: schedulePortraitWindow()
        onWidthChanged: schedulePortraitWindow()
        onHeightChanged: schedulePortraitWindow()
        Component.onCompleted: schedulePortraitWindow()
        Connections {
            target: root
            function onArtistEntriesChanged() { details.schedulePortraitWindow() }
        }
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
            Item {
                id: hero
                objectName: "artistHero"
                readonly property real inset: details.stacked ? 20 : 32
                readonly property real topInset: details.stacked ? 6 : 72 - Theme.titlebarHeight
                readonly property real base: details.stacked ? 20 : 28
                readonly property bool canBlur: GraphicsInfo.api !== GraphicsInfo.Software
                                                && GraphicsInfo.api !== GraphicsInfo.Unknown
                width: parent.width
                height: topInset + base + (details.stacked ? portrait.width + 16 + copy.height
                                                        : Math.max(portrait.width, copy.height))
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
                        Qt.rgba(root.accent.r, root.accent.g, root.accent.b, Theme.light ? 0.22 : 0.19))
                    onWashChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.reset();
                        if (!width || !height) return;
                        ctx.scale(width * 1.2, height * 1.4);
                        const radial = ctx.createRadialGradient(0, 0, 0, 0, 0, 0.70);
                        radial.addColorStop(0, wash);
                        radial.addColorStop(1, Qt.rgba(wash.r, wash.g, wash.b, 0));
                        ctx.fillStyle = radial;
                        ctx.fillRect(0, 0, 1, 1);
                    }
                }
                // Blur a small cropped texture once; stretching a tiny image
                // straight to the hero width distorted the portrait.
                Image {
                    anchors.centerIn: parent
                    width: 144; height: 144
                    scale: Math.max(hero.width, hero.height) / width
                    source: portrait.photo
                    sourceSize: Qt.size(144, 144)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    smooth: true
                    visible: !!portrait.photo
                    opacity: 0.34
                    layer.enabled: visible && hero.canBlur
                    layer.effect: MultiEffect {
                        blurEnabled: true
                        blur: 1
                        blurMax: 48
                        saturation: Theme.dark ? 0.55 : 0.65
                        brightness: -0.04
                    }
                }
                Repeater {
                    model: portrait.hasSleeve ? 0 : 2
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
                    enabled: root.visible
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
                    libraryArtwork: root.libraryCovers.get(details.displayArtist.toLowerCase()) || ""
                    lift: portraitArrival.crest
                    store: root.store; artist: details.displayArtist; accent: root.accent
                    x: hero.inset
                    y: details.stacked ? hero.topInset : hero.height - hero.base - width
                    width: details.stacked ? 112 : details.width <= 860 ? 150 : 200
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
                    LabelText {
                        opacity: kickerRise.progress
                        transform: Rise { id: kickerRise; delay: 30 }
                        text: (details.browsing ? qsTr("Biblioteca") : qsTr("Artista")).toUpperCase()
                        color: root.ink
                        height: 15; font.pixelSize: 11; font.letterSpacing: 1.7; font.weight: Font.Bold
                    }
                    LabelText {
                        id: title
                        opacity: titleRise.progress
                        transform: Rise { id: titleRise; delay: 70 }
                        objectName: "artistHeroName"
                        width: parent.width
                        text: details.displayArtist || qsTr("Todos los artistas")
                        height: Math.ceil(font.pixelSize * 1.02) * Math.max(1, lineCount)
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        readonly property int titleSize: details.stacked ? 30 : details.width <= 860 ? 44 : 56
                        font.pixelSize: titleSize; font.bold: true; font.letterSpacing: -0.035 * titleSize
                        ToolTip.visible: truncated && titleHover.hovered
                        ToolTip.text: text
                        HoverHandler { id: titleHover }
                    }
                    LabelText {
                        opacity: summaryRise.progress
                        transform: Rise { id: summaryRise; delay: 110 }
                        objectName: "artistHeroSummary"
                        width: parent.width; height: 15 * Math.max(1, lineCount)
                        text: (details.browsing ? root.librarySummary : root.summary).toUpperCase()
                        font.pixelSize: 11; font.letterSpacing: 0.95; font.weight: Font.Bold
                        wrapMode: Text.WordWrap
                        color: Theme.accentWash(Theme.text, Theme.bg, .16, 1)
                    }
                    Item {
                        opacity: actionsRise.progress
                        transform: Rise { id: actionsRise; delay: 150 }
                        visible: !details.browsing && root.primary.length > 0
                        width: parent.width; height: actions.implicitHeight + 6
                        Flow {
                            id: actions
                            width: parent.width; y: 6; spacing: 10
                            HeroAction {
                                objectName: "artistPlay"
                                text: qsTr("Reproducir"); glyph: "play"; main: true
                                onClicked: root.store.playTracksList(root.primary, 0)
                            }
                            HeroAction {
                                objectName: "artistShuffle"
                                text: qsTr("Aleatorio"); glyph: "shuffle"
                                onClicked: root.store.shuffleTracksList(root.primary)
                            }
                            HeroAction {
                                objectName: "artistFindOnline"
                                visible: !root.onlineContext && root.store.internetEnabled !== false
                                    && (root.store.searchSources || []).length > 0
                                text: qsTr("Buscar en fuentes"); glyph: "search"
                                width: Math.min(actions.width, 174)
                                onClicked: root.findOnline(root.artist)
                            }
                            HeroAction {
                                id: notes
                                objectName: "artistNotes"
                                text: compact ? "" : qsTr("Ver ficha"); glyph: "info"
                                readonly property bool compact: actions.width < 430
                                width: compact ? height : 132
                                Accessible.name: qsTr("Ver ficha del artista")
                                ToolTip.visible: compact && hovered
                                ToolTip.text: Accessible.name
                                onClicked: {
                                    // Reach the liner notes even after hundreds of virtual rows.
                                    details.positionViewAtEnd();
                                    details.forceLayout();
                                    const y = details.footerItem.y;
                                    details.contentY = Math.max(details.originY, Math.min(details.contentY, y));
                                    if (visualFocus) details.footerItem.focusNotes();
                                }
                            }
                        }
                    }
                }
            }
            ActionButton {
                objectName: "catalogueFrom-artists"
                x: details.stacked ? 20 : 32
                visible: details.browsing && (root.store.streamingSources || []).length > 0
                text: qsTr("Explorar")
                Accessible.name: qsTr("Explorar artistas de tus plugins")
                icon: "search"
                small: true
                onClicked: root.store.browseCatalogue("artist")
            }
            Flow {
                objectName: "artistProviders"
                visible: details.browsing && root.unified && root.providerChoices.length > 1
                x: details.stacked ? 20 : 32
                width: parent.width - x * 2
                height: visible ? 32 : 0
                spacing: 6

                Repeater {
                    model: root.providerChoices

                    ArtistButton {
                        id: providerChip
                        required property var modelData
                        readonly property bool selected: root.providerFilter === modelData.id
                        objectName: "artistProvider-" + (modelData.id || "all")
                        text: (modelData.name || qsTr("Plugin")) + (modelData.lossless ? "  Lossless" : "")
                        height: 28
                        horizontalPadding: 11
                        Accessible.selected: selected
                        onClicked: root.providerFilter = modelData.id
                        background: Rectangle {
                            radius: 14
                            color: providerChip.selected ? Theme.accentSoft
                                : providerChip.hovered ? Theme.hover : Theme.glassCard
                            border.width: 1
                            border.color: (!providerChip.pointerFocus && providerChip.visualFocus) ? Theme.focusRing
                                : providerChip.selected ? Theme.accentGlow : Theme.glassBorder
                        }
                        contentItem: LabelText {
                            text: providerChip.text
                            font.pixelSize: 12
                            font.weight: providerChip.selected ? Font.DemiBold : Font.Medium
                            color: providerChip.selected ? Theme.text : Theme.textSecondary
                            horizontalAlignment: Text.AlignHCenter
                        }
                    }
                }
            }
            Item { width: 1; height: 8; visible: details.browsing }
            ArtistShelf {
                width: parent.width
                store: root.store; artist: details.displayArtist
                albums: details.browsing ? [] : root.albumGroups.main
                selectedKey: root.albumKey; selection: directory.selected
                onToggle: key => root.toggleAlbum(key)
            }
            ArtistShelf {
                width: parent.width
                store: root.store; artist: details.displayArtist
                albums: details.browsing ? [] : root.albumGroups.guest; featured: true
                selectedKey: root.albumKey; selection: directory.selected
                onToggle: key => root.toggleAlbum(key)
            }
            Column {
                objectName: "artistOnlineSongs"
                x: details.stacked ? 20 : 32
                width: parent.width - x * 2
                spacing: 6
                visible: !details.browsing && !root.filteredAlbum && root.onlineSources.length > 0

                LabelText {
                    width: parent.width; height: 38
                    text: qsTr("Canciones de tus fuentes")
                    font.pixelSize: 20; font.bold: true
                }
                Repeater {
                    model: parent.visible ? root.onlineSongs.slice(0, root.onlineVisibleCount) : []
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
                Flow {
                    width: parent.width
                    spacing: 8
                    ActionButton {
                        objectName: "artistOnlineMore"
                        visible: root.onlineSongs.length > root.onlineVisibleCount
                        small: true; text: qsTr("Mostrar más canciones")
                        onClicked: root.onlineVisibleCount += 12
                    }
                    Repeater {
                        model: onlinePages.paged
                        ActionButton {
                            required property var modelData
                            readonly property var page: onlinePages.record(modelData)
                            objectName: "artistOnlineNextPage-" + modelData.providerId
                            visible: page.loading || page.failed || Number.isInteger(page.next)
                            enabled: !page.loading
                            small: true
                            text: page.loading ? qsTr("Cargando canciones de %1…").arg(modelData.providerLabel)
                                : page.failed ? qsTr("Reintentar en %1").arg(modelData.providerLabel)
                                : qsTr("Cargar más de %1").arg(modelData.providerLabel)
                            onClicked: { root.onlineVisibleCount += 12; onlinePages.more(modelData); }
                        }
                    }
                    Repeater {
                        model: root.onlineSources
                        ActionButton {
                            required property var modelData
                            small: true
                            text: qsTr("Ver en %1").arg(modelData.providerLabel)
                            onClicked: root.openArtistSource(modelData)
                        }
                    }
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
                font.pixelSize: 14; color: directory.muted
                horizontalAlignment: Text.AlignHCenter
            }
        }

        delegate: Item {
            id: line
            required property int index
            readonly property var modelData: details.browsing ? null : root.songs.rows[index]
            readonly property bool portraitRow: details.browsing
            readonly property int offset: index * details.columns
            Component.onCompleted: if (portraitRow) details.schedulePortraitWindow()
            width: details.width
            readonly property bool songRow: !!modelData
            height: songRow ? (modelData.track ? 48 : 60) : Math.min(details.cardWidth, 168) + 64

            Row {
                x: 18; spacing: 14
                Repeater {
                    model: details.browsing ? Math.max(0, Math.min(details.columns, root.artistEntries.length - line.offset)) : 0
                    ArtistButton {
                        id: tile
                        required property int index
                        readonly property var entry: root.artistEntries[line.offset + index]
                        readonly property string providerPhoto: root.providerPortrait(entry)
                        objectName: "artistTile-" + (line.offset + index)
                        width: details.cardWidth; height: line.height - 18
                        text: entry?.name || ""
                        onClicked: {
                            if (!entry) return;
                            if (entry.local === false && entry.source?.id
                                    && typeof root.store.openPluginHomeDetail === "function")
                                root.store.openPluginHomeDetail(entry.source.id, entry);
                            else
                                root.choose(entry.name);
                        }
                        onActiveFocusChanged: if (activeFocus) details.positionViewAtIndex(line.index, ListView.Contain)
                        background: Rectangle {
                            radius: 8
                            color: "transparent"
                            border.color: (!tile.pointerFocus && tile.visualFocus) ? Theme.focusRing : "transparent"
                        }
                        transform: Translate {
                            y: tile.hovered && Theme.motion ? -3 : 0
                            Behavior on y {
                                NumberAnimation { duration: Theme.motion ? 180 : 0; easing.type: Easing.OutCubic }
                            }
                        }
                        contentItem: Item {
                            CoverArt {
                                width: Math.min(parent.width, 168); height: width
                                anchors.horizontalCenter: parent.horizontalCenter
                                radius: width / 2
                                masked: true
                                visible: !!tile.providerPhoto
                                title: tile.text
                                source: tile.providerPhoto
                            }
                            ArtistPortrait {
                                id: photo
                                objectName: "artistTilePortrait"
                                retainSleeve: true
                                localPhoto: tile.entry?.local !== false
                                width: Math.min(parent.width, 168); height: width
                                anchors.horizontalCenter: parent.horizontalCenter
                                store: root.store; artist: tile.text; accent: root.accent
                                libraryArtwork: root.libraryCovers.get(tile.text.toLowerCase()) || ""
                                lift: tile.gesture.approach - .6 * tile.gesture.press
                                scale: 1 + .025 * lift
                                visible: !tile.providerPhoto
                            }
                            LabelText {
                                y: photo.height + 8
                                width: parent.width; height: 19
                                text: tile.text
                                horizontalAlignment: Text.AlignHCenter
                                font.pixelSize: 13; font.weight: Font.Bold
                            }
                            LabelText {
                                y: photo.height + 29
                                width: parent.width; height: 17
                                text: tile.entry ? directory.entryMeta(tile.entry) : ""
                                horizontalAlignment: Text.AlignHCenter
                                font.pixelSize: 12; color: directory.muted
                            }
                        }
                    }
                }
            }
            Loader {
                x: 20; width: parent.width - 40
                active: line.songRow && !!line.modelData?.track
                sourceComponent: TrackRow {
                    objectName: "artistTrack-" + line.index
                    artistDetail: true
                    currentBackground: directory.selected
                    showAlbum: (root.Window.window?.width || root.width) > 1100
                    store: root.store
                    track: line.modelData?.track
                    index: line.modelData?.position ?? 0
                    externalPlayback: true
                    onPlayRequested: root.store.playTracksList(line.modelData.list, index)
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
                        font.pixelSize: 20; font.bold: true; font.letterSpacing: -0.4
                    }
                    LabelText {
                        id: count
                        x: caption.x + caption.width + 10; y: 18; height: 36
                        text: line.modelData?.list.length || 0
                        font.family: Theme.editorial; font.italic: true; font.pixelSize: 14
                        font.features: { "tnum": 1 }
                        color: directory.muted
                    }
                    LabelText {
                        visible: section.featured
                        x: count.x + count.width + 10; y: 18; height: 36
                        width: Math.max(0, parent.width - x - (mini.visible ? 54 : 12))
                        text: qsTr("Participaciones en canciones de otros artistas")
                        color: directory.muted; font.pixelSize: 14
                    }
                    ArtistButton {
                        id: mini
                        objectName: "artistPlayFeatures"
                        visible: section.featured && root.songs.main.length > 0
                        x: parent.width - 44; y: 20
                        width: 32; height: 32; padding: 9; horizontalPadding: 9
                        text: qsTr("Reproducir colaboraciones")
                        background: Rectangle {
                            radius: width / 2; color: mini.hovered ? Theme.hover : directory.selected
                            border.color: (!mini.pointerFocus && mini.visualFocus) ? Theme.focusRing : "transparent"
                        }
                        textCue: false
                        contentItem: AppIcon { gesture: mini.gesture; name: "play"; filled: true; color: root.ink }
                        onClicked: root.store.playTracksList(line.modelData.list, 0)
                    }
                }
            }
        }

        // The library already shows the artist and record sleeves above.
        // Keep the editorial page below the songs, in the same scroller.
        footer: Item {
            width: details.width
            height: details.browsing ? 0 : profile.height + 18
            visible: !details.browsing
            function focusNotes() { profile.focusSource(); }
            ArtistProfile {
                id: profile
                objectName: "artistNotesBody"
                x: details.stacked ? 20 : 32
                y: 18
                width: Math.max(1, parent.width - 2 * x)
                viewport: details
                store: root.store
                artist: details.displayArtist
                info: details.browsing ? null : root.info
                onChoose: name => root.choose(name)
            }
        }
    }
}
