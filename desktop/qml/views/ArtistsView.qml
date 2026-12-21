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
    property int onlineVisibleCount: 3
    signal findOnline(string name)
    signal openArtistSource(var row)

    function sourceIdentity(row) {
        return JSON.stringify([row.providerId, row.media.remoteId || ""]);
    }

    function creditKey(name) {
        return String(name || "").trim().toLowerCase().normalize("NFC");
    }
    function candidateCreditKey(name) {
        return creditKey(name).normalize("NFD").replace(/([a-z])[\u0300-\u036f]+/g, "$1").replace(/^(el|la|los|las) (?=\S+ \S)/, "");
    }

    readonly property var availableArtistSources: store.internetEnabled === false || providerFilter === "local" ? []
        : (store.searchSources || []).filter(source => !source.sessionOnly
            && source.capabilities?.includes("search")
            && (!store.pluginAuthBusy || !store.pluginAuthBusy[source.id]))
    readonly property var returnSources: availableArtistSources.length && artist
        && typeof store.hasVerifiedLocalArtistLink === "function" ? (onlineContext?.providers || []).filter(row =>
            availableArtistSources.some(source => source.id === row.providerId)
            && store.hasVerifiedLocalArtistLink(row.providerId,
                onlineContext?.details?.[sourceIdentity(row)]?.tracks, artist)) : []
    function evidenceKey(value) {
        // Ignore presentational Unicode formatting, including the word joiner
        // YouTube Music adds to some titles. Keep punctuation and editions:
        // PASARÁ and PASARÁ REMIX are two different titles.
        return String(value || "").normalize("NFD").toLowerCase()
            .replace(/[\u200b-\u200f\u202a-\u202e\u2060-\u206f\ufeff]/g, "")
            .replace(/([a-z])[\u0300-\u036f]+/g, "$1").replace(/\s+/g, " ").trim();
    }
    function evidenceCredits(credits, key) {
        return !!key && Array.from(credits || []).some(credit => evidenceKey(credit) === key);
    }
    readonly property var releaseEvidence: {
        const releases = Object.create(null);
        const credit = evidenceKey(artist);
        if (!visible || !credit || store.section !== "artists" || store.searchOpen) return releases;
        for (const track of (store.tracks || [])) {
            if (!evidenceCredits(track.albumArtists, credit) || !evidenceCredits(track.artists, credit)) continue;
            const release = evidenceKey(track.albumTitle), song = evidenceKey(track.title);
            if (release.length < 5 || song.length < 5) continue;
            if (!releases[release]) releases[release] = new Set();
            releases[release].add(song);
        }
        return releases;
    }
    readonly property var hybridSources: {
        if (!visible || !artist || store.section !== "artists" || store.searchOpen
                || typeof store.localArtistHasMappedSource !== "function") return [];
        const available = availableArtistSources.filter(source =>
            !returnSources.some(row => row.providerId === source.id));
        const mapped = available.filter(source => store.localArtistHasMappedSource(source.id, artist));
        if (mapped.length) return mapped.slice(0, 2);
        // Only one opted-in catalogue when there is no exact download link.
        // A second source is never queried solely because a name resembles it.
        if (returnSources.length || Object.keys(releaseEvidence).length < 2
                || typeof core.requestPluginArtistRelease !== "function") return [];
        const source = available.find(row => row.id === "yt-music") || available[0];
        return source ? [source] : [];
    }
    readonly property string hybridKey: JSON.stringify([artist, hybridSources.map(source => {
        const auth = store.pluginAuthStates?.[source.id];
        return [source.id, auth?.state || "", auth?.authenticated === true,
            store.localArtistHasMappedSource(source.id, artist)];
    }), Object.keys(releaseEvidence).sort().map(key => [key, Array.from(releaseEvidence[key]).sort()])])
    property var hybridRecords: ({})
    onHybridKeyChanged: {
        hybridRecords = {};
        onlineVisibleCount = 3;
        if (hybridSources.length) hybridDebounce.restart();
        else hybridDebounce.stop();
    }

    Timer {
        id: hybridDebounce
        interval: 200
        onTriggered: {
            if (typeof core.searchPluginCatalog !== "function"
                    || typeof core.requestPluginArtistLink !== "function") return;
            for (const source of root.hybridSources) {
                const token = core.searchPluginCatalog(source.id, root.artist, "artist", 0);
                root.rememberHybrid(source.id, { origin: root.hybridKey, token,
                    mode: root.store.localArtistHasMappedSource(source.id, root.artist) ? "download" : "releases",
                    phase: token > 0 ? "search" : "failed" });
            }
        }
    }
    function rememberHybrid(pluginId, record) {
        const copy = Object.assign({}, hybridRecords);
        copy["@" + pluginId] = record;
        hybridRecords = copy;
    }
    function activeHybrid(pluginId) {
        const record = hybridRecords["@" + pluginId];
        return record?.origin === hybridKey && hybridSources.some(source => source.id === pluginId)
            ? record : null;
    }
    function artistTrackEvidence(tracks) {
        return Array.from(tracks || []).filter(item => item?.remoteId && (!item.kind || item.kind === "track"));
    }
    function finishHybridCandidate(pluginId, record, artistId, detail, failed) {
        const checks = record.checks.map(entry => entry.media.remoteId === artistId
            ? Object.assign({}, entry, { done: true, failed, detail }) : entry);
        if (checks.some(entry => !entry.done)) {
            rememberHybrid(pluginId, Object.assign({}, record, { checks }));
            return;
        }
        const matches = checks.filter(entry => entry.detail && (record.mode === "releases"
            ? entry.detail.corroborated === true
            : store.hasVerifiedLocalArtistLink(pluginId, entry.detail.tracks, artist)));
        const winner = !checks.some(entry => entry.failed) && matches.length === 1 ? matches[0] : null;
        rememberHybrid(pluginId, Object.assign({}, record, { checks, winner,
            phase: winner ? "ready" : "unverified" }));
    }
    function probeHybridReleases(pluginId, record, entry, detail) {
        const releases = new Map(), used = new Set();
        const artistKey = evidenceKey(artist);
        // The artist-scoped response names candidate releases. A title alone
        // is not enough; independently check owned credits and tracks below.
        const local = releaseEvidence;
        const candidates = detail.albums.filter(album => album?.remoteId && local[evidenceKey(album.title)])
            .sort((a, b) => local[evidenceKey(b.title)].size - local[evidenceKey(a.title)].size);
        for (const album of candidates) {
            const key = evidenceKey(album.title);
            if (used.has(key) || releases.has(album.remoteId) || used.size >= 4) continue;
            used.add(key);
            releases.set(album.remoteId, { key, remoteId: album.remoteId });
        }
        if (releases.size < 2) {
            finishHybridCandidate(pluginId, record, entry.media.remoteId, detail, false);
            return;
        }
        const pending = Array.from(releases.values()).map(row => {
            const token = core.requestPluginArtistRelease(pluginId, row.remoteId);
            return Object.assign({}, row, { token, done: !(token > 0), failed: !(token > 0) });
        });
        if (pending.every(row => row.done)) {
            finishHybridCandidate(pluginId, record, entry.media.remoteId, detail, true);
            return;
        }
        const checks = record.checks.map(check => check.token === entry.token
            ? Object.assign({}, check, { releaseChecks: pending, releaseDetail: detail, artistKey })
            : check);
        rememberHybrid(pluginId, Object.assign({}, record, { checks }));
    }
    Connections {
        target: core
        ignoreUnknownSignals: true
        function onPluginCatalogSearchFinished(token, pluginId, payload, error) {
            const record = root.activeHybrid(pluginId);
            if (!record || record.phase !== "search" || record.token !== token) return;
            const matches = new Map();
            for (const media of (payload?.items || [])) {
                if (media.kind === "artist" && media.remoteId
                        && root.candidateCreditKey(media.name) === root.candidateCreditKey(root.artist))
                    matches.set(media.remoteId, media);
            }
            if (error || !matches.size || matches.size > 2) {
                root.rememberHybrid(pluginId, Object.assign({}, record, { phase: "unverified" }));
                return;
            }
            const checks = Array.from(matches.values()).map(media => {
                const token = core.requestPluginArtistLink(pluginId, media.remoteId);
                return { media, token, done: !(token > 0), failed: !(token > 0) };
            });
            root.rememberHybrid(pluginId, Object.assign({}, record, { checks,
                phase: checks.every(entry => entry.done) ? "unverified" : "check" }));
        }

        function onPluginArtistLinkFinished(token, pluginId, artistId, payload, error) {
            const record = root.activeHybrid(pluginId);
            if (!record || record.phase !== "check") return;
            const entry = record.checks.find(item => !item.done && item.token === token
                && item.media.remoteId === artistId);
            if (!entry) return;
            const same = !error && payload?.artist?.remoteId === artistId;
            const detail = !same ? null : {
                tracks: root.artistTrackEvidence(payload.tracks).slice(0, 120),
                albums: Array.from(payload.albums || []).slice(0, 40),
                artworkUrl: String(payload.artist?.artworkUrl || "")
            };
            if (record.mode === "releases") {
                if (same) root.probeHybridReleases(pluginId, record, entry, detail);
                else root.finishHybridCandidate(pluginId, record, artistId, null, true);
                return;
            }
            // Only probe a published page as extra evidence for a singleton.
            // Multiple namesakes must be disambiguated by their detail data.
            if (same && record.checks.length === 1
                    && !root.store.hasVerifiedLocalArtistLink(pluginId, detail.tracks, root.artist)
                    && root.hybridSources.find(source => source.id === pluginId)?.capabilities?.includes("artist_tracks")
                    && typeof core.requestPluginArtistTracks === "function") {
                const pageToken = String(core.requestPluginArtistTracks(pluginId, artistId, 0) || "");
                if (pageToken) {
                    root.rememberHybrid(pluginId, Object.assign({}, record, {
                        pageProbe: { token: pageToken, artistId, detail }, phase: "probe" }));
                    return;
                }
            }
            root.finishHybridCandidate(pluginId, record, artistId, detail, !same);
        }

        function onPluginArtistReleaseFinished(token, pluginId, albumId, result, error) {
            const record = root.activeHybrid(pluginId);
            if (!record || record.phase !== "check" || record.mode !== "releases") return;
            const entry = record.checks.find(check => !check.done && check.releaseChecks?.some(row =>
                !row.done && row.token === token && row.remoteId === albumId));
            if (!entry) return;
            const req = entry.releaseChecks.find(row => row.token === token);
            const album = result?.album;
            const evidence = root.releaseEvidence[req.key];
            const sameAlbum = !error && album?.remoteId === albumId
                && root.evidenceKey(album.title) === req.key && evidence;
            const matched = !!sameAlbum && root.evidenceCredits(album.artists, entry.artistKey)
                && root.artistTrackEvidence(result?.tracks).some(row =>
                    evidence.has(root.evidenceKey(row.title))
                    && root.evidenceCredits(row.artists, entry.artistKey));
            const releaseChecks = entry.releaseChecks.map(row => row.token === token
                ? Object.assign({}, row, { done: true, failed: !!error, matched }) : row);
            const checks = record.checks.map(check => check.token === entry.token
                ? Object.assign({}, entry, { releaseChecks }) : check);
            const updated = Object.assign({}, record, { checks });
            if (releaseChecks.some(row => !row.done)) {
                root.rememberHybrid(pluginId, updated);
                return;
            }
            const corroborated = releaseChecks.filter(row => row.matched).length >= 2;
            root.finishHybridCandidate(pluginId, updated, entry.media.remoteId,
                Object.assign({}, entry.releaseDetail, { corroborated }),
                !corroborated && releaseChecks.some(row => row.failed));
        }

        function onPluginArtistTracksReady(token, pluginId, artistId, page, result, error) {
            const record = root.activeHybrid(pluginId);
            const probe = record?.pageProbe;
            if (!probe || record.phase !== "probe" || page !== 0 || probe.token !== String(token)
                    || probe.artistId !== artistId) return;
            const verified = !error && root.store.hasVerifiedLocalArtistLink(pluginId, root.artistTrackEvidence(result?.tracks), root.artist);
            const detail = verified ? Object.assign({}, probe.detail, {
                tracks: probe.detail.tracks.concat(root.artistTrackEvidence(result.tracks).slice(0, 120)),
                firstArtistPage: result
            }) : null;
            root.finishHybridCandidate(pluginId, record, artistId, detail, !!error);
        }
    }

    readonly property var onlineSources: {
        const rows = Array.from(returnSources);
        for (const source of hybridSources) {
            const winner = activeHybrid(source.id)?.winner;
            if (winner) rows.push({ providerId: source.id, providerLabel: source.name || source.id,
                source, media: winner.media, initialArtistPage: winner.detail.firstArtistPage });
        }
        return rows;
    }
    readonly property bool checkingArtistSources: hybridSources.some(source =>
        ["search", "check", "probe"].includes(activeHybrid(source.id)?.phase))
    readonly property bool unverifiedArtistSources: hybridSources.some(source =>
        ["failed", "unverified"].includes(activeHybrid(source.id)?.phase))
    ArtistTrackPages {
        id: onlinePages
        providers: root.onlineSources
    }
    onOnlineContextChanged: onlineVisibleCount = 3
    function verifiedArtistDetail(provider) {
        return activeHybrid(provider.providerId)?.winner?.detail
            || onlineContext?.details?.[sourceIdentity(provider)] || {};
    }
    readonly property var onlineSongs: {
        const rows = [], seen = new Set();
        for (const provider of onlineSources) {
            const add = media => {
                if (!media?.remoteId) return;
                const key = JSON.stringify([provider.providerId, media.remoteId]);
                if (seen.has(key)) return;
                seen.add(key);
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
        for (const provider of onlineSources) {
            const artwork = verifiedArtistDetail(provider).artworkUrl || "";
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
    readonly property var savedEntries: typeof store.savedArtistEntries === "function"
        ? store.savedArtistEntries() : []
    readonly property bool savedOnly: providerFilter === savedFilter
    readonly property bool showSavedToggle: savedEntries.length > 0 || savedOnly
    readonly property var artistEntries: {
        if (savedOnly) return savedEntries;
        const local = Array.from(store.artists || []).map(a => Object.assign({}, a, { local: true }));
        const remoteSaved = savedEntries.filter(entry => entry.local === false);
        return local.concat(remoteSaved);
    }
    onShowSavedToggleChanged: if (!showSavedToggle && savedOnly) providerFilter = ""
    function collectionEntryMeta(entry) {
        if (!entry) return "";
        if (entry.local === false) return entry._metaLabel || "";
        const count = Number(entry.trackCount || 0);
        return count === 1 ? qsTr("1 canción") : qsTr("%1 canciones").arg(count);
    }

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
        sortOnlineAlbumsByYear = false;
        albumKey = "";
        detailPane.item?.positionViewAtBeginning();
        schedulePortraitWindow();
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
                    visible: !!control.glyph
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

    Keys.onEscapePressed: event => {
        if (root.artist) {
            root.choose("");
            event.accepted = true;
        }
    }

    // Master-detail only when an artist is selected. Browsing all artists uses
    // a single full-width collection canvas so names are never listed twice.
    ArtistIndex {
        id: directory
        visible: !!root.artist && root.width > 720
        width: root.width <= 960 ? 248 : 284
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
        id: overviewPane
        anchors.left: parent.left; anchors.right: parent.right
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
        anchors.left: directory.visible ? directory.right : parent.left
        anchors.right: parent.right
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
                readonly property real topPad: Math.max(16, 40 - Theme.titlebarHeight * 0.5)
                height: visible ? overviewContent.height + topPad + 18 : 0

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    height: parent.height + 64
                    Accessible.ignored: true
                    gradient: Gradient {
                        GradientStop { position: 0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, Theme.light ? 0.08 : 0.10) }
                        GradientStop { position: 1; color: "transparent" }
                    }
                }

                Column {
                    id: overviewContent
                    x: overviewHeader.inset
                    y: overviewHeader.topPad
                    width: Math.max(1, overviewHeader.width - overviewHeader.inset * 2)
                    spacing: 6

                    Row {
                        spacing: 7
                        LabelText {
                            text: qsTr("Tu música").toUpperCase()
                            height: 16; font.pixelSize: 10; font.weight: Font.Bold
                            font.letterSpacing: 1.6; color: root.ink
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
                            anchors.rightMargin: savedTabs.visible ? 12 : 0
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10

                            LabelText {
                                id: overviewTitle
                                objectName: "artistOverviewTitle"
                                text: root.savedOnly ? qsTr("Artistas guardados") : qsTr("Artistas")
                                font.family: Theme.display
                                font.pixelSize: details.stacked ? 26 : 30
                                font.bold: true
                                font.letterSpacing: -0.7
                                width: Math.min(implicitWidth, Math.max(1, parent.width))
                            }
                            LabelText {
                                visible: overviewTitle.width + implicitWidth + 10 <= parent.width
                                y: 6
                                text: root.collectionCountLabel
                                font.family: Theme.editorial; font.italic: true; font.pixelSize: 15
                                font.features: { "tnum": 1 }
                                color: Theme.textSecondary
                            }
                        }

                        Row {
                            id: savedTabs
                            objectName: "artistSavedTabs"
                            visible: root.showSavedToggle
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6

                            Repeater {
                                model: [
                                    { id: "", name: qsTr("Todos") },
                                    { id: root.savedFilter, name: qsTr("Guardados") }
                                ]
                                ArtistButton {
                                    id: collectionTab
                                    required property var modelData
                                    readonly property bool selected: root.providerFilter === modelData.id
                                    objectName: modelData.id === root.savedFilter ? "artistProvider-saved" : "artistProvider-all"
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
                height: visible ? implicitHeight + 28 : 0
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                font.pixelSize: 14
                text: qsTr("Usa el corazón de una ficha para guardar el artista aquí.")
            }
            LabelText {
                objectName: "artistCollectionEmpty"
                visible: details.browsing && !root.savedOnly && !root.artistEntries.length
                x: details.sideInset
                width: parent.width - x * 2
                height: visible ? implicitHeight + 28 : 0
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                font.pixelSize: 14
                text: qsTr("Añade carpetas de música para ver tus artistas aquí.")
            }

            Item {
                id: hero
                objectName: "artistHero"
                visible: !details.browsing
                readonly property real inset: details.stacked ? 20 : 32
                readonly property real topInset: (details.stacked ? 6 : 64 - Theme.titlebarHeight) + backButton.height + 10
                readonly property real base: details.stacked ? 20 : 28
                readonly property bool canBlur: GraphicsInfo.api !== GraphicsInfo.Software
                                                && GraphicsInfo.api !== GraphicsInfo.Unknown
                width: parent.width
                height: visible ? topInset + base + (details.stacked ? portrait.width + 16 + copy.height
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
                ArtistButton {
                    id: backButton
                    objectName: "artistBack"
                    x: hero.inset - 8
                    y: details.stacked ? 8 : Math.max(10, 26 - Theme.titlebarHeight * 0.4)
                    height: 30
                    width: backRow.implicitWidth + 16
                    text: qsTr("Artistas")
                    textCue: false
                    Accessible.name: qsTr("Volver a todos los artistas")
                    onClicked: root.choose("")
                    background: Rectangle {
                        radius: Theme.radiusSm
                        color: backButton.hovered ? Theme.hover : "transparent"
                        border.width: (!backButton.pointerFocus && backButton.visualFocus) ? 2 : 0
                        border.color: (!backButton.pointerFocus && backButton.visualFocus) ? Theme.focusRing : "transparent"
                    }
                    contentItem: Row {
                        id: backRow
                        anchors.centerIn: parent
                        spacing: 5
                        AppIcon {
                            name: "chevron-left"
                            width: 14; height: 14
                            anchors.verticalCenter: parent.verticalCenter
                            color: backButton.hovered ? Theme.text : Theme.textSecondary
                        }
                        LabelText {
                            text: backButton.text
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            color: backButton.hovered ? Theme.text : Theme.textSecondary
                        }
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
                    LabelText {
                        opacity: kickerRise.progress
                        transform: Rise { id: kickerRise; delay: 30 }
                        text: qsTr("Artista").toUpperCase()
                        color: root.ink
                        height: 15; font.pixelSize: 11; font.letterSpacing: 1.7; font.weight: Font.Bold
                    }
                    LabelText {
                        id: title
                        opacity: titleRise.progress
                        transform: Rise { id: titleRise; delay: 70 }
                        objectName: "artistHeroName"
                        width: parent.width
                        text: details.displayArtist
                        height: Math.ceil(font.pixelSize * 1.02) * Math.max(1, lineCount)
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        readonly property int titleSize: details.stacked ? 30 : details.width <= 860 ? 40 : 52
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
                        text: root.summary.toUpperCase()
                        font.pixelSize: 11; font.letterSpacing: 0.95; font.weight: Font.Bold
                        wrapMode: Text.WordWrap
                        color: Theme.accentWash(Theme.text, Theme.bg, .16, 1)
                    }
                    Item {
                        opacity: actionsRise.progress
                        transform: Rise { id: actionsRise; delay: 150 }
                        visible: !details.browsing && (root.primary.length > 0 || artistDislike.available)
                        width: parent.width; height: actions.implicitHeight + 6
                        Flow {
                            id: actions
                            width: parent.width; y: 6; spacing: 10
                            HeroAction {
                                objectName: "artistPlay"
                                visible: root.primary.length > 0
                                text: qsTr("Reproducir"); glyph: "play"; main: true
                                onClicked: root.store.playTracksList(root.primary, 0)
                            }
                            HeroAction {
                                objectName: "artistShuffle"
                                visible: root.primary.length > 0
                                text: qsTr("Aleatorio"); glyph: "shuffle"
                                onClicked: root.store.shuffleTracksList(root.primary)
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
                                id: notes
                                objectName: "artistNotes"
                                visible: root.primary.length > 0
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
            Flow {
                objectName: "artistQuickSections"
                visible: !details.browsing && !!details.displayArtist
                x: details.stacked ? 20 : 32
                width: parent.width - x * 2
                height: visible ? implicitHeight : 0
                spacing: 8

                ActionButton {
                    objectName: "artistJumpLocalTracks"
                    visible: root.songs.rows.length > 0
                    text: qsTr("Canciones")
                    small: true
                    focusPolicy: Qt.NoFocus
                    onClicked: details.positionViewAtIndex(0, ListView.Beginning)
                }
                ActionButton {
                    objectName: "artistJumpLocalAlbums"
                    visible: localAlbumsShelf.visible || guestAlbumsShelf.visible
                    text: qsTr("Álbumes")
                    small: true
                    focusPolicy: Qt.NoFocus
                    onClicked: {
                        const shelf = localAlbumsShelf.visible ? localAlbumsShelf : guestAlbumsShelf;
                        const y = shelf.mapToItem(details.contentItem, 0, 0).y;
                        details.contentY = Math.max(details.originY,
                            Math.min(details.originY + details.contentHeight - details.height, y));
                    }
                }
                ActionButton {
                    objectName: "artistJumpGuestTracks"
                    visible: root.songs.main.length > 0 && root.songs.guest.length > 0
                    text: qsTr("Colaboraciones")
                    small: true
                    focusPolicy: Qt.NoFocus
                    onClicked: {
                        const first = root.songs.rows.findIndex(row => row.featured && !row.track);
                        if (first >= 0) details.positionViewAtIndex(first, ListView.Beginning);
                    }
                }
                ActionButton {
                    objectName: "artistJumpOnlineAlbums"
                    visible: !root.filteredAlbum && root.onlineAlbums.length > 0
                    text: root.onlineProviderTitle ? qsTr("Álbumes en %1").arg(root.onlineProviderTitle)
                        : qsTr("Álbumes en plugins")
                    small: true
                    onClicked: {
                        details.positionViewAtEnd();
                        details.forceLayout();
                        if (!details.footerItem) return;
                        const y = details.footerItem.onlineY("albums");
                        details.contentY = Math.max(details.originY,
                            Math.min(details.originY + details.contentHeight - details.height, y));
                    }
                }
                ActionButton {
                    objectName: "artistJumpOnlineTracks"
                    visible: !root.filteredAlbum && root.onlineSources.length > 0
                    text: root.onlineProviderTitle ? qsTr("En %1").arg(root.onlineProviderTitle)
                        : qsTr("Más en plugins")
                    small: true
                    onClicked: {
                        details.positionViewAtEnd();
                        details.forceLayout();
                        if (!details.footerItem) return;
                        const y = details.footerItem.onlineY("songs");
                        details.contentY = Math.max(details.originY,
                            Math.min(details.originY + details.contentHeight - details.height, y));
                    }
                }
            }
            ArtistShelf {
                id: localAlbumsShelf
                width: parent.width
                store: root.store; artist: details.displayArtist
                albums: details.browsing ? [] : root.albumGroups.main
                selectedKey: root.albumKey; selection: directory.selected
                onToggle: key => root.toggleAlbum(key)
            }
            ArtistShelf {
                id: guestAlbumsShelf
                width: parent.width
                store: root.store; artist: details.displayArtist
                albums: details.browsing ? [] : root.albumGroups.guest; featured: true
                selectedKey: root.albumKey; selection: directory.selected
                onToggle: key => root.toggleAlbum(key)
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
            Component.onCompleted: if (portraitRow && details.visible) root.schedulePortraitWindow()
            width: details.width
            readonly property bool songRow: !!modelData
            height: songRow ? (modelData.track ? 48 : 60) : Math.min(details.cardWidth, 168) + 66

            Row {
                x: details.sideInset; spacing: details.tileGap
                y: details.browsing ? 12 : 0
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
                                text: root.collectionEntryMeta(tile.entry)
                                horizontalAlignment: Text.AlignHCenter
                                font.pixelSize: 12; color: directory.muted
                            }
                            IconButton {
                                objectName: "artistSavedRemove-" + (line.offset + tile.index)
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

        // Local albums and songs come first; connected streaming plugins
        // extend the artist natively below, right before the editorial profile.
        footer: Item {
            id: detailFooter
            width: details.width
            height: details.browsing ? 0 : footerStack.implicitHeight + 24
            visible: !details.browsing
            function focusNotes() { profile.focusSource(); }
            function notesY() { return profile.mapToItem(details.contentItem, 0, 0).y; }
            function onlineY(part) {
                const target = part === "albums" && onlineAlbumsSection.visible
                    ? onlineAlbumsSection : onlineSection;
                return target.mapToItem(details.contentItem, 0, 0).y;
            }

            Column {
                id: footerStack
                x: details.stacked ? 20 : 32
                y: 18
                width: Math.max(1, parent.width - 2 * x)
                spacing: 24

                Column {
                    id: onlineSection
                    objectName: "artistOnlineSection"
                    width: parent.width
                    spacing: 14
                    visible: !details.browsing && !root.filteredAlbum
                        && root.store.internetEnabled !== false
                        && (root.onlineSources.length > 0 || root.availableArtistSources.length > 0)

                    Rectangle { width: parent.width; height: 1; color: Theme.border; Accessible.ignored: true }

                    // Connected plugin with corroborated artist catalog.
                    Column {
                        width: parent.width
                        spacing: 14
                        visible: root.onlineSources.length > 0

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
                                    text: root.onlineProviderTitle
                                        ? qsTr("Más en %1").arg(root.onlineProviderTitle)
                                        : qsTr("Más en tus plugins")
                                    font.pixelSize: 20; font.bold: true; font.letterSpacing: -0.4
                                    width: Math.min(implicitWidth, parent.width)
                                }
                            }
                            ActionButton {
                                id: singleSourceLink
                                objectName: "artistOpenPrimarySource"
                                visible: root.onlineSources.length === 1
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                small: true
                                text: root.onlineProviderTitle
                                    ? qsTr("Ver en %1").arg(root.onlineProviderTitle)
                                    : qsTr("Ver todo")
                                onClicked: root.openArtistSource(root.onlineSources[0])
                            }
                        }

                        Column {
                            objectName: "artistOnlineAlbums"
                            id: onlineAlbumsSection
                            width: parent.width
                            spacing: 8
                            visible: root.onlineAlbums.length > 0

                            Row {
                                width: parent.width
                                spacing: 10
                                LabelText {
                                    height: 28
                                    text: qsTr("Lanzamientos")
                                    font.pixelSize: 13; font.weight: Font.DemiBold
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
                            ListView {
                                width: parent.width
                                height: 76
                                orientation: ListView.Horizontal
                                spacing: 10
                                clip: true
                                model: onlineAlbumsSection.visible
                                    ? (root.sortOnlineAlbumsByYear ? root.recentOnlineAlbums : root.onlineAlbums) : []
                                ScrollBar.horizontal: ScrollBar {}
                                delegate: PluginEntry {
                                    required property var modelData
                                    objectName: "artistOnlineAlbum-" + modelData.providerId + "-" + modelData.media.remoteId
                                    width: Math.min(270, ListView.view.width)
                                    store: root.store
                                    sourceId: modelData.providerId
                                    providerLabel: modelData.providerLabel
                                    media: modelData.media
                                    kind: "album"
                                    busy: false
                                    tile: true; number: 0
                                    capabilities: modelData.source.capabilities || []
                                    onActivated: root.openArtistSource(modelData)
                                }
                            }
                        }

                        Column {
                            objectName: "artistOnlineSongs"
                            id: onlineSongsSection
                            width: parent.width
                            spacing: 6

                            LabelText {
                                objectName: "artistOnlinePartial"
                                width: parent.width
                                height: visible ? implicitHeight + 2 : 0
                                visible: root.onlineSources.some(source => {
                                    const page = onlinePages.record(source);
                                    return page.coverage !== "published" || page.incomplete
                                        || page.failed || Number.isInteger(page.next);
                                })
                                text: qsTr("Selección parcial del catálogo. La disponibilidad depende de cada plugin.")
                                color: Theme.textSecondary
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                            Repeater {
                                model: onlineSongsSection.visible ? root.onlineSongs.slice(0, root.onlineVisibleCount) : []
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
                                topPadding: 4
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
                                        text: page.loading ? qsTr("Cargando de %1…").arg(modelData.providerLabel)
                                            : page.failed ? qsTr("Reintentar en %1").arg(modelData.providerLabel)
                                            : qsTr("Cargar más de %1").arg(modelData.providerLabel)
                                        onClicked: { root.onlineVisibleCount += 12; onlinePages.more(modelData); }
                                    }
                                }
                                Repeater {
                                    model: root.onlineSources.length > 1 ? root.onlineSources : []
                                    ActionButton {
                                        required property var modelData
                                        small: true
                                        text: qsTr("Ver en %1").arg(modelData.providerLabel)
                                        onClicked: root.openArtistSource(modelData)
                                    }
                                }
                            }
                        }
                    }

                    // Active plugin not yet verified for this artist: calm, native discovery row.
                    Item {
                        id: discoverRow
                        width: parent.width
                        visible: root.onlineSources.length === 0 && root.availableArtistSources.length > 0
                        readonly property bool narrow: width < 480
                        height: visible ? (narrow
                            ? discoverCopy.implicitHeight + (discoverBtn.visible ? discoverBtn.height + 12 : 0) + 8
                            : Math.max(discoverCopy.implicitHeight, discoverBtn.visible ? discoverBtn.height : 0) + 8) : 0

                        Column {
                            id: discoverCopy
                            anchors.left: parent.left
                            anchors.right: (!discoverRow.narrow && discoverBtn.visible) ? discoverBtn.left : parent.right
                            anchors.rightMargin: (!discoverRow.narrow && discoverBtn.visible) ? 16 : 0
                            y: discoverRow.narrow ? 4 : (parent.height - height) / 2
                            spacing: 4

                            LabelText {
                                width: parent.width
                                text: root.discoverProviderTitle
                                    ? qsTr("Más en %1").arg(root.discoverProviderTitle)
                                    : qsTr("Más en tus plugins")
                                font.pixelSize: 18; font.bold: true; font.letterSpacing: -0.3
                            }
                            LabelText {
                                objectName: "artistOnlineLinkStatus"
                                width: parent.width
                                wrapMode: Text.WordWrap
                                font.pixelSize: 13
                                color: Theme.textSecondary
                                text: root.checkingArtistSources
                                    ? qsTr("Buscando grabaciones verificadas…")
                                    : root.discoverProviderTitle
                                        ? qsTr("Explora más lanzamientos en %1 sin mezclar tu biblioteca.").arg(root.discoverProviderTitle)
                                        : qsTr("Explora más lanzamientos en tus plugins sin mezclar tu biblioteca.")
                            }
                        }

                        ActionButton {
                            id: discoverBtn
                            objectName: "artistFindOnline"
                            visible: root.primary.length > 0
                            x: discoverRow.narrow ? 0 : Math.max(0, parent.width - width)
                            y: discoverRow.narrow ? discoverCopy.y + discoverCopy.implicitHeight + 10
                                                  : (parent.height - height) / 2
                            small: true
                            icon: "search"
                            text: root.discoverProviderTitle
                                ? qsTr("Buscar en %1").arg(root.discoverProviderTitle)
                                : qsTr("Buscar en plugins")
                            onClicked: root.findOnline(root.artist)
                        }
                    }
                }

                ArtistProfile {
                    id: profile
                    objectName: "artistNotesBody"
                    width: parent.width
                    viewport: details
                    store: root.store
                    artist: details.displayArtist
                    info: details.browsing ? null : root.info
                    onChoose: name => root.choose(name)
                }
            }
        }
    }
}
