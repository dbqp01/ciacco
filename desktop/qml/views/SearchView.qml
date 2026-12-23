// Hallmark: native app redesign, artist-led result on Ciacco theme tokens.
// Critique: the old toolbar ran wider than the results, and the main action floated away from the artist.
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop
import "../effects/Synesthesia.js" as Palette

Item {
    id: root

    required property var store

    // A dispatch means "preparing", not "playing". Keep cancellation within
    // this view's own request and let the bridge arbitrate late completion.
    property var pluginBridge: core
    readonly property bool preparing: pluginBridge.pluginPlayPending
    readonly property bool playbackBusy: preparing || store.pluginNextPending === true
        || store.pluginPreviousPending === true
    readonly property bool preparingNext: store.pluginNextPending === true
        && (sourceId ? store.pluginNextSourceId === sourceId : combined)
    readonly property string sourceId: sources.source ? sources.source.id : ""
    property string pendingSource: ""
    property var pendingOrigin: null
    property bool pendingKeyboard: false
    property bool finishing: false

    // Selecting a source is separate from submitting text. Never send a
    // keystroke, filter or local command to a provider in the background.
    property string selectedId: ""
    property real chromeClearance: 0
    property string providerFilter: ""
    property bool libraryOnly: false
    readonly property string explicitId: store.pluginSearchPluginId || ""
    readonly property var services: store.searchSources || []
    readonly property bool online: store.internetEnabled !== false
    readonly property var selectedProvider: services.find(s => s.id === providerFilter)
    readonly property bool localFilter: /^(artist|album|genre):/i.test(store.trimmedQuery || "")
    readonly property bool remote: !!sources.source && !store.commandQuery && !localFilter
    readonly property string serviceName: sources.source?.name || sourceId
    readonly property bool retryable: !playbackBusy && !!store.pluginPlaybackRetry
        && (sourceId ? store.pluginPlaybackRetry.pluginId === sourceId : combined)
    readonly property int inset: width < 550 ? 16 : Theme.pagePadding
    readonly property bool compactShell: (root.Window.window ? root.Window.window.width : root.width) <= 1000
    readonly property bool resultWorkspace: !remote && !store.commandQuery && !!store.trimmedQuery
    readonly property real resultMeasure: Math.max(0, Math.min(1120, width - inset * 2))
    readonly property color accentInk: Theme.foregroundOn(Theme.accent,
        Theme.dark ? [Theme.bg, Theme.ambientColor] : [Theme.ambientColor, Theme.bg], 4.5, Theme.text)


    property bool detailFromCombined: false
    property real combinedReturnY: -1
    property string kindFilter: store.catalogBrowseKind || ""
    readonly property bool combined: !remote && !libraryOnly && !store.commandQuery && !localFilter
    readonly property var catalogHomes: []
    readonly property bool catalogSubmitted: combined && !!store.trimmedQuery && store.catalogQuery === store.trimmedQuery
    readonly property var catalogStates: catalogSubmitted && typeof store.catalogRecord === "function"
        ? services.filter(source => !providerFilter || source.id === providerFilter)
            .map(source => ({ source: source, record: store.catalogRecord(source.id) }))
            .filter(row => row.record)
        : []
    readonly property var unifiedTracks: typeof store.unifiedSearchResults === "function"
        ? store.unifiedSearchResults("track", providerFilter) : []
    readonly property var unifiedAlbums: typeof store.unifiedSearchResults === "function"
        ? store.unifiedSearchResults("album", providerFilter) : []
    readonly property var unifiedArtists: typeof store.unifiedSearchResults === "function"
        ? store.unifiedSearchResults("artist", providerFilter) : []
    readonly property var unifiedPlaylists: typeof store.unifiedSearchResults === "function"
        ? store.unifiedSearchResults("playlist", providerFilter) : []
    readonly property bool hasCatalogResults: unifiedTracks.length + unifiedAlbums.length
        + unifiedArtists.length + unifiedPlaylists.length > 0

    function kindAllowed(kind) { return !kindFilter || kindFilter === kind; }
    readonly property bool hasRankedSearch: !remote && !localFilter && !store.commandQuery
        && !!store.trimmedQuery
    readonly property bool overview: hasRankedSearch && !kindFilter
    readonly property var rankedGroups: [unifiedTracks, unifiedArtists, unifiedAlbums, unifiedPlaylists]
        .filter((rows, i) => kindAllowed(["track", "artist", "album", "playlist"][i]))
    readonly property var rankedMatches: hasRankedSearch ? rankMatches(store.trimmedQuery, rankedGroups)
        : ({ top: null, choices: [] })
    readonly property var topRow: rankedMatches.top
        || (hasRankedSearch ? bestVisibleMatch(store.trimmedQuery, rankedGroups) : null)
    readonly property var priorityMatches: (overview ? rankedMatches.choices : []).filter(row => row !== topRow)
    // A display winner in a tie is not a verified artist intent.
    readonly property var artistFocus: overview && rankedMatches.top?.kind === "artist" ? rankedMatches.top : null
    readonly property var artistLocalTracks: artistFocus?.local ? creditedLocalTracks(artistFocus) : []
    property int artistPageSize: 6
    onArtistFocusChanged: if (!artistFocus) artistPageSize = 6
    readonly property var artistCandidates: pluginDetail ? [] : candidateArtistProviders(artistFocus)
    readonly property var artistProviders: matchedArtistProviders(artistFocus)
    function candidateArtistProviders(artist) {
        if (!visible || !artist || libraryOnly || !combined || !online) return [];
        if (!artist.local) return [artist];
        const key = withoutArtistArticle(titleKey(artistName(artist)));
        return services.map(source => {
            if ((providerFilter && source.id !== providerFilter)
                    || typeof store.localArtistHasMappedSource !== "function"
                    || !store.localArtistHasMappedSource(source.id, artistName(artist))) return null;
            // Inspect the raw catalogue response before unified search collapses
            // same-name results. Two IDs from one provider are ambiguous.
            const found = new Map();
            for (const media of (store.catalogRecord(source.id)?.items || [])) {
                if (media.kind !== "artist" || !media.remoteId
                        || withoutArtistArticle(titleKey(media.name || media.title)) !== key) continue;
                found.set(media.remoteId, media);
            }
            if (found.size !== 1) return null;
            const media = found.values().next().value;
            return store.unifiedRemoteCandidate("artist", source, media, 0);
        }).filter(Boolean);
    }

    function matchedArtistProviders(artist) {
        const candidates = candidateArtistProviders(artist);
        if (!artist?.local) return candidates;
        return candidates.filter(row => typeof store.hasVerifiedLocalArtistLink === "function"
            && store.hasVerifiedLocalArtistLink(row.providerId,
                artistDetails[artistIdentity(row)]?.tracks, artistName(artist)));
    }
    readonly property var localArtistRows: artistLocalTracks.map((track, i) =>
        store.unifiedLocalCandidate("track", track, i, []))
    ArtistTrackPages {
        id: artistPages
        providers: root.pluginDetail ? [] : root.artistProviders
    }
    property var artistDetails: ({})
    property var requestedArtistDetails: ({})
    function artistIdentity(row) {
        return JSON.stringify([row.providerId, row.media.remoteId || ""]);
    }
    readonly property string artistDetailKeys: artistCandidates.map(artistIdentity).join("\n")
    function forgetArtistLookups(keep) {
        const asked = Object.assign({}, requestedArtistDetails);
        for (const key of Object.keys(asked)) if (!keep.has(key)) {
            if (asked[key] > 0 && typeof core?.cancelArtistBrowse === "function")
                core.cancelArtistBrowse(asked[key]);
            delete asked[key];
        }
        requestedArtistDetails = asked;
    }
    onArtistDetailKeysChanged: {
        forgetArtistLookups(new Set(artistCandidates.map(artistIdentity)));
        if (artistDetailKeys) artistDetailsDelay.restart();
        else artistDetailsDelay.stop();
    }
    Timer {
        id: artistDetailsDelay
        interval: 220
        onTriggered: {
            if (!root.visible) return;
            const asked = Object.assign({}, root.requestedArtistDetails);
            for (const row of root.artistCandidates) {
                const key = root.artistIdentity(row);
                if (asked[key] || !row.media.remoteId || !root.usableCapabilities(row.source).includes("search"))
                    continue;
                asked[key] = Math.max(0, core.openPluginArtist(row.providerId, row.media.remoteId));
            }
            root.requestedArtistDetails = asked;
        }
    }
    Connections {
        target: core
        function onPluginArtistReady(pluginId, result) {
            // Background artist requests are separate from opening a detail page.
            // Never apply a late response to another query, identity or scope.
            const row = root.artistCandidates.find(candidate => candidate.providerId === pluginId
                && candidate.media.remoteId === result.artist?.remoteId);
            if (!row || !root.requestedArtistDetails[root.artistIdentity(row)]) return;
            const details = Object.assign({}, root.artistDetails);
            details[root.artistIdentity(row)] = {
                tracks: Array.from(result.tracks || []).slice(0, 120),
                albums: Array.from(result.albums || []).slice(0, 40)
            };
            root.artistDetails = details;
        }
    }
    readonly property var remoteArtistRows: {
        if (!artistProviders.length) return [];
        const localIds = new Set(artistLocalTracks.map(track => track.id));
        const known = new Set();
        const matches = [];
        for (const provider of artistProviders) {
            // Only the exact artist endpoint and its pages supply this group.
            // Catalogue search keywords aren't evidence of an artist credit.
            const songs = (artistDetails[artistIdentity(provider)]?.tracks || [])
                .concat(artistPages.record(provider).tracks || []);
            for (const track of songs) {
                if (!track?.remoteId) continue;
                const id = JSON.stringify([provider.providerId, track.remoteId]);
                if (known.has(id)) continue;
                known.add(id);
                const saved = typeof store.downloadedPluginTrack === "function"
                    ? store.downloadedPluginTrack(provider.providerId, track.remoteId) : null;
                if (saved && localIds.has(saved.id)) continue;
                matches.push(store.unifiedRemoteCandidate("track", provider.source,
                    Object.assign({}, track, { kind: "track" }), matches.length));
            }
        }
        return matches;
    }
    readonly property var artistTracks: {
        if (!localArtistRows.length || !remoteArtistRows.length)
            return localArtistRows.concat(remoteArtistRows);
        const remotePreview = Math.min(2, remoteArtistRows.length);
        const localPreview = Math.min(6 - remotePreview, localArtistRows.length);
        const firstRemote = remoteArtistRows.slice(0, 6 - localPreview);
        const preview = localArtistRows.slice(0, localPreview).concat(firstRemote);
        // Rotate the next slice across both origins, so a very large local
        // library cannot push the remaining online songs to the end.
        let l = localPreview, r = firstRemote.length;
        while (l < localArtistRows.length || r < remoteArtistRows.length) {
            if (r < remoteArtistRows.length) preview.push(remoteArtistRows[r++]);
            if (l < localArtistRows.length) preview.push(localArtistRows[l++]);
        }
        return preview;
    }
    // Keep edition qualifiers and all scripts: stripping "(live)" or folding unrelated
    // non-Latin names to the same key would turn a weak match into a confident action.
    function titleKey(text) {
        return String(text || "").normalize("NFD").toLowerCase()
            .replace(/([a-z])[\u0300-\u036f]+/g, "$1").replace(/[\u0027\u2019]/g, "")
            .replace(/[\s\x21-\x2f\x3a-\x40\x5b-\x60\x7b-\x7e\u2010-\u2027\u3000-\u3002]+/g, " ").trim();
    }
    function withoutArtistArticle(name) {
        // Only fold a Spanish article when a multi-word artist name remains.
        return name.replace(/^(?:el|la|los|las) (?=\S+ \S)/, "");
    }
    function artistName(row) {
        return row.media?.name || row.media?.title || "";
    }
    function hasArtistCredit(media, needle) {
        if (!needle || !media) return false;
        const raw = media.artists ?? media.artist;
        const names = typeof raw === "string" ? [raw]
            : raw && typeof raw.length === "number" ? Array.from(raw) : [];
        return names.some(entry => titleKey(typeof entry === "string" ? entry : entry?.name) === needle);
    }
    function creditedLocalTracks(artist) {
        // Use the index, not only the first few unified search hits. Co-credits
        // are separate names; a title or an album credit is not a performer.
        const creditKey = titleKey(artistName(artist));
        return (store.tracks || []).filter(track => !String(track.path || "").startsWith("plugin://")
            && hasArtistCredit(track, creditKey));
    }
    function preferredArtist(matches) {
        const local = matches.find(row => row.local);
        if (libraryOnly && local) return local;
        const localWithTracks = matches.find(row => row.local && creditedLocalTracks(row).length > 0);
        if (localWithTracks) return localWithTracks;
        const remote = matches.filter(row => !row.local);
        // Provider-scoped unified rows already exclude the library and peers.
        // Todo uses the same provider order as the scope chips (not quality).
        for (const source of services) {
            const candidates = remote.filter(row => row.providerId === source.id);
            if (candidates.length > 1) return null;
            if (candidates.length === 1) return candidates[0];
        }
        return remote[0] || local || null;
    }
    function rankMatches(text, groups) {
        const query = titleKey(text);
        if (!query) return { top: null, choices: [] };
        const exact = [], artistPrefixes = [], localTitlePrefixes = [], localTitleFragments = [];
        // A narrowed single-word query can already identify a saved song
        // before its title is complete. Never infer this for short queries.
        const strongLocalWord = !query.includes(" ") && Array.from(query).length >= 5;
        let prefix = null, prefixCount = 0;
        const words = query.split(" ").length;
        const artistQuery = withoutArtistArticle(query);
        for (const group of groups) {
            for (const row of group) {
                const artist = row.kind === "artist";
                const name = titleKey(artist ? artistName(row) : (row.media?.title || row.media?.name));
                const canonicalArtistName = artist ? withoutArtistArticle(name) : "";
                if (strongLocalWord && row.local && (name.startsWith(query)
                        || (artist && canonicalArtistName.startsWith(artistQuery))))
                    localTitlePrefixes.push(row);
                // A phrase with two or more leading words can identify a
                // downloaded song even while its last word is still being typed.
                if (words >= 3 && query.length >= 8 && row.local && name.startsWith(query)
                        && name.length > query.length && name[query.length] !== " ")
                    localTitleFragments.push(row);
                if (name === query || (artist && canonicalArtistName === artistQuery)) {
                    exact.push(row);
                } else if (words >= 2 && (name.startsWith(query + " ")
                           || (artist && canonicalArtistName.startsWith(artistQuery + " ")))) {
                    ++prefixCount;
                    const compareName = artist ? canonicalArtistName : name;
                    const compareQuery = artist ? artistQuery : query;
                    if (compareQuery.split(" ").length * 2 >= compareName.split(" ").length) {
                        prefix = row;
                        if (artist) artistPrefixes.push(row);
                    }
                }
            }
        }
        // A single artist for this view isn't an identity merge: the complete
        // groups and provider scopes still expose every origin independently.
        // In Todo/Library, narrow local song intent beats a same-word
        // online album/list collision, not an exact song, artist or local result.
        // Other types stay in their own groups; no stale result is carried over.
        if (localTitlePrefixes.length === 1 && localTitlePrefixes[0].kind === "track"
                && !exact.some(row => row.local || row.kind === "track" || row.kind === "artist"))
            return { top: localTitlePrefixes[0], choices: [] };
        if (exact.length === 1) return { top: exact[0], choices: [] };
        if (exact.length > 1) {
            const artists = exact.filter(row => row.kind === "artist");
            if (artists.length) {
                const artist = preferredArtist(artists);
                const others = exact.filter(row => row.kind !== "artist");
                if (!artist) return { top: null, choices: artists.concat(others) };
                return others.length ? { top: null, choices: [artist].concat(others) }
                    : { top: artist, choices: [] };
            }
            return { top: null, choices: [] };
        }
        if (localTitleFragments.length === 1 && localTitleFragments[0].kind === "track")
            return { top: localTitleFragments[0], choices: [], narrowedTitle: query };
        return prefixCount === 1 ? { top: prefix, choices: [] }
            : { top: null, choices: artistPrefixes };
    }
    function bestVisibleMatch(text, groups) {
        const query = titleKey(text);
        const artistQuery = withoutArtistArticle(query);
        const words = query.split(" ").filter(Boolean);
        let best = null, bestScore = -1;
        for (const rows of groups) {
            for (const row of rows) {
                const artist = row.kind === "artist";
                const normalized = titleKey(artist ? artistName(row) : row.media?.title || row.media?.name);
                const name = artist ? withoutArtistArticle(normalized) : normalized;
                const needle = artist ? artistQuery : query;
                const titleScore = !needle ? 0 : name === needle ? 4 : name.startsWith(needle) ? 3
                    : (" " + name).includes(" " + needle) ? 2
                    : words.length && words.every(word => (" " + name).includes(" " + word)) ? 1 : 0;
                // Prefer library on equal relevance; otherwise keep the existing result order.
                const score = titleScore * 2 + Number(row.local === true);
                if (score > bestScore) {
                    best = row;
                    bestScore = score;
                }
            }
        }
        return best;
    }
    function previewRows(kind, rows, limit) {
        if (!kindAllowed(kind)) return [];
        if (!overview) return rows.filter(row => row !== topRow);
        // Keep weak keyword hits in explicit type/source scopes. In Todo,
        // once a local title is identified, preview only related online titles.
        const needle = !providerFilter && !libraryOnly ? rankedMatches.narrowedTitle : "";
        return rows.filter(row => row !== topRow && !priorityMatches.includes(row)
            && (!needle || row.local || ((" " + titleKey(row.media?.title || row.media?.name))
                .includes(" " + needle)))).slice(0, limit);
    }
    function hasMore(kind, rows, shown) {
        return overview && rows.length > shown.length + (topRow?.kind === kind ? 1 : 0)
            + priorityMatches.filter(row => row.kind === kind).length;
    }
    readonly property var visibleTracks: artistFocus ? artistTracks.slice(0, artistPageSize)
        : previewRows("track", unifiedTracks, topRow ? 3 : 4)
    readonly property var visibleAlbums: artistFocus ? [] : previewRows("album", unifiedAlbums, 2)
    readonly property var visibleArtists: artistFocus ? [] : previewRows("artist", unifiedArtists, 2)
    readonly property var visiblePlaylists: artistFocus ? [] : previewRows("playlist", unifiedPlaylists, 2)
    readonly property int localTrackCount: {
        let count = 0;
        for (const row of unifiedTracks)
            if (row.local) count++;
        return count;
    }
    readonly property int remoteTrackCount: unifiedTracks.length - localTrackCount

    function submitCatalogue() {
        return combined && typeof store.beginCatalogSearch === "function"
            && !!store.trimmedQuery
            && store.beginCatalogSearch(store.trimmedQuery, "all");
    }

    function showKind(kind) {
        kindFilter = kind;
        scroller.contentY = 0;
    }

    function fromCombined(entry, item, kind, origin) {
        if (kind === "track") {
            startSource(item, origin, null, 0, entry.source.id);
            return;
        }
        if (kind === "artist" && typeof store.openUnifiedArtist === "function"
                && store.openUnifiedArtist(item.name || item.title || "",
                    entry.source.id, item.remoteId || "", item.artworkUrl || "", true)) {
            return;
        }
        detailFromCombined = true;
        combinedReturnY = scroller.contentY;
        if (store.openPluginDetail(entry.source.id, kind, item.remoteId, item.title || item.name || "") === false
                && !store.pluginDetail) detailFromCombined = false;
    }

    property real pendingResultY: -1

    function restoreResultLocation(state) {
        choose(state.provider, state.libraryOnly);
        kindFilter = state.kind;
        store.searchQuery = state.query;
        pendingResultY = state.y;
        restoreResultTimer.restart();
        Qt.callLater(restoreResultScroll);
    }

    // Local results lay out in more than one polish pass on compact windows.
    // Wait until the previous scroll coordinate actually fits; if results
    // were removed meanwhile, clamp after giving the view time to build.
    function restoreResultScroll(clampToEnd) {
        if (pendingResultY < 0 || !scroller.visible) return;
        const bottom = Math.max(0, scroller.contentHeight - scroller.height);
        if (!clampToEnd && pendingResultY > bottom) return;
        const y = Math.min(pendingResultY, bottom);
        cancelResultScroll();
        scroller.contentY = y;
    }

    function cancelResultScroll() {
        pendingResultY = -1;
        restoreResultTimer.stop();
    }

    Timer {
        id: restoreResultTimer
        interval: 500
        onTriggered: root.restoreResultScroll(true)
    }

    Connections {
        target: root.store
        ignoreUnknownSignals: true
        function onSearchQueryChanged() {
            root.cancelResultScroll();
            root.artistPageSize = 6;
            root.artistDetails = {};
            root.forgetArtistLookups(new Set());
        }
    }

    function openLocalDetail(kind, key) {
        const host = root.Window.window;
        if (host && typeof host.openLocalSearchResult === "function") {
            const entry = kind === "artist" && !libraryOnly
                ? unifiedArtists.find(row => row.local && artistName(row) === key) : null;
            const providers = matchedArtistProviders(entry);
            const sameArtist = entry && artistFocus?.local && artistName(artistFocus) === key;
            host.openLocalSearchResult(kind, key, {
                query: store.searchQuery, provider: providerFilter, libraryOnly: libraryOnly,
                kind: kindFilter, y: scroller.contentY,
                artistOnline: providers.length ? { providers,
                    tracks: sameArtist ? remoteArtistRows : [], details: artistDetails,
                    requested: requestedArtistDetails } : null
            });
        } else if (kind === "album") store.openAlbum(key);
        else if (kind === "artist") store.openArtist(key);
        else if (kind === "playlist") {
            const list = store.localPlaylistForKey(key);
            if (list) store.openPlaylist(list);
        }
    }

    function fromUnified(row, item, kind, origin, replaceQueue = false) {
        if (!row) return;
        if (kind === "track" && !artistFocus && row.localMatch && row.preferLocalMatch !== false) {
            const matchedTrack = row.localMatch;
            const matchedList = store.searchTrackResults || [];
            const matchedIndex = matchedList.findIndex(track => track.id === matchedTrack.id);
            playLocalSearchRow(matchedIndex >= 0 ? matchedList : [matchedTrack],
                Math.max(0, matchedIndex), replaceQueue);
            return;
        }
        if (row.local) {
            if (kind === "track") {
                const localTrack = row.track || row.media;
                const list = artistFocus ? artistLocalTracks : (store.searchTrackResults || []);
                const index = list.findIndex(track => track.id === localTrack.id);
                playLocalSearchRow(index >= 0 ? list : [localTrack], Math.max(0, index), replaceQueue);
            } else if (kind === "album") {
                openLocalDetail("album", row.media.albumKey);
            } else if (kind === "artist") {
                openLocalDetail("artist", row.media.name);
            } else if (kind === "playlist") {
                openLocalDetail("playlist", row.media.id || row.media.path);
            }
            return;
        }
        fromCombined({ source: row.source, media: row.media }, item, kind, origin);
    }

    function playLocalSearchRow(list, index, replaceQueue) {
        if (!replaceQueue && typeof store.playLocalRow === "function")
            store.playLocalRow(list, index);
        else
            store.playTracksList(list, index);
    }

    function unifiedMeta(row) {
        return typeof store.unifiedMetaLabel === "function" ? store.unifiedMetaLabel(row) : "";
    }

    function kindLabel(kind) {
        if (kind === "track") return qsTr("Canción");
        if (kind === "artist") return qsTr("Artista");
        if (kind === "album") return qsTr("Álbum");
        return qsTr("Lista");
    }

    function localResultId(row) {
        const m = row.media;
        const key = row.kind === "track" ? m.id
            : row.kind === "album" ? unifiedAlbums.indexOf(row)
            : row.kind === "artist" ? unifiedArtists.indexOf(row) : (m.id || m.path);
        return "localSearchResult-" + row.kind + "-" + key;
    }

    onPluginDetailChanged: if (!pluginDetail && detailFromCombined) {
        detailFromCombined = false;
        if (combinedReturnY >= 0) combinedScrollTimer.restart();
    }

    // The deferred restore belongs to this view, not to the next Loader instance.
    Timer {
        id: combinedScrollTimer
        interval: 0
        onTriggered: {
            if (root.pluginDetail || root.combinedReturnY < 0) return;
            scroller.contentY = Math.min(root.combinedReturnY, Math.max(0, scroller.contentHeight - scroller.height));
            root.combinedReturnY = -1;
        }
    }

    // Offline the scope chips claim Local; a provider filter left behind would
    // hide every local row.
    onOnlineChanged: if (!online) providerFilter = ""
    onExplicitIdChanged: if (explicitId && !detailFromCombined) {
        selectedId = explicitId;
        providerFilter = "";
        libraryOnly = false;
    }
    onServicesChanged: {
        if (selectedId && !services.some(s => s.id === selectedId)) {
            store.searchQuery = "";
            selectedId = "";
        }
        if (providerFilter && !services.some(s => s.id === providerFilter)) {
            store.searchQuery = "";
            providerFilter = "";
        }
    }
    onSelectedIdChanged: if (store.searchExplicitSource !== undefined)
        store.searchExplicitSource = !!selectedId
    onProviderFilterChanged: if (store.searchCatalogSourceId !== undefined)
        store.searchCatalogSourceId = providerFilter
    onLibraryOnlyChanged: if (store.searchLocalOnly !== undefined && store.searchLocalOnly !== libraryOnly)
        store.searchLocalOnly = libraryOnly
    Component.onCompleted: {
        if (explicitId) selectedId = explicitId;
        if (store.searchLocalOnly !== undefined) store.searchLocalOnly = libraryOnly;
    }

    function choose(target, local) {
        artistPageSize = 6;
        // A query typed for the library must not be replayed to a provider
        // just because the listener changes the scope.
        if (libraryOnly && !local) store.searchQuery = "";
        if (remote) {
            selectedId = target;
            providerFilter = "";
            libraryOnly = local === true;
            if (!target) {
                store.clearSourceResults();
                if (!local && store.trimmedQuery && typeof store.beginCatalogSearch === "function")
                    store.beginCatalogSearch(store.trimmedQuery, "all");
            } else {
                store.searchPlugin(target, store.trimmedQuery, "track", 0);
            }
            return;
        }
        selectedId = "";
        if (local) libraryOnly = true;
        providerFilter = target || "";
        libraryOnly = local === true;
    }

    function startSource(item, origin, tracks, index, providerId) {
        const id = providerId || sourceId || store.pluginPlaybackRetry?.pluginId || "";
        if (playbackBusy || !id) return;
        const keyboard = origin && (origin.showGlyphKeyFocus ?? origin.visualFocus);
        const started = !item ? store.retryPluginPlayback()
            : typeof store.playCatalogSelection === "function" ? store.playCatalogSelection(id, item, tracks, index)
            : tracks ? store.playPluginTracks(id, tracks, index)
            : store.playPluginTrack(id, item, true);
        if (started && preparing) {
            pendingSource = id;
            pendingOrigin = origin;
            pendingKeyboard = !!keyboard;
            cancelSource.forceActiveFocus(keyboard ? Qt.TabFocusReason : Qt.MouseFocusReason);
        }
    }

    function abandonSource() {
        if (!pendingSource) return;
        pendingOrigin = null;
        pendingSource = "";
        finishing = false;
        if (pluginBridge && pluginBridge.pluginPlayPending)
            pluginBridge.cancelPluginPlay();
    }

    onPreparingChanged: {
        if (!preparing && pendingSource) {
            const restore = cancelSource.activeFocus ? pendingOrigin : null;
            const keyboard = pendingKeyboard;
            pendingSource = "";
            pendingOrigin = null;
            finishing = false;
            if (restore) Qt.callLater(function () {
                if (root.visible && !root.preparing && restore && restore.visible && restore.enabled
                    && (!root.Window.window?.activeFocusItem || root.Window.window.activeFocusItem === root
                        || root.Window.window.activeFocusItem === cancelSource))
                    restore.forceActiveFocus(keyboard ? Qt.TabFocusReason : Qt.MouseFocusReason);
            });
        }
    }
    onSourceIdChanged: if (sourceId !== pendingSource) abandonSource()
    onCombinedChanged: if (!combined && pendingSource && pendingSource !== sourceId) abandonSource()
    onVisibleChanged: {
        if (!visible) { forgetArtistLookups(new Set()); abandonSource(); }
        else if (artistDetailKeys && artistDetailsDelay) artistDetailsDelay.restart();
    }
    Component.onDestruction: { forgetArtistLookups(new Set()); abandonSource(); }

    function focusFirstResult() {
        if (combined && !!store.trimmedQuery && store.catalogQuery !== store.trimmedQuery)
            submitCatalogue();
        if (store.commandQuery && commandResults.count > 0) {
            commandResults.itemAt(0).forceActiveFocus();
        } else if (remote) {
            if (browser.typing) {
                browser.firstOnReply = true;
                choose(sourceId);
            } else if (pluginDetail) {
                back.forceActiveFocus(Qt.TabFocusReason);
            } else {
                browser.first();
            }
        } else if (topResult.visible && topAction.enabled
                && (topResult.localPlayback && topResult.kind === "track"
                    || !(visibleTracks.length > 0 && trackResults.count > 0 && visibleTracks[0]?.local))) {
            topAction.forceActiveFocus(Qt.TabFocusReason);
        } else if (visibleTracks.length > 0 && trackResults.count > 0) {
            trackResults.itemAt(0).focusFirst();
        } else if (topResult.visible && topAction.enabled) {
            topAction.forceActiveFocus(Qt.TabFocusReason);
        } else if (priorityResults.count > 0) {
            priorityResults.itemAt(0).focusFirst();
        } else if (visibleAlbums.length > 0 && albumResults.count > 0) {
            albumResults.itemAt(0).focusFirst();
        } else if (visibleArtists.length > 0 && artistResults.count > 0) {
            artistResults.itemAt(0).focusFirst();
        } else if (visiblePlaylists.length > 0 && playlistResults.count > 0) {
            playlistResults.itemAt(0).action.forceActiveFocus(Qt.TabFocusReason);
        } else if (clearQuery.visible && !combined) {
            clearQuery.forceActiveFocus();
        }
    }

    readonly property bool hasVisibleHits: !!topRow || priorityMatches.length > 0
        || visibleTracks.length > 0 || visibleAlbums.length > 0
        || visibleArtists.length > 0 || visiblePlaylists.length > 0
    readonly property var pluginDetail: store.pluginDetail

    function usableCapabilities(source) {
        const caps = (source && source.capabilities) || [];
        return source && source.sessionOnly === true
             ? caps.filter(cap => cap !== "download" && !cap.startsWith("import_"))
             : caps;
    }

    component Choice: GestureButton {
        id: choice
        required property bool selected
        property bool quiet: false
        property real limit: sources.width
        property bool pointerFocus: false
        readonly property bool showKeyFocus: visualFocus && !pointerFocus
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        PointHandler { onActiveChanged: if (active) choice.pointerFocus = true }
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && !choice.pointerFocus) event.accepted = true;
        }
        padding: 0
        width: Math.max(0, Math.min(limit, title.implicitWidth + (quiet ? 16 : 28)))
        height: root.resultWorkspace ? 36 : 32
        Accessible.name: text
        Accessible.role: Accessible.PageTab
        Accessible.selected: selected
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        contentItem: Text {
            id: title
            text: choice.text
            textFormat: Text.PlainText
            font.family: Theme.font
            font.pixelSize: root.resultWorkspace ? 14 : 13
            font.weight: choice.selected ? 650 : 500
            color: choice.selected || choice.hovered ? Theme.text : Theme.textSecondary
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            scale: 1 - 0.035 * choice.gesture.press
        }
        background: Rectangle {
            radius: 18
            color: choice.selected && !choice.quiet ? Theme.accentSoft
                : choice.hovered || choice.showKeyFocus ? Theme.glassCardHover
                : !choice.quiet ? Theme.glassCard : "transparent"
            border.color: choice.showKeyFocus ? Theme.focusRing
                : choice.selected && !choice.quiet ? Theme.accentRing
                : !choice.quiet ? Theme.glassBorder : "transparent"
            border.width: choice.showKeyFocus ? 2 : !choice.quiet ? 1 : 0
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
            Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
            Rectangle {
                id: choiceLine
                visible: choice.quiet
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                height: 2
                width: Math.min(36, parent.width - 12)
                radius: 1
                opacity: choice.selected ? 1 : 0
                color: root.accentInk
                transform: Scale {
                    origin.x: choiceLine.width / 2
                    origin.y: choiceLine.height / 2
                    xScale: choice.selected ? 1 : 0.35
                    Behavior on xScale { NumberAnimation { duration: Theme.motion ? 220 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
                }
                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
            }
        }
    }


    // The result surface is shared: a thin source credit is enough to keep
    // two identical titles from different providers distinct.
    // Shared measure leaves room for artwork, the full source credit and
    // the open action. Use one column rather than squeezing two at 125% DPI.
    readonly property int resultGap: 16
    readonly property real remoteTileWidth: results.width >= 780
        ? Math.floor((results.width - resultGap) / 2) : Math.max(0, results.width)

    component GroupHeading: Item {
        id: heading
        required property string kind
        required property string label
        required property bool more
        width: results.width
        height: Math.max(30, groupTitle.implicitHeight)
        Text {
            id: groupTitle
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: heading.label
            font.family: Theme.font
            font.pixelSize: 18
            font.weight: 650
            color: Theme.text
        }
        ActionButton {
            objectName: "searchMore-" + heading.kind
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: heading.more
            text: qsTr("Ver todo")
            Accessible.name: qsTr("Ver todo: %1").arg(heading.label)
            small: true
            onClicked: root.showKind(heading.kind)
        }
    }

    component CatalogueEntry: PluginEntry {
        id: result
        required property var row
        property bool showType: false
        readonly property var localMatch: row.localMatch || null
        store: root.store
        media: row.media
        kind: row.media.kind || row.kind || ""
        capabilities: root.usableCapabilities(row.source || {})
        busy: root.playbackBusy
        number: 0
        tile: kind !== "track"
        width: tile ? root.remoteTileWidth : results.width
        sourceId: row.source?.id || ""
        providerLabel: {
            const name = row.providerLabel || row.source?.name || row.source?.id || "";
            // PluginEntry already names artist, album and playlist.
            return showType && kind === "track" ? [root.kindLabel(kind), name].filter(Boolean).join(" · ") : name;
        }
        badge: !root.artistFocus ? row.badge || row.qualityLabel || "" : row.qualityLabel || ""
        objectName: row.source
            ? "catalogResult-" + row.source.id + "-" + kind + "-" + row.media.remoteId : ""
        onActivated: (item, mediaKind, origin) => root.fromUnified(row, item, mediaKind, origin)
        onDownload: item => root.store.downloadPluginTrack(sourceId, item)
    }

    component SearchTrackResult: Item {
        id: trackDelegate
        required property var row
        required property int index
        width: results.width
        height: row.local ? 60 : 58
        objectName: row.local
            ? "localSearchResult-track-" + (row.track?.id ?? index) : ""

        function focusFirst() {
            if (localRow.visible) localRow.forceActiveFocus();
            else if (remoteRow.visible) remoteRow.action.forceActiveFocus(Qt.TabFocusReason);
        }

        TrackRow {
            id: localRow
            visible: trackDelegate.row.local
            width: parent.width
            height: parent.height
            store: root.store
            track: trackDelegate.row.track || trackDelegate.row.media
            index: trackDelegate.index
            showAlbum: true
            externalPlayback: true
            metaLabel: root.unifiedMeta(trackDelegate.row)
            onPlayRequested: replaceQueue => root.fromUnified(trackDelegate.row, track, "track", null, replaceQueue)
        }
        CatalogueEntry {
            id: remoteRow
            visible: !trackDelegate.row.local
            row: trackDelegate.row
            x: 0
            y: 0
            width: parent.width
            height: parent.height
        }
    }

    component LocalCollectionResult: GestureButton {
        id: localEntry
        required property var row
        property bool choice: false
        readonly property var media: row.media
        readonly property bool album: row.kind === "album"
        readonly property bool artist: row.kind === "artist"
        readonly property bool track: row.kind === "track"
        readonly property string title: media.title || media.name || ""
        Accessible.name: track ? qsTr("Reproducir %1").arg(title) : qsTr("Abrir %1").arg(title)
        onClicked: root.fromUnified(row, media, row.kind, localEntry)
        background: Rectangle {
            radius: Theme.radiusMd
            color: localEntry.hovered ? Theme.glassCardHover : Theme.glassCard
            border.width: 1
            border.color: localEntry.hovered ? Theme.glassBorderStrong : Theme.glassBorder
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
            Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
        }
        contentItem: Item {
            CoverArt {
                x: 10
                anchors.verticalCenter: parent.verticalCenter
                width: 50; height: width
                radius: Theme.radiusSm
                masked: true
                visible: localEntry.album || localEntry.track
                title: localEntry.title
                source: visible && localEntry.visible ? root.store.coverUrlForTrack(localEntry.media) : ""
            }
            ArtistPortrait {
                x: 10
                anchors.verticalCenter: parent.verticalCenter
                width: 50; height: width
                visible: localEntry.artist
                store: root.store
                artist: visible ? localEntry.title : ""
                accent: Theme.accent
            }
            AppIcon {
                x: 20
                anchors.verticalCenter: parent.verticalCenter
                name: "list"; width: 22; height: width
                visible: localEntry.row.kind === "playlist"; color: Theme.textSecondary
            }
            Column {
                anchors.left: parent.left
                anchors.leftMargin: 72
                anchors.right: parent.right
                anchors.rightMargin: 28
                anchors.verticalCenter: parent.verticalCenter
                spacing: 3
                Text {
                    objectName: "searchLocalCollectionTitle"
                    width: parent.width; text: localEntry.title
                    textFormat: Text.PlainText; color: Theme.text
                    font.family: Theme.font; font.pixelSize: 15; font.weight: 650
                    elide: Text.ElideRight
                }
                Text {
                    objectName: "searchLocalCollectionCredit"
                    width: parent.width
                    text: localEntry.choice
                        ? (localEntry.track || localEntry.album
                            ? [root.kindLabel(localEntry.row.kind), (localEntry.media.artists || []).join(", "),
                               qsTr("Local")].filter(Boolean).join(" · ")
                            : qsTr("%1 · Local").arg(root.kindLabel(localEntry.row.kind)))
                        : localEntry.album
                        ? [(localEntry.media.artists || []).join(", "), localEntry.row.qualityLabel || qsTr("Local")].filter(Boolean).join(" · ")
                        : qsTr("Lista · Local")
                    textFormat: Text.PlainText; elide: Text.ElideRight
                    color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 12
                }
            }
            AppIcon {
                anchors.right: parent.right; anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                name: localEntry.track ? "play" : "chevron-right"
                width: 14; height: width; color: Theme.textSecondary
            }
        }
    }

    component SearchAlbumResult: Item {
        id: albumDelegate
        required property var row
        required property int index
        width: parent.width
        height: parent.height
        objectName: row.local ? "localSearchResult-album-" + root.unifiedAlbums.indexOf(row) : ""

        function focusFirst() {
            if (localCard.visible) localCard.forceActiveFocus();
            else if (compactAlbum.visible) compactAlbum.forceActiveFocus(Qt.TabFocusReason);
            else if (remoteCard.visible) remoteCard.action.forceActiveFocus(Qt.TabFocusReason);
        }

        LocalCollectionResult {
            id: compactAlbum
            anchors.fill: parent
            visible: albumDelegate.row.local && root.overview
            row: albumDelegate.row
        }
        AlbumCard {
            id: localCard
            visible: albumDelegate.row.local && !root.overview
            width: parent.width
            store: root.store
            album: visible ? albumDelegate.row.media : null
            openOnClick: true
            cardWidth: parent.width
            onActivated: root.fromUnified(albumDelegate.row, albumDelegate.row.media, "album", null)
        }
        Rectangle {
            visible: localCard.visible && albumDelegate.row.qualityTier === 0
            z: 2
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.margins: 6
            width: qualityText.implicitWidth + 12
            height: 20
            radius: 10
            color: Theme.glassPanel
            border.width: 1
            border.color: Theme.navActiveBorder
            Text {
                id: qualityText
                anchors.centerIn: parent
                text: albumDelegate.row.qualityLabel || qsTr("Lossless")
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 10
                font.weight: 650
            }
        }
        CatalogueEntry {
            id: remoteCard
            visible: !albumDelegate.row.local
            row: albumDelegate.row
            x: 0
            y: 0
            width: albumDelegate.width
            height: albumDelegate.height
        }
    }

    component SearchArtistResult: Item {
        id: artistDelegate
        required property var row
        required property int index
        width: root.remoteTileWidth
        height: 72
        objectName: row.local
            ? "localSearchResult-artist-" + root.unifiedArtists.indexOf(row) : ""

        function focusFirst() {
            if (localTile.visible) localTile.forceActiveFocus();
            else if (remoteTile.visible) remoteTile.action.forceActiveFocus(Qt.TabFocusReason);
        }

        Rectangle {
            id: localTile
            property bool pointerFocus: false
            readonly property bool showKeyFocus: activeFocus && !pointerFocus
            visible: artistDelegate.row.local
            width: parent.width
            height: parent.height
            radius: Theme.radiusMd
            color: searchArtistPointer.containsMouse ? Theme.glassCardHover : Theme.glassCard
            border.width: showKeyFocus ? 2 : 1
            border.color: showKeyFocus ? Theme.focusRing
                : searchArtistPointer.containsMouse ? Theme.glassBorderStrong : Theme.glassBorder
            activeFocusOnTab: true
            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
            Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
            Accessible.role: Accessible.Button
            Accessible.name: artistDelegate.row.media.name || ""
            Accessible.onPressAction: root.fromUnified(
                artistDelegate.row, artistDelegate.row.media, "artist", null)
            Keys.onPressed: function (event) {
                pointerFocus = false;
                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter
                        || event.key === Qt.Key_Space) {
                    root.fromUnified(artistDelegate.row, artistDelegate.row.media, "artist", null);
                    event.accepted = true;
                }
            }

            ArtistPortrait {
                x: 10
                width: 50
                height: 50
                anchors.verticalCenter: parent.verticalCenter
                store: root.store
                artist: localTile.visible ? artistDelegate.row.media.name || "" : ""
                accent: Theme.accent
            }

            Column {
                anchors.left: parent.left
                anchors.leftMargin: 72
                anchors.right: parent.right
                anchors.rightMargin: 28
                anchors.verticalCenter: parent.verticalCenter
                spacing: 3
                Text {
                    width: parent.width
                    text: artistDelegate.row.media.name || ""
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: 15
                    font.weight: 650
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    text: (artistDelegate.row.media.trackCount || 0)
                        + (artistDelegate.row.media.trackCount === 1
                            ? qsTr(" canción · Local") : qsTr(" canciones · Local"))
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.features: ({ "tnum": 1 })
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }

            AppIcon {
                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                name: "chevron-right"
                width: 14; height: width
                color: Theme.textSecondary
            }

            MouseArea {
                id: searchArtistPointer
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onPressed: localTile.pointerFocus = true
                onClicked: {
                    localTile.pointerFocus = true;
                    root.fromUnified(artistDelegate.row, artistDelegate.row.media, "artist", null);
                }
            }
        }
        CatalogueEntry {
            id: remoteTile
            visible: !artistDelegate.row.local
            row: artistDelegate.row
            x: 0
            y: 0
            width: artistDelegate.width
            height: artistDelegate.height
        }
    }

    Column {
        id: header
        x: root.resultWorkspace ? Math.round((root.width - width) / 2) : root.inset
        width: root.resultWorkspace ? root.resultMeasure : Math.max(0, parent.width - root.inset * 2)
        y: Math.max(14, root.chromeClearance + (root.resultWorkspace ? 12 : 5))
        spacing: root.resultWorkspace ? 6 : 8
        Item {
            width: parent.width
            height: root.pluginDetail ? 38 : root.resultWorkspace ? 36 : 45
            IconButton {
                id: back
                objectName: "pluginDetailBack"
                visible: !!root.pluginDetail
                anchors.verticalCenter: parent.verticalCenter
                icon: "arrow-left"
                tooltip: qsTr("Volver")
                onClicked: root.store.closePluginDetail()
            }
            Text {
                anchors.left: parent.left
                anchors.leftMargin: back.visible ? 42 : 0
                anchors.verticalCenter: parent.verticalCenter
                anchors.right: controls.left
                anchors.rightMargin: 10
                text: root.pluginDetail ? root.serviceName
                    : root.store.trimmedQuery || (root.libraryOnly ? qsTr("Tu biblioteca") : qsTr("Buscar"))
                textFormat: Text.PlainText
                color: root.pluginDetail ? Theme.textSecondary : Theme.text
                font.family: Theme.display
                font.pixelSize: root.pluginDetail ? 14 : root.resultWorkspace ? 23 : root.width < 500 ? 24 : 32
                font.weight: root.pluginDetail ? 600 : 700
                font.letterSpacing: root.pluginDetail ? 0 : -0.6
                elide: Text.ElideRight
            }
            Item {
                id: controls
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: (clearQuery.visible ? clearQuery.width + 6 : 0)
                    + (discoveryRetry.visible ? discoveryRetry.width : exploreRefresh.visible ? exploreRefresh.width : 0)
                height: parent.height

                ActionButton {
                    id: clearQuery
                    objectName: "clearSearchQuery"
                    Accessible.name: qsTr("Limpiar búsqueda")
                    anchors.right: discoveryRetry.visible ? discoveryRetry.left
                        : exploreRefresh.visible ? exploreRefresh.left : parent.right
                    anchors.rightMargin: discoveryRetry.visible || exploreRefresh.visible ? 6 : 0
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !root.pluginDetail && !!root.store.searchQuery
                    text: qsTr("Limpiar")
                    icon: "close"
                    small: true
                    onClicked: {
                        root.store.searchQuery = "";
                        root.store.clearSourceResults();
                    }
                }
                ActionButton {
                    id: discoveryRetry
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    objectName: "pluginDiscoveryRetry"
                    visible: browser.visible && browser.discovery && !!browser.problem && !browser.loading
                    text: qsTr("Reintentar")
                    small: true
                    onClicked: browser.retry()
                }
                IconButton {
                    id: exploreRefresh
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    objectName: "pluginExploreRefresh"
                    visible: browser.visible && browser.discovery && !browser.problem
                    enabled: !browser.loading
                    tooltip: qsTr("Actualizar %1").arg(root.serviceName)
                    icon: "refresh"
                    onClicked: root.store.refreshPluginHome(true, false, root.sourceId)
                }
            }
        }

        Text {
            width: parent.width
            visible: !root.remote
            objectName: "searchScopeCaption"
            text: root.store.commandQuery ? qsTr("Elige un comando para ejecutarlo")
                : root.libraryOnly || root.localFilter || !root.online || !root.services.length
                    ? qsTr("Solo se busca en tu biblioteca.")
                : root.selectedProvider
                    ? qsTr("Buscar en %1.").arg(root.selectedProvider.name || root.selectedProvider.id)
                    : qsTr("Buscar en tu biblioteca y tus plugins.")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }

        Column {
            id: sources
            width: parent.width
            spacing: 8
            visible: !root.store.commandQuery && !root.localFilter && !root.pluginDetail
                && (root.services.length > 0 || !!root.store.trimmedQuery)
            readonly property var source: {
                if (root.pluginDetail && root.store.activeSource) return root.store.activeSource;
                if (root.libraryOnly) return null;
                return root.services.find(s => s.id === root.selectedId) || null;
            }
            readonly property var caps: root.usableCapabilities(source)

            Flow {
                id: facets
                width: parent.width
                readonly property bool showTypes: (!root.remote && !!root.store.trimmedQuery)
                    || (root.remote && !!root.store.trimmedQuery && browser.submitted && sources.caps.includes("home"))
                readonly property bool oneLine: scopeChoices.visible && showTypes
                    && root.services.length <= 3 && width >= 760
                spacing: 10

                Row {
                    id: scopeChoices
                    visible: root.services.length > 0
                    spacing: 6
                    Choice {
                        objectName: root.remote ? "pluginLocalLibrary" : "catalogAllSources"
                        text: qsTr("Todo")
                        visible: root.online
                        enabled: root.online
                        selected: root.online && root.combined && !root.providerFilter
                        onClicked: root.choose("", false)
                    }
                    Choice {
                        objectName: "searchLibraryScope"
                        text: qsTr("Local")
                        selected: root.libraryOnly || !root.online
                        onClicked: root.choose("", true)
                    }
                    Repeater {
                        model: root.online ? root.services : []
                        Choice {
                            required property var modelData
                            objectName: "pluginSelect-" + modelData.id
                            readonly property string label: modelData.name || modelData.id
                            selected: root.remote ? root.sourceId === modelData.id
                                : (root.combined && root.providerFilter === modelData.id)
                            text: root.remote && root.store.trimmedQuery && (!selected || browser.typing)
                                ? qsTr("Buscar en %1").arg(label) : label
                            enabled: root.online && !(root.remote && root.store.pluginSearching && selected)
                            onClicked: root.choose(modelData.id)
                        }
                    }
                }
                Item {
                    visible: facets.oneLine
                    width: 1
                    height: root.resultWorkspace ? 36 : 32
                    Rectangle {
                        anchors.centerIn: parent
                        width: 1
                        height: 20
                        color: Theme.borderStrong
                    }
                }
                Row {
                    id: typeChoices
                    spacing: 4
                    visible: facets.showTypes
                    Repeater {
                        model: (!root.remote ? [{ kind: "", label: qsTr("Todos") }] : []).concat([
                            { kind: "track", label: qsTr("Canciones") },
                            { kind: "album", label: qsTr("Álbumes") },
                            { kind: "artist", label: qsTr("Artistas") },
                            { kind: "playlist", label: qsTr("Listas") }
                        ])
                        Choice {
                            required property var modelData
                            objectName: "pluginKind-" + modelData.kind
                            text: modelData.label
                            selected: !root.remote ? root.kindFilter === modelData.kind : root.store.pluginSearchKind === modelData.kind
                            quiet: true
                            enabled: !root.remote || !root.store.pluginSearching
                            onClicked: {
                                if (!root.remote) root.showKind(modelData.kind);
                                else root.store.searchPlugin(root.sourceId, root.store.trimmedQuery, modelData.kind, 0);
                            }
                        }
                    }
                }
            }

            // Only show notices for the enabled Audius source. External links
            // are fixed here, never taken from plugin or track input.
            Flow {
                objectName: "audius-notices"
                width: parent.width
                onWidthChanged: if (visible) forceLayout()
                spacing: 6
                visible: !root.pluginDetail && !root.libraryOnly
                         && (sources.source ? [sources.source] : root.store.searchSources)
                            .some(p => p.id === "audius" && (p.allowedDomains || []).includes("api.audius.co"))

                Text {
                    width: Math.min(implicitWidth, parent.width)
                    height: Math.max(28, implicitHeight)
                    verticalAlignment: Text.AlignVCenter
                    text: qsTr("Audius recibe tu consulta al buscar en su catálogo.")
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
                ActionButton {
                    small: true
                    text: qsTr("Términos de la API")
                    onClicked: shell.openExternal("https://audius.co/documents/ApiTerms.pdf")
                }
                ActionButton {
                    small: true
                    text: qsTr("Privacidad")
                    onClicked: shell.openExternal("https://audius.co/documents/PrivacyPolicy.pdf")
                }
                ActionButton {
                    small: true
                    text: qsTr("Licencia OML")
                    onClicked: shell.openExternal("https://openaudiofoundation.org/open-music-license.pdf")
                }
            }
        }
        Item {
            visible: (root.remote || root.combined) && (!!root.pendingSource || root.preparingNext || root.retryable)
            width: parent.width
            height: 30
            Text {
                width: Math.max(0, parent.width - Math.max(cancelSource.width, retry.width) - 12)
                anchors.verticalCenter: parent.verticalCenter
                text: root.preparingNext ? qsTr("Preparando la siguiente pista…") : root.pendingSource
                    ? (root.finishing ? qsTr("Terminando la solicitud…") : qsTr("Preparando la reproducción…"))
                    : qsTr("No se pudo reproducir «%1».").arg(root.store.pluginPlaybackRetry?.title || "")
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
                elide: Text.ElideRight
            }
            ActionButton {
                id: cancelSource
                objectName: "cancel-plugin-play"
                anchors.right: parent.right
                visible: !!root.pendingSource || root.preparingNext
                small: true
                text: root.preparingNext ? qsTr("Cancelar salto") : qsTr("Cancelar carga")
                Accessible.name: root.preparingNext ? qsTr("Cancelar el salto a la siguiente pista")
                    : qsTr("Cancelar la reproducción pendiente")
                enabled: !root.finishing
                onClicked: {
                    if (root.preparingNext) {
                        root.store.cancelRemoteNext();
                        return;
                    }
                    if (!root.pluginBridge.cancelPluginPlay() && root.preparing)
                        root.finishing = true;
                }
            }
            ActionButton {
                id: retry
                objectName: "pluginPlaybackRetry"
                anchors.right: parent.right
                visible: !root.pendingSource && root.retryable
                enabled: !root.playbackBusy
                small: true
                text: qsTr("Reintentar")
                icon: "refresh"
                onClicked: root.startSource(null, retry, null, 0)
            }
        }
        Rectangle { width: parent.width; height: 1; color: Theme.border }
    }

    PluginBrowser {
        id: browser
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        anchors.leftMargin: root.inset
        anchors.rightMargin: root.inset - 8
        visible: root.remote
        source: sources.source
        store: root.store
        capabilities: sources.caps
        busy: root.playbackBusy
        onPlayRequested: (item, origin, tracks, index) => root.startSource(item, origin, tracks, index)
        onDetailEntered: keyboard => {
            if (keyboard) back.forceActiveFocus(Qt.TabFocusReason);
        }
    }

    Flickable {
        id: scroller
        objectName: "searchResultsScroll"
        visible: !root.remote
        onContentHeightChanged: if (root.pendingResultY >= 0) Qt.callLater(root.restoreResultScroll)
        onMovementStarted: root.cancelResultScroll()
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        contentWidth: width
        contentHeight: results.height + 32
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: results
            x: root.resultWorkspace ? header.x : Theme.pagePadding
            y: root.resultWorkspace ? 24 : 16
            width: root.resultWorkspace ? root.resultMeasure : Math.min(1080, parent.width - Theme.pagePadding * 2)
            spacing: root.resultWorkspace ? 28 : 24

            Rectangle {
                objectName: "sourcesHint"
                width: parent.width
                visible: !root.store.commandQuery && !sources.source && !root.hasCatalogResults
                         && (root.store.searchSources || []).length === 0
                height: hintRow.implicitHeight + 20
                radius: Theme.radiusMd
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder

                Row {
                    id: hintRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10

                    AppIcon {
                        id: hintIcon
                        width: 16
                        height: 16
                        anchors.verticalCenter: parent.verticalCenter
                        name: "radio"
                        color: Theme.textSecondary
                    }

                    Text {
                        id: hintText
                        width: parent.width - hintIcon.width - hintButton.width - 20
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Activa plugins para buscar en más catálogos.")
                        textFormat: Text.PlainText
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    ActionButton {
                        id: hintButton
                        anchors.verticalCenter: parent.verticalCenter
                        small: true
                        text: qsTr("Ver plugins")
                        icon: "radio"
                        onClicked: root.store.go("sources")
                    }
                }
            }

            // Commands
            Column {
                width: parent.width
                spacing: 10
                visible: root.store.commandQuery

                Text {
                    text: qsTr("Comandos")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Column {
                    width: parent.width
                    spacing: 2

                    Repeater {
                        id: commandResults
                        model: root.store.searchCommandResults

                        Rectangle {
                            id: commandRow
                            required property var modelData
                            property bool pointerFocus: false
                            readonly property bool showKeyFocus: activeFocus && !pointerFocus
                            width: results.width
                            height: 46
                            radius: Theme.radiusSm
                            color: commandPointer.containsMouse || showKeyFocus ? Theme.hover : "transparent"
                            border.width: showKeyFocus ? 2 : 0
                            border.color: Theme.focusRing
                            activeFocusOnTab: true
                            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.title
                            Accessible.onPressAction: run()
                            Keys.onPressed: function (event) {
                                pointerFocus = false;
                                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                    run();
                                    event.accepted = true;
                                }
                            }
                            function run() {
                                root.store.runCommand(modelData.id);
                                if (modelData.id === "library" || modelData.id === "settings")
                                    root.store.clearSourceResults();
                            }

                            Rectangle {
                                x: 8
                                width: 30
                                height: 30
                                radius: Theme.radiusSm
                                anchors.verticalCenter: parent.verticalCenter
                                color: Theme.coverBg
                                border.width: 1
                                border.color: Theme.border

                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 14
                                    height: 14
                                    name: commandRow.modelData.id === "settings" ? "settings"
                                          : commandRow.modelData.id === "queue" ? "queue"
                                          : commandRow.modelData.id === "eq" ? "eq"
                                          : commandRow.modelData.id === "shuffle" ? "shuffle"
                                          : commandRow.modelData.id === "library" ? "library"
                                          : commandRow.modelData.id === "nowplaying" ? "lyrics" : "play"
                                    color: Theme.textSecondary
                                }
                            }

                            Text {
                                x: 50
                                y: 7
                                text: commandRow.modelData.title
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }

                            Text {
                                x: 50
                                y: 25
                                text: commandRow.modelData.subtitle
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: commandPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onPressed: commandRow.pointerFocus = true
                                onClicked: {
                                    commandRow.pointerFocus = true;
                                    commandRow.forceActiveFocus(Qt.MouseFocusReason);
                                    commandRow.run();
                                }
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 1
                                color: Theme.border
                            }
                        }
                    }
                }
            }

            // The sidebar owns the input; this page explains the searchable catalog.
            Rectangle {
                width: parent.width
                height: searchPrimer.implicitHeight + 44
                radius: Theme.radiusLg
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorderStrong
                visible: !sources.source && !root.store.commandQuery && root.store.trimmedQuery.length === 0
                    && (root.store.trackCount > 0 || root.services.length > 0)
                    && root.catalogHomes.length === 0

                Column {
                    id: searchPrimer
                    x: 22
                    y: 22
                    width: parent.width - 44
                    spacing: 10
                    Text {
                        width: parent.width
                        text: qsTr("Busca canciones, artistas, álbumes o listas")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 24
                        font.weight: 700
                        font.letterSpacing: -0.45
                        wrapMode: Text.WordWrap
                    }
                    Text {
                        width: parent.width
                        text: root.compactShell
                            ? qsTr("Escribe en el buscador de arriba. Usa artist:, album: o genre: para acotar los resultados.")
                            : qsTr("Escribe en el buscador lateral. Usa artist:, album: o genre: para acotar los resultados.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                    Flow {
                        width: parent.width
                        spacing: 8
                        topPadding: 4
                        Repeater {
                            model: [
                                { prefix: "artist:", label: qsTr("artist:") },
                                { prefix: "album:", label: qsTr("album:") },
                                { prefix: "genre:", label: qsTr("genre:") },
                                { prefix: ">", label: qsTr("> comandos") }
                            ]
                            ActionButton {
                                required property var modelData
                                small: true
                                text: modelData.label
                                Accessible.name: qsTr("Filtrar con %1").arg(modelData.label)
                                onClicked: root.store.searchQuery = modelData.prefix
                            }
                        }
                    }
                }
            }

            EmptyState {
                width: parent.width
                height: 230
                visible: !sources.source && !root.store.commandQuery && !root.store.trimmedQuery
                    && root.store.trackCount === 0
                    && (!root.combined || (!root.services.length && !root.catalogHomes.length))
                icon: "folder"
                title: qsTr("Busca en tu música")
                body: root.store.folderFeedback || qsTr("Añade una carpeta o activa un plugin: los resultados aparecerán juntos en una sola biblioteca.")
                actionText: root.store.scanning ? "" : qsTr("Añadir carpeta")
                onAction: root.store.requestMusicFolder()
            }

            // Idle: commands and recent
            Column {
                width: parent.width
                spacing: 12
                visible: !sources.source && !root.store.commandQuery && root.store.trimmedQuery.length === 0 && root.catalogHomes.length === 0

                Text {
                    text: qsTr("Atajos")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 18
                    font.weight: 650
                }

                Grid {
                    id: shortcutGrid
                    width: parent.width
                    columns: width >= 620 ? 2 : 1
                    columnSpacing: 12
                    rowSpacing: 8

                    Repeater {
                        model: root.store.commandList.slice(0, 6)

                        Rectangle {
                            id: shortcutRow
                            required property var modelData
                            property bool pointerFocus: false
                            readonly property bool showKeyFocus: activeFocus && !pointerFocus
                            width: Math.floor((shortcutGrid.width - (shortcutGrid.columns - 1) * shortcutGrid.columnSpacing) / shortcutGrid.columns)
                            height: 44
                            radius: Theme.radiusMd
                            color: shortcutPointer.containsMouse || showKeyFocus ? Theme.glassCardHover : Theme.glassCard
                            border.width: showKeyFocus ? 2 : 1
                            border.color: showKeyFocus ? Theme.focusRing
                                : shortcutPointer.containsMouse ? Theme.glassBorderStrong : Theme.glassBorder
                            activeFocusOnTab: true
                            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.title
                            Accessible.onPressAction: root.store.searchQuery = ">" + modelData.id
                            Keys.onPressed: function (event) {
                                pointerFocus = false;
                                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                    root.store.searchQuery = ">" + modelData.id;
                                    event.accepted = true;
                                }
                            }
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            Behavior on border.color { ColorAnimation { duration: Theme.durFast } }

                            Row {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 12

                                Text {
                                    width: Math.min(136, Math.max(88, shortcutRow.width * 0.36))
                                    text: "> " + shortcutRow.modelData.id
                                    color: root.accentInk
                                    font.family: Theme.mono
                                    font.pixelSize: 12
                                    font.weight: 600
                                    elide: Text.ElideRight
                                    transform: Translate {
                                        x: Theme.motion && shortcutPointer.containsMouse ? 2 : 0
                                        Behavior on x { NumberAnimation { duration: Theme.motion ? 180 : 0; easing.type: Easing.OutCubic } }
                                    }
                                }

                                Text {
                                    width: Math.max(0, parent.width - Math.min(136, Math.max(88, shortcutRow.width * 0.36)) - 12)
                                    text: shortcutRow.modelData.title
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    elide: Text.ElideRight
                                }
                            }

                            MouseArea {
                                id: shortcutPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onPressed: shortcutRow.pointerFocus = true
                                onClicked: {
                                    shortcutRow.pointerFocus = true;
                                    root.store.searchQuery = ">" + shortcutRow.modelData.id;
                                }
                            }
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 12
                visible: !sources.source && !root.store.commandQuery && root.store.trimmedQuery.length === 0
                         && root.store.recentTracks.length > 0

                Text {
                    text: qsTr("Escuchado recientemente")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Column {
                    width: parent.width
                    spacing: 0

                    Repeater {
                        model: root.store.recentTracks.slice(0, 6)

                        Item {
                            required property var modelData
                            required property int index
                            width: results.width
                            height: 54

                            TrackRow {
                                width: parent.width
                                store: root.store
                                track: parent.modelData
                                index: parent.index
                                showAlbum: true
                            }
                        }
                    }
                }
            }

            // One unified result surface: local library and every enabled
            // provider share these lists, ordered by quality and deduplicated.
            Item {
                id: topResult
                objectName: "SearchTopResult"
                readonly property var row: root.topRow
                readonly property var media: row?.media || ({})
                readonly property string kind: row?.kind || ""
                readonly property string name: kind === "artist" ? root.artistName(row) : media.title || media.name || ""
                readonly property bool local: row?.local === true
                readonly property var caps: root.usableCapabilities(row?.source || {})
                readonly property bool localPlayback: local || (!!row?.localMatch && row.preferLocalMatch !== false)
                readonly property bool canActivate: local || (kind === "track" && localPlayback)
                    || (!!media.remoteId && caps.includes(kind === "track" ? "stream" : "search"))
                readonly property string typeText: root.kindLabel(kind)
                readonly property bool narrow: width < 520
                readonly property string paletteArt: {
                    if (!visible || !row || root.store.settings.liteMode
                            || root.store.settings.followAlbumCoverColor === false) return "";
                    const ownArt = kind === "artist" && local ? resultPortrait.photo
                        : local ? (kind === "playlist" ? "" : root.store.coverUrlForTrack(media))
                        : media.artworkUrl || "";
                    if (kind !== "artist") return ownArt;
                    // This list is already filtered to the matched identity and source.
                    // A credited cover supplies the light first; a real portrait
                    // is the fallback and remains a separate image.
                    for (const song of root.visibleTracks) {
                        const art = song.local ? root.store.coverUrlForTrack(song.track || song.media)
                            : song.media?.artworkUrl;
                        if (art) return art;
                    }
                    return ownArt;
                }
                width: parent.width
                height: Math.max(narrow ? 150 : 180, topCopy.height + (narrow ? topButtons.height + 40 : 48))
                visible: !!row

                Rectangle {
                    id: topHit
                    readonly property string title: topResult.name
                    readonly property string providerLabel: topResult.row?.providerLabel || ""
                    readonly property alias action: topAction
                    objectName: !topResult.row ? "" : topResult.local
                        ? root.localResultId(topResult.row)
                        : "catalogResult-" + topResult.row.providerId + "-" + topResult.kind + "-" + topResult.media.remoteId
                    anchors.fill: parent
                    radius: Theme.radiusLg
                    color: Theme.hero
                    border.width: 1
                    border.color: Theme.glassBorderStrong

                    // Sample a thumbnail once. The surface below paints only
                    // two soft lights, never the cover bitmap or a stretched portrait.
                    Canvas {
                        id: resultLight
                        objectName: "searchResultLight"
                        anchors.fill: parent
                        readonly property string artwork: topResult.paletteArt
                        property string sampled: ""
                        property var pigments: []
                        onArtworkChanged: {
                            if (sampled && sampled !== artwork) unloadImage(sampled);
                            sampled = artwork;
                            pigments = [];
                            if (sampled) loadImage(sampled, Qt.size(32, 32));
                            requestPaint();
                        }
                        onImageLoaded: requestPaint()
                        onWidthChanged: requestPaint()
                        onHeightChanged: requestPaint()
                        Connections {
                            target: Theme
                            function onLightChanged() { resultLight.requestPaint(); }
                        }
                        onPaint: {
                            const ctx = getContext("2d");
                            ctx.reset();
                            ctx.clearRect(0, 0, width, height);
                            if (!artwork || !isImageLoaded(artwork)) return;
                            if (!pigments.length) pigments = Palette.coverPalette(ctx.createImageData(artwork).data, false);
                            const main = pigments[0];
                            if (!main || main.s < .10) return;
                            const paintLight = (cx, cy, radius, pigment, strength) => {
                                const fade = ctx.createRadialGradient(cx, cy, 0, cx, cy, radius);
                                const light = Theme.dark ? Math.min(.62, pigment.l + .06) : .56;
                                const tint = alpha => Qt.hsla(pigment.h / 360, pigment.s, light, alpha);
                                fade.addColorStop(0, tint(strength));
                                fade.addColorStop(.52, tint(strength * .54));
                                fade.addColorStop(1, tint(0));
                                ctx.fillStyle = fade;
                                ctx.fillRect(0, 0, width, height);
                            };
                            paintLight(Math.min(width * .62, 560), height * .18, Math.min(width * .46, 375),
                                main, Theme.dark ? .20 : .14);
                            if (pigments[1]?.s >= .10)
                                paintLight(width * .80, height * .90, Math.min(width * .32, 265),
                                    pigments[1], Theme.dark ? .15 : .10);
                        }
                    }

                    // The left rail ties the portrait and the action together.
                    Rectangle {
                        x: 1
                        anchors.verticalCenter: parent.verticalCenter
                        width: 2
                        height: topArt.height
                        radius: 1
                        color: Theme.accentInk
                    }
                    MouseArea {
                        anchors.fill: parent
                        enabled: topAction.enabled
                        cursorShape: Qt.PointingHandCursor
                        onClicked: topAction.triggerAction()
                    }
                    Item {
                        id: topArt
                        x: topResult.narrow ? 16 : 28
                        y: topResult.narrow ? 16 : (parent.height - height) / 2
                        width: topResult.narrow ? 68 : 116
                        height: width
                        CoverArt {
                            anchors.fill: parent
                            visible: !(topResult.kind === "artist" && topResult.local)
                            title: topResult.name
                            source: !visible || !topResult.row ? "" : !topResult.local ? (topResult.media.artworkUrl || "")
                                : topResult.kind === "playlist" ? ""
                                : root.store.coverUrlForTrack(topResult.media)
                            masked: true
                            radius: topResult.kind === "artist" ? width / 2 : Theme.radiusSm
                        }
                        ArtistPortrait {
                            id: resultPortrait
                            anchors.fill: parent
                            visible: topResult.kind === "artist" && topResult.local
                            store: root.store
                            artist: visible ? topResult.name : ""
                            accent: Theme.accent
                        }
                    }
                    Column {
                        id: topCopy
                        x: topArt.x + topArt.width + (topResult.narrow ? 14 : 28)
                        y: topResult.narrow ? topArt.y + Math.max(0, (topArt.height - height) / 2)
                            : (parent.height - height - topButtons.height - 14) / 2
                        width: Math.max(0, parent.width - x - (topResult.narrow ? 16 : 28))
                        spacing: 5
                        Text {
                            width: parent.width
                            text: topResult.name
                            textFormat: Text.PlainText
                            font.family: Theme.display
                            font.pixelSize: topResult.narrow ? 20 : 32
                            font.weight: 700
                            color: Theme.text
                            elide: Text.ElideRight
                        }
                        Text {
                            width: parent.width
                            text: {
                                const m = topResult.media;
                                const artists = (m.artists || m.albumArtists || []).join(", ");
                                const time = topResult.kind === "track" && m.durationMs > 0
                                    ? root.store.formatTime(m.durationMs) : "";
                                const count = m.trackCount ?? m.trackPaths?.length;
                                const credit = topResult.kind === "track" || topResult.kind === "album" ? artists
                                    : count === 1 ? qsTr("1 canción") : count > 1 ? qsTr("%1 canciones").arg(count) : "";
                                const detail = [credit, time].filter(Boolean).join(", ");
                                return detail ? qsTr("%1 — %2").arg(topResult.typeText).arg(detail) : topResult.typeText;
                            }
                            textFormat: Text.PlainText
                            font.family: Theme.font
                            font.pixelSize: 14
                            color: Theme.textSecondary
                            elide: Text.ElideRight
                        }
                        Text {
                            width: parent.width
                            visible: !!text
                            text: topResult.local ? qsTr("En tu biblioteca") : topHit.providerLabel
                            textFormat: Text.PlainText
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                    }
                    Flow {
                        id: topButtons
                        x: topResult.narrow ? topArt.x : topCopy.x
                        y: Math.max(topResult.narrow ? topArt.y + topArt.height + 12 : 0, topCopy.y + topCopy.height + 12)
                        width: Math.max(0, parent.width - x - (topResult.narrow ? 16 : 28))
                        spacing: 8
                        ActionButton {
                            id: topAction
                            objectName: "SearchTopAction"
                            readonly property var track: topResult.kind === "track" && topResult.localPlayback
                                ? (topResult.row?.localMatch || topResult.row?.track || topResult.media) : null
                            function play(replaceQueue = true) {
                                if (!topResult.row) return;
                                root.fromUnified(topResult.row, topResult.media, topResult.kind, topAction, replaceQueue);
                            }
                            enabled: !!topResult.row && topResult.canActivate && (topResult.kind !== "track"
                                || topResult.localPlayback || !root.playbackBusy)
                            primary: true
                            text: topResult.kind === "track" ? qsTr("Reproducir")
                                : topResult.kind === "artist" ? qsTr("Ver artista") : qsTr("Abrir")
                            icon: topResult.kind === "track" ? "play" : "chevron-right"
                            Accessible.name: text + ": " + topResult.name
                            onClicked: root.fromUnified(topResult.row, topResult.media, topResult.kind, topAction)
                        }
                        ActionButton {
                            readonly property string stateLabel: visible
                                ? root.store.pluginTrackDownloadState(topResult.row.providerId, topResult.media.remoteId) : ""
                            visible: !!topResult.row && !topResult.local && topResult.kind === "track"
                                && !!topResult.media.remoteId && topResult.caps.includes("download")
                            enabled: visible && stateLabel !== "pending"
                            objectName: topHit.objectName + "-download"
                            text: stateLabel === "saved" ? qsTr("Ver archivo") : stateLabel === "pending"
                                ? qsTr("Descargando…") : stateLabel === "failed" ? qsTr("Reintentar descarga") : qsTr("Descargar")
                            icon: stateLabel === "saved" ? "folder" : "download"
                            onClicked: root.store.downloadPluginTrack(topResult.row.providerId, topResult.media)
                        }
                        PluginTrackReactionControl {
                            objectName: "searchTopReaction"
                            visible: !!topResult.row && !topResult.local && topResult.kind === "track" && available
                            store: root.store
                            pluginId: topResult.row?.providerId || ""
                            remoteId: topResult.media?.remoteId || ""
                            media: topResult.media
                        }
                        ActionButton {
                            objectName: "searchTopTrackArtist"
                            visible: topResult.kind === "track" && !topResult.local
                                && !!topResult.media.artists?.length && topResult.caps.includes("search")
                                && typeof root.store.openArtistForTrack === "function"
                            icon: "artists"
                            text: qsTr("Ver artista")
                            onClicked: root.store.openArtistForTrack(topResult.media,
                                topResult.media.artists[0], topResult.row.providerId)
                        }
                        PlaylistSaveControl {
                            objectName: "searchTopSavePlaylist"
                            compact: false
                            visible: !!topResult.row && !topResult.local && topResult.kind === "track"
                                && root.store.canSaveRemotePlaylistTrack(topResult.row.providerId)
                            store: root.store
                            pluginId: topResult.row?.providerId || ""
                            media: topResult.media
                        }
                        Repeater {
                            model: topResult.local && topResult.kind === "artist" ? root.artistProviders : []
                            ActionButton {
                                id: artistCatalogAction
                                required property var modelData
                                objectName: "searchArtistCatalog-" + modelData.providerId
                                enabled: !!modelData.media.remoteId
                                text: qsTr("Ver en %1").arg(modelData.providerLabel)
                                icon: "chevron-right"
                                onClicked: root.fromUnified(modelData, modelData.media, "artist", artistCatalogAction)
                            }
                        }
                    }
                }
            }
            Column {
                objectName: "searchPriorityMatches"
                width: parent.width
                spacing: 10
                visible: root.priorityMatches.length > 0
                GroupHeading {
                    kind: ""
                    label: root.priorityMatches.every(row => row.kind === "artist") ? qsTr("Artistas") : qsTr("Coincidencias")
                    more: false
                }
                Flow {
                    width: parent.width
                    spacing: root.resultGap
                    Repeater {
                        id: priorityResults
                        model: root.priorityMatches
                        Item {
                            id: matchSlot
                            required property var modelData
                            width: root.remoteTileWidth
                            height: 70
                            function focusFirst() {
                                if (modelData.local) localMatch.forceActiveFocus(Qt.TabFocusReason);
                                else if (remoteMatch.action.enabled) remoteMatch.action.forceActiveFocus(Qt.TabFocusReason);
                            }
                            LocalCollectionResult {
                                id: localMatch
                                anchors.fill: parent
                                visible: matchSlot.modelData.local
                                row: matchSlot.modelData
                                choice: true
                                objectName: visible ? root.localResultId(row) : ""
                            }
                            CatalogueEntry {
                                id: remoteMatch
                                visible: !matchSlot.modelData.local
                                row: matchSlot.modelData
                                width: parent.width
                                height: parent.height
                                showType: true
                            }
                        }
                    }
                }
            }
            Column {
                objectName: root.artistFocus ? "searchArtistTracks" : ""
                width: parent.width
                spacing: root.resultWorkspace ? 8 : 10
                visible: !root.store.commandQuery && root.visibleTracks.length > 0

                GroupHeading {
                    label: qsTr("Canciones")
                    kind: "track"
                    more: !root.artistFocus && root.hasMore(kind, root.unifiedTracks, root.visibleTracks)
                    ActionButton {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        visible: root.artistFocus ? root.artistLocalTracks.length > 1
                            : !parent.more && root.localTrackCount > 0 && (!root.overview || root.unifiedTracks.length > 1)
                        text: root.artistFocus
                            ? (root.remoteArtistRows.length ? qsTr("Reproducir locales") : qsTr("Reproducir canciones"))
                            : root.remoteTrackCount > 0
                            ? qsTr("Reproducir locales")
                            : root.localTrackCount === 1
                                ? qsTr("Reproducir 1 resultado")
                                : qsTr("Reproducir %1 resultados").arg(root.localTrackCount)
                        icon: "play"
                        small: true
                        onClicked: root.store.playTracksList(root.artistFocus ? root.artistLocalTracks
                            : root.store.searchTrackResults, 0)
                    }
                }

                Column {
                    width: parent.width
                    spacing: 0

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: Theme.borderStrong
                        visible: root.resultWorkspace
                    }

                    Repeater {
                        id: trackResults
                        model: root.visibleTracks
                        Item {
                            id: trackResultSlot
                            required property var modelData
                            required property int index
                            width: results.width
                            height: modelData.local ? 60 : 58
                            function focusFirst() { trackResult.focusFirst(); }

                            SearchTrackResult {
                                id: trackResult
                                row: parent.modelData
                                index: parent.index
                            }
                        }
                    }
                }
                ActionButton {
                    objectName: "searchMoreArtistTracks"
                    visible: !!root.artistFocus && root.artistTracks.length > root.visibleTracks.length
                    text: qsTr("Mostrar más canciones")
                    small: true
                    onClicked: root.artistPageSize += 12
                }
            }

            Flow {
                width: parent.width
                spacing: 8
                visible: artistPages.paged.length > 0
                Repeater {
                    model: artistPages.paged
                    ActionButton {
                        required property var modelData
                        readonly property var page: artistPages.record(modelData)
                        objectName: "searchArtistNextPage-" + modelData.providerId
                        visible: page.loading || page.failed || Number.isInteger(page.next)
                        enabled: !page.loading
                        small: true
                        text: page.loading ? qsTr("Cargando canciones de %1…").arg(modelData.providerLabel)
                            : page.failed ? qsTr("Reintentar en %1").arg(modelData.providerLabel)
                            : qsTr("Cargar más de %1").arg(modelData.providerLabel)
                        onClicked: { root.artistPageSize += 12; artistPages.more(modelData); }
                    }
                }
            }

            Text {
                objectName: "searchArtistNoTracks"
                width: parent.width
                visible: !!root.artistFocus && root.visibleTracks.length === 0
                text: root.artistFocus?.local ? qsTr("No hay canciones de este artista en tu biblioteca.")
                    : qsTr("No hay canciones de este artista en estos resultados. Abre su ficha para explorar.")
                font.family: Theme.font
                font.pixelSize: 13
                color: Theme.textSecondary
                wrapMode: Text.WordWrap
            }

            // Album results
            Column {
                width: parent.width
                spacing: 12
                visible: !root.store.commandQuery && root.visibleAlbums.length > 0

                GroupHeading {
                    label: qsTr("Álbumes")
                    kind: "album"
                    more: root.hasMore(kind, root.unifiedAlbums, root.visibleAlbums)
                }

                Flow {
                    width: parent.width
                    spacing: root.resultGap

                    Repeater {
                        id: albumResults
                        model: root.visibleAlbums
                        Item {
                            id: albumResultSlot
                            required property var modelData
                            required property int index
                            width: modelData.local && !root.overview ? 156 : root.remoteTileWidth
                            height: modelData.local && !root.overview ? 214 : 72
                            function focusFirst() { albumResult.focusFirst(); }

                            SearchAlbumResult {
                                id: albumResult
                                row: parent.modelData
                                index: parent.index
                            }
                        }
                    }
                }
            }

            // Artist results
            Column {
                width: parent.width
                spacing: 12
                visible: !root.store.commandQuery && root.visibleArtists.length > 0

                GroupHeading {
                    label: qsTr("Artistas")
                    kind: "artist"
                    more: root.hasMore(kind, root.unifiedArtists, root.visibleArtists)
                }

                Flow {
                    width: parent.width
                    spacing: root.resultGap

                    Repeater {
                        id: artistResults
                        model: root.visibleArtists
                        Item {
                            id: artistResultSlot
                            required property var modelData
                            required property int index
                            width: root.remoteTileWidth
                            height: 72
                            function focusFirst() { artistResult.focusFirst(); }

                            SearchArtistResult {
                                id: artistResult
                                row: parent.modelData
                                index: parent.index
                            }
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 12
                visible: root.visiblePlaylists.length > 0
                GroupHeading {
                    label: qsTr("Listas")
                    kind: "playlist"
                    more: root.hasMore(kind, root.unifiedPlaylists, root.visiblePlaylists)
                }
                Flow {
                    width: parent.width
                    spacing: root.resultGap
                    Repeater {
                        id: playlistResults
                        model: root.visiblePlaylists
                        Item {
                            id: playlistResultSlot
                            required property var modelData
                            width: root.remoteTileWidth
                            height: 72
                            readonly property var action: modelData.local ? listOpen : playlistResult.action

                            CatalogueEntry {
                                id: playlistResult
                                visible: !parent.modelData.local
                                row: parent.modelData
                            }
                            LocalCollectionResult {
                                id: listOpen
                                anchors.fill: parent
                                visible: playlistResultSlot.modelData.local
                                row: playlistResultSlot.modelData
                                objectName: visible ? "localSearchResult-playlist-" + (media.id || media.path) : ""
                            }
                        }
                    }
                }
            }

            Repeater {
                model: root.catalogStates.filter(row => row.record.phase !== "ready"
                    || row.record.next !== null || row.record.items.length > (row.record.limit || 8))
                Rectangle {
                    id: status
                    required property var modelData
                    width: results.width
                    height: Math.max(46, caption.implicitHeight + 18)
                    objectName: "catalogStatus-" + modelData.source.id
                    radius: Theme.radiusMd
                    color: Theme.glassCard
                    readonly property var info: modelData.record
                    readonly property bool pending: ["queued","loading"].includes(info.phase)
                    Text {
                        id: caption
                        anchors.left: parent.left
                        anchors.leftMargin: 14
                        anchors.right: statusAction.left
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        text: (status.modelData.source.name || status.modelData.source.id) + "   ·   "
                            + (status.pending ? qsTr("Buscando…") : status.info.error || qsTr("Hay más resultados"))
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                    }
                    ActionButton {
                        id: statusAction
                        objectName: "catalogContinue-" + status.modelData.source.id
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        visible: !status.pending
                        small: true
                        text: status.info.error ? qsTr("Reintentar") : qsTr("Ver más")
                        onClicked: root.store.continueCatalogSearch(status.modelData.source.id)
                    }
                }
            }

            EmptyState {
                id: emptyResults
                objectName: "searchEmptyResults"
                readonly property bool filtered: !!root.kindFilter
                width: parent.width
                height: 280
                visible: !root.store.commandQuery && !!root.store.trimmedQuery
                    && !root.hasVisibleHits && !sources.source
                    && (!root.combined || !root.online || root.services.length === 0 || (root.catalogSubmitted
                        && root.catalogStates.every(row => row.record.phase === "ready")))
                icon: "search"
                title: root.kindFilter === "artist" ? qsTr("No se encontraron artistas")
                    : root.kindFilter === "playlist" ? qsTr("No se encontraron listas")
                    : root.kindFilter === "album" ? qsTr("No se encontraron álbumes")
                    : root.kindFilter === "track" ? qsTr("No se encontraron canciones") : qsTr("Sin resultados")
                body: filtered ? qsTr("Prueba con otro nombre o busca en todos los tipos.")
                    : qsTr("Prueba con otro título, artista o género.")
                actionObjectName: filtered ? "searchShowAllTypes" : ""
                actionText: filtered ? qsTr("Ver todos los tipos") : qsTr("Limpiar búsqueda")
                onAction: {
                    if (filtered) root.showKind("");
                    else root.store.searchQuery = "";
                }
            }
        }
    }
}
