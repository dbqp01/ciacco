import QtQuick
import Ciacco.Desktop

Item {
    id: store

    // ----- Navigation -----
    property string section: "home"
    property string previousSection: "home"
    // Search has its own return point; opening it in Settings must not erase
    // the collection (including the selected tab, album, artist or list).
    property string lastCollectionSection: "home"
    onSectionChanged: {
        pendingLocalArtistLookup = -1;
        if (section !== "search" && pendingRemoteArtistRead > 0) abandonRemoteArtistRead();
        if (section !== "settings" && section !== "search") lastCollectionSection = section;
    }
    property string libraryTab: "songs"
    property string selectedFolderPath: ""
    property string libraryLayout: "list"
    property string trackSort: "title"
    property bool sortAscending: true
    property string albumSort: "title"
    property string searchQuery: ""
    property bool searchOpen: false
    property bool nowPlayingOpen: false
    property bool queueOpen: false
    property bool eqOpen: false
    property bool studioOpen: false
    property bool onboardingOpen: false
    property bool floatingOpen: false
    property bool similarOpen: false
    property bool typing: false
    property int settingsTab: 3
    property string selectedAlbumKey: ""
    property string selectedArtist: ""
    property var selectedGenre: "" // null is untagged; empty string is all genres.
    property string selectedPlaylistPath: ""
    property string selectedPlaylistName: ""
    property var playlistTracks: []

    // ----- Core mirrors -----
    readonly property var player: core.player
    readonly property var queue: core.queue
    readonly property var progress: core.progress
    readonly property var settings: core.settings
    readonly property var library: core.library
    readonly property var jobs: core.jobs
    readonly property var syncInfo: core.syncInfo
    readonly property bool jamLabAvailable: core.jamLabAvailable === true
    function copyJamInvitation(text) {
        return jamLabAvailable && !!text && core.copyToClipboard(text);
    }
    function jamHost(action, payload) {
        return jamLabAvailable ? core.jamHost(action, payload || ({})) : ({ok:false});
    }
    readonly property var plugins: core.plugins
    readonly property var marketplacePlugins: core.marketplacePlugins
    readonly property var marketplaceRepositories: core.marketplaceRepositories || []
    readonly property bool internetEnabled: settings.internetEnabled !== false
    readonly property bool pluginCatalogueOnline: settings.pluginCatalogueOnline !== false
    readonly property string marketplaceNotice: {
        if (!internetEnabled || !pluginCatalogueOnline) {
            return (marketplacePlugins || []).length
                ? qsTr("Consultas en línea desactivadas. Se muestra la copia guardada.")
                : qsTr("Consultas en línea desactivadas. Aún no hay una copia guardada.");
        }
        const reports = Array.from(marketplaceRepositories);
        const offline = reports.find(row => row.state === "offline");
        const unavailable = reports.find(row => row.state === "unavailable");
        const copy = offline ? qsTr("No se pudo actualizar %1. Se muestra su copia guardada.").arg(offline.title) : "";
        if (!unavailable) {
            if (!copy && marketplaceLoading && reports.some(row => row.state === "cached"))
                return qsTr("Mostrando la copia guardada mientras se comprueba el catálogo.");
            return copy;
        }
        const name = unavailable.title;
        const issue = unavailable.issue;
        let message = "";
        if (issue === "notFound" || issue === "forbidden")
            message = qsTr("No se pudo leer %1. Comprueba que sea público y tenga registry.json.").arg(name);
        else if (issue === "rateLimited")
            message = qsTr("%1 limitó las consultas. Vuelve a intentarlo más tarde.").arg(name);
        else if (issue === "invalid")
            message = qsTr("%1 no devolvió un índice JSON válido.").arg(name);
        else if (issue === "redirect")
            message = qsTr("%1 redirigió a otra dirección. Usa el enlace directo al registro.").arg(name);
        else message = qsTr("No se pudo consultar %1. Vuelve a intentarlo cuando tengas conexión.").arg(name);
        return copy ? message + " " + copy : message;
    }
    onInternetEnabledChanged: {
        pendingLocalArtistLookup = -1;
        if (!internetEnabled) {
            for (const source of homeSources) {
                setPluginHomeRecord(source.id, { loading: false, checked: false,
                    health: "unavailable", error: qsTr("Sin Internet · plugin no disponible") });
            }
            catalogDebounce.stop();
            clearCatalogSearch();
        } else {
            artistPrefetchFailed = {};
            if (canAutoCatalogSearch()) catalogDebounce.restart();
            Qt.callLater(refreshAllPluginHomes);
            Qt.callLater(resumeEnabledServices);
        }
    }
    // Do not enumerate graphics adapters and inspect the model tree just to
    // open the library. Surfaces that display the status request it on entry.
    readonly property bool localAlignStatusVisible: onboardingOpen || nowPlayingOpen || studioOpen
        || section === "lyrics" || (section === "settings" && settingsTab === 4)
    onLocalAlignStatusVisibleChanged: {
        if (localAlignStatusVisible) refreshLocalAlignStatus();
    }
    readonly property var localAlignStatus: core.localAlignStatus || ({})
    readonly property bool localAlignSupported: localAlignStatus.supported === true
    readonly property string localAlignState: localAlignStatus.state || "idle"
    readonly property bool localAlignReady: localAlignStatus.ready === true
    readonly property string localAlignDownloadSize: {
        switch (settings.localSyncPlan || "lite") {
        case "basic": return "~1,1 GB";
        case "medium": return "~3,4 GB";
        default: return "~470 MB"; // Lite with the compact transcription model.
        }
    }
    readonly property bool localAlignBusy: localAlignState === "downloading" || localAlignState === "extracting"
    readonly property real localAlignProgress: localAlignStatus.totalBytes > 0
        ? Math.min(1, (localAlignStatus.downloadedBytes || 0) / localAlignStatus.totalBytes) : 0
    readonly property var localAlignModels: localAlignStatus.whisperModels || []
    property bool localAlignPreparing: false
    property bool localAlignRemoving: false
    property string localAlignActionError: ""
    property var albumDownloads: ({})
    property var trackDownloads: ({})
    readonly property var alignLibraryJob: latestJob("align-library")
    readonly property bool aligningLibrary: isActive(alignLibraryJob)
    readonly property string bootError: core.bootError
    readonly property bool isReady: core.ready
    readonly property string appVersion: core.appVersion
    readonly property string coreVersion: core.coreVersion

    readonly property var tracks: library.tracks || []
    readonly property var albums: library.albums || []
    readonly property var artists: library.artists || []
    readonly property var genres: library.genres || []
    readonly property var folders: library.folders || []
    readonly property var customPlaylists: library.customPlaylists || []
    readonly property var playlists: library.playlists || []
    readonly property var remoteTracks: library.remoteTracks || []

    // ----- Playback -----
    readonly property bool playing: player.playing === true && player.paused !== true
    readonly property bool paused: player.paused === true
    readonly property int currentId: player.trackId !== undefined && player.trackId !== null ? player.trackId : -1
    readonly property real positionMs: progress.positionMs !== undefined ? progress.positionMs : (player.positionMs || 0)
    readonly property var trackById: {
        const map = Object.create(null);
        for (let i = 0; i < tracks.length; ++i) {
            const t = tracks[i];
            if (t && t.id !== undefined) map[t.id] = t;
        }
        return map;
    }
    readonly property var indexedCurrentTrack: currentId < 0 ? null : (trackById[currentId] || null)
    // Queue updates replace the array even when the playing row is identical.
    // Compare just this occurrence and its displayed metadata by value so a
    // tail refill cannot replay a track change or reset its lyrics.
    readonly property string queueCurrentTrackValue: {
        if (currentId < 0 || indexedCurrentTrack) return "";
        const indexed = currentQueueIndex >= 0 ? queue[currentQueueIndex] : null;
        // Remote entries may share trackId 0. Only the active slot identifies them.
        const entry = indexed && indexed.trackId === currentId
                    ? indexed : (currentId === 0 ? null : queue.find(item => item.trackId === currentId));
        if (!entry) return "";
        const track = {
            id: entry.trackId,
            path: entry.path,
            sessionOnly: entry.sessionOnly === true,
            title: entry.title,
            artists: entry.artist ? entry.artist.split(", ") : [],
            albumTitle: entry.album || "",
            albumKey: "",
            durationMs: entry.durationMs || 0,
            artworkId: entry.artworkId || null,
            artworkUrl: entry.artworkUrl || "",
            mimeType: entry.mimeType || "",
            bitRate: entry.bitRate || 0,
            sampleRate: entry.sampleRate || 0,
            lossless: entry.lossless === true,
            love: 0,
            rating: 0
        };
        return JSON.stringify({ entryId: entry.entryId || "", track: track });
    }
    readonly property var currentTrack: indexedCurrentTrack
        || (queueCurrentTrackValue ? JSON.parse(queueCurrentTrackValue).track : null)
    readonly property string playbackInteractionKey: currentId === 0
                                                        ? "0:" + (currentTrack ? currentTrack.path || currentTrack.title : "")
                                                        : String(currentId)
    readonly property real durationMs: currentTrack && currentTrack.durationMs > 0
                                        ? currentTrack.durationMs
                                        : (player.durationMs || 0)
    readonly property real progressFraction: durationMs > 0 ? Math.max(0, Math.min(1, positionMs / durationMs)) : 0
    property var meters: ({ low: 0, mid: 0, high: 0, level: 0, kick: 0, pan: 0, centroid: 0 })
    onProgressChanged: syncMeters()
    function syncMeters() {
        const p = progress || {};
        const m = p.meters || {};
        const low = p.levelLow || m.levelLow || 0;
        const mid = p.levelMid || m.levelMid || 0;
        const high = p.levelHigh || m.levelHigh || 0;
        const level = p.level || m.level || 0;
        const kick = p.kickImpulse || m.kickImpulse || 0;
        const pan = p.stereoPan || m.stereoPan || 0;
        const centroid = m.spectralCentroid || 0;
        const prev = meters;
        const eps = 0.008;
        const changed = (a, b) => Math.abs(a - b) > eps || ((a === 0) !== (b === 0));
        if (!changed(low, prev.low) && !changed(mid, prev.mid) && !changed(high, prev.high)
                && !changed(level, prev.level) && !changed(kick, prev.kick)
                && !changed(pan, prev.pan) && !changed(centroid, prev.centroid)) {
            return;
        }
        meters = { low, mid, high, level, kick, pan, centroid };
    }
    function capCacheMap(map, limit) {
        const maxEntries = limit || 80;
        const keys = Object.keys(map);
        for (let i = 0; i < keys.length - maxEntries; ++i) delete map[keys[i]];
        return map;
    }
    readonly property bool effectsVisible: settings.bloomIntensity !== "off"
                                            && settings.liteMode !== true
                                            && settings.reducedMotion !== true
    readonly property string loopMode: player.loopMode || "off"
    readonly property bool shuffle: player.shuffle === true
    readonly property var sleepMode: player.sleepTimerMode || ({ kind: "off" })
    readonly property int sleepRemainingSec: player.sleepTimerRemainingSec || 0
    readonly property int currentQueueIndex: Number.isInteger(player.queueIndex)
                                                   && player.queueIndex >= 0
                                                   && player.queueIndex < queue.length ? player.queueIndex : -1

    // ----- Lyrics -----
    // Plugin URIs share the sentinel ID 0; remote lyric state is keyed by
    // the stable path instead so two streaming tracks never collide.
    function pluginWithoutLyrics(track) {
        return track?.id === 0 && String(track.path || "").startsWith("plugin://");
    }
    function lyricsKeyForTrack(track) {
        if (!track) return "";
        if (pluginWithoutLyrics(track)) return "p:" + String(track.path);
        return "i:" + String(track.id);
    }
    readonly property string currentLyricsKey: lyricsKeyForTrack(currentTrack)
    // Kept for older consumers: remote tracks now have persisted/generated lyrics.
    readonly property bool remoteLyricsUnavailable: false
    readonly property var pluginLyricRef: pluginWithoutLyrics(currentTrack) ? pluginReferenceForPath(currentTrack.path) : null
    readonly property bool pluginLyricsTrack: pluginLyricRef !== null
    // The host can attempt to resolve audio only for an active streaming
    // source. A source can still refuse a specific track at request time.
    readonly property bool lyricsSourceHasAudio: {
        const info = pluginLyricRef ? pluginById(pluginLyricRef.pluginId) : null;
        return !!info?.enabled && !!info.manifest?.capabilities?.includes("stream");
    }
    readonly property bool canCompareRemoteLyrics: pluginLyricsTrack
        && !!currentTrack?.title?.trim() && currentTrack?.durationMs >= 1000
        && Array.from(currentTrack.artists || []).concat(currentTrack.albumArtists || [])
            .some(artist => !!String(artist).trim())
        && typeof core.compareLyrics === "function"
    readonly property string pluginLyricsUnavailableMessage: {
        const info = pluginLyricRef ? pluginById(pluginLyricRef.pluginId) : null;
        return info && !info.enabled && info.manifest?.capabilities?.includes("lyrics")
            ? qsTr("Activa el plugin para ver sus letras.")
            : qsTr("Este plugin no ofrece letras");
    }
    readonly property bool pluginLyricsSupported: {
        if (!pluginLyricRef || typeof core.requestPluginLyrics !== "function") return false;
        const info = pluginById(pluginLyricRef.pluginId);
        return !!info?.enabled && !!info.manifest?.capabilities?.includes("lyrics");
    }
    onPluginLyricsSupportedChanged: {
        if (pluginLyricsTrack) {
            if (!pluginLyricsSupported) {
                if (pluginLyricRef) invalidatePluginLyrics(pluginLyricRef.pluginId);
                if (nowPlayingOpen || studioOpen) ensureLyrics(false);
            } else if ((nowPlayingOpen || studioOpen) && !lyricsData.text) {
                forgetPluginLyricsRequest();
                ensureLyrics(false);
            }
        }
    }
    property string pluginLyricPath: ""
    property int pluginLyricRequestId: 0
    property bool pluginLyricRequestForce: false
    property var pluginLyricsCache: ({})
    property var remoteLyricsCache: ({})
    property var lyricsLookupCache: ({})
    property var lyricsData: ({})
    property var lyricsCache: ({})
    property bool lyricsLoading: false
    property bool lyricsBackgroundLookup: false
    property bool lyricsAutoLookupSuppressed: false
    property var lyricsFetches: ({})
    property var lyricsAlignments: ({})
    readonly property var currentLyricsAlignment: lyricsAlignments[currentLyricsKey] || ({})
    readonly property string lyricsAlignmentState: currentLyricsAlignment.state || "idle"
    readonly property string lyricsAlignmentError: currentLyricsAlignment.error || ""
    readonly property string lyricsAlignmentStatus: {
        if (lyricsAlignmentState === "running") return qsTr("Alineando letra…");
        if (lyricsAlignmentState === "succeeded") return qsTr("Letra sincronizada.");
        return lyricsAlignmentError;
    }
    readonly property bool lyricsAligning: lyricsAlignmentState === "running"
    property bool lyricsPreviousAvailable: false
    property string lyricsError: ""
    property int lyricsTrackId: -1
    property int lyricsRevision: 0
    property int lyricComparisonTrackId: -1
    property string lyricComparisonPath: ""
    property var studioProposals: ({})
    property bool lyricComparisonOpen: false
    property bool lyricComparisonAuto: false
    property bool lyricComparisonSilent: false
    property int lyricComparisonRequest: -1
    property string lyricComparisonError: ""
    property string lyricComparisonDetail: ""
    property var lyricComparisonVersions: []
    property var stagedLyricVersion: null
    property var pendingRemoteLyricVersion: null
    property var lyricsLookupFallback: null
    readonly property var lyricLines: lyricsData.lines || []
    readonly property bool hasSyncedLyrics: lyricsData.isSynced === true && lyricLines.length > 0
    readonly property int activeLyricIndex: {
        if (!hasSyncedLyrics) {
            return -1;
        }
        let active = -1;
        for (let i = 0; i < lyricLines.length; ++i) {
            if (lyricLines[i].timeMs <= positionMs + 140) {
                active = i;
            } else {
                break;
            }
        }
        return active;
    }

    // ----- Artist info / AutoEQ / similar -----
    property var artistInfoCache: ({})
    property string artistInfoLoading: ""
    property string artistInfoUnavailable: ""
    property var artistPrefetchQueue: []
    property int artistPrefetchActive: 0
    property var artistPrefetchPending: ({})
    property var artistPrefetchFailed: ({})
    property var autoEqModels: []
    property bool autoEqSearching: false
    property var autoEqProfile: null
    property var similarTracks: []
    property string similarTrackTitle: ""
    property var updateInfo: ({})

    // ----- Theme / cover palette -----
    property var coverPaletteCache: ({})
    property var displayedCoverPalette: null
    property bool moodInstalling: false

    // ----- Plugins -----
    property bool marketplaceLoading: false
    property string marketplaceError: ""
    property bool pluginInstalling: false
    property string pluginInstallingId: ""
    property bool pluginConnecting: false
    property string pluginConnectingId: ""
    property var pendingServiceResumeIds: []
    property bool serviceResumeChecked: false
    property string pluginConnectAfterInstallId: ""
    property bool pluginConfigSaving: false
    property string pluginConfigSavingId: ""
    property bool pluginConfigHadChanges: false
    property var pluginAuthStates: ({})
    readonly property bool pluginAccountBridgeAvailable: typeof core.requestPluginUserLibrary === "function"
    signal pluginAccountCollectionReceived(string requestId, string pluginId, string kind, real page, var result, string error)
    property var pluginAuthPending: ({})
    property var pluginAuthBusy: ({})
    property var pluginAuthChecked: ({})
    property var bundledPlugins: []
    readonly property var searchSources: (plugins || []).filter(p => pluginServiceConnected(p) && p.manifest
        && (p.manifest.capabilities || []).includes("search")).map(p => p.manifest)
    readonly property var homeSources: (plugins || []).filter(p => pluginServiceConnected(p) && p.manifest
        && (p.manifest.capabilities || []).includes("home")).map(p => p.manifest)
    readonly property var streamingSources: (plugins || []).filter(p => pluginServiceConnected(p) && p.manifest
        && (p.manifest.capabilities || []).some(c => c === "home" || c === "search" || c === "stream" || c === "download" || c === "import_playlists" || c === "import_likes" || c === "import_subscriptions")).map(p => p.manifest)
    // Being connected is not enough: a catalogue must expose a way to find
    // music and grant streaming independently of downloads or imports.
    readonly property bool canFindStreamableMusic: isReady && internetEnabled
        && typeof core.searchPluginCatalog === "function"
        && searchSources.some(source => (source.capabilities || []).includes("stream"))
    readonly property bool canBrowseStreamableMusic: isReady && internetEnabled
        && homeSources.some(source => (source.capabilities || []).includes("stream"))
    readonly property var streamingCatalog: buildStreamingCatalog()
    readonly property var likesImportSources: (plugins || []).filter(p => pluginServiceConnected(p) && p.manifest
        && (p.manifest.capabilities || []).includes("import_likes")).map(p => p.manifest)
    readonly property var activeSource: searchSources.find(p => p.id === pluginSearchPluginId) || null
    property var pluginSearchResults: []
    onTrimmedQueryChanged: {
        clearSourceResults();
        clearCatalogSearch();
        if (canAutoCatalogSearch()) catalogDebounce.restart();
        else catalogDebounce.stop();
    }
    onSearchOpenChanged: {
        pendingLocalArtistLookup = -1;
        if (!searchOpen) {
            catalogDebounce.stop();
            if (searchLocalOnly) searchQuery = "";
            searchLocalOnly = false;
            searchExplicitSource = false;
            searchCatalogSourceId = "";
            clearSourceResults();
            clearCatalogSearch();
            catalogBrowseKind = "";
        } else if (canAutoCatalogSearch()) {
            catalogDebounce.restart();
        }
    }
    onSearchLocalOnlyChanged: {
        if (searchLocalOnly) {
            catalogDebounce.stop();
            clearCatalogSearch();
        } else if (searchOpen && canAutoCatalogSearch()) {
            catalogDebounce.restart();
        }
    }
    onSearchSourcesChanged: {
        if (pluginSearchPluginId && !searchSources.some(p => p.id === pluginSearchPluginId))
            clearSourceResults();
        if (!searchOpen) return;
        if (catalogQuery && catalogQuery === trimmedQuery) reconcileCatalogSources();
        else if (canAutoCatalogSearch() && !catalogDebounce.running) catalogDebounce.restart();
        else if (!canAutoCatalogSearch()) {
            catalogDebounce.stop();
            clearCatalogSearch();
        }
    }


    // These results are a transient extension of search, not library rows.
    // The provider id and remote id remain separate throughout.
    property string catalogQuery: ""
    property string catalogKind: "all"
    property string catalogBrowseKind: ""
    property bool searchLocalOnly: false
    property bool searchExplicitSource: false
    onSearchExplicitSourceChanged: if (searchExplicitSource) {
        catalogDebounce.stop();
        clearCatalogSearch();
    }
    property string searchCatalogSourceId: ""
    readonly property var catalogSources: searchCatalogSourceId
        ? searchSources.filter(source => source.id === searchCatalogSourceId) : searchSources
    onSearchCatalogSourceIdChanged: {
        if (searchOpen && !searchLocalOnly && catalogQuery === trimmedQuery)
            reconcileCatalogSources();
        else if (canAutoCatalogSearch()) catalogDebounce.restart();
    }
    property var catalogSearchRecords: ({})
    property var catalogSearchRequests: ({})
    property var catalogSearchCache: ({})
    readonly property bool catalogDebouncePending: catalogDebounce.running
    readonly property bool catalogSearchPending: {
        if (catalogDebounce.running) return true;
        if (!catalogQuery || catalogQuery !== trimmedQuery) return false;
        for (const key in catalogSearchRecords) {
            const phase = catalogSearchRecords[key]?.phase;
            if (phase === "queued" || phase === "loading") return true;
        }
        return false;
    }

    function canAutoCatalogSearch() {
        return searchOpen && !searchLocalOnly && !searchExplicitSource && internetEnabled && !!trimmedQuery
            && !commandQuery && !/^(?:artist|album|genre):/i.test(trimmedQuery)
            && encodeURIComponent(trimmedQuery).replace(/%[0-9A-F]{2}/gi, "x").length <= 512
            && catalogSources.length > 0
            && typeof core.searchPluginCatalog === "function";
    }

    function clearCatalogSearch() {
        catalogQuery = "";
        catalogSearchRecords = ({});
        catalogSearchRequests = ({});
    }

    function catalogRecord(pluginId) {
        return catalogSearchRecords["@" + pluginId] || null;
    }

    function setCatalogRecord(pluginId, record) {
        const copy = Object.assign({}, catalogSearchRecords);
        copy["@" + pluginId] = record;
        catalogSearchRecords = copy;
    }

    function catalogSearchKindFor(source, type) {
        if (["track", "album", "artist", "playlist"].includes(type)) return type;
        return source?.runtime === "http" && (source.capabilities || []).includes("home")
            ? "all" : "track";
    }

    function catalogCacheKey(pluginId, query, kind) {
        const normalized = normalizeSearchText(query) || String(query || "").trim().toLowerCase();
        return [pluginId, normalized, kind].join("\x1f");
    }

    function catalogCacheGet(pluginId, query, kind) {
        const key = catalogCacheKey(pluginId, query, kind);
        const entry = catalogSearchCache[key];
        if (!entry) return null;
        if (!Number.isFinite(entry.at) || Date.now() - entry.at > 5 * 60 * 1000) {
            const copy = Object.assign({}, catalogSearchCache);
            delete copy[key];
            catalogSearchCache = copy;
            return null;
        }
        return entry;
    }

    function catalogCachePut(pluginId, query, kind, items, nextPage) {
        const key = catalogCacheKey(pluginId, query, kind);
        const copy = Object.assign({}, catalogSearchCache);
        copy[key] = { at: Date.now(), items: (items || []).slice(), nextPage: nextPage ?? null };
        const keys = Object.keys(copy);
        if (keys.length > 48) {
            keys.sort(function (a, b) { return (copy[a]?.at || 0) - (copy[b]?.at || 0); });
            for (let idx = 0; idx < keys.length - 48; ++idx) delete copy[keys[idx]];
        }
        catalogSearchCache = copy;
    }

    function invalidateCatalogSource(pluginId) {
        artistSourceRevision++;
        if (pluginSearchPluginId === pluginId) pendingLocalArtistLookup = -1;
        if (!pluginId) return;
        const cache = Object.assign({}, catalogSearchCache);
        let cacheChanged = false;
        const prefix = pluginId + "\x1f";
        for (const key of Object.keys(cache)) {
            if (key.indexOf(prefix) === 0) {
                delete cache[key];
                cacheChanged = true;
            }
        }
        if (cacheChanged) catalogSearchCache = cache;
        const recordKey = "@" + pluginId;
        if (catalogSearchRecords[recordKey]) {
            const records = Object.assign({}, catalogSearchRecords);
            delete records[recordKey];
            catalogSearchRecords = records;
        }
        if (catalogSearchRequests[recordKey]) {
            const pending = Object.assign({}, catalogSearchRequests);
            delete pending[recordKey];
            catalogSearchRequests = pending;
        }
        if (searchOpen && catalogQuery && catalogQuery === trimmedQuery) {
            const source = catalogSources.find(p => p.id === pluginId);
            if (source && !searchLocalOnly) {
                setCatalogRecord(pluginId, queuedCatalogRecord(source, catalogQuery, catalogKind));
                drainCatalogRequests();
            }
        }
    }

    function queuedCatalogRecord(source, query, type) {
        const kind = catalogSearchKindFor(source, type);
        const cached = catalogCacheGet(source.id, query, kind);
        if (cached) {
            return { phase: "ready", page: 0, items: cached.items || [], error: "", next: cached.nextPage ?? null,
                     kind: kind, query: query, request: null, limit: 8, fallbackTried: false, fromCache: true };
        }
        return { phase: "queued", page: 0, items: [], error: "", next: null,
                 kind: kind, query: query, request: null, limit: 8, fallbackTried: false, fromCache: false };
    }

    function reconcileCatalogSources() {
        if (!internetEnabled || !catalogQuery || !searchOpen || searchLocalOnly) return;
        const records = {};
        const valid = new Set();
        for (const source of catalogSources) {
            const key = "@" + source.id;
            valid.add(key);
            records[key] = catalogSearchRecords[key] || queuedCatalogRecord(source, catalogQuery, catalogKind);
        }
        const pending = {};
        for (const key of Object.keys(catalogSearchRequests)) {
            if (valid.has(key)) pending[key] = catalogSearchRequests[key];
        }
        catalogSearchRecords = records;
        catalogSearchRequests = pending;
        drainCatalogRequests();
    }

    function beginCatalogSearch(raw, kind) {
        const query = String(raw || "").trim();
        const type = ["all", "main", "track", "album", "artist", "playlist"].includes(kind) ? kind : "all";
        if (!internetEnabled || !query || searchLocalOnly || /^(>|(?:artist|album|genre):)/i.test(query)
                || encodeURIComponent(query).replace(/%[0-9A-F]{2}/gi, "x").length > 512
                || typeof core.searchPluginCatalog !== "function") return false;
        if (catalogQuery === query && catalogKind === type && Object.keys(catalogSearchRecords).length) return false;
        catalogQuery = query;
        catalogKind = type;
        const records = {};
        catalogSearchRequests = ({});
        for (const source of catalogSources) {
            records["@" + source.id] = queuedCatalogRecord(source, query, type);
        }
        catalogSearchRecords = records;
        drainCatalogRequests();
        return Object.keys(records).length > 0;
    }

    function drainCatalogRequests() {
        if (!internetEnabled || !catalogQuery || !searchOpen || searchLocalOnly) return;
        let pending = Object.assign({}, catalogSearchRequests);
        let budget = 4 - Object.keys(pending).length;
        for (const source of catalogSources) {
            if (budget <= 0) break;
            const key = "@" + source.id;
            const record = catalogSearchRecords[key];
            if (!record || record.phase !== "queued" || pending[key]) continue;
            const query = record.query || catalogQuery;
            const kind = record.kind || catalogSearchKindFor(source, catalogKind);
            const request = core.searchPluginCatalog(source.id, query, kind, record.page);
            if (request > 0) {
                pending[key] = { request: request, query: query, kind: kind, page: record.page };
                setCatalogRecord(source.id, Object.assign({}, record, { phase: "loading", request: request }));
                budget--;
            } else {
                setCatalogRecord(source.id, Object.assign({}, record, { phase: "error",
                    error: qsTr("No se pudo iniciar la búsqueda.") }));
            }
        }
        catalogSearchRequests = pending;
    }

    function acceptCatalogReply(request, pluginId, result, error) {
        const key = "@" + pluginId;
        const job = catalogSearchRequests[key];
        if (!job || job.request !== request) return;
        const pending = Object.assign({}, catalogSearchRequests);
        delete pending[key];
        catalogSearchRequests = pending;
        const record = catalogRecord(pluginId);
        const active = record?.request === request && !searchLocalOnly && catalogSources.some(p => p.id === pluginId)
            && searchOpen && catalogQuery === job.query && trimmedQuery === job.query;
        if (active) {
            if (error && job.kind === "all" && !record.fallbackTried) {
                setCatalogRecord(pluginId, Object.assign({}, record, {
                    phase: "queued", request: null, kind: "track", fallbackTried: true, error: ""
                }));
            } else {
                const message = error ? pluginConnectionMessage(pluginId, error) : "";
                const nextPage = Number.isInteger(result?.nextPage) && result.nextPage > record.page ? result.nextPage : null;
                const items = error ? record.items : appendCatalogItems(record.items, result?.items);
                setCatalogRecord(pluginId, Object.assign({}, record, {
                    phase: error ? "error" : "ready", items: items, request: null,
                    next: !error ? nextPage : record.next, error: message
                }));
                if (!error && record.page === 0) {
                    catalogCachePut(pluginId, job.query, job.kind, items, nextPage);
                }
            }
        }
        drainCatalogRequests();
    }

    function appendCatalogItems(previous, incoming) {
        const seen = new Set();
        const items = [];
        const input = previous.concat(Array.from(incoming || []));
        for (const row of input) {
            if (!row?.remoteId || !["track", "artist", "album", "playlist"].includes(row.kind)) continue;
            const key = row.kind + "\x1f" + row.remoteId;
            if (seen.has(key)) continue;
            seen.add(key);
            items.push(row);
            if (items.length >= 120) break;
        }
        return items;
    }

    function continueCatalogSearch(pluginId) {
        const record = catalogRecord(pluginId);
        if (!record || catalogQuery !== trimmedQuery || record.query !== catalogQuery || record.phase === "queued"
                || record.phase === "loading" || !searchSources.some(p => p.id === pluginId)) return false;
        if (record.phase === "ready" && record.items.length > (record.limit || 8)) {
            setCatalogRecord(pluginId, Object.assign({}, record, { limit: (record.limit || 8) + 8 }));
            return true;
        }
        const page = record.phase === "error" ? record.page : record.next;
        if (!Number.isInteger(page)) return false;
        setCatalogRecord(pluginId, Object.assign({}, record, { phase: "queued", page: page, error: "" }));
        drainCatalogRequests();
        return true;
    }

    function browseCatalogue(kind) {
        if (!["track", "album", "artist", "playlist"].includes(kind) || !streamingSources.length) return false;
        searchQuery = "";
        clearSourceResults();
        clearCatalogSearch();
        catalogBrowseKind = kind;
        openSearch();
        return true;
    }

    Timer {
        id: catalogDebounce
        interval: 260
        repeat: false
        onTriggered: {
            if (store.canAutoCatalogSearch())
                store.beginCatalogSearch(store.trimmedQuery, "all");
        }
    }

    function pluginConnectionMessage(pluginId, rawError) {
        if (!internetEnabled) return qsTr("Internet está desactivado. Tus archivos locales siguen disponibles.");
        const info = pluginById(pluginId);
        const endpoint = info?.config?.baseUrl || info?.manifest?.endpoint || "";
        const local = /^https?:\/\/(?:localhost|127\.0\.0\.1|\[::1\])(?::\d{1,5})?(?:\/|$)/i.test(endpoint);
        const error = String(rawError || "");
        if (local && /refused|rechaz|(?:os error |^)(?:10061|111)\b/i.test(error))
            return qsTr("El servicio local no está iniciado.");
        if (local && /sending request|connect|timeout|time out/i.test(error))
            return qsTr("El servicio local no responde. Comprueba que esté iniciado.");
        if (/\bHTTP (?:401|403)\b/i.test(error))
            return qsTr("La fuente no concedió acceso. Revisa sus permisos en Fuentes.");
        if (/\bHTTP 429\b/i.test(error))
            return qsTr("El plugin limitó las consultas. Inténtalo más tarde.");
        return qsTr("El plugin no respondió. Puedes reintentarlo.");
    }

    function clearSourceResults() {
        pendingLocalArtistLookup = -1;
        pluginSearchPluginId = "";
        pluginSearchResults = [];
        pluginSearchError = "";
        pluginSearching = false;
        pluginSearchQuery = "";
        pluginSearchNextPage = null;
        pluginSearchPage = 0;
        pluginSearchKind = "track";
        pluginDetail = null;
        pluginDetailBack = [];
        pluginDetailFromHome = false;
        pluginDetailLoading = false;
        pluginDetailError = "";
    }
    property string pluginSearchPluginId: ""
    property string pluginSearchKind: "track"
    property bool pluginSearching: false
    property string pluginSearchQuery: ""
    property var pluginSearchNextPage: null
    property int pluginSearchPage: 0
    property string pluginSearchError: ""
    property var pluginDetail: null
    property var pluginDetailBack: []
    property bool pluginDetailFromHome: false
    property bool pluginDetailLoading: false
    property int pendingRemoteArtistRead: -1
    function abandonRemoteArtistRead() {
        if (pendingRemoteArtistRead > 0 && typeof core?.cancelArtistBrowse === "function")
            core.cancelArtistBrowse(pendingRemoteArtistRead);
        pendingRemoteArtistRead = -1;
        pluginDetailLoading = false;
    }
    onPluginDetailLoadingChanged: {
        if (!pluginDetailLoading && pendingRemoteArtistRead > 0) abandonRemoteArtistRead();
    }
    property string pluginDetailError: ""
    // The preference is independent of the last completed/in-flight request.
    property string preferredPluginHomeSourceId: ""
    property string pluginHomePluginId: ""
    readonly property string pluginHomeSourceId: {
        if (preferredPluginHomeSourceId && homeSources.some(p => p.id === preferredPluginHomeSourceId))
            return preferredPluginHomeSourceId;
        return homeSources.length > 0 ? homeSources[0].id : "";
    }
onPluginHomeSourceIdChanged: Qt.callLater(reconcilePluginHomeSource)
    onHomeSourcesChanged: Qt.callLater(reconcilePluginHomeSource)
    property var pluginHomeCatalog: ({})

    function reconcilePluginHomeSource() {
        if (preferredPluginHomeSourceId && !homeSources.some(p => p.id === preferredPluginHomeSourceId))
            preferredPluginHomeSourceId = "";
        if (pluginHomeBookmark && !homeSources.some(p => p.id === pluginHomeBookmark.pluginId))
            pluginHomeBookmark = null;
        const copy = {};
        for (const source of homeSources) {
            const key = "@" + source.id;
            if (pluginHomeCatalog[key]) copy[key] = pluginHomeCatalog[key];
        }
        pluginHomeCatalog = copy;
        syncPreferredPluginHome();
        refreshAllPluginHomes();
    }

    function pluginHomeFor(pluginId) {
        // Preserve the focused source bindings used by existing now-playing,
        // single-source detail and test surfaces while keeping every shelf.
        if (pluginId && pluginId === pluginHomePluginId) {
            return { feed: pluginHomeFeed, checked: pluginHomeChecked, loading: pluginHomeLoading,
                     error: pluginHomeError, health: pluginHomeHealth };
        }
        return pluginHomeCatalog["@" + pluginId] || {
            feed: { shelves: [], pluginId: pluginId }, checked: false, loading: false, error: "", health: "unsupported"
        };
    }

    function syncPreferredPluginHome() {
        const id = pluginHomeSourceId;
        const record = pluginHomeCatalog["@" + id];
        pluginHomePluginId = id;
        pluginHomeFeed = record?.feed || { shelves: [], pluginId: id };
        pluginHomeLoading = !!record?.loading;
        pluginHomeChecked = !!record?.checked;
        pluginHomeError = record?.error || "";
        pluginHomeHealth = record?.health || "unsupported";
    }

    function setPluginHomeRecord(pluginId, patch) {
        const copy = Object.assign({}, pluginHomeCatalog);
        const key = "@" + pluginId;
        copy[key] = Object.assign({}, copy[key] || pluginHomeFor(pluginId), patch);
        pluginHomeCatalog = copy;
        if (pluginId === pluginHomeSourceId) syncPreferredPluginHome();
    }

    function refreshAllPluginHomes() {
        for (const source of homeSources) refreshPluginHome(false, false, source.id);
    }
    property var pluginHomeFeed: ({ shelves: [], pluginId: "" })
    property var pluginHomeBookmark: null
    property bool pluginHomeLoading: false
    property bool pluginHomeChecked: false
    property string pluginHomeError: ""
    readonly property string pluginHomeStatus: {
        if (!pluginHomeSourceId || pluginHomePluginId !== pluginHomeSourceId) return "idle";
        if (pluginHomeLoading) return "loading";
        if (pluginHomeError) return "unavailable";
        return pluginHomeChecked ? "ready" : "idle";
    }
    property string pluginHomeHealth: "unsupported"
    // Retry uses the exact provider reference, or the stable occurrence ID
    // when the selection belongs to the current queue. Never re-add rows.
    property var pendingPluginPlayback: null
    readonly property string pluginNextSourceId: core.pluginNextSourceId || ""
    readonly property bool pluginNextPending: pluginNextSourceId.length > 0
    readonly property bool pluginPreviousPending: core.pluginPreviousPending === true
    property var currentPluginCovers: ({})
    property var failedPluginPlayback: null
    readonly property var pluginPlaybackRetry: {
        const failed = failedPluginPlayback;
        const info = failed ? pluginById(failed.pluginId) : null;
        if (!info?.enabled || !info.manifest?.capabilities?.includes("stream")) return null;
        if (failed.entryId && !Array.from(queue || []).some(row => row.entryId === failed.entryId)) return null;
        return { pluginId: failed.pluginId, title: failed.title,
                 remoteId: failed.remoteId, message: failed.message };
    }

    // ----- Jobs -----
    readonly property var activeJobs: {
        const result = [];
        for (let i = 0; i < jobs.length; ++i) {
            const state = jobs[i].state;
            if (state === "queued" || state === "running") {
                result.push(jobs[i]);
            }
        }
        return result;
    }
    readonly property bool busy: activeJobs.length > 0
    readonly property var scanJob: latestJob("library-scan")
    readonly property var analysisJob: latestJob("analyze")
    readonly property var moodJob: latestJob("mood-install")
    readonly property bool scanning: isActive(scanJob)
    property string folderError: ""
    property bool scanStartFailed: false
    readonly property bool canRetryScan: !scanning && folders.length > 0
        && (scanStartFailed || (scanJob !== null && (scanJob.state === "failed" || scanJob.state === "cancelled"))
            || trackCount === 0)
    readonly property string folderFeedback: {
        if (folderError) return folderError;
        if (scanning) return qsTr("Buscando música en tus carpetas…");
        if (folders.length === 0) return "";
        if (scanJob && scanJob.state === "failed")
            return scanJob.error || qsTr("No se pudo leer la carpeta. Revisa los permisos e inténtalo otra vez.");
        if (scanJob && scanJob.state === "cancelled") return qsTr("Escaneo cancelado.");
        if (trackCount === 0) return qsTr("No encontramos audio en estas carpetas. Añade otra o vuelve a escanear.");
        return "";
    }
    readonly property bool analyzing: isActive(analysisJob)
    readonly property bool installingMood: moodInstalling || isActive(moodJob)

    // ----- Library summaries -----
    readonly property int trackCount: tracks.length
    readonly property int albumCount: albums.length
    readonly property int artistCount: artists.length
    readonly property int genreCount: genres.length
    readonly property int moodTrackCount: library.moodTrackCount || 0
    readonly property real totalHours: {
        let total = 0;
        for (let i = 0; i < tracks.length; ++i) {
            total += tracks[i].durationMs || 0;
        }
        return total / 3600000;
    }
    // The full sorted list is only needed when a play-all action asks for it;
    // each real collection view already sorts its own active subset.
    function sortedTracksForPlayback() { return sortTrackList(tracks); }
    readonly property var sortedAlbums: sortAlbumList(albums)
    readonly property var recentTracks: {
        const list = tracks.filter(function (track) { return (track.dateLastPlayed || 0) > 0; });
        list.sort(function (a, b) { return (b.dateLastPlayed || 0) - (a.dateLastPlayed || 0); });
        return list.slice(0, 8);
    }
    readonly property var mostPlayedTracks: {
        const list = tracks.filter(function (track) { return (track.playCount || 0) > 0; });
        list.sort(function (a, b) { return (b.playCount || 0) - (a.playCount || 0); });
        return list.slice(0, 8);
    }
    readonly property var recentlyAdded: {
        const list = tracks.slice();
        list.sort(function (a, b) { return (b.dateAdded || 0) - (a.dateAdded || 0); });
        return list.slice(0, 12);
    }
    readonly property var favoriteTracks: tracks.filter(function (track) { return (track.love || 0) > 0; })
    readonly property var recentAlbums: albumsFromTracks(recentTracks)
    readonly property var recentAddedAlbums: albumsFromTracks(recentlyAdded)
    readonly property var homeAlbums: sortedAlbums.slice(0, 10)
    readonly property var homeArtists: {
        const list = artists.slice();
        list.sort(function (a, b) { return (b.trackCount || 0) - (a.trackCount || 0); });
        return list.slice(0, 5);
    }
    readonly property var selectedAlbum: albumFor(selectedAlbumKey)
    readonly property var selectedAlbumTracks: selectedAlbumKey.length > 0 ? albumTracks(selectedAlbumKey) : []
    readonly property var selectedArtistTracks: selectedArtist.length > 0 ? artistTracks(selectedArtist) : []
    readonly property var selectedArtistAlbums: selectedArtist.length > 0 ? albumsForArtist(selectedArtist) : []

    // ----- Search -----
    readonly property string trimmedQuery: searchQuery.trim()
    readonly property bool commandQuery: trimmedQuery.startsWith(">")
    readonly property var searchTrackResults: searchTracksFor(trimmedQuery)
    readonly property var searchAlbumResults: searchAlbumsFor(trimmedQuery)
    readonly property var searchArtistResults: searchArtistsFor(trimmedQuery)
    readonly property var searchPlaylistResults: searchPlaylistsFor(trimmedQuery)
    readonly property var searchCommandResults: {
        if (!commandQuery) {
            return [];
        }
        const query = trimmedQuery.substring(1).trim().toLowerCase();
        return commandList.filter(function (command) {
            return query.length === 0
                    || command.id.indexOf(query) >= 0
                    || command.title.toLowerCase().indexOf(query) >= 0;
        });
    }
    readonly property var commandList: [
        { id: "play", title: qsTr("Reproducir"), subtitle: qsTr("Reanudar o iniciar la biblioteca") },
        { id: "pause", title: qsTr("Pausa"), subtitle: qsTr("Pausar la reproducción") },
        { id: "next", title: qsTr("Siguiente"), subtitle: qsTr("Saltar a la pista siguiente") },
        { id: "previous", title: qsTr("Anterior"), subtitle: qsTr("Volver a la pista anterior") },
        { id: "shuffle", title: qsTr("Aleatorio"), subtitle: qsTr("Reproducir toda la biblioteca en orden aleatorio") },
        { id: "queue", title: qsTr("Cola"), subtitle: qsTr("Abrir la cola de reproducción") },
        { id: "eq", title: qsTr("Ecualizador"), subtitle: qsTr("Abrir el ecualizador") },
        { id: "nowplaying", title: qsTr("Ahora suena"), subtitle: qsTr("Abrir la pista actual con letras") },
        { id: "lyrics", title: qsTr("Letras e IA"), subtitle: qsTr("Motores de letras sincronizadas y análisis local") },
        { id: "sources", title: qsTr("Fuentes"), subtitle: qsTr("Radio, catálogos y streaming") },
        { id: "settings", title: qsTr("Ajustes"), subtitle: qsTr("Abrir los ajustes") },
        { id: "library", title: qsTr("Biblioteca"), subtitle: qsTr("Abrir la biblioteca") }
    ]

    // ----- Settings sections -----
    readonly property var settingsSections: [
        "Biblioteca",
        "Audio y EQ",
        "Reproducción",
        "Apariencia",
        "Letras",
        "Sincronización",
        "Integraciones",
        "Actualizaciones",
        "Acerca de"
    ]

    readonly property var defaultControls: ["shuffle", "previous", "next", "loop", "sleep", "eq", "queue", "volume"]
    readonly property var activeControls: (settings.controlsLayout && settings.controlsLayout.length > 0)
                                          ? settings.controlsLayout : defaultControls

    function hasControl(id) {
        return activeControls.indexOf(id) >= 0;
    }

    function setControlEnabled(id, enabled) {
        const next = activeControls.slice();
        const index = next.indexOf(id);
        if (enabled && index < 0) {
            next.push(id);
        } else if (!enabled && index >= 0) {
            next.splice(index, 1);
        }
        return setSetting("controlsLayout", next);
    }

    // ----- Greeting / dates -----
    property date homeClock: new Date()
    Timer {
        objectName: "homeClockTimer"
        interval: 60000
        repeat: true
        triggeredOnStart: true
        running: store.section === "home" && !store.searchOpen && !store.nowPlayingOpen
                 && Qt.application.state === Qt.ApplicationActive
        onTriggered: store.homeClock = new Date()
    }
    readonly property string greeting: {
        const hour = homeClock.getHours();
        if (hour < 6) {
            return "Buenas noches";
        }
        if (hour < 12) {
            return "Buenos días";
        }
        if (hour < 20) {
            return "Buenas tardes";
        }
        return "Buenas noches";
    }
    readonly property string todayLabel: {
        const days = ["DOMINGO", "LUNES", "MARTES", "MIÉRCOLES", "JUEVES", "VIERNES", "SÁBADO"];
        const months = ["ENERO", "FEBRERO", "MARZO", "ABRIL", "MAYO", "JUNIO",
                        "JULIO", "AGOSTO", "SEPTIEMBRE", "OCTUBRE", "NOVIEMBRE", "DICIEMBRE"];
        const now = homeClock;
        return days[now.getDay()] + ", " + now.getDate() + " DE " + months[now.getMonth()];
    }
    readonly property string librarySummary: trackCount + (trackCount === 1 ? " canción" : " canciones")
                                            + "  /  " + albumCount + (albumCount === 1 ? " álbum" : " álbumes")
                                            + "  /  " + artistCount + (artistCount === 1 ? " artista" : " artistas")

    Timer {
        id: paletteTimer
        interval: 40
        onTriggered: store.loadCoverPalette()
    }

    // The aligner downloads on a background thread; poll its progress while a
    // model is being prepared or downloaded.
    Timer {
        id: localAlignPoll
        interval: 700
        repeat: true
        running: store.localAlignPreparing || store.localAlignBusy
        onTriggered: store.refreshLocalAlignStatus()
    }

    Timer {
        id: lyricsAutoLookup
        interval: 320
        repeat: false
        onTriggered: store.runAutomaticLyricsLookup()
    }

    Timer {
        id: lyricsPreviousTimer
        interval: 400
        repeat: false
        onTriggered: {
            if ((store.nowPlayingOpen || store.studioOpen) && store.currentTrack)
                store.refreshLyricsPreviousAvailability();
        }
    }

    Timer {
        id: pluginAuthPoll
        interval: 1800
        repeat: true
        running: false
        onTriggered: store.pollPluginAuth()
    }

    Connections {
        target: typeof core.compareLyrics === "function" ? core : null

        function onLyricComparisonReady(requestId, versions, error) {
            if (requestId !== store.lyricComparisonRequest) return;
            const current = store.currentTrack;
            if (!current || String(current.path || "") !== store.lyricComparisonPath
                || current.id !== store.lyricComparisonTrackId) return;
            const automatic = store.lyricComparisonAuto;
            const silent = store.lyricComparisonSilent;
            const fallback = store.lyricsLookupFallback;
            store.lyricsLookupFallback = null;
            store.lyricComparisonRequest = -1;
            store.lyricComparisonAuto = false;
            store.lyricComparisonSilent = false;
            store.lyricsBackgroundLookup = false;
            const list = Array.from(versions || []);
            store.lyricComparisonVersions = list;
            if (automatic) {
                store.lyricsLoading = false;
                store.lyricComparisonDetail = error || "";
                if ((error || !store.internetEnabled || store.settings.downloadLyricsOnline !== true)
                        && store.publishLyricsLookupFallback(fallback))
                    return;
                if (!store.internetEnabled || store.settings.downloadLyricsOnline !== true) return;
                if (error) {
                    store.lyricComparisonError = !store.internetEnabled
                        ? qsTr("El acceso a Internet está apagado.")
                        : qsTr("No se pudo consultar LRCLIB. Puedes volver a intentar.");
                    if (!silent && !String(store.lyricsData?.text || "").trim())
                        store.lyricsError = store.lyricComparisonError;
                    if (!silent && store.pluginLyricsTrack && store.pluginLyricsSupported
                        && store.pluginLyricRequestId <= 0
                        && !store.savedRemoteLyrics(store.lyricComparisonPath)?.text
                        && !store.pluginLyricsCache[store.lyricComparisonPath]?.text)
                        store.requestProviderLyrics(!silent);
                    return;
                }
                const identity = store.lyricsLookupIdentity(current);
                if (identity) store.cacheLyricsLookup(identity, list);
                const best = store.bestLyricVersion(list);
                if (fallback && store.lyricsScore(best?.lyrics) <= store.lyricsScore(fallback)
                        && store.publishLyricsLookupFallback(fallback))
                    return;
                if (best) {
                    if (store.pluginLyricsTrack
                            && !store.savedRemoteLyrics(store.lyricComparisonPath)?.text
                            && !store.pluginLyricsCache[store.lyricComparisonPath]?.text
                            && store.pluginLyricRequestId > 0) {
                        store.pendingRemoteLyricVersion = best;
                        store.lyricsLoading = !String(store.lyricsData?.text || "").trim();
                        return;
                    }
                    if (!store.applyAutomaticLyricVersion(best, silent)
                            && !store.publishLyricsLookupFallback(fallback) && !silent)
                        store.showToast(store.hasSyncedLyrics
                            ? qsTr("La letra ya está sincronizada.")
                            : qsTr("No hay una versión mejor para esta canción."));
                    return;
                }
                if (String(store.lyricsData?.text || "").trim()) {
                    if (!silent) store.showToast(qsTr("No se encontró una letra sincronizada mejor."));
                    return;
                }
                if (store.pluginLyricsTrack) {
                    const saved = store.savedRemoteLyrics(store.lyricComparisonPath);
                    if (saved?.text) {
                        store.displayRemoteLyrics(saved, store.lyricComparisonPath);
                        store.refreshLyricsPreviousAvailability();
                    } else if (!silent && store.pluginLyricsSupported
                               && store.pluginLyricRequestId <= 0
                               && !store.pluginLyricsCache[store.lyricComparisonPath]?.text) {
                        store.requestProviderLyrics(!silent);
                    } else if (!silent) {
                        store.lyricsError = qsTr("No se encontró una letra para esta canción.");
                    }
                } else if (!store.lyricsData?.text) {
                    if (!silent) store.lyricsError = qsTr("No se encontró una letra para esta canción.");
                }
                return;
            }
            store.lyricsLoading = false;
            if (!store.lyricComparisonOpen) return;
            // Keep diagnostics available, but lead with a recovery that doesn't imply
            // the user's file was changed (this request never writes lyrics).
            store.lyricComparisonDetail = error || "";
            store.lyricComparisonError = error
                ? (!store.internetEnabled ? qsTr("El acceso a Internet está apagado.")
                   : qsTr("No se pudo consultar LRCLIB. Tu letra no cambió. Puedes volver a intentar."))
                : "";
        }
    }

    Connections {
        target: core

        function onSettingsChanged() {
            // Switching to cover color must work on the song already playing.
            if (store.settings.followAlbumCoverColor && store.currentTrack?.artworkId)
                store.loadCoverPalette();
            else store.applyTheme();
            if (store.settings.onboardingVersion >= 1) {
                store.onboardingOpen = false;
            }
            if (store.localAlignStatusVisible) store.refreshLocalAlignStatus();
        }

        function onSystemDarkChanged() {
            store.applyTheme();
        }

        function onLyricsResponse(requestId, trackId, kind, lyrics, error) {
            if (kind === "align") {
                const found = store.alignmentJobForRequest(requestId);
                if (!found || found.job.state !== "running") {
                    return;
                }
                const key = found.key;
                const job = found.job;
                const jobTrackId = store.alignmentTrackId(key);
                const proposal = store.studioProposals[requestId];
                store.setLyricsAlignment(key, requestId, proposal?.discarded ? "idle" : error ? "failed" : "succeeded",
                                         proposal?.discarded ? "" : error, job.path || "");
                if (proposal) {
                    const jobs = Object.assign({}, store.studioProposals);
                    delete jobs[requestId];
                    store.studioProposals = jobs;
                    if (!error && !proposal.discarded && store.currentLyricsKey === key) {
                        store.stagedLyricVersion = {
                            trackId: jobTrackId,
                            path: job.path || "",
                            lines: lyrics.lines,
                            estimated: true
                        };
                        store.studioOpen = true;
                    }
                } else if (!error) {
                    if (jobTrackId === 0 && job.path) {
                        store.setRemoteLyricsCache(job.path, lyrics);
                        if (store.currentTrack?.path === job.path) store.displayRemoteLyrics(lyrics);
                    } else {
                        store.cacheLyricsResult(jobTrackId, lyrics);
                    }
                    store.refreshLyricsPreviousAvailability();
                }
                return;
            }

            const fetch = store.lyricsFetches[trackId];
            if (!fetch || fetch.requestId !== requestId) {
                return;
            }
            store.forgetLyricsFetch(trackId);
            if (store.currentId === trackId) {
                store.lyricsLoading = false;
                store.lyricsError = error;
            }
            if (!error) {
                if (!fetch.force && store.currentId === trackId && lyrics?.source === "embedded"
                        && store.deferPlainLyrics(lyrics))
                    return;
                store.cacheLyricsResult(trackId, lyrics);
                store.refreshLyricsPreviousAvailability();
                // Only the explicit online menu action opts into the legacy
                // search-then-align workflow, never background lyric loads.
                if (fetch.alignAfterSearch && store.currentId === trackId) {
                    if (!lyrics.text || !lyrics.text.trim()) {
                        store.lyricsError = qsTr("LRCLIB no tiene una letra para esta canción.");
                    } else if (!lyrics.hasWordTiming && (store.settings.localSyncPlan || "lite") !== "lite") {
                        store.requestAlignment();
                    }
                }
                if (store.currentId === trackId) store.scheduleAutomaticLyricsLookup();
            }
        }

        function onLyricsSaved(trackId, savedPath) {
            // A response queued before a manual save must not replace that edit.
            store.forgetLyricsFetch(trackId)
            store.showToast(savedPath.length > 0
                            ? "Letra guardada en " + savedPath
                            : "Letra guardada en la biblioteca");
            if (store.currentId === trackId) {
                store.discardLyricsLookup();
                store.lyricsLoading = false
                store.lyricsError = ""
                const next = Object.assign({}, store.lyricsCache);
                delete next[trackId];
                store.lyricsCache = next;
                if (store.lyricsData.text) {
                    const refreshed = Object.assign({}, store.lyricsData);
                    refreshed.savedLrcPath = savedPath;
                    store.lyricsData = refreshed;
                }
                store.refreshLyricsPreviousAvailability();
            }
        }

        function onArtistInfoReady(artist, info) {
            const key = artist.trim().toLowerCase();
            const next = Object.assign({}, store.artistInfoCache);
            const useful = info?.musicbrainzId || info?.biography || info?.bio || info?.imagePath;
            if (useful) {
                if (store.artistInfoUnavailable === key) store.artistInfoUnavailable = "";
                delete next[key];
                next[key] = info;
                store.artistInfoCache = store.capCacheMap(next, 80);
            }
            if (store.internetEnabled && !store.usableArtistPortrait(key, info)) {
                // A usable profile is not proof that its portrait was available.
                const failed = Object.assign({}, store.artistPrefetchFailed);
                failed[key] = Date.now() + 30000;
                store.artistPrefetchFailed = failed;
                store.requestPluginArtistPhotoFallback(artist);
            }
            store.finishArtistPrefetch(artist);
            if (store.artistInfoLoading.toLowerCase() === key) {
                store.artistInfoLoading = "";
            }
        }

        function onArtistInfoFailed(artist, error) {
            const key = artist.trim().toLowerCase();
            const background = !!store.artistPrefetchPending[key];
            if (background) {
                const failed = Object.assign({}, store.artistPrefetchFailed);
                failed[key] = Date.now() + 30000;
                store.artistPrefetchFailed = failed;
            }
            if (store.internetEnabled) {
                store.requestPluginArtistPhotoFallback(artist);
            }
            store.finishArtistPrefetch(artist);
            // Biography is optional. A late failure may arrive after the listener
            // returned to the library, so keep the outcome in the artist pane.
            if (key && store.artistInfoLoading.toLowerCase() === key) {
                store.artistInfoUnavailable = key;
                store.artistInfoLoading = "";
            }
        }

        function onAutoEqSearchReady(models) {
            store.autoEqModels = models;
            store.autoEqSearching = false;
        }

        function onAutoEqSearchFailed(error) {
            store.autoEqSearching = false;
            store.showToast(error);
        }

        function onAutoEqProfileReady(profile) {
            store.autoEqProfile = profile;
            store.showToast("Perfil AutoEQ cargado: " + (profile.name || ""));
        }

        function onAutoEqProfileFailed(error) {
            store.showToast(error);
        }

        function onCoverPaletteReady(artworkPath, palette) {
            store.cachePalette(artworkPath, palette);
        }

        function onMoodInstallFinished(analysisJobId, error) {
            store.moodInstalling = false;
            if (error.length > 0) {
                store.showToast(error);
            } else {
                store.showToast("Mood CLAP instalado. Análisis de la biblioteca iniciado.");
            }
        }

        function onLocalAlignPrepareFinished(error) {
            store.localAlignPreparing = false;
            store.refreshLocalAlignStatus();
            if (error.length > 0) {
                store.localAlignActionError = error;
                store.showToast(error);
            } else {
                store.localAlignActionError = "";
                store.showToast("Motor de letras listo.");
            }
        }

        function onLocalAlignRemoveFinished(error) {
            store.localAlignRemoving = false;
            store.refreshLocalAlignStatus();
            if (error.length > 0) {
                store.localAlignActionError = error;
                store.showToast(error);
            } else {
                store.localAlignActionError = "";
                store.showToast("Modelos de letras locales eliminados.");
            }
        }

        function onUpdateReady(info) {
            store.updateInfo = info;
            if (!info.available && !store.silentUpdateCheck) {
                store.showToast("Ciacco está actualizado (" + info.currentVersion + ").");
            }
        }

        function onUpdateFailed(error) {
            if (!store.silentUpdateCheck) {
                store.showToast(error);
            }
        }

        function onMarketplacePluginsChanged() {
            // The first emission may be a cache preview, not the online result.
            if (typeof core.fetchMarketplaceMode !== "function") {
                store.marketplaceLoading = false;
                store.marketplaceError = "";
            }
        }

        function onMarketplaceFailed(error) {
            store.marketplaceLoading = false;
            store.marketplaceError = error;
            if (error.length > 0) {
                store.showToast(error);
            }
        }

        function onPluginInstalled(info) {
            store.pluginInstalling = false;
            store.pluginInstallingId = "";
            const pendingConnect = store.pluginConnectAfterInstallId;
            store.pluginConnectAfterInstallId = "";
            const label = info && info.manifest && info.manifest.name
                          ? info.manifest.name
                          : (info && info.id ? info.id : "");
            const connected = info?.enabled === true
                && info?.manifest?.service != null
                && info?.service?.state === "running";
            store.showToast((connected ? "Plugin instalado y conectado: " : "Plugin instalado: ") + label);
            if (info?.manifest?.id) {
                store.invalidatePluginLyrics(info.manifest.id);
                store.invalidatePluginAuth(info.manifest.id);
                Qt.callLater(store.syncPluginAuthChecks);
            }
            if (pendingConnect && info?.manifest?.id === pendingConnect
                    && !store.pluginServiceConnected(info)) {
                store.connectPlugin(pendingConnect);
                return;
            }
            if (info?.enabled && info?.manifest?.id && store.homeSources.some(p => p.id === info.manifest.id)) {
                store.setPluginHomeRecord(info.manifest.id, {
                    feed: { shelves: [], pluginId: info.manifest.id }, checked: false
                });
                store.refreshPluginHome(true);
            }
        }

        function onPluginInstallFailed(error) {
            store.pluginInstalling = false;
            store.pluginInstallingId = "";
            store.pluginConnectAfterInstallId = "";
            store.showToast(error);
        }

        function onPluginSearchReady(pluginId, result) {
            if (!store.pluginSearching || pluginId !== store.pluginSearchPluginId) return;
            store.pluginSearching = false;
            const items = result?.items ? Array.from(result.items) : [];
            store.pluginSearchResults = store.pluginSearchPage > 0
                                      ? store.pluginSearchResults.concat(items) : items;
            const after = result?.nextPage;
            store.pluginSearchNextPage = Number.isInteger(after) && after > store.pluginSearchPage
                                       ? after : null;
            store.pluginSearchError = "";
        }

        function onPluginSearchFailed(pluginId, error) {
            if (!store.pluginSearching || pluginId !== store.pluginSearchPluginId) return;
            store.pluginSearching = false;
            store.pluginSearchError = store.pluginConnectionMessage(pluginId, error);
        }

        function onPluginHomeReady(pluginId, result) {
            if (!store.homeSources.some(p => p.id === pluginId) || !store.pluginHomeFor(pluginId).loading) return;
            store.setPluginHomeRecord(pluginId, {
                loading: false, checked: true, error: "", feed: store.normalizePluginHome(result, pluginId)
            });
        }

        function onPluginHomeFailed(pluginId, error) {
            if (!store.homeSources.some(p => p.id === pluginId) || !store.pluginHomeFor(pluginId).loading) return;
            store.setPluginHomeRecord(pluginId, {
                loading: false, checked: true, error: store.pluginConnectionMessage(pluginId, error)
            });
        }

        function onPluginDetailReady(pluginId, kind, remoteId, result) {
            if (!store.pluginDetailLoading || pluginId !== store.pluginSearchPluginId
                    || store.pluginDetail?.requestKind !== kind
                    || store.pluginDetail?.remoteId !== remoteId) return;
            store.pluginDetailLoading = false;
            store.pluginDetailError = "";
            store.applyPluginDetail(kind, remoteId, result);
        }

        function onPluginDetailFailed(pluginId, kind, remoteId, error) {
            if (!store.pluginDetailLoading || pluginId !== store.pluginSearchPluginId
                    || store.pluginDetail?.requestKind !== kind
                    || store.pluginDetail?.remoteId !== remoteId) return;
            store.pluginDetailLoading = false;
            store.pluginDetailError = store.pluginConnectionMessage(pluginId, error);
            if (store.pluginDetail) {
                const next = Object.assign({}, store.pluginDetail);
                next.loading = false;
                store.pluginDetail = next;
            }
        }

        function onPluginDownloadFinished(result) {
            store.showToast(result && result.reusedExisting
                            ? "Ya descargado en tu biblioteca."
                            : "Pista descargada e indexada.");
        }

        function onPluginDownloadFailed(error) {
            store.showToast(error);
        }

        function onPluginImportFinished(kind, summary) {
            if (kind === "subscriptions") {
                const artistCount = summary && summary.artistCount ? summary.artistCount : 0;
                const localCount = summary && summary.matchedLocal ? summary.matchedLocal : 0;
                const remoteCount = summary && summary.remoteOnly ? summary.remoteOnly : 0;
                let message = "Suscripciones importadas (" + artistCount + " artistas, "
                    + localCount + " locales, " + remoteCount + " remotas).";
                if (summary && summary.incomplete)
                    message += " El plugin falló antes del final; se conservó lo importado.";
                store.showToast(message);
            } else if (kind === "likes") {
                const localCount = summary && summary.lovedLocal ? summary.lovedLocal : 0;
                const remoteCount = summary && summary.remoteOnly ? summary.remoteOnly : 0;
                let message = "Me gusta importados (" + localCount + " locales, " + remoteCount + " remotos).";
                if (summary && summary.incomplete)
                    message += " El plugin falló antes del final; se conservó lo importado.";
                store.showToast(message);
            } else {
                const name = summary && summary.playlistName ? summary.playlistName : "playlist";
                let message = "Playlist importada: " + name;
                if (summary && summary.incomplete)
                    message = "Playlist incompleta: " + name + " conservó "
                        + (summary.totalTracks || 0) + " pistas.";
                store.showToast(message);
            }
        }

        function onPluginImportFailed(kind, error) {
            store.showToast(error);
        }

        function onErrorOccurred(message) {
            if (message.length > 0) {
                store.showToast(message);
            }
        }
    }

    Connections {
        target: typeof core.searchPluginCatalog === "function" ? core : null

        function onPluginCatalogSearchFinished(request, pluginId, result, error) {
            if (store.handlePluginArtistPhotoReply(request, result, error)) return;
            store.acceptCatalogReply(request, pluginId, result, error);
        }
    }

    Connections {
        target: core
        ignoreUnknownSignals: true

        function onArtistSourceCatalogReady(artist, provider, generation, requestId, payload) {
            store.acceptArtistSourceCatalog(artist, provider, generation, requestId, payload);
        }
        function onLocalArtistSourceReady(requestId, name) {
            if (requestId !== store.pendingLocalArtistLookup) return;
            store.pendingLocalArtistLookup = -1;
            if (!name || store.nowPlayingOpen || !store.internetEnabled
                    || !store.artistSourceAllowed(store.pluginSearchPluginId)
                    || store.pluginDetail?.kind !== "artist"
                    || !store.artists.some(row => row.name === name)) return;
            store.pendingArtistTab = "artist";
            store.closePluginDetail();
            store.openArtist(name);
        }

        function onArtistPhotosWarmed(photos) {
            store.mergeCachedArtistPhotos(photos);
        }
    }

    Connections {
        target: typeof core.connectPlugin === "function" ? core : null

        function onPluginConnected(pluginId, info) {
            store.invalidateCatalogSource(pluginId);
            store.pluginConnecting = false;
            store.pluginConnectingId = "";
            const label = info?.manifest?.name || pluginId;
            store.showToast("Plugin conectado: " + label);
            store.invalidatePluginLyrics(pluginId);
            store.invalidatePluginAuth(pluginId);
            if (info?.enabled && store.homeSources.some(p => p.id === pluginId)) {
                store.setPluginHomeRecord(pluginId, {
                    feed: { shelves: [], pluginId: pluginId }, checked: false
                });
                store.refreshPluginHome(true, true, pluginId);
            }
            Qt.callLater(function () { store.checkPluginAuth(pluginId, true); });
            Qt.callLater(store.drainServiceResume);
        }

        function onPluginConnectionFailed(pluginId, error) {
            store.pluginConnecting = false;
            store.pluginConnectingId = "";
            store.showToast(error);
            Qt.callLater(store.drainServiceResume);
        }
    }

    Connections {
        target: typeof core.disconnectPlugin === "function" ? core : null

        function onPluginDisconnected(pluginId, info) {
            store.invalidateCatalogSource(pluginId);
            store.pluginConnecting = false;
            store.pluginConnectingId = "";
            const label = info?.manifest?.name || pluginId;
            store.showToast("Plugin detenido: " + label);
            store.invalidatePluginLyrics(pluginId);
            store.invalidatePluginAuth(pluginId);
        }
    }

    Connections {
        target: typeof core.setPluginConfig === "function" ? core : null

        function onPluginConfigSaved(pluginId, info) {
            store.invalidateCatalogSource(pluginId);
            const changed = store.pluginConfigHadChanges;
            store.pluginConfigSaving = false;
            store.pluginConfigSavingId = "";
            store.pluginConfigHadChanges = false;
            store.showToast("Configuración del plugin guardada.");
            store.invalidatePluginLyrics(pluginId);
            if (changed) store.invalidatePluginAuth(pluginId);
            Qt.callLater(store.syncPluginAuthChecks);
            if (changed && info?.enabled && store.homeSources.some(p => p.id === pluginId)) {
                store.setPluginHomeRecord(pluginId, {
                    feed: { shelves: [], pluginId: pluginId }, checked: false
                });
                store.refreshPluginHome(true, true, pluginId);
            }
        }

        function onPluginConfigFailed(pluginId, error) {
            store.pluginConfigSaving = false;
            store.pluginConfigSavingId = "";
            store.pluginConfigHadChanges = false;
            store.showToast(error);
        }
    }

    Connections {
        target: typeof core.downloadPluginAlbum === "function" ? core : null

        function onPluginDownloadAlbumFinished(pluginId, remoteId, result) {
            const key = store.albumDownloadKey(pluginId, remoteId);
            const next = Object.assign({}, store.albumDownloads);
            const saved = Number(result?.downloaded || 0) + Number(result?.reused || 0);
            const failed = Number(result?.failed || 0);
            const cancelled = result?.cancelled === true;
            next[key] = {
                state: cancelled ? "idle" : (failed > 0 && saved === 0 ? "failed" : "done"),
                title: String(result?.albumTitle || ""),
                message: ""
            };
            store.albumDownloads = next;
            if (cancelled) {
                store.showToast(qsTr("Guardado del álbum cancelado."));
                return;
            }
            let message = Number(result?.downloaded || 0) === 0 && Number(result?.reused || 0) === 1
                ? qsTr("El álbum ya estaba guardado.")
                : qsTr("Álbum guardado: %1 pistas disponibles sin conexión.").arg(saved);
            if (failed > 0)
                message += " " + qsTr("%1 no se pudieron guardar.").arg(failed);
            store.showToast(message);
        }

        function onPluginDownloadAlbumFailed(pluginId, remoteId, error) {
            const key = store.albumDownloadKey(pluginId, remoteId);
            const next = Object.assign({}, store.albumDownloads);
            next[key] = { state: "failed", title: "", message: error || "" };
            store.albumDownloads = next;
            store.showToast(error);
        }
    }

    Connections {
        target: typeof core.checkPluginHealth === "function" ? core : null

        function onPluginHealthReady(pluginId, status) {
            if (!store.homeSources.some(p => p.id === pluginId)
                    || store.pluginHomeFor(pluginId).health !== "checking") return;
            store.setPluginHomeRecord(pluginId, { health: status === "ok" || status === "degraded" ? status : "unavailable" });
        }
    }

    Connections {
        target: typeof core.requestPluginAuthStatus === "function" ? core : null

        function onPluginAuthReady(requestId, pluginId, status) {
            if (store.pluginAuthPending[pluginId] !== requestId) return;
            store.acceptPluginAuth(pluginId, status || {});
        }

        function onPluginAuthFailed(requestId, pluginId, error) {
            if (store.pluginAuthPending[pluginId] !== requestId) return;
            store.acceptPluginAuthFailure(pluginId, error || "");
        }
    }

    Connections {
        target: store.pluginAccountBridgeAvailable ? core : null

        function onPluginUserLibraryReady(requestId, pluginId, kind, page, result, error) {
            if (!requestId || store.pluginAccountAccess(pluginId, kind) !== "ready") return;
            store.pluginAccountCollectionReceived(requestId, pluginId, kind, Number(page), result, error);
        }
    }

    Connections {
        target: typeof core.playPluginTracks === "function" ? core : null

        function onPluginPlayFinished(pluginId, error, result) {
            const pending = store.pendingPluginPlayback;
            if (!pending || pending.pluginId !== pluginId) return;
            store.pendingPluginPlayback = null;
            if (error) {
                store.failedPluginPlayback = Object.assign({}, pending, { message: error });
            } else if (result?.covers) {
                store.currentPluginCovers = Object.assign({}, store.currentPluginCovers || {}, result.covers);
            }
        }

        function onPluginPlayPendingChanged() {
            if (!core.pluginPlayPending || store.pluginNextPending || store.pluginPreviousPending)
                store.pendingPluginPlayback = null;
        }

        function onPluginQueuePlaybackWarning(entryId, pluginId, title, skipped) {
            const row = Array.from(store.queue || []).find(item => item.entryId === entryId);
            if (row && !pluginId && !store.pluginReferenceForPath(row.path)) {
                store.showToast(skipped
                    ? qsTr("No se pudo leer «%1». Se pasó a la siguiente canción.").arg(title)
                    : qsTr("No se pudo leer «%1». Comprueba el archivo.").arg(title));
                return;
            }
            const ref = store.pluginReferenceForPath(row?.path);
            if (!row || !ref || ref.pluginId !== pluginId) return;
            const message = skipped
                ? qsTr("No se pudo reproducir «%1». Se pasó a la siguiente pista local.").arg(title)
                : qsTr("El plugin no pudo reproducir «%1». Puedes reintentar o elegir otra pista.").arg(title);
            store.failedPluginPlayback = { pluginId: pluginId, entryId: entryId,
                                             remoteId: ref.remoteId, title: title, message: message };
            store.showToast(message);
        }
    }

    Connections {
        target: typeof core.downloadPluginTrack === "function" ? core : null
        ignoreUnknownSignals: true
        function onPluginTrackDownloadSettled(requestId, pluginId, remoteId, ok) {
            const key = store.pluginTrackDownloadKey(pluginId, remoteId);
            if (store.trackDownloads[key]?.requestId === requestId)
                store.setTrackDownloadState(key, ok ? "" : "failed");
        }
    }

    Connections {
        target: typeof core.requestPluginLyrics === "function" ? core : null

        function onPluginLyricsReady(requestId, trackPath, result, error) {
            if (requestId !== store.pluginLyricRequestId || trackPath !== store.pluginLyricPath
                    || trackPath !== store.currentTrack?.path || !store.pluginLyricsSupported) return;
            const force = store.pluginLyricRequestForce;
            store.forgetPluginLyricsRequest();
            if (error) {
                const saved = store.savedRemoteLyrics(trackPath);
                const pending = store.pendingRemoteLyricVersion;
                store.pendingRemoteLyricVersion = null;
                if (saved?.text) store.displayRemoteLyrics(saved);
                if (pending && store.internetEnabled && store.settings.downloadLyricsOnline === true)
                    store.applyAutomaticLyricVersion(pending, true);
                else if (!saved?.text) store.lyricsError = error;
                store.refreshLyricsPreviousAvailability();
                store.scheduleAutomaticLyricsLookup();
                return;
            }
            const lyric = { source: "plugin", text: result?.text || "", footer: result?.footer || "",
                            isSynced: result?.isSynced === true, lines: Array.from(result?.lines || []),
                            hasWordTiming: result?.hasWordTiming === true, createdLyrics: false };
            const cache = Object.assign({}, store.pluginLyricsCache);
            delete cache[trackPath];
            cache[trackPath] = lyric;
            const paths = Object.keys(cache);
            for (let i = 0; i < paths.length - 24; ++i) delete cache[paths[i]];
            store.pluginLyricsCache = cache;
            const saved = store.savedRemoteLyrics(trackPath);
            const pending = store.pendingRemoteLyricVersion;
            store.pendingRemoteLyricVersion = null;
            if (force && !saved?.text) store.lyricsAutoLookupSuppressed = true;
            if (saved?.text && !force) {
                store.displayRemoteLyrics(saved);
            } else if (pending && store.internetEnabled && store.settings.downloadLyricsOnline === true
                       && store.lyricsScore(pending.lyrics) > store.lyricsScore(lyric)
                       && store.applyAutomaticLyricVersion(pending, true)) {
                // The provider baseline is saved for Restore, not shown en route.
            } else if (!force && store.deferPlainLyrics(lyric)) {
                return;
            } else {
                store.displayRemoteLyrics(lyric);
            }
            store.refreshLyricsPreviousAvailability();
            store.scheduleAutomaticLyricsLookup();
        }
    }

    Connections {
        target: typeof core.fetchMarketplaceMode === "function" ? core : null

        function onMarketplaceCatalogueFinished(error) {
            store.marketplaceLoading = false;
            store.marketplaceError = error || "";
        }
    }

    Component.onCompleted: {
        applyTheme();
        onboardingOpen = settings.onboardingVersion === undefined || settings.onboardingVersion < 1;
        if (currentTrack) {
            loadCoverPalette();
        }
        if (settings.autoCheckUpdates !== false) {
            checkForUpdates(true);
        }
        loadBundledCatalog();
        Qt.callLater(reconcilePluginHomeSource);
        Qt.callLater(resumeEnabledServices);
    }

    onIsReadyChanged: if (isReady) {
        loadBundledCatalog();
        if (typeof core.cachedArtistPhotos === "function") {
            mergeCachedArtistPhotos(core.cachedArtistPhotos());
            pluginArtistPhotosHydrated = true;
        }
        Qt.callLater(reconcilePluginHomeSource);
        Qt.callLater(resumeEnabledServices);
        Qt.callLater(syncPluginAuthChecks);
    }
    onPluginsChanged: if (isReady) {
        // Forget retired instances before a queued callback can repopulate them.
        prunePluginAuthChecks();
        Qt.callLater(resumeEnabledServices);
        Qt.callLater(syncPluginAuthChecks);
    }

    onPlaybackInteractionKeyChanged: {
        lyricsAutoLookup.stop();
        lyricsBackgroundLookup = false;
        lyricsAutoLookupSuppressed = false;
        pendingRemoteLyricVersion = null;
        lyricsLookupFallback = null;
        lyricComparisonOpen = false;
        lyricComparisonAuto = false;
        lyricComparisonSilent = false;
        lyricComparisonRequest = -1;
        stagedLyricVersion = null;
    }

    onCurrentTrackChanged: {
        lyricsAutoLookup.stop();
        lyricsBackgroundLookup = false;
        lyricsAutoLookupSuppressed = false;
        pendingRemoteLyricVersion = null;
        lyricsLookupFallback = null;
        applyTheme();
        if (settings.followAlbumCoverColor && currentTrack?.artworkId)
            paletteTimer.restart();
        else
            paletteTimer.stop();
        lyricComparisonOpen = false;
        lyricComparisonAuto = false;
        lyricComparisonSilent = false;
        lyricComparisonRequest = -1;
        if (pluginLyricPath && currentTrack?.path !== pluginLyricPath) {
            forgetPluginLyricsRequest();
            pluginLyricPath = "";
            lyricsData = ({});
            lyricsTrackId = -1;
            lyricsError = "";
        }
        lyricsLoading = false;
        if (nowPlayingOpen || studioOpen) {
            ensureLyrics(false);
            scheduleLyricsPreviousAvailabilityRefresh();
        } else {
            lyricsPreviousTimer.stop();
            lyricsPreviousAvailable = false;
            if (pluginWithoutLyrics(currentTrack)) {
                forgetPluginLyricsRequest();
                lyricsData = ({});
                lyricsTrackId = -1;
                lyricsError = "";
            }
        }
        scheduleAutomaticLyricsLookup();
    }

    onNowPlayingOpenChanged: {
        if (nowPlayingOpen && currentTrack) {
            ensureLyrics(false);
            refreshLyricsPreviousAvailability();
            scheduleAutomaticLyricsLookup();
        } else if (!studioOpen) {
            lyricsAutoLookup.stop();
            lyricsPreviousTimer.stop();
        }
    }

    onStudioOpenChanged: {
        if (studioOpen && currentTrack)
            refreshLyricsPreviousAvailability();
        else if (!nowPlayingOpen)
            lyricsPreviousTimer.stop();
    }

    onLyricsDataChanged: scheduleAutomaticLyricsLookup()

    // ----- Navigation -----
    function go(target) {
        if (section !== target) {
            previousSection = section;
            section = target;
        }
        if (searchOpen) searchOpen = false;
        if (nowPlayingOpen) nowPlayingOpen = false;
        if (similarOpen) similarOpen = false;
    }

    function openPluginSource(pluginId, searchOnly = false) {
        if (!internetEnabled) return false;
        const hasSearch = searchSources.some(p => p.id === pluginId);
        const hasHome = !searchOnly && homeSources.some(p => p.id === pluginId);
        if (!hasSearch && !hasHome) return false;
        searchQuery = "";
        clearSourceResults();
        if (hasHome) selectPluginHomeSource(pluginId);
        if (!hasSearch) {
            go("home");
            return true;
        }
        openSearch();
        pluginSearchPluginId = pluginId;
        return true;
    }

    function openSearch() {
        if (!searchOpen) {
            previousSection = section;
        }
        searchOpen = true;
        section = "search";
    }

    function closeSearch() {
        searchOpen = false;
        searchQuery = "";
        section = previousSection;
    }

    signal lyricsTabRequested()

    function openNowPlayingLyrics() {
        openNowPlaying();
        if (nowPlayingOpen) lyricsTabRequested();
    }

    function openNowPlaying() {
        if (!currentTrack) {
            showToast("Reproduce una pista para verla en reproducción.");
            return;
        }
        nowPlayingOpen = true;
        queueOpen = false;
        eqOpen = false;
        studioOpen = false;
        ensureLyrics(false);
        scheduleAutomaticLyricsLookup();
    }

    function openSettings(tab) {
        settingsTab = tab === undefined ? 3 : tab;
        section = "settings";
        searchOpen = false;
        nowPlayingOpen = false;
    }

    function toggleSettings() {
        if (section === "settings") go(lastCollectionSection);
        else openSettings();
    }

    function closeOverlays() {
        similarOpen = false;
        if (studioOpen) {
            studioOpen = false;
        } else if (eqOpen) {
            eqOpen = false;
        } else if (queueOpen) {
            queueOpen = false;
        } else if (nowPlayingOpen) {
            nowPlayingOpen = false;
        }
    }

    function openAlbum(key) {
        selectedAlbumKey = key;
        section = "library";
        libraryTab = "albums";
        nowPlayingOpen = false;
        searchOpen = false;
    }

    property string pendingArtistTab: ""
    property int pendingLocalArtistLookup: -1
    property var nextArtistRoute: null
    onPendingLocalArtistLookupChanged: {
        if (pendingLocalArtistLookup < 0 && typeof core.cancelArtistRoute === "function")
            core.cancelArtistRoute();
    }

    // Accent/punctuation-insensitive match against local library artists
    // (e.g. "Mérida" -> "Merida", "Absa G." -> "Absa G").
    function findLocalArtistMatch(name) {
        const raw = String(name || "").trim();
        if (!raw) return "";
        const exact = raw.toLowerCase();
        const hitExact = (artists || []).find(a => String(a.name || "").trim().toLowerCase() === exact);
        if (hitExact) return hitExact.name;
        const target = artistPhotoKey(raw);
        if (!target) return "";
        const hitFolded = (artists || []).find(a => artistPhotoKey(a.name) === target);
        return hitFolded ? hitFolded.name : "";
    }

    // A typed remote ID may open a local profile only with evidence. If
    // no live proof exists, the caller opens the provider detail normally.
    function openUnifiedArtist(name, pluginId, remoteId, artworkUrl, openCatalogTab) {
        if (!remoteId || !artistSourceAllowed(pluginId)) return false;
        const record = artistSourceCatalogs["@" + pluginId];
        if (!record || record.remoteArtistId !== remoteId || !artistSourceName) {
            // Only the immediately following normal artist navigation may redirect.
            // An explicit “Ver todo” on a provider must keep its independent detail.
            const hint = {provider:pluginId, remote:remoteId};
            nextArtistRoute = hint;
            Qt.callLater(() => { if (store && store.nextArtistRoute === hint) store.nextArtistRoute = null; });
            return false;
        }
        pendingArtistTab = openCatalogTab === true ? "artist" : "library";
        openArtist(artistSourceName);
        return true;
    }

    function openArtist(name) {
        selectedArtist = name;
        section = "artists";
        nowPlayingOpen = false;
        searchOpen = false;
    }

    function openGenre(name) {
        selectedGenre = name;
        section = "genres";
        nowPlayingOpen = false;
        searchOpen = false;
    }

    function selectPlaylist(item) {
        selectedPlaylistPath = item.id !== undefined ? item.id : item.path;
        selectedPlaylistName = item.name;
        playlistTracks = core.playlistEntries(selectedPlaylistPath);
    }

    function openPlaylist(item) {
        selectPlaylist(item);
        libraryTab = "playlists";
        section = "library";
        nowPlayingOpen = false;
        searchOpen = false;
    }

    function setLibraryTab(tab) {
        if (selectedFolderPath !== "") selectedFolderPath = "";
        if (libraryTab !== tab) libraryTab = tab;
        if (selectedAlbumKey !== "") selectedAlbumKey = "";
        if (selectedPlaylistPath !== "") selectedPlaylistPath = "";
        if (selectedPlaylistName !== "") selectedPlaylistName = "";
        if (playlistTracks.length > 0) playlistTracks = [];
        if (section !== "library") section = "library";
        if (nowPlayingOpen) nowPlayingOpen = false;
        if (searchOpen) searchOpen = false;
    }

    // ----- Playback commands -----
    function playTrack(track) {
        if (!track) {
            return;
        }
        if (!(track.id > 0) || typeof core.playLocalStation !== "function") {
            core.playTracks([track.id], 0);
            return;
        }
        core.playLocalStation(track.id, localStationCandidates(track));
    }

    function localStationCandidates(track) {
        // Build a small, local-only pool from the existing library snapshot.
        // Exact credits first, then neutral library fallback. No audio model
        // or plugin lookup is triggered by this row action.
        const normalizeCredit = name => String(name).trim().toLowerCase();
        const names = new Set((track.artists || []).map(normalizeCredit));
        names.delete("");
        const excludedPaths = new Set(localRecommendationExclusions.tracks || []);
        const excludedCredits = new Set(localRecommendationExclusions.artists || []);
        // Filter before taking the first 15 so an excluded favorite artist
        // cannot starve the pool while other playable music exists.
        const pools = [[], [], [], []];
        const limit = 15;
        for (const item of tracks) {
            if (!(item.id > 0) || item.id === track.id || !item.path
                    || String(item.path).includes("://") || excludedPaths.has(item.path)) continue;
            const credits = (item.artists || []).map(normalizeCredit);
            if (credits.some(name => excludedCredits.has(name))) continue;
            const pool = pools[(credits.some(name => names.has(name)) ? 0 : 2) + (item.love > 0 ? 0 : 1)];
            if (pool.length < limit) pool.push(item.id);
            if (pools[0].length === limit) break;
        }
        return pools[0].concat(pools[1], pools[2], pools[3]).slice(0, limit);
    }

    function playLocalRow(list, index) {
        const track = list?.[index];
        if (list?.length === 1 && track?.id > 0) {
            playTrack(track);
        } else if (track?.id > 0 && list.length <= 4000
                   && typeof core.playLocalContext === "function"
                   && list.every(row => row?.id > 0 && !String(row.path || "").includes("://"))) {
            core.playLocalContext(list.map(row => row.id), index, localStationCandidates(track));
        } else {
            playTracksList(list, index);
        }
    }

    function playTracksList(list, startIndex) {
        if (!list || list.length === 0) {
            showToast("No hay pistas que reproducir.");
            return;
        }
        const ids = list.map(function (track) { return track.id; });
        core.playTracks(ids, startIndex || 0);
    }

    function playAlbum(album) {
        if (!album) {
            return;
        }
        const list = albumTracks(album.albumKey);
        if (list.length > 0) {
            playTracksList(list, 0);
        }
    }

    function playArtist(name) {
        const list = artistTracks(name);
        if (list.length > 0) {
            playTracksList(list, 0);
        }
    }

    function playGenre(name) {
        const list = genreTracks(name);
        if (list.length > 0) {
            playTracksList(list, 0);
        }
    }

    function playPlaylistTracks(list) {
        playTracksList(list, 0);
    }

    function playSelectedPlaylist() {
        if (playlistTracks.length > 0) {
            playTracksList(playlistTracks, 0);
        }
    }

    function playPlaylistPath(path) {
        const entries = core.playlistEntries(path);
        if (entries.length === 0) {
            showToast("La lista está vacía.");
            return;
        }
        const first = entries.findIndex(playlistTrackPlayable);
        if (first >= 0) playPlaylistEntries(entries, first, false);
        else showToast(qsTr("No hay canciones disponibles para reproducir."));
    }

    function togglePlay() {
        core.command({ kind: "toggle" });
    }

    function pause() {
        core.command({ kind: "pause" });
    }

    function resume() {
        core.command({ kind: "resume" });
    }

    function next() {
        if (pluginNextPending) return cancelRemoteNext();
        return core.command({ kind: "next" });
    }

    function cancelRemoteNext() {
        return pluginNextPending && core.cancelPluginPlay();
    }

    function previous() {
        core.command({ kind: "previous" });
    }

    property int seekRevision: 0

    function seekFraction(fraction) {
        return seekTo(Math.max(0, Math.min(1, fraction)) * durationMs);
    }

    function seekTo(ms) {
        const moved = core.command({ kind: "seek", position_ms: Math.max(0, Math.round(ms)) });
        // CoreBridge refreshes progress before acknowledging; use decoded
        // position, not the requested timestamp (some codecs seek by frame).
        if (moved === true) ++seekRevision;
        return moved;
    }

    property real lastNonZeroVolume: 0.75

    function setVolume(value) {
        const clamped = Math.max(0, Math.min(1, value));
        // Remember even very low levels so unmuting restores the slider
        // value used just before it reached zero.
        if (clamped > 0) lastNonZeroVolume = clamped;
        else if (player.volume > 0) lastNonZeroVolume = player.volume;
        core.command({ kind: "set_volume", volume: clamped });
    }

    function toggleMute() {
        const current = player.volume !== undefined ? player.volume : 0.75;
        const restore = lastNonZeroVolume > 0 ? lastNonZeroVolume : 0.75;
        setVolume(current > 0 ? 0 : restore);
    }

    readonly property var nextUpTrack: {
        if (currentQueueIndex < 0 || queue.length === 0) {
            return null;
        }
        if (loopMode === "one") {
            return queue[currentQueueIndex] || null;
        }
        const nextIdx = currentQueueIndex + 1;
        if (nextIdx < queue.length) {
            return queue[nextIdx];
        }
        return loopMode === "all" ? queue[0] : null;
    }

    // Core keeps the normal volume and swaps to the ambient one while active;
    // set_volume above always edits whichever volume is currently in use.
    function setAmbientMode(enabled) {
        return core.patchSettings({ ambientMode: enabled === true });
    }

    function setAmbientVolume(value) {
        return core.patchSettings({ ambientVolume: Math.max(0, Math.min(1, value)) });
    }

    function setCrossfade(seconds) {
        if (!Number.isFinite(seconds)) return false;
        // Settings expose seconds; the narrow patch accepts milliseconds.
        const whole = Math.max(0, Math.min(10, Math.round(seconds)));
        return core.patchSettings({ crossfadeMs: whole * 1000 });
    }

    function toggleShuffle() {
        core.command({ kind: "set_shuffle", enabled: !shuffle });
    }

    function cycleLoop() {
        const nextMode = loopMode === "off" ? "all" : (loopMode === "all" ? "one" : "off");
        core.command({ kind: "set_loop", mode: nextMode });
    }

    function sleepOff() {
        core.command({ kind: "set_sleep_timer", mode: { kind: "off" } });
    }

    function sleepEndOfTrack() {
        core.command({ kind: "set_sleep_timer", mode: { kind: "end_of_track" } });
    }

    function sleepMinutes(minutes) {
        core.command({ kind: "set_sleep_timer", mode: { kind: "minutes", minutes: minutes } });
    }

    function shuffleAll() {
        shuffleTracksList(tracks);
    }

    function shuffleTracksList(context) {
        if (!context || context.length === 0) return;
        const list = context.slice();
        for (let i = list.length - 1; i > 0; --i) {
            const j = Math.floor(Math.random() * (i + 1));
            const temp = list[i];
            list[i] = list[j];
            list[j] = temp;
        }
        playTracksList(list, 0);
        if (!shuffle) {
            core.command({ kind: "set_shuffle", enabled: true });
        }
    }

    function enqueueTrack(track) {
        if (!track) return false;
        const row = unifiedQueueRowFor(track);
        const remote = !!row && row.local === false;
        if (row && typeof core.enqueueUnified === "function") {
            const added = core.enqueueUnified([row]);
            if (added) showToast("Añadida a la cola: " + (track.title || row.title || ""));
            return added;
        }
        if (!remote && track.id > 0) {
            core.enqueueTracks([track.id]);
            showToast("Añadida a la cola: " + track.title);
            return true;
        }
        return false;
    }

    function toggleLove(track) {
        if (!(track?.id > 0)) return;
        core.setLove(track.id, !(track.love > 0));
    }

    function setTrackRating(track, stars) {
        if (!(track?.id > 0)) return;
        core.setRating(track.id, stars * 2);
    }

    function trackEqOverride(trackId) {
        if (!trackId || trackId < 0) {
            return null;
        }
        const info = core.trackEqOverride(trackId);
        return info && info.eq ? info.eq : null;
    }

    function saveTrackEqOverride(trackId, eq) {
        if (!trackId || trackId < 0 || !eq) {
            return false;
        }
        const saved = core.saveTrackEqOverride(trackId, eq);
        showToast(saved ? "Override de EQ guardado para esta pista." : "No se pudo guardar el override.");
        return saved;
    }

    function deleteTrackEqOverride(trackId) {
        if (!trackId || trackId < 0) {
            return false;
        }
        const removed = core.deleteTrackEqOverride(trackId);
        showToast(removed ? "Override de EQ eliminado." : "No se pudo eliminar el override.");
        return removed;
    }

    function queueRemove(index) {
        core.queueRemove(index);
    }

    function playQueueIndex(index) {
        if (index < 0 || index >= queue.length) return false;
        const row = queue[index];
        const ref = pluginReferenceForPath(row?.path);
        if (ref && typeof core.playPluginQueueIndex === "function") {
            if (!row.entryId) return false;
            return startPluginPlayback({ pluginId: ref.pluginId, remoteId: ref.remoteId,
                                         title: row.title, entryId: row.entryId });
        }
        return core.playQueueIndex(index);
    }

    function queueMove(from, to) {
        core.queueMove(from, to);
    }

    function queueClear() {
        core.queueClear();
    }

    function queueClearExceptCurrent() {
        return core.queueClearExceptCurrent();
    }

    function saveQueueAsPlaylist(name) {
        if (!queue.length) return "";
        let label = (name || "").trim();
        if (!label) {
            const locale = Qt.locale();
            const date = locale.dateFormat(Locale.ShortFormat);
            const format = date.indexOf("M") < date.indexOf("d") ? "MMM d" : "d MMM";
            label = "Queue " + new Date().toLocaleDateString(locale, format);
        }
        // Keep the live queue and current collection untouched. The backend
        // snapshots paths once, including unindexed files with trackId 0.
        const saved = core.saveQueuePlaylist(label);
        if (!saved?.id) return "";
        showToast(qsTr("Guardada «%1» (%2 canciones)").arg(saved.name).arg(saved.trackPaths.length));
        return saved.id;
    }

    // ----- Jobs -----
    function latestJob(kind) {
        // JobManager.list() returns newest first, including completed jobs.
        for (let i = 0; i < jobs.length; ++i) {
            if (jobs[i].kind === kind) {
                return jobs[i];
            }
        }
        return null;
    }

    function isActive(job) {
        return job !== null && (job.state === "queued" || job.state === "running");
    }

    function jobPercent(job) {
        return job ? Math.max(0, Math.min(1, job.progress || 0)) * 100 : 0;
    }

    function jobStateLabel(job) {
        if (!job) {
            return "";
        }
        switch (job.state) {
        case "queued": return "En cola";
        case "running": return "En curso";
        case "done": return "Completado";
        case "failed": return "Error";
        case "cancelled": return "Cancelado";
        default: return job.state;
        }
    }

    function cancelJob(job) {
        if (job) {
            core.cancelJob(job.id);
        }
    }

    function scanLibrary(full) {
        if (scanning) return false;
        if (folders.length === 0) {
            requestMusicFolder();
            return false;
        }
        folderError = "";
        scanStartFailed = !core.scanLibrary(full === undefined ? true : full);
        if (scanStartFailed) {
            folderError = qsTr("No se pudo iniciar el escaneo. Vuelve a intentarlo.");
            showToast(folderError);
            return false;
        }
        showToast(qsTr("Buscando música…"));
        return true;
    }

    function analyzeLibrary(force) {
        if (core.analyzeLibrary(force === undefined ? false : force)) {
            showToast("Análisis de Mood iniciado.");
        }
    }

    function installMoodModel() {
        if (moodInstalling) {
            return;
        }
        moodInstalling = true;
        if (!core.installMoodModel()) {
            moodInstalling = false;
        }
    }

    // ----- Folders / playlists -----
    signal musicFolderRequested()
    signal musicFolderAdded(string path)

    function requestMusicFolder() {
        if (scanning) {
            showToast(qsTr("Espera a que termine el escaneo actual."));
            return false;
        }
        if (!isReady) {
            folderError = bootError || qsTr("La biblioteca todavía no está disponible.");
            showToast(folderError);
            return false;
        }
        musicFolderRequested();
        return true;
    }

    function manualFolderUrl(path) {
        return shell.localFolderUrl(path);
    }

    function addFolder(url) {
        if (scanning) return false;
        const path = shell.localFolderPath(url);
        if (!path || !core.addFolder(path)) {
            folderError = qsTr("No se pudo abrir esa carpeta. Revisa la ruta y los permisos.");
            if (!path) showToast(folderError);
            return false;
        }
        if (!scanLibrary(false)) return false;
        musicFolderAdded(path);
        return true;
    }

    function revealPath(path) {
        if (shell.revealPath(path)) return true;
        showToast(qsTr("No se pudo abrir la ubicación. Comprueba que siga disponible."));
        return false;
    }

    function removeFolder(folder) {
        if (folder && !scanning && core.removeFolder(folder.id)) {
            folderError = "";
            scanStartFailed = false;
            if (selectedFolderPath === folder.path) selectedFolderPath = "";
        }
    }

    // null means "do not follow"; "" is a valid selection (implicit first
    // list). Publishing the new library may synchronously notify navigation.
    function playlistOrigin() {
        return section === "library" && libraryTab === "playlists" && !searchOpen
            && !nowPlayingOpen && !studioOpen && !onboardingOpen && !queueOpen && !eqOpen
            ? selectedPlaylistPath : null;
    }

    function createPlaylistWithTracks(name, list, follow) {
        const origin = follow === true ? playlistOrigin() : null;
        const ids = (list || []).map(t => t.id);
        const saved = core.createPlaylistRecord(name, ids);
        if (!saved?.id) return false;
        if (origin !== null && origin === playlistOrigin()) selectPlaylist(saved);
        showToast(follow && ids.length
            ? qsTr("Importada «%1» (%2 canciones)").arg(saved.name).arg(saved.trackPaths.length)
            : qsTr("Lista creada: %1").arg(saved.name));
        return true;
    }

    function createEmptyPlaylist(name) {
        return createPlaylistWithTracks(name, [], true);
    }

    function addToPlaylist(playlistPath, track) {
        if (!track) {
            return;
        }
        if (core.addPlaylistTrack(playlistPath, track.id)) {
            if (selectedPlaylistPath === playlistPath) {
                playlistTracks = core.playlistEntries(playlistPath);
            }
            showToast("Añadida a la lista.");
        }
    }

    function canReactToPluginTrack(pluginId) {
        const manifest = pluginById(pluginId)?.manifest;
        return typeof core.pluginTrackReaction === "function"
            && typeof core.setPluginTrackReaction === "function"
            && !!manifest && manifest.sessionOnly !== true && (manifest.capabilities || []).includes("stream");
    }

    function pluginTrackReaction(pluginId, remoteId) {
        return canReactToPluginTrack(pluginId) ? core.pluginTrackReaction(pluginId, remoteId) : "";
    }

    function setPluginTrackReaction(pluginId, remoteId, reaction) {
        if (!canReactToPluginTrack(pluginId) || !core.setPluginTrackReaction(pluginId, remoteId, reaction)) {
            showToast(qsTr("No se pudo guardar la reacción."));
            return false;
        }
        showToast(reaction === "like" ? qsTr("Te gusta esta pista.")
                  : reaction === "dislike" ? qsTr("No sugeriremos esta pista automáticamente.")
                  : qsTr("Reacción eliminada."));
        return true;
    }

    function canSaveRemotePlaylistTrack(pluginId) {
        const manifest = pluginById(pluginId)?.manifest;
        return !!manifest && manifest.sessionOnly !== true && (manifest.capabilities || []).includes("stream");
    }

    function saveRemoteTrackInPlaylist(playlistPath, name, pluginId, item) {
        if (!item?.remoteId || !canSaveRemotePlaylistTrack(pluginId)) return false;
        const result = core.saveRemotePlaylistTrack(playlistPath || "", String(name || "").trim(), pluginId, {
            remoteId: item.remoteId, title: item.title || item.name || "",
            artists: Array.from(item.artists || []), album: item.album || item.albumTitle || "",
            durationMs: Number(item.durationMs) || 0
        });
        if (!result || (!result.id && result.added === undefined)) return false;
        if (playlistPath && selectedPlaylistPath === playlistPath)
            playlistTracks = core.playlistEntries(playlistPath);
        showToast(result.id ? qsTr("Lista creada: %1").arg(result.name)
            : result.added ? qsTr("Añadida a la lista.") : qsTr("Esta canción ya está en la lista."));
        return true;
    }

    function playlistTrackPlayable(track) {
        const ref = pluginReferenceForPath(track?.path);
        return ref ? internetEnabled && pluginById(ref.pluginId)?.enabled === true
            && canSaveRemotePlaylistTrack(ref.pluginId) : track?.id > 0;
    }

    function playPlaylistEntries(list, startIndex, shuffle) {
        const initial = Number(startIndex) || 0;
        if (!shuffle && !playlistTrackPlayable(list?.[initial])) {
            showToast(qsTr("Esta canción no está disponible. Comprueba la conexión y que la fuente esté activa."));
            return false;
        }
        const entries = (list || []).filter(playlistTrackPlayable);
        if (!entries.length) return false;
        if (!entries.some(track => pluginReferenceForPath(track.path))) {
            if (shuffle) shuffleTracksList(entries);
            else playTracksList(entries, list.slice(0, initial).filter(playlistTrackPlayable).length);
            return true;
        }
        if (shuffle) {
            for (let i = entries.length - 1; i > 0; --i) {
                const j = Math.floor(Math.random() * (i + 1));
                const item = entries[i]; entries[i] = entries[j]; entries[j] = item;
            }
        }
        return playUnifiedTracks(entries, shuffle ? 0 : list.slice(0, initial).filter(playlistTrackPlayable).length);
    }

    function removeFromPlaylist(playlistPath, track) {
        if (!track?.path || !customPlaylists.some(p => p.id === playlistPath)) return false;
        // Pass the raw provider URI, or the local path with its ID, as seen.
        const removed = pluginReferenceForPath(track.path)
            ? core.removeRemotePlaylistTrack(playlistPath, track.path)
            : core.removePlaylistTrack(playlistPath, track.id, track.path);
        if (!removed) return false;
        if (selectedPlaylistPath === playlistPath)
            playlistTracks = core.playlistEntries(playlistPath);
        showToast(qsTr("Canción quitada de la lista."));
        return true;
    }

    function renamePlaylist(item, name) {
        if (!item || !name.trim()) return false;
        const origin = playlistOrigin();
        const selectedId = origin || customPlaylists[0]?.id;
        const saved = core.renamePlaylistRecord(item.id, name.trim());
        if (!saved?.id) return false;
        if (origin !== null && origin === playlistOrigin() && selectedId === item.id)
            selectPlaylist(saved);
        return true;
    }

    function deletePlaylist(item) {
        if (!item || !core.deletePlaylist(item.id)) return false;
        if (selectedPlaylistPath === item.id) {
            selectedPlaylistPath = "";
            selectedPlaylistName = "";
            playlistTracks = [];
        }
        return true;
    }

    // ----- Settings -----
    function clone(value) {
        return JSON.parse(JSON.stringify(value));
    }

    function saveSettings(next) {
        if (!next) {
            return false;
        }
        return core.replaceSettings(next);
    }

    readonly property var libraryWatchStatus: core.libraryWatchStatus || ({})

    function setLibraryWatchPreference(enabled) {
        if (typeof core.setLibraryWatchPreference !== "function")
            return {ok: false, code: "worker_unavailable"};
        return core.setLibraryWatchPreference(enabled);
    }

    property int recommendationPreferenceRevision: 0
    readonly property var localRecommendationExclusions: {
        const revision = recommendationPreferenceRevision;
        return isReady && typeof core.localRecommendationExclusions === "function"
            ? core.localRecommendationExclusions() : {};
    }

    function isArtistDisliked(name, providerId, remoteId) {
        const revision = recommendationPreferenceRevision;
        const provider = String(providerId || "");
        const target = String((provider ? remoteId : name) || "");
        return !!target && typeof core.recommendationExcluded === "function"
            && core.recommendationExcluded("artist", provider, target);
    }

    function setArtistDisliked(name, providerId, remoteId, disliked) {
        const provider = String(providerId || "");
        return saveRecommendationExclusion("artist", provider, String((provider ? remoteId : name) || ""),
                                           String(name || ""), disliked);
    }

    function isLocalTrackDisliked(track) {
        const revision = recommendationPreferenceRevision;
        return (track?.id || 0) > 0 && !!track.path && typeof core.recommendationExcluded === "function"
            && core.recommendationExcluded("track", "", track.path);
    }

    function setLocalTrackDisliked(track, disliked) {
        return (track?.id || 0) > 0 && !!track.path
            && saveRecommendationExclusion("track", "", track.path, "", disliked);
    }

    function saveRecommendationExclusion(kind, provider, target, credit, excluded) {
        if (!target || typeof core.setRecommendationExclusion !== "function"
            || !core.setRecommendationExclusion(kind, provider, target, credit, excluded)) {
            showToast(qsTr("No se pudo guardar la preferencia."));
            return false;
        }
        ++recommendationPreferenceRevision;
        return true;
    }

    readonly property var savedArtists: Array.from(settings.savedArtists || [])
    readonly property var hiddenArtists: Array.from(settings.hiddenArtists || [])

    function isArtistHidden(name) {
        const key = String(name || "").trim().toLowerCase();
        return !!key && hiddenArtists.some(item => String(item || "").trim().toLowerCase() === key);
    }

    function hideArtist(name) {
        const clean = String(name || "").trim();
        const key = clean.toLowerCase();
        if (!key || isArtistHidden(clean)) return false;
        const next = hiddenArtists.concat([clean]);
        if (!setSetting("hiddenArtists", next)) return false;
        if (String(selectedArtist || "").trim().toLowerCase() === key) {
            selectedArtist = "";
        }
        showToast(qsTr("Artista ocultado de tu lista"));
        return true;
    }

    function unhideArtist(name) {
        const key = String(name || "").trim().toLowerCase();
        if (!key) return false;
        const next = hiddenArtists.filter(item => String(item || "").trim().toLowerCase() !== key);
        if (next.length === hiddenArtists.length) return false;
        return setSetting("hiddenArtists", next);
    }

    function restoreHiddenArtists() {
        if (!hiddenArtists.length) return false;
        if (!setSetting("hiddenArtists", [])) return false;
        showToast(qsTr("Artistas ocultos restaurados"));
        return true;
    }

    function artistIsSaved(name, providerId, remoteId) {
        const provider = String(providerId || "");
        const id = String(remoteId || "");
        const localName = String(name || "").trim().toLowerCase();
        return savedArtists.some(item => String(item.providerId || "") === provider
            && (provider ? !!id && item.remoteId === id : item.name.toLowerCase() === localName));
    }

    function toggleSavedArtist(name, providerId, remoteId) {
        return typeof core.toggleSavedArtist === "function"
            && core.toggleSavedArtist(String(name || ""), String(providerId || ""), String(remoteId || ""));
    }

    function savedArtistEntries() {
        return savedArtists.map(ref => {
            const provider = String(ref.providerId || "");
            if (!provider) {
                const local = artists.find(a => a.name.toLowerCase() === ref.name.toLowerCase());
                return Object.assign({}, local || {name: ref.name, trackCount: 0},
                                     {local: true, savedReference: ref});
            }
            const source = searchSources.find(item => item.id === provider);
            return {kind: "artist", local: false, name: ref.name, remoteId: ref.remoteId,
                    source: source || {id: provider}, savedReference: ref,
                    _metaLabel: source?.name || qsTr("Fuente no disponible")};
        });
    }

    function openSavedArtist(ref) {
        if (!ref?.name) return;
        if (!ref.providerId) {
            const local = findLocalArtistMatch(ref.name);
            if (local) openArtist(local);
            else showToast(qsTr("Este artista ya no está en tu biblioteca."));
            return;
        }
        if (internetEnabled && searchSources.some(item => item.id === ref.providerId)
                && preparePluginSource(ref.providerId)) {
            if (!openUnifiedArtist(ref.name, ref.providerId, ref.remoteId, "", true))
                openPluginArtist(ref.providerId, ref.remoteId, ref.name);
        } else {
            showToast(qsTr("Activa la fuente para abrir este artista."));
        }
    }

    function setSetting(key, value) {
        const next = clone(settings);
        next[key] = value;
        return saveSettings(next);
    }

    function setNested(parentKey, key, value) {
        const next = clone(settings);
        if (!next[parentKey] || typeof next[parentKey] !== "object") {
            next[parentKey] = {};
        }
        next[parentKey][key] = value;
        return saveSettings(next);
    }

    function saveEqualizer(eq) {
        return core.patchSettings({ equalizer: eq });
    }

    function finishOnboarding() {
        const next = clone(settings);
        next.onboardingVersion = 1;
        if (!saveSettings(next)) return false;
        onboardingOpen = false;
        return true;
    }

    function replayOnboarding() {
        const next = clone(settings);
        next.onboardingVersion = 0;
        saveSettings(next);
        closeOverlays();
        onboardingOpen = true;
    }

    function completeOnboarding() {
        if (finishOnboarding()) go("home");
    }

    // WASAPI enumeration blocks the UI thread; cache it until the user asks.
    function refreshOutputDevices(force) {
        if (!force && (outputDevicesLoaded || outputDevicesList.length > 0)) return;
        outputDevicesList = core.outputDevices();
        outputDevicesLoaded = true;
    }

    property var outputDevicesList: []
    property bool outputDevicesLoaded: false

    // ----- Sync -----
    function startSync() {
        const next = clone(settings);
        next.syncEnabled = true;
        saveSettings(next);
        if (core.startSync()) {
            showToast("Servidor de sincronización iniciado.");
        }
    }

    function stopSync() {
        const next = clone(settings);
        next.syncEnabled = false;
        saveSettings(next);
        if (core.stopSync()) {
            showToast("Servidor de sincronización detenido.");
        }
    }

    // ----- Updates -----
    property bool silentUpdateCheck: false

    function checkForUpdates(silent) {
        silentUpdateCheck = silent === true;
        if (!internetEnabled) {
            if (!silentUpdateCheck) showToast(qsTr("Activa Internet para buscar actualizaciones."));
            return;
        }
        if (!silentUpdateCheck) {
            showToast("Buscando actualizaciones…");
        }
        core.checkForUpdates();
    }

    function openUpdatePage() {
        if (updateInfo.releaseUrl) {
            shell.openExternal(updateInfo.releaseUrl);
        }
    }

    // ----- Plugins -----
    function refreshPlugins() {
        core.refreshPlugins();
    }

    function isPluginInstalled(pluginId) {
        return pluginById(pluginId) !== null;
    }

    function pluginById(pluginId) {
        for (let i = 0; i < plugins.length; ++i) {
            if (plugins[i].manifest && plugins[i].manifest.id === pluginId) {
                return plugins[i];
            }
        }
        return null;
    }

    function loadBundledCatalog() {
        if (typeof core.bundledPlugins !== "function") return;
        const items = core.bundledPlugins();
        if (items && items.length > 0) {
            bundledPlugins = items;
        }
    }

    function pluginCapabilityLabels(capabilities) {
        const labels = {
            home: "Inicio",
            health: "Estado del plugin",
            lyrics: "Letras del plugin",
            search: "Buscar",
            stream: "Escuchar en streaming",
            download: "Descargar",
            import_playlists: "Importar listas",
            import_likes: "Importar Me gustos",
            import_subscriptions: "Importar suscripciones",
            auth: "Cuenta o sesión local"
        };
        return (capabilities || []).map(function (cap) {
            return labels[cap] || String(cap);
        });
    }

    function pluginSupportsStreaming(manifest) {
        const caps = manifest?.capabilities || [];
        return ["home", "search", "stream", "download", "import_playlists",
                "import_likes", "import_subscriptions"].some(cap => caps.includes(cap));
    }

    function pluginServiceConnected(info) {
        if (!info || info.enabled !== true) return false;
        const service = info.service;
        if (info.manifest?.service == null) return true;
        return !!service && service.installed === true && service.state === "running";
    }

    function pluginStateLabel(info) {
        if (!info) return qsTr("No instalada");
        const service = info.service;
        if (info.manifest?.service == null) return info.enabled ? qsTr("Activa") : qsTr("Desactivada");
        if (service?.state === "starting") return qsTr("Iniciando…");
        if (service?.state === "running" && info.enabled) return qsTr("Conectada");
        if (service?.state === "failed") return qsTr("Error");
        if (service?.state === "notInstalled" || service?.installed !== true) return qsTr("Sin instalar");
        return qsTr("Detenida");
    }

    function pluginMonogram(name) {
        const raw = String(name || "").trim();
        const cleaned = raw.replace(/\([^)]*\)/g, " ").trim();
        const words = (cleaned || raw.replace(/[()]/g, " ").trim()).split(/\s+/).filter(Boolean);
        if (words.length === 0) return "?";
        if (words.length === 1) return Array.from(words[0]).slice(0, 2).join("").toUpperCase();
        return (Array.from(words[0])[0] + Array.from(words[1])[0]).toUpperCase();
    }

    function buildStreamingCatalog() {
        const rows = [];
        const seen = {};
        const append = function (manifest, entry, installed, origin) {
            if (!manifest || !manifest.id || seen[manifest.id]
                    || !pluginSupportsStreaming(manifest)) return;
            seen[manifest.id] = true;
            const updateAvailable = !!(installed && entry && installed.manifest
                && installed.manifest.version !== entry.version);
            const service = entry?.service || installed?.manifest?.service || manifest.service || null;
            rows.push({
                id: manifest.id,
                origin: origin,
                entry: entry || null,
                installed: installed || null,
                updateAvailable: updateAvailable,
                installedVersion: installed?.manifest?.version || "",
                manifest: manifest,
                service: service,
                name: manifest.name || manifest.id,
                version: manifest.version || "0.1.0",
                description: manifest.description || "",
                author: manifest.author || "",
                license: manifest.license || "",
                homepage: manifest.homepage || entry?.homepage || "",
                icon: manifest.icon || entry?.icon || "",
                accentColor: manifest.accentColor || entry?.accentColor || "",
                capabilities: manifest.capabilities || [],
                allowedDomains: manifest.allowedDomains || [],
                allowLocalhost: manifest.allowLocalhost === true,
                sessionOnly: manifest.sessionOnly === true,
                pinned: entry ? hasPinnedCataloguePackage(entry) : false
            });
        };
        for (const entry of (marketplacePlugins || [])) {
            const installed = pluginById(entry.id);
            const manifest = installed?.manifest?.version === entry.version
                ? installed.manifest
                : Object.assign({}, installed?.manifest || {}, entry, {
                    service: entry.service || installed?.manifest?.service || null
                });
            append(manifest, entry, installed, "catalogue");
        }
        for (const manifest of (bundledPlugins || [])) {
            const installed = pluginById(manifest.id);
            append(installed?.manifest || manifest, null, installed, "bundled");
        }
        for (const info of (plugins || [])) {
            if (info?.manifest) append(info.manifest, null, info, "local");
        }
        return rows;
    }

    function installBundledPlugin(pluginId) {
        if (pluginInstalling) return false;
        if (typeof core.installBundledPlugin !== "function") {
            showToast("Esta versión no permite instalar plugins incluidos.");
            return false;
        }
        pluginInstalling = true;
        pluginInstallingId = pluginId;
        if (core.installBundledPlugin(pluginId) < 0) {
            pluginInstalling = false;
            pluginInstallingId = "";
            showToast("No se pudo instalar el plugin.");
            return false;
        }
        return true;
    }

    function installPluginPath(path) {
        const cleanPath = String(path || "").trim();
        if (cleanPath.length === 0) {
            showToast("Elige un archivo .zip o una carpeta de plugin.");
            return false;
        }
        if (pluginInstalling) return false;
        if (typeof core.installPluginPath !== "function") {
            showToast("Esta versión no permite instalar plugins locales.");
            return false;
        }
        pluginInstalling = true;
        pluginInstallingId = cleanPath;
        if (core.installPluginPath(cleanPath) < 0) {
            pluginInstalling = false;
            pluginInstallingId = "";
            showToast("No se pudo instalar el plugin.");
            return false;
        }
        return true;
    }

    function setPluginEnabled(pluginId, enabled) {
        const info = pluginById(pluginId);
        if (!info) return false;
        if (info.manifest?.service != null)
            return enabled ? connectPlugin(pluginId) : disconnectPlugin(pluginId);
        // Readback masks secrets. Toggling must patch only the enabled bit,
        // never write the masked values back into the provider's configuration.
        return setPluginConfig(pluginId, enabled, ({}));
    }

    function connectPlugin(pluginId) {
        const info = pluginById(pluginId);
        if (!info || pluginConnecting) return false;
        if (typeof core.connectPlugin !== "function")
            return setPluginEnabledPlain(pluginId, true);
        pluginConnecting = true;
        pluginConnectingId = pluginId;
        if (core.connectPlugin(pluginId) < 0) {
            pluginConnecting = false;
            pluginConnectingId = "";
            showToast("No se pudo iniciar la conexión con el plugin.");
            return false;
        }
        return true;
    }

    function resumeEnabledServices() {
        if (!isReady || !internetEnabled || serviceResumeChecked
                || typeof core.connectPlugin !== "function") return;
        const pending = [];
        for (const info of (plugins || [])) {
            if (info?.enabled !== true || info?.manifest?.service == null
                    || info?.service?.installed !== true || pluginServiceConnected(info)) continue;
            pending.push(info.manifest.id);
        }
        if (pending.length === 0) return;
        serviceResumeChecked = true;
        pendingServiceResumeIds = pending;
        drainServiceResume();
    }

    function drainServiceResume() {
        if (!isReady || !internetEnabled || pluginConnecting) return;
        while (pendingServiceResumeIds.length > 0) {
            const pluginId = pendingServiceResumeIds[0];
            pendingServiceResumeIds = pendingServiceResumeIds.slice(1);
            const info = pluginById(pluginId);
            if (!info || info.enabled !== true || info.manifest?.service == null
                    || info.service?.installed !== true || pluginServiceConnected(info)) continue;
            pluginConnecting = true;
            pluginConnectingId = pluginId;
            if (core.connectPlugin(pluginId) < 0) {
                pluginConnecting = false;
                pluginConnectingId = "";
                continue;
            }
            return;
        }
    }

    function disconnectPlugin(pluginId) {
        const info = pluginById(pluginId);
        if (!info || pluginConnecting) return false;
        if (info.manifest?.service == null) return setPluginEnabledPlain(pluginId, false);
        if (typeof core.disconnectPlugin !== "function")
            return setPluginEnabledPlain(pluginId, false);
        pluginConnecting = true;
        pluginConnectingId = pluginId;
        if (core.disconnectPlugin(pluginId) < 0) {
            pluginConnecting = false;
            pluginConnectingId = "";
            showToast("No se pudo detener el plugin.");
            return false;
        }
        return true;
    }

    function pluginSupportsAuth(manifest) {
        return !!(manifest && (manifest.capabilities || []).includes("auth"));
    }

    function pluginAuthFor(pluginId) {
        return pluginAuthStates[pluginId] || ({ authenticated: false, state: "idle" });
    }

    function pluginAccountScope(info, kind) {
        if (!info?.manifest || info.manifest.sessionOnly === true) return false;
        const scope = kind === "playlists" ? "import_playlists" : kind === "likes" ? "import_likes" : "";
        const capabilities = info.manifest.capabilities || [];
        return !!scope && capabilities.includes("auth") && capabilities.includes(scope);
    }

    function pluginAccountSources(kind) {
        if (!isReady || !pluginAccountBridgeAvailable) return [];
        return (plugins || []).filter(info => pluginAccountScope(info, kind))
            .map(info => ({id: info.manifest.id, name: info.manifest.name || info.manifest.id}));
    }

    function pluginAccountAccess(pluginId, kind) {
        const info = pluginById(pluginId);
        if (!isReady || !pluginAccountBridgeAvailable || !pluginAccountScope(info, kind))
            return "unavailable";
        if (!internetEnabled) return "offline";
        if (!pluginServiceConnected(info)) return "disconnected";
        if (pluginAuthPending[pluginId] || pluginAuthBusy[pluginId]
                || (pluginConfigSaving && pluginConfigSavingId === pluginId)
                || (pluginConnecting && pluginConnectingId === pluginId))
            return "checking";
        const auth = pluginAuthFor(pluginId);
        if (auth.authenticated !== true) return "signed-out";
        return auth.libraryReadVerified === true ? "ready" : "denied";
    }

    function requestPluginAccountCollection(pluginId, kind, page) {
        if (pluginAccountAccess(pluginId, kind) !== "ready"
                || !Number.isInteger(page) || page < 0 || page > 0xffffffff) return "";
        return core.requestPluginUserLibrary(pluginId, kind, page);
    }

    function canPlayPluginAccountTrack(pluginId, item) {
        return pluginAccountAccess(pluginId, "likes") === "ready"
            && (pluginById(pluginId)?.manifest?.capabilities || []).includes("stream")
            && typeof item?.remoteId === "string" && item.remoteId.trim().length > 0;
    }

    function pluginLibraryImportAvailable(pluginId) {
        const info = pluginById(pluginId);
        if (!info || !pluginServiceConnected(info)) return false;
        if (!pluginSupportsAuth(info.manifest)) return true;
        const auth = pluginAuthFor(pluginId);
        if (auth.authenticated !== true) return false;
        return auth.libraryImportAvailable !== false;
    }

    function pluginLibraryImportMessage(pluginId) {
        const auth = pluginAuthFor(pluginId);
        if (auth.authenticated !== true)
            return qsTr("Conecta tu cuenta en Plugins para importar tu biblioteca.");
        if (auth.libraryImportAvailable === false)
            return qsTr("Esta sesión no permite importar tu biblioteca. Revisa la cuenta conectada en Plugins.");
        return qsTr("La integración no permite importar esta biblioteca.");
    }

    function setPluginAuthRecord(pluginId, next) {
        const states = Object.assign({}, pluginAuthStates);
        if (next === null) delete states[pluginId];
        else states[pluginId] = next;
        pluginAuthStates = states;
        pluginAuthUpdatePolling();
    }

    function pluginAuthUpdatePolling() {
        let pending = false;
        for (const id of Object.keys(pluginAuthStates)) {
            const row = pluginAuthStates[id];
            if (row && row.authenticated !== true && row.state === "pending") {
                pending = true;
                break;
            }
        }
        if (pending) {
            if (!pluginAuthPoll.running) pluginAuthPoll.start();
        } else {
            pluginAuthPoll.stop();
        }
    }

    function pluginAuthTrackRequest(pluginId, request, busy) {
        if (!(request > 0)) return false;
        const pending = Object.assign({}, pluginAuthPending);
        pending[pluginId] = request;
        pluginAuthPending = pending;
        const busyMap = Object.assign({}, pluginAuthBusy);
        busyMap[pluginId] = busy === true;
        pluginAuthBusy = busyMap;
        return true;
    }

    function pluginAuthClearRequest(pluginId) {
        const pending = Object.assign({}, pluginAuthPending);
        delete pending[pluginId];
        pluginAuthPending = pending;
        const busyMap = Object.assign({}, pluginAuthBusy);
        delete busyMap[pluginId];
        pluginAuthBusy = busyMap;
    }

    // A plugin ID may be reinstalled or pointed at a different configured
    // account in this session. Request IDs, not the ID alone, own replies.
    function invalidatePluginAuth(pluginId) {
        pluginAuthClearRequest(pluginId);
        const checked = Object.assign({}, pluginAuthChecked);
        delete checked[pluginId];
        pluginAuthChecked = checked;
        setPluginAuthRecord(pluginId, null);
    }

    function prunePluginAuthChecks() {
        const known = Object.assign({}, pluginAuthStates, pluginAuthChecked,
                                    pluginAuthPending, pluginAuthBusy);
        for (const id of Object.keys(known)) {
            const info = pluginById(id);
            if (!info || !pluginServiceConnected(info) || !pluginSupportsAuth(info.manifest))
                invalidatePluginAuth(id);
        }
    }

    function checkPluginAuth(pluginId, force) {
        const info = pluginById(pluginId);
        if (!info || !pluginServiceConnected(info) || !pluginSupportsAuth(info.manifest)) return false;
        if (typeof core.requestPluginAuthStatus !== "function") return false;
        if (!force && pluginAuthChecked[pluginId]) return false;
        if (pluginAuthPending[pluginId]) return false;
        if (!pluginAuthTrackRequest(pluginId, core.requestPluginAuthStatus(pluginId), false))
            return false;
        const checked = Object.assign({}, pluginAuthChecked);
        checked[pluginId] = true;
        pluginAuthChecked = checked;
        return true;
    }

    function refreshPluginAuth(pluginId) {
        return checkPluginAuth(pluginId, true);
    }

    function beginPluginAuth(pluginId) {
        const info = pluginById(pluginId);
        if (!info || !pluginServiceConnected(info) || !pluginSupportsAuth(info.manifest)) return false;
        if (typeof core.beginPluginAuth !== "function" || pluginAuthBusy[pluginId]) return false;
        return pluginAuthTrackRequest(pluginId, core.beginPluginAuth(pluginId), true);
    }

    function logoutPluginAuth(pluginId) {
        const info = pluginById(pluginId);
        if (!info || !pluginServiceConnected(info) || !pluginSupportsAuth(info.manifest)) return false;
        if (typeof core.logoutPluginAuth !== "function" || pluginAuthBusy[pluginId]) return false;
        return pluginAuthTrackRequest(pluginId, core.logoutPluginAuth(pluginId), true);
    }

    function acceptPluginAuth(pluginId, raw) {
        const previous = pluginAuthFor(pluginId);
        const busy = pluginAuthBusy[pluginId] === true;
        pluginAuthClearRequest(pluginId);
        const authenticated = raw.authenticated === true || raw.state === "connected";
        const importHint = raw.libraryImportAvailable === true
            || raw.libraryImportAvailable === false;
        const status = {
            authenticated: authenticated,
            libraryImportAvailable: importHint ? raw.libraryImportAvailable === true : null,
            libraryReadVerified: raw.authenticated === true && raw.libraryImportAvailable === true,
            method: raw.method || "",
            state: authenticated ? "connected" : (raw.state === "pending" ? "pending" : (raw.state || "idle")),
            verificationUrl: raw.verificationUrl || "",
            userCode: raw.userCode || "",
            expiresIn: Number(raw.expiresIn) > 0 ? Number(raw.expiresIn) : 0,
            error: raw.error || ""
        };
        setPluginAuthRecord(pluginId, status);
        if (previous.authenticated !== status.authenticated) {
            invalidateCatalogSource(pluginId);
            if (status.authenticated) {
                setPluginHomeRecord(pluginId, { feed: { shelves: [], pluginId: pluginId }, checked: false });
                refreshPluginHome(true, true, pluginId);
            }
        }
        if (busy || previous.state === "pending") {
            if (status.authenticated) {
                const label = pluginById(pluginId)?.manifest?.name || pluginId;
                showToast(qsTr("Cuenta conectada: ") + label);
            } else if (status.state === "failed") {
                showToast(status.error || qsTr("No se completó el inicio de sesión."));
            }
        }
    }

    function acceptPluginAuthFailure(pluginId, error) {
        const previous = pluginAuthFor(pluginId);
        const busy = pluginAuthBusy[pluginId] === true;
        pluginAuthClearRequest(pluginId);
        if (previous.state === "pending" && !busy) return;
        setPluginAuthRecord(pluginId, {
            authenticated: previous.authenticated === true,
            libraryImportAvailable: typeof previous.libraryImportAvailable === "boolean"
                ? previous.libraryImportAvailable : null,
            libraryReadVerified: false,
            method: previous.method || "",
            state: previous.authenticated === true ? "connected" : (busy ? "failed" : (previous.state || "idle")),
            verificationUrl: "",
            userCode: "",
            expiresIn: 0,
            error: busy ? (error || qsTr("No se pudo conectar la cuenta.")) : ""
        });
        if (busy) showToast(error || qsTr("No se pudo conectar la cuenta."));
    }

    function pollPluginAuth() {
        if (typeof core.requestPluginAuthStatus !== "function") return;
        for (const id of Object.keys(pluginAuthStates)) {
            const row = pluginAuthStates[id];
            if (!row || row.authenticated || row.state !== "pending" || pluginAuthPending[id]) continue;
            pluginAuthTrackRequest(id, core.requestPluginAuthStatus(id), false);
        }
    }

    function syncPluginAuthChecks() {
        prunePluginAuthChecks();
        for (const info of (plugins || [])) {
            if (info?.manifest && pluginServiceConnected(info) && pluginSupportsAuth(info.manifest))
                checkPluginAuth(info.manifest.id, false);
        }
    }

    function setPluginEnabledPlain(pluginId, enabled) {
        return setPluginConfig(pluginId, enabled, ({}));
    }

    function openPluginCatalog() {
        return fetchMarketplace("open");
    }

    function setPluginCatalogueOnline(enabled, discoverOpen) {
        if (enabled === pluginCatalogueOnline) return;
        if (setSetting("pluginCatalogueOnline", enabled))
            fetchMarketplace(enabled && discoverOpen ? "open" : "cache");
    }

    function fetchMarketplace(mode, address) {
        if (!isReady) return false;
        const policy = internetEnabled && pluginCatalogueOnline ? (mode || "refresh") : "cache";
        marketplaceLoading = policy !== "cache";
        marketplaceError = "";
        const request = typeof core.fetchMarketplaceMode === "function"
            ? core.fetchMarketplaceMode(policy, address || "") : core.fetchMarketplace();
        if (request < 0) {
            marketplaceLoading = false;
            marketplaceError = qsTr("No se pudo abrir el catálogo.");
            return false;
        }
        return true;
    }

    function installPlugin(url, sha256) {
        const cleanUrl = String(url || "").trim();
        if (cleanUrl.length === 0) {
            showToast("Introduce una URL de plugin.");
            return;
        }
        pluginInstalling = true;
        pluginInstallingId = cleanUrl;
        if (core.installPlugin(cleanUrl, String(sha256 || "").trim()) < 0) {
            pluginInstalling = false;
            pluginInstallingId = "";
        }
    }

    function uninstallPlugin(pluginId) {
        if (core.uninstallPlugin(pluginId)) {
            invalidatePluginAuth(pluginId);
            invalidateCatalogSource(pluginId);
            invalidatePluginLyrics(pluginId);
            if (pluginSearchPluginId === pluginId) {
                pluginSearchPluginId = "";
                pluginSearchResults = [];
                pluginSearchError = "";
            }
            showToast("Plugin desinstalado.");
        }
    }

    function setPluginConfig(pluginId, enabled, config) {
        const info = pluginById(pluginId);
        if (info?.manifest?.service != null
                && typeof core.setPluginConfigAsync === "function") {
            if (pluginConfigSaving) return false;
            const patch = config || ({});
            pluginConfigSaving = true;
            pluginConfigSavingId = pluginId;
            pluginConfigHadChanges = Object.keys(patch).length > 0;
            const request = core.setPluginConfigAsync(pluginId, enabled === true, patch);
            if (request < 0) {
                pluginConfigSaving = false;
                pluginConfigSavingId = "";
                pluginConfigHadChanges = false;
                showToast("No se pudo guardar la configuración del plugin.");
                return false;
            }
            return true;
        }
        if (core.setPluginConfig(pluginId, enabled === true, config || ({}))) {
            if (!enabled || (config && Object.keys(config).length > 0))
                invalidatePluginAuth(pluginId);
            Qt.callLater(syncPluginAuthChecks);
            invalidateCatalogSource(pluginId);
            showToast("Configuración del plugin guardada.");
            if (!enabled || (config && Object.keys(config).length > 0))
                invalidatePluginLyrics(pluginId);
            if (enabled && homeSources.some(p => p.id === pluginId) && config && Object.keys(config).length > 0) {
                setPluginHomeRecord(pluginId, { feed: { shelves: [], pluginId: pluginId }, checked: false });
                refreshPluginHome(true, true, pluginId);
            }
            return true;
        }
        return false;
    }

    function searchPlugin(pluginId, query, kind, page) {
        const text = String(query || "").trim();
        if (!searchSources.some(p => p.id === pluginId)) return false;
        // Legacy search-only providers such as Radio use an empty query for
        // their preset list; sources with Home already have a browse endpoint.
        if (!text && homeSources.some(p => p.id === pluginId)) return openPluginSource(pluginId);
        const selectedKind = kind || "track";
        const requestedPage = page || 0;
        if (requestedPage > 0) {
            if (pluginSearching || pluginSearchPluginId !== pluginId || pluginSearchQuery !== text
                    || pluginSearchKind !== selectedKind || pluginSearchNextPage !== requestedPage)
                return false;
        } else {
            clearSourceResults();
        }
        pluginSearching = true;
        pluginSearchPluginId = pluginId;
        pluginSearchQuery = text;
        pluginSearchKind = selectedKind;
        pluginSearchPage = requestedPage;
        pluginSearchError = "";
        if (core.searchPlugin(pluginId, text, selectedKind, requestedPage) < 0) {
            pluginSearching = false;
            pluginSearchError = qsTr("No se pudo iniciar la búsqueda. Vuelve a intentarlo.");
            return false;
        }
        return true;
    }

    function loadMorePluginSearch() {
        return pluginSearchNextPage !== null
            && searchPlugin(pluginSearchPluginId, pluginSearchQuery, pluginSearchKind, pluginSearchNextPage);
    }

    function openPluginDetail(pluginId, kind, remoteId, title, replaceCurrent) {
        const cleanKind = String(kind || "").trim().toLowerCase();
        const cleanRemote = String(remoteId || "").trim();
        if (!pluginId || !cleanRemote || !searchSources.some(p => p.id === pluginId)) {
            showToast(qsTr("Activa la fuente en Fuentes para explorar su catálogo."));
            return false;
        }
        if (pluginDetailLoading) return false;
        pendingLocalArtistLookup = -1;
        if (pluginSearchPluginId !== pluginId) {
            pluginSearchResults = [];
            pluginSearchError = "";
            pluginSearchNextPage = null;
            pluginDetailBack = [];
        } else if (pluginDetail && replaceCurrent !== true) {
            const stack = pluginDetailBack.slice(-15);
            stack.push(pluginDetail);
            pluginDetailBack = stack;
        }
        pluginSearchPluginId = pluginId;
        pluginDetailLoading = true;
        pluginDetailError = "";
        pluginDetail = {
            kind: cleanKind.indexOf("radio-") === 0 ? "radio" : cleanKind,
            requestKind: cleanKind,
            remoteId: cleanRemote,
            title: title || "",
            subtitle: "",
            description: "",
            artworkUrl: "",
            tracks: [],
            otherVersions: [],
            albums: [],
            playlists: [],
            artists: [],
            similarArtists: [],
            incomplete: false,
            radioId: "",
            loading: true
        };
        const request = core.openPluginDetail(pluginId, cleanKind, cleanRemote);
        if (cleanKind === "artist") pendingRemoteArtistRead = request;
        if (request < 0) {
            pluginDetailLoading = false;
            pluginDetailError = qsTr("No se pudo abrir el detalle. Vuelve a intentarlo.");
            const next = Object.assign({}, pluginDetail);
            next.loading = false;
            pluginDetail = next;
            return false;
        }
        if (cleanKind === "artist" && nextArtistRoute?.provider === pluginId
                && nextArtistRoute.remote === cleanRemote && artistSourceAllowed(pluginId)
                && typeof core.requestLocalArtistForSource === "function") {
            const key = artistPhotoKey(title);
            const candidates = key ? artists.filter(a => artistPhotoKey(a.name) === key) : [];
            pendingLocalArtistLookup = core.requestLocalArtistForSource(pluginId, cleanRemote,
                candidates.length === 1 ? candidates[0].name : "");
        }
        nextArtistRoute = null;
        return true;
    }

    function retryPluginDetail() {
        const detail = pluginDetail;
        return !!detail && !!pluginDetailError
            && openPluginDetail(pluginSearchPluginId, detail.requestKind, detail.remoteId, detail.title, true);
    }

    function openPluginArtist(pluginId, remoteId, title) {
        openPluginDetail(pluginId, "artist", remoteId, title || "");
    }

    function openPluginAlbum(pluginId, remoteId, title) {
        openPluginDetail(pluginId, "album", remoteId, title || "");
    }

    function openPluginPlaylist(pluginId, remoteId, title) {
        openPluginDetail(pluginId, "playlist", remoteId, title || "");
    }

    function openPluginRelated(pluginId, remoteId, title) {
        openPluginDetail(pluginId, "related", remoteId, title || qsTr("Contenido relacionado"));
    }

    function openPluginRadio(pluginId, radioKind, remoteId, title) {
        openPluginDetail(pluginId, "radio-" + radioKind, remoteId, title || qsTr("Radio"));
    }

    function applyPluginDetail(kind, remoteId, result) {
        const data = result || {};
        // Core signals deliver QVariantList as a Qt sequence, not a JS Array.
        const list = value => Array.isArray(value) ? value
            : (value && typeof value.length === "number" ? Array.prototype.slice.call(value) : []);
        const base = pluginDetail || {};
        let next = {
            kind: kind.indexOf("radio-") === 0 ? "radio" : kind,
            requestKind: kind,
            remoteId: remoteId,
            title: base.title || "",
            subtitle: "",
            description: "",
            artworkUrl: "",
            tracks: [],
            otherVersions: [],
            albums: [],
            playlists: [],
            artists: [],
            similarArtists: [],
            incomplete: false,
            radioId: "",
            loading: false
        };
        if (kind === "album") {
            const album = data.album || {};
            next = Object.assign(next, {
                remoteId: album.remoteId || remoteId,
                title: album.title || next.title,
                subtitle: [(album.artists || []).join(", "), album.year || ""].filter(Boolean).join("  ·  "),
                artworkUrl: album.artworkUrl || "",
                tracks: list(data.tracks)
            });
        } else if (kind.indexOf("radio-") === 0) {
            next = Object.assign(next, {
                title: next.title || qsTr("Radio"),
                subtitle: kind === "radio-artist"
                          ? qsTr("Radio del artista · generada por el plugin")
                          : qsTr("Radio de la pista · generada por el plugin"),
                tracks: list(data.tracks)
            });
        } else if (kind === "playlist") {
            const playlist = data.playlist || {};
            const tracks = list(data.tracks);
            next = Object.assign(next, {
                remoteId: playlist.remoteId || remoteId,
                title: playlist.title || next.title,
                subtitle: qsTr("%1 pistas").arg(playlist.trackCount || tracks.length),
                artworkUrl: playlist.artworkUrl || "",
                tracks: tracks,
                incomplete: data.incomplete === true
            });
        } else if (kind === "artist") {
            const artist = data.artist || {};
            next = Object.assign(next, {
                remoteId: artist.remoteId || remoteId,
                title: artist.name || next.title,
                subtitle: artist.subscriberCount ? qsTr("%1 suscriptores").arg(artist.subscriberCount)
                                                 : qsTr("Artista"),
                description: data.description || "",
                artworkUrl: artist.artworkUrl || "",
                tracks: list(data.tracks),
                albums: list(data.albums),
                playlists: list(data.playlists),
                similarArtists: list(data.similarArtists),
                radioId: data.radioId || ""
            });
        } else if (kind === "related") {
            next = Object.assign(next, {
                title: next.title || qsTr("Contenido relacionado"),
                subtitle: qsTr("Relacionado con esta pista"),
                tracks: list(data.tracks),
                otherVersions: list(data.otherVersions),
                albums: list(data.albums),
                artists: list(data.artists),
                playlists: list(data.playlists)
            });
        } else {
            next = Object.assign(next, { tracks: list(data.tracks) });
        }
        pluginDetail = next;
    }

    function closePluginDetail() {
        pendingLocalArtistLookup = -1;
        pluginDetailLoading = false;
        const stack = pluginDetailBack.slice();
        if (stack.length > 0) {
            pluginDetail = stack.pop();
            pluginDetailBack = stack;
        } else {
            pluginDetail = null;
            if (pluginDetailFromHome) closeSearch();
        }
        pluginDetailError = "";
    }

    function preparePluginSource(pluginId) {
        if (!pluginId) return false;
        if (!searchSources.some(p => p.id === pluginId)) {
            showToast(qsTr("Activa la fuente en Fuentes para explorar su catálogo."));
            return false;
        }
        clearSourceResults();
        openSearch();
        nowPlayingOpen = false;
        similarOpen = false;
        pluginSearchPluginId = pluginId;
        return true;
    }

    function coverUrlForTrack(row) {
        if (row?.artworkId) return fileUrl(row.artworkId);
        const ref = pluginReferenceForPath(row?.path);
        if (ref) {
            if (pluginById(ref.pluginId)?.enabled !== true) return "";
            return row?.artworkUrl || currentPluginCovers[row.path] || "";
        }
        return row?.artworkUrl || "";
    }

    readonly property bool canExploreCurrentPlugin: {
        const ref = pluginReferenceForPath(currentTrack?.path);
        return !!ref && searchSources.some(p => p.id === ref.pluginId);
    }

    function openPluginRelatedFromCurrentTrack() {
        const ref = pluginReferenceForPath(currentTrack?.path);
        if (!ref || !preparePluginSource(ref.pluginId)) return;
        openPluginRelated(ref.pluginId, ref.remoteId, currentTrack.title || "");
    }

    function openPluginRadioFromCurrentTrack() {
        const ref = pluginReferenceForPath(currentTrack?.path);
        if (!ref || !preparePluginSource(ref.pluginId)) return;
        openPluginRadio(ref.pluginId, "track", ref.remoteId, currentTrack.title || "");
    }

    function searchArtistInPlugin(pluginId, name) {
        const title = String(name || "").trim();
        if (!title || !preparePluginSource(pluginId)) return false;
        searchQuery = title;
        return searchPlugin(pluginId, title, "artist", 0);
    }

    function openArtistForTrack(track, name, providerId) {
        const title = String(name || "").trim();
        if (!title || track?.sessionOnly === true) return false;
        const ref = pluginReferenceForPath(track?.path);
        const id = ref?.pluginId || providerId || "";
        if (!id) {
            openArtist(title);
            return true;
        }
        // A display credit alone must not resolve to a local namesake or to
        // an arbitrary provider result. A source can supply typed credits;
        // otherwise show that source's candidates for explicit selection.
        const media = track?._remote || track;
        const remoteId = ref?.remoteId || media?.remoteId || "";
        const proven = new Set();
        for (const credit of (media?.artistCredits || [])) {
            if (credit?.name === title && typeof credit.remoteId === "string" && credit.remoteId)
                proven.add(credit.remoteId);
        }
        const detail = pluginDetail;
        if (pluginSearchPluginId === id && detail?.kind === "artist" && !detail.loading
                && detail.title === title && detail.remoteId && remoteId
                && detail.tracks?.some(row => row.remoteId === remoteId))
            proven.add(detail.remoteId);
        if (proven.size !== 1) return searchArtistInPlugin(id, title);
        const artistId = proven.values().next().value;
        const wasNowPlaying = nowPlayingOpen;
        if (!preparePluginSource(id)) return false;
        if (!wasNowPlaying && openUnifiedArtist(title, id, artistId, "", true)) return true;
        return openPluginDetail(id, "artist", artistId, title);
    }

    function openPluginArtistSearchForCurrentTrack() {
        return openArtistForTrack(currentTrack, currentTrack?.artists?.[0] || "");
    }

    function localArtistHasMappedSource(pluginId, localName) {
        const prefix = "plugin://" + pluginId + "/";
        const name = String(localName || "").trim().toLowerCase();
        return !!name && Object.keys(library.savedPluginTracks || {}).some(uri =>
            uri.startsWith(prefix) && Array.from(trackById[library.savedPluginTracks[uri]]?.artists || [])
                .some(artist => String(artist).trim().toLowerCase() === name));
    }

    // The downloaded URI is a durable, explicit mapping, unlike a title
    // similarity hit. Only a recording credited to this local artist can
    // link the provider artist whose exact detail contains that recording.
    function hasVerifiedLocalArtistLink(pluginId, recordings, localName) {
        if (!pluginId || !localName) return false;
        const name = String(localName).trim().toLowerCase();
        return Array.from(recordings || []).some(media => {
            const local = media?.remoteId ? downloadedPluginTrack(pluginId, media.remoteId) : null;
            return !!local && Array.from(local.artists || []).some(credit => String(credit).trim().toLowerCase() === name);
        });
    }

    function pluginReferenceForPath(path) {
        if (typeof path !== "string" || !path.startsWith("plugin://")) return null;
        const ref = path.slice("plugin://".length);
        const separator = ref.indexOf("/");
        if (separator <= 0 || separator >= ref.length - 1) return null;
        return { pluginId: ref.slice(0, separator), remoteId: ref.slice(separator + 1) };
    }

    function playPluginTrack(pluginId, item, preserveQueue = false) {
        return !!item && playPluginTracks(pluginId, [item], 0, preserveQueue);
    }

    function playPluginTracks(pluginId, items, startIndex, preserveQueue = false) {
        const list = items ? Array.from(items) : [];
        if (!list.length || list.length > 4000 || !Number.isInteger(startIndex)
                || startIndex < 0 || startIndex >= list.length) return false;
        const rows = list.map(item => {
            if (!item?.remoteId || (item.kind && item.kind !== "track")) return null;
            return { remoteId: String(item.remoteId), title: String(item.title || item.remoteId),
                     artists: Array.from(item.artists || []), album: String(item.album || ""),
                     durationMs: Math.max(0, Math.round(item.durationMs || 0)),
                     artworkUrl: String(item.artworkUrl || ""),
                     mimeType: String(item.mimeType || ""),
                     bitrate: Math.max(0, Math.round(item.bitrate || item.bitRate || 0)),
                     lossless: item.lossless === true };
        });
        if (rows.some(row => !row)) return false;
        const row = rows[startIndex];
        return startPluginPlayback({ pluginId: pluginId, remoteId: row.remoteId,
                                     title: row.title, rows: rows, startIndex: startIndex, preserveQueue: preserveQueue });
    }

    function unifiedQueueRowFor(track) {
        if (!track) return null;
        const ref = pluginReferenceForPath(track.path);
        const remote = !!ref || track._unifiedRemote === true;
        if (remote) {
            const media = track._remote || track;
            const pluginId = String(track._pluginId || ref?.pluginId || "");
            const remoteId = String(track.remoteId || media.remoteId || ref?.remoteId || "");
            if (!pluginId || !remoteId) return null;
            return {
                local: false,
                pluginId: pluginId,
                remoteId: remoteId,
                title: String(track.title || media.title || remoteId),
                artists: Array.from(track.artists || media.artists || []),
                album: String(track.albumTitle || track.album || media.album || ""),
                durationMs: Math.max(0, Math.round(Number(track.durationMs ?? media.durationMs ?? 0))),
                artworkUrl: String(track.artworkUrl || media.artworkUrl || ""),
                mimeType: String(track.mimeType || media.mimeType || ""),
                bitrate: Math.max(0, Math.round(Number(
                    track.bitrate || track.bitRate || media.bitrate || media.bitRate || 0))),
                lossless: track.lossless === true || media.lossless === true
            };
        }
        if (!(track.id > 0)) return null;
        return { local: true, trackId: track.id };
    }

    function playUnifiedTracks(list, startIndex) {
        const input = list ? Array.from(list) : [];
        if (!input.length || input.length > 4000 || !Number.isInteger(startIndex)
                || startIndex < 0 || startIndex >= input.length) return false;
        const rows = input.map(unifiedQueueRowFor);
        if (rows.some(row => !row)) return false;
        if (typeof core.playUnifiedTracks === "function") {
            return core.playUnifiedTracks(rows, startIndex);
        }
        const selected = rows[startIndex];
        if (!selected.local) {
            const group = [];
            let selectedIndex = 0;
            for (let i = 0; i < rows.length; ++i) {
                if (rows[i].local || rows[i].pluginId !== selected.pluginId) continue;
                if (i === startIndex) selectedIndex = group.length;
                group.push(input[i]._remote || input[i]);
            }
            return playPluginTracks(selected.pluginId, group, selectedIndex);
        }
        const locals = input.filter((_, index) => rows[index].local);
        const localIndex = rows.slice(0, startIndex).filter(row => row.local).length;
        playTracksList(locals, localIndex);
        return true;
    }

    function startPluginPlayback(selection) {
        if (!selection?.pluginId) return false;
        // The native worker checks the live stream grant before any network
        // request. Missing/uninstalled providers still return a correlated,
        // asynchronous error without touching the current playback.
        let started = false;
        failedPluginPlayback = null;
        if (selection.entryId) {
            const index = Array.from(queue || []).findIndex(row => row.entryId === selection.entryId);
            if (index < 0) return false;
            started = core.playPluginQueueIndex(selection.pluginId, index, selection.entryId);
        } else if (typeof core.playPluginTracks === "function") {
            started = core.playPluginTracks(selection.pluginId, selection.rows, selection.startIndex,
                                            selection.preserveQueue === true);
        } else if (selection.rows.length === 1) {
            const row = selection.rows[0];
            started = core.playPluginTrack(selection.pluginId, row.remoteId, row.title,
                                           row.artists.join(", "), row.album, row.durationMs,
                                           row.artworkUrl || "");
        }
        if (started) {
            pendingPluginPlayback = selection;
        } else {
            failedPluginPlayback = Object.assign({}, selection, {
                message: qsTr("No se pudo preparar esta pista. Vuelve a intentarlo.")
            });
        }
        return started;
    }

    function retryPluginPlayback() {
        return !!pluginPlaybackRetry && startPluginPlayback(failedPluginPlayback);
    }

    function selectPluginHomeSource(pluginId) {
        if (!homeSources.some(p => p.id === pluginId)) return false;
        preferredPluginHomeSourceId = pluginId;
        syncPreferredPluginHome();
        refreshPluginHome(false, false, pluginId);
        return true;
    }

    function refreshPluginHome(force, replaceInFlight, sourceId) {
        const id = sourceId || pluginHomeSourceId;
        const manifest = homeSources.find(p => p.id === id);
        if (!isReady || !internetEnabled || !manifest) return false;
        const prior = pluginHomeFor(id);
        if (replaceInFlight !== true && (prior.loading || (!force && prior.checked))) return false;
        const health = manifest.capabilities?.includes("health") && typeof core.checkPluginHealth === "function";
        setPluginHomeRecord(id, { loading: true, error: "", health: health ? "checking" : "unsupported" });
        if (health && core.checkPluginHealth(id) < 0) setPluginHomeRecord(id, { health: "unavailable" });
        if (typeof core.fetchPluginHome !== "function" || core.fetchPluginHome(id) < 0) {
            setPluginHomeRecord(id, { loading: false, checked: true,
                error: qsTr("No se pudo iniciar la carga del plugin.") });
            return false;
        }
        return true;
    }

    function normalizePluginHome(payload, pluginId) {
        // C++ signal maps expose nested lists as Qt sequences, not JS arrays.
        const list = value => Array.isArray(value) ? value
            : (value && typeof value.length === "number" ? Array.prototype.slice.call(value) : []);
        const normalizeItem = function (raw) {
            const item = raw || {};
            const kind = item.kind;
            if (!["artist", "album", "playlist", "track"].includes(kind)
                    || typeof item.remoteId !== "string" || !item.remoteId.trim()) return null;
            if (kind === "artist") {
                return { kind: kind, remoteId: item.remoteId || "", name: item.name || "",
                         artworkUrl: item.artworkUrl || "",
                         subscriberCount: item.subscriberCount || 0 };
            }
            if (kind === "album") {
                return { kind: kind, remoteId: item.remoteId || "", title: item.title || "",
                         artists: list(item.artists), year: item.year || 0,
                         artworkUrl: item.artworkUrl || "" };
            }
            if (kind === "playlist") {
                return { kind: kind, remoteId: item.remoteId || "", title: item.title || "",
                         trackCount: item.trackCount || 0, artworkUrl: item.artworkUrl || "" };
            }
            return { kind: "track", remoteId: item.remoteId || "", title: item.title || "",
                     artists: list(item.artists), album: item.album || "",
                     durationMs: item.durationMs || 0, artworkUrl: item.artworkUrl || "",
                     mimeType: item.mimeType || "", bitrate: item.bitrate || item.bitRate || 0,
                     lossless: item.lossless === true };
        };
        const shelves = [];
        const rawShelves = list(payload && payload.shelves);
        for (let i = 0; i < rawShelves.length; ++i) {
            const shelf = rawShelves[i] || {};
            const items = list(shelf.items).map(normalizeItem).filter(function (item) {
                return item !== null;
            });
            const title = String(shelf.title || "").trim();
            if (items.length === 0 || !title) continue;
            shelves.push({
                id: shelf.id || ("shelf-" + i),
                title: title,
                subtitle: shelf.subtitle || "",
                library: typeof shelf.library === "boolean" ? shelf.library : null,
                items: items
            });
        }
        return { pluginId: pluginId, shelves: shelves };
    }

    function pluginLibraryShelves(feed) {
        return Array.from(feed?.shelves || [])
            .filter(shelf => shelf?.library !== false);
    }

    function openPluginHomeDetail(pluginId, item) {
        const catalogueWasOpen = searchOpen;
        if (!item || !homeSources.some(p => p.id === pluginId) || !item.remoteId
                || !["artist", "album", "playlist"].includes(item.kind)
                || !preparePluginSource(pluginId)) return;
        searchQuery = "";
        pluginDetailFromHome = previousSection !== "search" && section === "search" && !catalogueWasOpen;
        if (item.kind === "artist")
            openPluginArtist(pluginId, item.remoteId, item.name || "");
        else if (item.kind === "album")
            openPluginAlbum(pluginId, item.remoteId, item.title || "");
        else if (item.kind === "playlist")
            openPluginPlaylist(pluginId, item.remoteId, item.title || "");
    }

    function pluginTrackDownloadKey(pluginId, remoteId) {
        return "plugin://" + pluginId + "/" + String(remoteId || "").trim();
    }

    function downloadedPluginTrack(pluginId, remoteId) {
        return trackById[library.savedPluginTracks?.[pluginTrackDownloadKey(pluginId, remoteId)]] || null;
    }

    function setTrackDownloadState(key, state, requestId = -1) {
        const next = Object.assign({}, trackDownloads);
        if (state) next[key] = {state: state, requestId: requestId};
        else delete next[key];
        trackDownloads = next;
    }

    function pluginTrackDownloadState(pluginId, remoteId) {
        const state = trackDownloads[pluginTrackDownloadKey(pluginId, remoteId)]?.state;
        if (state === "pending") return state;
        return downloadedPluginTrack(pluginId, remoteId) ? "saved" : state || "";
    }

    function downloadPluginTrack(pluginId, item) {
        if (!pluginId || !String(item?.remoteId || "").trim()) return;
        const key = pluginTrackDownloadKey(pluginId, item.remoteId);
        const local = downloadedPluginTrack(pluginId, item.remoteId);
        if (local) {
            revealPath(local.path);
            return;
        }
        if (trackDownloads[key]?.state === "pending") return;
        const request = core.downloadPluginTrack(
                pluginId,
                item.remoteId || "",
                item.title || "",
                (item.artists || []).join(", "),
                item.album || "",
                item.durationMs || 0,
                item.artworkUrl || "");
        if (request >= 0) {
            setTrackDownloadState(key, "pending", request);
            showToast(qsTr("Descarga iniciada en segundo plano."));
        } else {
            setTrackDownloadState(key, "failed");
        }
    }

    function albumDownloadKey(pluginId, remoteId) {
        return String(pluginId || "") + "|" + String(remoteId || "");
    }

    function albumDownloadState(pluginId, remoteId) {
        return albumDownloads[albumDownloadKey(pluginId, remoteId)] || null;
    }

    function savePluginAlbum(pluginId, remoteId, title) {
        if (!pluginId || !remoteId || typeof core.downloadPluginAlbum !== "function")
            return false;
        const key = albumDownloadKey(pluginId, remoteId);
        if (albumDownloads[key]?.state === "running") return false;
        if (core.downloadPluginAlbum(pluginId, remoteId) < 0) {
            showToast(qsTr("No se pudo iniciar el guardado del álbum."));
            return false;
        }
        const next = Object.assign({}, albumDownloads);
        next[key] = { state: "running", title: String(title || ""), message: "" };
        albumDownloads = next;
        showToast(qsTr("Guardando «%1» en segundo plano.").arg(title || qsTr("álbum")));
        return true;
    }

    function importPluginPlaylist(pluginId, remoteId) {
        if (!pluginLibraryImportAvailable(pluginId)) {
            showToast(pluginLibraryImportMessage(pluginId));
            return false;
        }
        if (core.importPluginPlaylist(pluginId, remoteId) >= 0) {
            showToast("Importando playlist…");
            return true;
        }
        return false;
    }

    function importPluginLikes(pluginId) {
        if (!pluginLibraryImportAvailable(pluginId)) {
            showToast(pluginLibraryImportMessage(pluginId));
            return false;
        }
        if (core.importPluginLikes(pluginId) >= 0) {
            showToast("Importando Me gusta…");
            return true;
        }
        return false;
    }

    function importPluginSubscriptions(pluginId) {
        if (!pluginLibraryImportAvailable(pluginId)) {
            showToast(pluginLibraryImportMessage(pluginId));
            return false;
        }
        if (core.importPluginSubscriptions(pluginId) >= 0) {
            showToast("Importando suscripciones…");
            return true;
        }
        return false;
    }

    function hasPinnedCataloguePackage(entry) {
        return /^[0-9a-fA-F]{64}$/.test(String(entry?.sha256 || ""));
    }

    function catalogueRequiresService(manifest) {
        if (manifest?.service != null) return true;
        return manifest?.runtime === "http" && manifest.allowLocalhost === true
            && (manifest.allowedDomains || []).length === 0;
    }

    function connectStreamingProvider(provider) {
        if (!provider || !provider.id) return false;
        const entry = provider.entry || null;
        const info = pluginById(provider.id);
        const outdated = !!(info && entry && info.manifest?.version !== entry.version);
        if (info && !outdated) return pluginServiceConnected(info) ? true : connectPlugin(provider.id);
        if (pluginInstalling || pluginConnecting) return false;
        if (entry && typeof installCatalogueAndConnect === "function")
            return installCatalogueAndConnect(entry);
        if (!info && (provider.origin === "bundled" || (!entry && provider.manifest))) {
            pluginConnectAfterInstallId = provider.id;
            if (typeof core.installBundledPlugin !== "function") {
                pluginConnectAfterInstallId = "";
                showToast("Esta versión no permite instalar plugins incluidos.");
                return false;
            }
            const started = installBundledPlugin(provider.id);
            if (!started) pluginConnectAfterInstallId = "";
            return started;
        }
        pluginConnectAfterInstallId = "";
        showToast("No se pudo identificar el origen de este plugin.");
        return false;
    }

    function installCatalogueAndConnect(entry) {
        if (!entry?.id) return false;
        const installed = pluginById(entry.id);
        if (installed && installed.manifest?.version === entry.version)
            return pluginServiceConnected(installed) ? true : connectPlugin(entry.id);
        if (pluginInstalling || pluginConnecting) return false;
        pluginConnectAfterInstallId = entry.id;
        const started = installMarketplacePlugin(entry);
        if (!started) pluginConnectAfterInstallId = "";
        return started;
    }

    function installMarketplacePlugin(entry) {
        if (!internetEnabled || !pluginCatalogueOnline || pluginInstalling || !entry?.id
                || !hasPinnedCataloguePackage(entry) || typeof core.installMarketplacePlugin !== "function") return false;
        pluginInstalling = true;
        pluginInstallingId = entry.id;
        if (core.installMarketplacePlugin(entry.id, entry.sha256) < 0) {
            pluginInstalling = false;
            pluginInstallingId = "";
            showToast(qsTr("La ficha cambió. Vuelve a revisar el plugin."));
            return false;
        }
        return true;
    }

    function addPluginRegistry(url) {
        const input = String(url || "").trim();
        const normalized = typeof core.normalizePluginRegistry === "function"
            ? core.normalizePluginRegistry(input) : ({ address: input });
        if (!normalized?.address) {
            showToast(normalized?.error || qsTr("El enlace del catálogo no es válido."));
            return false;
        }
        const address = normalized.address;
        const current = Array.from(settings.pluginRegistries || []);
        if (!current.includes(address)) {
            if (current.length >= 16) {
                showToast(qsTr("Quita un repositorio antes de añadir otro."));
                return false;
            }
            current.push(address);
            if (!setSetting("pluginRegistries", current)) return false;
        }
        return fetchMarketplace("add", address);
    }

    function removePluginRegistry(url) {
        const current = Array.from(settings.pluginRegistries || []).filter(item => item !== url);
        if (!setSetting("pluginRegistries", current)) return false;
        // Removing consent must not contact the remaining repositories.
        return fetchMarketplace("cache");
    }

    // ----- Letras locales: estado del motor, modelos y análisis de biblioteca -----
    function refreshLocalAlignStatus() {
        if (typeof core.refreshLocalAlignStatus === "function") {
            core.refreshLocalAlignStatus(settings.localSyncPlan || "lite");
        }
    }

    function openInternetSettings() {
        openSettings(6); // Integraciones → Acceso a Internet
    }

    function prepareLocalAlignModel(plan) {
        if (localAlignPreparing) return false;
        if (!internetEnabled) {
            showToast(qsTr("Abre Ajustes → Integraciones → Acceso a Internet para volver a conectarte."));
            return false;
        }
        if (typeof core.prepareLocalAlign !== "function") return false;
        localAlignActionError = "";
        localAlignPreparing = true;
        if (core.prepareLocalAlign(String(plan || settings.localSyncPlan || "lite")) < 0) {
            localAlignPreparing = false;
            localAlignActionError = qsTr("No se pudo iniciar la descarga del motor de letras.");
            return false;
        }
        return true;
    }

    function cancelLocalAlignDownload() {
        if (typeof core.cancelLocalAlignDownload === "function") {
            core.cancelLocalAlignDownload();
        }
        refreshLocalAlignStatus();
    }

    function removeLocalAlignModel() {
        if (localAlignRemoving) return false;
        if (typeof core.removeLocalAlignModel !== "function") return false;
        localAlignActionError = "";
        localAlignRemoving = true;
        if (core.removeLocalAlignModel() < 0) {
            localAlignRemoving = false;
            localAlignActionError = qsTr("No se pudo borrar el modelo local.");
            return false;
        }
        return true;
    }

    function setWhisperModel(modelId) {
        const id = String(modelId || "");
        if ((settings.whisperModelId || "") === id) return true;
        return setSetting("whisperModelId", id);
    }

    function startLibraryAlign() {
        if (aligningLibrary) return false;
        if (typeof core.startLibraryAlign !== "function") return false;
        if (!core.startLibraryAlign()) return false;
        showToast("Análisis de letras iniciado.");
        return true;
    }

    // ----- Lyrics -----
    function formatLrcTime(ms) {
        const centis = Math.round(Math.max(0, Number(ms) || 0) / 10);
        const mins = Math.floor(centis / 6000);
        const secs = Math.floor(centis / 100) % 60;
        return String(mins).padStart(2, "0") + ":" + String(secs).padStart(2, "0")
            + "." + String(centis % 100).padStart(2, "0");
    }

    function lyricsToLrc(lyrics) {
        if (!lyrics) return "";
        const lines = Array.from(lyrics.lines || []);
        if (!lines.length) return String(lyrics.text || "").trim();
        const output = [];
        for (const line of lines) {
            const words = Array.from(line.words || []).filter(word => word && !word.synthetic);
            let body = "";
            if (words.length) {
                body = words.map((word, index) => (index ? " " : "")
                    + "<" + formatLrcTime(word.timeMs) + ">" + String(word.text || "").trim()).join("");
            } else {
                body = String(line.text || "").trim();
            }
            if (!body) continue;
            output.push("[" + formatLrcTime(line.timeMs) + "]" + body);
        }
        return output.join("\n");
    }

    function setLyricsAlignment(key, requestId, state, error, path) {
        const next = Object.assign({}, lyricsAlignments);
        if (state === "idle") {
            delete next[key];
        } else {
            next[key] = {
                requestId: requestId,
                state: state,
                error: error || "",
                path: path || ""
            };
        }
        lyricsAlignments = next;
    }

    function alignmentJobForRequest(requestId) {
        for (const key of Object.keys(lyricsAlignments)) {
            const job = lyricsAlignments[key];
            if (job && job.requestId === requestId) return { key: key, job: job };
        }
        return null;
    }

    function alignmentTrackId(key) {
        const value = String(key || "");
        if (value.startsWith("p:")) return 0;
        return value.startsWith("i:") ? Number(value.slice(2)) : -1;
    }

    function forgetLyricsFetch(trackId) {
        if (lyricsFetches[trackId] !== undefined) {
            const next = Object.assign({}, lyricsFetches);
            delete next[trackId];
            lyricsFetches = next;
        }
    }

    function displayLyrics(trackId, lyrics) {
        if (currentId === trackId) {
            lyricsData = lyrics;
            lyricsError = "";
            lyricsTrackId = trackId;
            lyricsRevision = lyricsRevision + 1;
        }
    }

    function cacheLyricsResult(trackId, lyrics) {
        const next = Object.assign({}, lyricsCache);
        delete next[trackId];
        next[trackId] = lyrics;
        lyricsCache = capCacheMap(next, 80);
        displayLyrics(trackId, lyrics);
    }

    function setRemoteLyricsCache(path, lyrics) {
        if (!path) return;
        const next = Object.assign({}, remoteLyricsCache);
        if (lyrics && lyrics.text) {
            delete next[path];
            next[path] = lyrics;
            capCacheMap(next, 80);
        } else {
            delete next[path];
        }
        remoteLyricsCache = next;
    }

    function savedRemoteLyrics(path) {
        if (!path || typeof core.savedRemoteLyrics !== "function") return null;
        if (Object.prototype.hasOwnProperty.call(remoteLyricsCache, path))
            return remoteLyricsCache[path];
        const result = core.savedRemoteLyrics(path);
        const lyric = result && result.text ? result : null;
        const next = Object.assign({}, remoteLyricsCache);
        delete next[path];
        next[path] = lyric;
        remoteLyricsCache = capCacheMap(next, 80);
        return lyric;
    }

    function displayRemoteLyrics(lyrics, expectedPath) {
        const path = expectedPath || currentTrack?.path || pluginLyricPath;
        if (!currentTrack || !pluginWithoutLyrics(currentTrack)
            || (path && currentTrack.path !== path)) return;
        if (path && pluginLyricPath !== path) pluginLyricPath = path;
        lyricsData = lyrics || ({});
        lyricsTrackId = 0;
        if (lyricsData.text) lyricsError = "";
        lyricsRevision += 1;
    }

    function scheduleLyricsPreviousAvailabilityRefresh() {
        lyricsPreviousAvailable = false;
        if ((nowPlayingOpen || studioOpen) && currentTrack)
            lyricsPreviousTimer.restart();
        else
            lyricsPreviousTimer.stop();
    }

    function refreshLyricsPreviousAvailability() {
        lyricsPreviousTimer.stop();
        const track = currentTrack;
        if (!track || typeof core.lyricsPreviousAvailable !== "function") {
            lyricsPreviousAvailable = false;
            return;
        }
        const remote = pluginWithoutLyrics(track);
        lyricsPreviousAvailable = core.lyricsPreviousAvailable(
            remote ? 0 : track.id, String(track.path || "")) === true;
    }

    function ensureRemoteProviderBaseline(path, publish = true) {
        if (!path || typeof core.saveRemoteLyrics !== "function") return false;
        if (savedRemoteLyrics(path)?.text) return true;
        const provider = pluginLyricsCache[path];
        if (!provider?.text) return false;
        const lrc = lyricsToLrc(provider);
        if (!lrc.trim()) return false;
        const saved = core.saveRemoteLyrics(path, lrc, "plugin");
        if (!saved || !saved.text) return false;
        setRemoteLyricsCache(path, saved);
        if (publish && currentTrack?.path === path && pluginLyricPath === path) displayRemoteLyrics(saved, path);
        refreshLyricsPreviousAvailability();
        return true;
    }

    function ensureLyrics(force, alignAfterSearch) {
        const track = currentTrack;
        // Provider content stays tied to its case-sensitive path, not the
        // sentinel id shared by all remote tracks.
        if (pluginWithoutLyrics(track)) {
            ensurePluginLyrics(track, pluginReferenceForPath(track.path), force === true);
            scheduleAutomaticLyricsLookup();
            return;
        }
        if (!track || track.id === undefined || track.id === null) {
            lyricsData = ({});
            lyricsError = "";
            lyricsTrackId = -1;
            lyricsLoading = false;
            return;
        }
        if (lyricsTrackId !== track.id) {
            // A draft or a result from the previous track must not be displayed on this one.
            lyricsData = ({});
            lyricsError = "";
            lyricsTrackId = track.id;
            lyricsLoading = false;
        }
        if (!force && lyricsLookupFallback) return;
        const cached = lyricsCache[track.id];
        if (!force && cached) {
            if (cached.source === "embedded" && deferPlainLyrics(cached)) return;
            displayLyrics(track.id, cached);
            lyricsLoading = lyricsFetches[track.id] !== undefined;
            scheduleAutomaticLyricsLookup();
            return;
        }
        if (lyricsAligning) {
            return;
        }
        if (!force && lyricsFetches[track.id] !== undefined) {
            lyricsLoading = true;
            return;
        }

        const requestId = core.requestLyrics(track.id, force === true);
        if (requestId < 0) {
            forgetLyricsFetch(track.id);
            lyricsLoading = false;
            lyricsError = qsTr("No se pudo cargar la letra.");
            return;
        }
        const next = Object.assign({}, lyricsFetches);
        next[track.id] = { requestId, force: force === true, alignAfterSearch: alignAfterSearch === true };
        lyricsFetches = next;
        lyricsLoading = true;
        lyricsError = "";
    }

    function ensurePluginLyrics(track, ref, force) {
        if (!track) return;
        const path = String(track.path || "");
        if (pluginLyricPath !== path) {
            forgetPluginLyricsRequest();
            pluginLyricPath = path;
            lyricsData = ({});
            lyricsTrackId = 0;
            lyricsError = "";
            lyricsLoading = false;
        }
        const saved = savedRemoteLyrics(path);
        if (saved?.text) {
            displayRemoteLyrics(saved, path);
            refreshLyricsPreviousAvailability();
            scheduleAutomaticLyricsLookup();
            return;
        }
        if (!force && lyricsLookupFallback) return;
        const provider = pluginLyricsCache[path];
        if (!force && provider) {
            if (deferPlainLyrics(provider)) return;
            displayRemoteLyrics(provider, path);
            refreshLyricsPreviousAvailability();
            scheduleAutomaticLyricsLookup();
            return;
        }
        if (ref && pluginLyricsSupported) {
            if (!force && pluginLyricRequestId > 0) return;
            if (requestProviderLyrics(force === true, ref)) {
                scheduleAutomaticLyricsLookup();
                return;
            }
        }
        forgetPluginLyricsRequest();
        refreshLyricsPreviousAvailability();
        scheduleAutomaticLyricsLookup();
    }

    function requestProviderLyrics(force, expectedRef) {
        const track = currentTrack;
        const ref = expectedRef || pluginReferenceForPath(track?.path || "");
        if (!track || !ref || !pluginLyricsSupported) return false;
        if (pluginLyricPath !== track.path) pluginLyricPath = track.path;
        if (!force && pluginLyricRequestId > 0) return true;
        const requestId = core.requestPluginLyrics(ref.pluginId, ref.remoteId);
        if (requestId <= 0) {
            forgetPluginLyricsRequest();
            lyricsError = qsTr("No se pudo solicitar la letra al plugin.");
            return false;
        }
        pluginLyricRequestId = requestId;
        pluginLyricRequestForce = force === true;
        lyricsLoading = true;
        lyricsError = "";
        return true;
    }

    function forgetPluginLyricsRequest() {
        pluginLyricRequestId = 0;
        pluginLyricRequestForce = false;
        lyricsLoading = false;
    }

    function invalidatePluginLyrics(pluginId) {
        const prefix = "plugin://" + pluginId + "/";
        const cache = Object.assign({}, pluginLyricsCache);
        for (const path of Object.keys(cache)) {
            if (path.startsWith(prefix)) delete cache[path];
        }
        pluginLyricsCache = cache;
        if (pluginLyricPath.startsWith(prefix)) {
            forgetPluginLyricsRequest();
            const saved = savedRemoteLyrics(pluginLyricPath);
            if (saved?.text) displayRemoteLyrics(saved, pluginLyricPath);
            else if (lyricsData?.source === "plugin") lyricsData = ({});
        }
    }

    function openLyricsSearch() {
        return lookupBestLyrics(false, true);
    }

    function lyricsHasWordTiming(lyrics) {
        return lyrics?.hasWordTiming === true && Array.from(lyrics.lines || []).length > 0;
    }

    function lyricsScore(lyrics) {
        if (!String(lyrics?.text || "").trim()) return 0;
        const lines = Array.from(lyrics.lines || []);
        if (lyrics?.hasWordTiming === true && lines.length) return 3;
        if (lyrics?.isSynced === true && lines.length) return 2;
        return 1;
    }

    function lyricsLookupIdentity(track) {
        if (!track) return "";
        const title = String(track.title || "").trim();
        const artists = Array.from(track.artists || []).concat(track.albumArtists || [])
            .map(name => String(name || "").trim()).filter(Boolean).join(", ");
        if (!title || !artists) return "";
        return [lyricsKeyForTrack(track), title.toLowerCase(), artists.toLowerCase(),
                String(track.durationMs || 0)].join("|");
    }

    function cacheLyricsLookup(identity, versions) {
        if (!identity) return;
        const next = Object.assign({}, lyricsLookupCache);
        next[identity] = { versions: Array.from(versions || []) };
        const keys = Object.keys(next);
        for (let i = 0; i < keys.length - 48; ++i) delete next[keys[i]];
        lyricsLookupCache = next;
    }

    function deferPlainLyrics(lyrics) {
        if (lyricsData?.text || lyricsScore(lyrics) !== 1) return false;
        // A user-initiated best-version lookup may already be waiting on this
        // provider. Its result should still compete with the first plain text.
        if (lyricComparisonRequest > 0 && lyricComparisonAuto) {
            lyricsLookupFallback = lyrics;
            lyricsLoading = true;
            return true;
        }
        return automaticLyricsLookupEligible() && lookupBestLyrics(true, false, lyrics);
    }

    function publishLyricsLookupFallback(fallback) {
        if (!fallback || lyricsData?.text || lyricsAligning) return false;
        if (pluginLyricsTrack) displayRemoteLyrics(fallback, lyricComparisonPath);
        else cacheLyricsResult(lyricComparisonTrackId, fallback);
        refreshLyricsPreviousAvailability();
        return true;
    }

    function discardLyricsLookup() {
        lyricsLookupFallback = null;
        pendingRemoteLyricVersion = null;
        if (lyricComparisonAuto) {
            lyricComparisonRequest = -1;
            lyricComparisonAuto = false;
            lyricComparisonSilent = false;
            lyricsBackgroundLookup = false;
            lyricsLoading = false;
        }
    }

    function automaticLyricsLookupEligible() {
        const track = currentTrack;
        if (!track || lyricsAligning || lyricComparisonOpen) return false;
        if (!(nowPlayingOpen || studioOpen)) return false;
        if (lyricsAutoLookupSuppressed) return false;
        if (internetEnabled !== true || settings.downloadLyricsOnline !== true) return false;
        if (typeof core.compareLyrics !== "function") return false;
        // Let the first source finish and never revise already visible lyrics
        // behind the listener's back. Native local lookup already tried LRCLIB
        // if it could not find an embedded or saved version.
        if (lyricsLoading || lyricComparisonRequest > 0 || lyricsData?.text) return false;
        if (pluginWithoutLyrics(track)) {
            if (!canCompareRemoteLyrics || savedRemoteLyrics(track.path)?.text) return false;
        } else if (!(track.id > 0) || lyricsData?.source === "none") {
            return false;
        }
        return !!lyricsLookupIdentity(track);
    }

    function scheduleAutomaticLyricsLookup() {
        if (!automaticLyricsLookupEligible()) {
            lyricsAutoLookup.stop();
            return false;
        }
        lyricsAutoLookup.restart();
        return true;
    }

    function runAutomaticLyricsLookup() {
        if (!automaticLyricsLookupEligible() || lyricComparisonRequest > 0) return false;
        return lookupBestLyrics(true, false);
    }

    function lookupBestLyrics(fromAuto, force, fallback) {
        const track = currentTrack;
        if (!track || lyricsAligning) return false;
        const silent = fromAuto === true;
        if (silent && lyricComparisonOpen) return false;
        const online = internetEnabled && settings.downloadLyricsOnline === true;
        const canCompare = online && typeof core.compareLyrics === "function"
            && (pluginWithoutLyrics(track) ? canCompareRemoteLyrics : track.id > 0);
        if (!canCompare) {
            if (!silent) {
                if (pluginLyricsTrack) {
                    if (pluginLyricsSupported) requestProviderLyrics(true);
                    else showToast(online
                        ? qsTr("El plugin no ofrece los datos necesarios para buscar esta letra.")
                        : qsTr("La búsqueda en línea está apagada. Revísala en Ajustes → Integraciones."));
                } else {
                    requestLyrics(false);
                }
            }
            return false;
        }
        const identity = lyricsLookupIdentity(track);
        if (silent && !identity) return false;
        if (!force && identity
            && Object.prototype.hasOwnProperty.call(lyricsLookupCache, identity)) {
            const cached = lyricsLookupCache[identity];
            const best = bestLyricVersion(cached?.versions || []);
            if (best && lyricsScore(best.lyrics) > lyricsScore(fallback))
                return applyAutomaticLyricVersion(best, true);
            return false;
        }
        if (silent && lyricComparisonRequest > 0) return false;
        lyricComparisonRequest = -1;
        lyricComparisonVersions = [];
        lyricComparisonError = "";
        lyricComparisonDetail = "";
        lyricComparisonTrackId = track.id;
        lyricComparisonPath = String(track.path || "");
        lyricComparisonAuto = true;
        lyricComparisonSilent = silent;
        lyricComparisonOpen = false;
        if (track.id > 0) forgetLyricsFetch(track.id);
        const id = core.compareLyrics(track.id, lyricComparisonPath);
        if (!(id > 0)) {
            lyricComparisonAuto = false;
            lyricComparisonSilent = false;
            lyricsBackgroundLookup = false;
            lyricsLoading = false;
            if (!silent) {
                lyricsError = qsTr("No se pudo buscar la letra en línea.");
                showToast(lyricsError);
            }
            return false;
        }
        lyricComparisonRequest = id;
        if (fallback) lyricsLookupFallback = fallback;
        lyricsBackgroundLookup = silent;
        lyricsLoading = !silent || !String(lyricsData?.text || "").trim();
        if (!silent) lyricsError = "";
        return true;
    }

    function bestLyricVersion(versions) {
        let best = null;
        let bestScore = 0;
        for (const version of Array.from(versions || [])) {
            const lyrics = version?.lyrics || ({});
            const score = lyricsScore(lyrics);
            // LRCLIB sends no LRC field for a valid plain-only match.
            if (score > 1 && !String(version?.lrc || "").trim()) continue;
            if (score > bestScore) {
                best = version;
                bestScore = score;
            }
        }
        return best;
    }

    function applyLyricVersionRecord(version, automatic) {
        const track = currentTrack;
        if (!track || lyricsAligning || !version) return false;
        const isRemote = pluginWithoutLyrics(track);
        const path = String(track.path || "");
        const lrc = String(version.lrc || lyricsToLrc(version.lyrics) || "");
        if (!lrc.trim()) return false;
        const source = version.lyrics?.source || "lrclib";
        let applied = null;
        if (typeof core.applyLyricsVersion === "function") {
            if (isRemote) ensureRemoteProviderBaseline(path, false);
            applied = core.applyLyricsVersion(isRemote ? 0 : track.id, path, lrc, source);
        } else if (isRemote) {
            ensureRemoteProviderBaseline(path, false);
            if (typeof core.saveRemoteLyrics === "function")
                applied = core.saveRemoteLyrics(path, lrc, source);
        } else if (typeof core.saveLyrics === "function") {
            if (!core.saveLyrics(track.id, lrc, false)) return false;
            applied = Object.assign({}, version.lyrics, { text: version.lyrics?.text || "" });
        }
        if (!applied || !applied.text) {
            if (!automatic) showToast(qsTr("No se pudo guardar la letra."));
            return false;
        }
        if (isRemote) {
            setRemoteLyricsCache(path, applied);
            if (currentTrack?.path === path) displayRemoteLyrics(applied, path);
        } else {
            cacheLyricsResult(track.id, applied);
        }
        refreshLyricsPreviousAvailability();
        if (!automatic)
            showToast(isRemote ? qsTr("Letra guardada para esta pista.") : qsTr("Letra actualizada."));
        return true;
    }

    function applyAutomaticLyricVersion(version, silent) {
        const track = currentTrack;
        if (!track || !version) return false;
        const candidateScore = lyricsScore(version.lyrics);
        const currentScore = lyricsScore(lyricsData);
        if (candidateScore <= currentScore && currentScore > 0) {
            if (silent !== true) {
                showToast(currentScore >= 2
                    ? qsTr("La letra ya está sincronizada.")
                    : qsTr("No hay una versión mejor para esta canción."));
            }
            return false;
        }
        const ok = applyLyricVersionRecord(version, true);
        if (ok) {
            if (silent !== true) {
                showToast(version.lyrics?.isSynced
                    ? qsTr("Letra sincronizada desde LRCLIB.")
                    : qsTr("Letra encontrada en LRCLIB."));
            }
        } else if (silent !== true) {
            lyricsError = qsTr("No se pudo guardar la letra encontrada.");
        }
        return ok;
    }

    function requestLyrics(alignAfterSearch) {
        if (!currentTrack || lyricsAligning) return;
        if (pluginLyricsTrack) {
            if (internetEnabled && settings.downloadLyricsOnline === true && canCompareRemoteLyrics)
                lookupBestLyrics(false);
            else if (pluginLyricsSupported) requestProviderLyrics(true);
            return;
        }
        setLyricsAlignment(currentLyricsKey, -1, "idle", "");
        ensureLyrics(true, alignAfterSearch === true && settings.downloadLyricsOnline === true);
    }

    // Keep the three legacy actions distinct: align the reference, repair its
    // timings, or regenerate text from the audio.
    function alignForStudio(repairTiming, regenerate) {
        requestAlignment(repairTiming, regenerate, true);
    }

    function discardAlignmentProposal() {
        const id = currentLyricsAlignment?.requestId;
        if (!studioProposals[id]) return;
        const jobs = Object.assign({}, studioProposals);
        jobs[id] = {discarded: true};
        studioProposals = jobs;
    }

    function requestAlignment(repairTiming, regenerate, proposal) {
        const track = currentTrack;
        if (!track || lyricsAligning) {
            return;
        }
        const key = lyricsKeyForTrack(track);
        const isRemote = pluginWithoutLyrics(track);
        if (isRemote) {
            if (!String(track.path || "").startsWith("plugin://")) return;
        } else if (!(track.id > 0)) {
            return;
        }
        const currentLyrics = isRemote
            ? (pluginLyricPath === track.path && lyricsData.text ? lyricsData : null)
            : (lyricsTrackId === track.id && lyricsData.text ? lyricsData : null);
        if (isRemote && !regenerate && currentLyrics && typeof core.saveRemoteLyrics === "function")
            ensureRemoteProviderBaseline(track.path);
        const status = core.requestAlignment(isRemote ? 0 : track.id, JSON.stringify({
            reference: currentLyrics,
            repairTiming: repairTiming === true || proposal === true,
            proposal: proposal === true,
            regenerate: regenerate === true,
            expectedPath: String(track.path || "")
        }));
        if (!(status.requestId > 0)) {
            setLyricsAlignment(key, -1, "failed",
                               status.error || qsTr("No se pudo iniciar la sincronización."),
                               String(track.path || ""));
            return;
        }
        if (proposal === true) {
            const jobs = Object.assign({}, studioProposals);
            jobs[status.requestId] = {discarded: false};
            studioProposals = jobs;
        }
        // Ignore an older, overlapping lookup; its response must not overwrite karaoke timings.
        if (!isRemote) forgetLyricsFetch(track.id);
        lyricsLoading = false;
        lyricsError = "";
        setLyricsAlignment(key, status.requestId, "running", "", String(track.path || ""));
    }

    function compareCurrentLyrics() {
        if (!currentTrack) return false;
        if (currentTrack.id <= 0 && !canCompareRemoteLyrics) {
            showToast(qsTr("El plugin no ofrece el título, artista o duración para comparar esta grabación."));
            return false;
        }
        if (!internetEnabled || settings.downloadLyricsOnline !== true
            || typeof core.compareLyrics !== "function") {
            showToast(qsTr("La búsqueda en línea está apagada. Revísala en Ajustes → Integraciones."));
            return false;
        }
        lyricComparisonVersions = [];
        lyricComparisonError = "";
        lyricComparisonDetail = "";
        lyricComparisonTrackId = currentTrack.id;
        lyricComparisonPath = String(currentTrack.path || "");
        publishLyricsLookupFallback(lyricsLookupFallback);
        discardLyricsLookup();
        lyricComparisonOpen = true;
        lyricComparisonRequest = core.compareLyrics(currentTrack.id, lyricComparisonPath);
        if (lyricComparisonRequest <= 0)
            lyricComparisonError = qsTr("No se pudo iniciar la comparación.");
        return lyricComparisonRequest > 0;
    }

    function useLyricVersion(version, expectedTrack) {
        if (!lyricComparisonOpen || !currentTrack || currentTrack.id !== lyricComparisonTrackId
            || (lyricComparisonPath && currentTrack.path !== lyricComparisonPath)
            || currentTrack.id !== expectedTrack || lyricsAligning || !version?.lyrics?.isSynced
            || !version.lrc?.trim() || !lyricComparisonVersions.some(item => item.lrc === version.lrc))
            return false;
        if (!applyLyricVersionRecord(version, false)) return false;
        lyricComparisonOpen = false;
        return true;
    }

    function restoreCurrentLyricsVersion() {
        const track = currentTrack;
        if (!track) return false;
        const isRemote = pluginWithoutLyrics(track);
        const path = String(track.path || "");
        let restored = null;
        if (typeof core.restoreLyricsVersion === "function")
            restored = core.restoreLyricsVersion(isRemote ? 0 : track.id, path);
        else if (isRemote && typeof core.restoreRemoteLyrics === "function")
            restored = core.restoreRemoteLyrics(path);
        if (!restored || !restored.text) {
            refreshLyricsPreviousAvailability();
            showToast(qsTr("No hay una versión anterior para restaurar."));
            return false;
        }
        discardLyricsLookup();
        if (isRemote) {
            forgetPluginLyricsRequest();
            setRemoteLyricsCache(path, restored);
            if (currentTrack?.path === path) displayRemoteLyrics(restored, path);
        } else {
            cacheLyricsResult(track.id, restored);
        }
        refreshLyricsPreviousAvailability();
        showToast(qsTr("Letra anterior restaurada."));
        return true;
    }

    function restoreRemoteLyrics() {
        return restoreCurrentLyricsVersion();
    }

    function stageLyricVersion(version) {
        if (!lyricComparisonOpen || !currentTrack
            || (lyricComparisonPath && currentTrack.path !== lyricComparisonPath)
            || !version?.lyrics?.isSynced || !version.lyrics.lines?.length)
            return false;
        stagedLyricVersion = {
            trackId: currentTrack.id,
            path: String(currentTrack.path || ""),
            lines: version.lyrics.lines,
            estimated: false
        };
        lyricComparisonOpen = false;
        studioOpen = true;
        return true;
    }

    function saveLyrics(lrc, sidecar) {
        const track = currentTrack;
        if (!track || lyricsAligning || !String(lrc || "").trim()) {
            showToast(qsTr("La letra todavía no está lista para guardar en esta pista."));
            return false;
        }
        if (pluginWithoutLyrics(track)) {
            if (pluginLyricPath !== track.path || lyricsTrackId !== 0) {
                showToast(qsTr("La letra todavía no está lista para guardar en esta pista."));
                return false;
            }
            if (typeof core.saveRemoteLyrics !== "function") return false;
            const saved = core.saveRemoteLyrics(track.path, lrc, "manual");
            if (!saved || !saved.text) {
                showToast(qsTr("No se pudo guardar la letra."));
                return false;
            }
            discardLyricsLookup();
            forgetPluginLyricsRequest();
            setRemoteLyricsCache(track.path, saved);
            displayRemoteLyrics(saved, track.path);
            refreshLyricsPreviousAvailability();
            showToast(qsTr("Letra guardada para esta pista."));
            return true;
        }
        if (track.id <= 0 || lyricsTrackId !== track.id) {
            showToast(qsTr("La letra todavía no está lista para guardar en esta pista."));
            return false;
        }
        const saved = core.saveLyrics(track.id, lrc, sidecar === true);
        if (saved) refreshLyricsPreviousAvailability();
        return saved;
    }

    function exportLyricsCopy(destination, lrc) {
        if (!currentTrack || currentTrack.id <= 0 || !lrc.trim()) return false;
        if (!core.exportLyricsCopy(currentTrack.id, destination, lrc)) return false;
        showToast(qsTr("Se exportó una copia. La letra activa no cambió."));
        return true;
    }

    // ----- Artist info / AutoEQ -----
    function loadArtistInfo(name, force) {
        // A visit can only fetch profiles if automatic artist info is enabled.
        name = String(name || "").trim();
        const manual = force === true;
        if (manual && !internetEnabled) {
            showToast(qsTr("Activa Internet para actualizar la ficha del artista."));
            return;
        }
        if (!name || (!manual && settings.downloadArtistInformation !== true)) {
            return;
        }
        const key = name.toLowerCase();
        if (!manual && artistInfoCache[key]) {
            return;
        }
        artistInfoLoading = name;
        const requestId = core.requestArtistInfo(name, manual ? 0 : -1);
        if (requestId < 0) {
            artistInfoUnavailable = key;
            artistInfoLoading = "";
        }
    }

    property var pluginArtistPhotos: ({})
    property bool pluginArtistPhotosHydrated: false
    property bool pluginArtistPhotosDirty: false
    property var pluginPhotoTokens: ({})
    property var pluginPhotoFailed: ({})
    // Provider-scoped requests, at most two concurrently. Nothing here registers
    // tracks, changes a playlist, or persists an identity inferred by the UI.
    property int artistSourceRevision: 0
    readonly property var eligibleArtistSources: (internetEnabled ? searchSources :
        (plugins || []).filter(p => p.enabled && p.manifest?.capabilities?.includes("search"))
            .map(p => p.manifest)).filter(s => !s.sessionOnly && !pluginAuthBusy[s.id])
    property int artistSourceGeneration: 0
    property string artistSourceName: ""
    property var artistSourceCatalogs: ({})
    property var artistSourcePending: ({})
    property var artistSourceQueue: []

    function beginArtistSources(name) {
        artistSourceGeneration++;
        if (typeof core.setArtistSourceGeneration === "function")
            core.setArtistSourceGeneration(artistSourceGeneration);
        artistSourceName = name;
        artistSourceCatalogs = {};
        artistSourcePending = {};
        artistSourceQueue = [];
        return artistSourceGeneration;
    }
    function artistSourceAllowed(provider) {
        return eligibleArtistSources.some(s => s.id === provider);
    }
    function loadArtistSources(ids) {
        if (!artistSourceName || typeof core.requestArtistSourceCatalog !== "function") return;
        artistSourceQueue = ids.filter(id => artistSourceAllowed(id));
        pumpArtistSources();
    }
    function pumpArtistSources() {
        while (artistSourceQueue.length && Object.keys(artistSourcePending).length < 2) {
            const provider = artistSourceQueue[0];
            artistSourceQueue = artistSourceQueue.slice(1);
            if (!artistSourceAllowed(provider)) continue;
            const id = core.requestArtistSourceCatalog(artistSourceName, provider, artistSourceGeneration);
            if (id > 0) {
                const pending = Object.assign({}, artistSourcePending);
                pending["@" + provider] = id;
                artistSourcePending = pending;
            }
        }
    }
    function acceptArtistSourceCatalog(artist, provider, generation, requestId, payload) {
        const key = "@" + provider;
        if (generation !== artistSourceGeneration || artist !== artistSourceName
                || artistSourcePending[key] !== requestId) return;
        const pending = Object.assign({}, artistSourcePending);
        delete pending[key];
        artistSourcePending = pending;
        if (artistSourceAllowed(provider) && payload?.providerId === provider
                && ["fresh","stale","offline"].includes(payload.status)
                && ["exactMap","releases"].includes(payload.evidence)
                && payload.remoteArtistId && payload.detail?.artist?.remoteId === payload.remoteArtistId
                && (internetEnabled || payload.status === "offline")) {
            const next = Object.assign({}, artistSourceCatalogs);
            next[key] = payload;
            artistSourceCatalogs = next;
        }
        pumpArtistSources();
    }



    function mergeCachedArtistPhotos(rawMap) {
        if (!rawMap || typeof rawMap !== "object") return;
        const merged = Object.assign({}, rawMap, pluginArtistPhotos);
        const same = Object.keys(merged).length === Object.keys(pluginArtistPhotos).length
            && Object.keys(merged).every(k => pluginArtistPhotos[k] === merged[k]);
        if (!same) pluginArtistPhotos = capCacheMap(merged, 500);
    }

    function hydratePluginArtistPhotos() {
        if (typeof core.cachedArtistPhotos === "function") {
            const sqlitePhotos = core.cachedArtistPhotos();
            if (sqlitePhotos && typeof sqlitePhotos === "object") {
                mergeCachedArtistPhotos(sqlitePhotos);
            }
            pluginArtistPhotosHydrated = true;
            return;
        }
        const persisted = settings?.pluginArtistPhotos;
        if (!persisted || typeof persisted !== "object") return;
        mergeCachedArtistPhotos(persisted);
        pluginArtistPhotosHydrated = true;
    }

    onSettingsChanged: {
        if (!pluginArtistPhotosHydrated) hydratePluginArtistPhotos();
    }

    Timer {
        id: pluginPhotoSaveTimer
        interval: 800
        onTriggered: store.flushPluginArtistPhotos()
    }

    function flushPluginArtistPhotos() {
        if (!pluginArtistPhotosDirty || !isReady || typeof setSetting !== "function") return;
        pluginArtistPhotosDirty = false;
        // When ciacco-core's SQLite plugin_artist_cache is active, persistence is handled in Rust.
        if (typeof core.cachedArtistPhotos === "function") return;
        setSetting("pluginArtistPhotos", capCacheMap(pluginArtistPhotos, 250));
    }

    function artistPhotoKey(name) {
        return String(name || "").trim().toLowerCase().normalize("NFD")
            .replace(/([a-z])[\u0300-\u036f]+/g, "$1")
            .replace(/\s*-\s*topic$/i, "")
            .replace(/[.,·]+/g, " ").replace(/\s+/g, " ").trim();
    }

    function pluginArtistPhotoFor(name) {
        if (internetEnabled === false || !name) return "";
        const key = artistPhotoKey(name);
        return key ? (pluginArtistPhotos[key] || "") : "";
    }

    function rememberPluginArtistPhoto(name, url) {
        const key = artistPhotoKey(name);
        const clean = String(url || "").trim();
        if (!key || !/^https?:\/\//i.test(clean) || pluginArtistPhotos[key] === clean) return;
        const next = Object.assign({}, pluginArtistPhotos);
        delete next[key];
        next[key] = clean;
        pluginArtistPhotos = capCacheMap(next, 500);
        if (typeof core.cachedArtistPhotos !== "function") {
            pluginArtistPhotosDirty = true;
            pluginPhotoSaveTimer.restart();
        }
    }

    function requestPluginArtistPhotoFallback(name) {
        // The library artist view uses the verified, provider-scoped resolver.
        // Never launch the legacy name-photo fallback on its behalf.
        if (section === "artists" || internetEnabled !== true || settings.downloadArtistInformation !== true) return;
        const clean = String(name || "").trim();
        const key = artistPhotoKey(clean);
        if (!key || pluginArtistPhotos[key] || pluginPhotoFailed[key] > Date.now()) return;
        if (typeof core.warmArtistPhotos === "function") {
            core.warmArtistPhotos([clean], 1);
            return;
        }
        if (typeof core.searchPluginCatalog !== "function") return;
        for (const pending of Object.values(pluginPhotoTokens)) {
            if (pending?.key === key) return;
        }
        const candidates = (searchSources || []).filter(source =>
            !source.sessionOnly && source.capabilities?.includes("search")
            && (!pluginAuthBusy || !pluginAuthBusy[source.id]));
        const source = candidates.find(row => row.id === "yt-music" || row.id === "ytm-bridge") || candidates[0];
        if (!source) return;
        const token = core.searchPluginCatalog(source.id, clean, "artist", 0);
        if (token > 0) {
            const next = Object.assign({}, pluginPhotoTokens);
            next[String(token)] = { key: key, name: clean, sourceId: source.id,
                searchKind: "artist", canFallbackAll: source.runtime === "http" && (source.capabilities || []).includes("home") };
            pluginPhotoTokens = next;
        }
    }

    function handlePluginArtistPhotoReply(token, result, error) {
        const tokenKey = String(token);
        const entry = pluginPhotoTokens[tokenKey];
        if (!entry) return false;
        const pending = Object.assign({}, pluginPhotoTokens);
        delete pending[tokenKey];
        if (!error && result?.items?.length) {
            const artistsWithArt = result.items.filter(item =>
                item?.kind === "artist" && /^https?:\/\//i.test(String(item.artworkUrl || "")));
            let matches = artistsWithArt.filter(item => artistPhotoKey(item.name) === entry.key);
            if (!matches.length && entry.key.length >= 4) {
                matches = artistsWithArt.filter(item => {
                    const candidate = artistPhotoKey(item.name);
                    return candidate.length >= 4
                        && ((" " + candidate + " ").includes(" " + entry.key + " ")
                            || (" " + entry.key + " ").includes(" " + candidate + " "));
                });
            }
            if (matches.length >= 1) {
                pluginPhotoTokens = pending;
                rememberPluginArtistPhoto(entry.name, matches[0].artworkUrl);
                return true;
            }
        }
        if (entry.searchKind !== "all" && entry.canFallbackAll && typeof core.searchPluginCatalog === "function") {
            const fallbackToken = core.searchPluginCatalog(entry.sourceId, entry.name, "all", 0);
            if (fallbackToken > 0) {
                pending[String(fallbackToken)] = Object.assign({}, entry, { searchKind: "all" });
                pluginPhotoTokens = pending;
                return true;
            }
        }
        pluginPhotoTokens = pending;
        const failed = Object.assign({}, pluginPhotoFailed);
        failed[entry.key] = Date.now() + 60000;
        pluginPhotoFailed = failed;
        return true;
    }

    function artistInfoFor(name) {
        return name ? (artistInfoCache[name.trim().toLowerCase()] || null) : null;
    }

    function usableArtistPortrait(key, info) {
        return String(info?.name || "").trim().toLowerCase() === key
            && /^file:\/\/\/(?!\/)/i.test(fileUrl(info?.imagePath));
    }

    // Portraits for the artists on screen, two at a time. Each call replaces
    // the pending window so fast scrolling never queues every artist passed.
    function prefetchArtistPhotos(names) {
        if (!internetEnabled || settings.downloadArtistInformation !== true) names = [];
        const pending = Object.assign({}, artistPrefetchPending);
        for (const queued of artistPrefetchQueue) {
            delete pending[queued.toLowerCase()];
        }
        const queue = [];
        for (const raw of names || []) {
            const name = String(raw || "").trim();
            const key = name.toLowerCase();
            if (!key || usableArtistPortrait(key, artistInfoCache[key])
                || pending[key] || artistPrefetchFailed[key] > Date.now()) {
                continue;
            }
            pending[key] = true;
            queue.push(name);
        }
        artistPrefetchPending = pending;
        artistPrefetchQueue = queue;
        drainArtistPrefetch();
    }

    function drainArtistPrefetch() {
        if (!internetEnabled || settings.downloadArtistInformation !== true) {
            // A request already in flight may finish after consent changes.
            // Drop queued names, without losing accounting for in-flight names.
            if (artistPrefetchQueue.length) {
                const pending = Object.assign({}, artistPrefetchPending);
                for (const name of artistPrefetchQueue) delete pending[name.toLowerCase()];
                artistPrefetchQueue = [];
                artistPrefetchPending = pending;
            }
            return;
        }
        while (artistPrefetchActive < 2 && artistPrefetchQueue.length > 0) {
            const queue = artistPrefetchQueue.slice();
            const name = queue.shift();
            const key = name.toLowerCase();
            artistPrefetchQueue = queue;
            if (core.requestArtistInfo(name, -1) < 0) {
                const pending = Object.assign({}, artistPrefetchPending);
                delete pending[key];
                artistPrefetchPending = pending;
                const failed = Object.assign({}, artistPrefetchFailed);
                failed[key] = Date.now() + 30000;
                artistPrefetchFailed = failed;
                continue;
            }
            artistPrefetchActive += 1;
        }
    }

    function finishArtistPrefetch(artist) {
        const key = String(artist || "").toLowerCase();
        if (!artistPrefetchPending[key]) {
            return;
        }
        const pending = Object.assign({}, artistPrefetchPending);
        delete pending[key];
        artistPrefetchPending = pending;
        artistPrefetchActive = Math.max(0, artistPrefetchActive - 1);
        drainArtistPrefetch();
    }

    function clearArtistPrefetchFailures() {
        if (Object.keys(artistPrefetchFailed).length > 0) {
            artistPrefetchFailed = {};
        }
    }

    function previewAutoEqFile(url) {
        return core.previewAutoEqFile(url);
    }

    function searchAutoEq(query) {
        autoEqSearching = true;
        if (core.searchAutoEq(query) < 0) {
            autoEqSearching = false;
        }
    }

    function loadAutoEqProfile(path) {
        if (core.loadAutoEqProfile(path) < 0) {
            showToast("No se pudo cargar el perfil AutoEQ.");
        }
    }

    function applyAutoEqProfile(profile) {
        if (!profile) {
            return;
        }
        const next = clone(settings);
        if (!next.equalizer) {
            next.equalizer = {};
        }
        next.equalizer.autoEq = profile;
        next.equalizer.autoEqEnabled = true;
        next.equalizer.enabled = true;
        saveSettings(next);
        showToast("AutoEQ aplicado: " + (profile.name || "perfil"));
    }

    // ----- Similar tracks -----
    function showSimilarTracks(track) {
        if (!track) {
            return;
        }
        similarTrackTitle = track.title;
        similarTracks = core.similarTracks(track.id, 8);
        similarOpen = true;
    }

    // ----- Theme -----
    function applyTheme() {
        const config = settings || {};
        const mode = config.theme === "light"
                ? "light"
                : (config.theme === "system" ? (core.systemDark ? "dark" : "light") : "dark");
        Theme.light = mode === "light";
        Theme.motion = !config.reducedMotion && !config.liteMode;
        Theme.glassBlur = !config.liteMode;
        // The fallback applies when following artwork, independently of light/dark mode.
        let accent = (config.followAlbumCoverColor ? config.fallbackAccentColor : config.accentColor)
                     || String(Theme.defaultAccent);
        let ambient = Theme.light ? "#e6e6eb" : "#18181b";
        let hasAmbient = false;
        if (currentTrack && currentTrack.artworkId) {
            // A miss is null; before a new local cover resolves keep the whole previous palette.
            const key = currentTrack.artworkId;
            const resolved = Object.prototype.hasOwnProperty.call(coverPaletteCache, key);
            const cached = resolved ? coverPaletteCache[key]
                                    : (config.followAlbumCoverColor && localCoverPalettePath(key)
                                       ? displayedCoverPalette : null);
            if (resolved) displayedCoverPalette = cached;
            if (cached && cached.accent) {
                ambient = cached.accent;
                hasAmbient = true;
                if (config.followAlbumCoverColor) {
                    accent = cached.accent;
                }
            }
        }
        if (!config.followAlbumCoverColor || !currentTrack?.artworkId
            || !localCoverPalettePath(currentTrack.artworkId)) displayedCoverPalette = null;
        Theme.accentColor = accent;
        Theme.accentTextColor = Theme.readableInk(Theme.accent);
        Theme.ambientColor = ambient;
        Theme.hasAmbientColor = hasAmbient;

        // Missing or near-neutral artwork uses a neutral bloom matched to the theme.
        const bloom = deriveBloomStops(hasAmbient ? ambient : accent, Theme.light, hasAmbient);
        Theme.ambient2Color = bloom.ambient2;
        Theme.bloomLowColor = bloom.low;
        Theme.bloomMidColor = bloom.mid;
        Theme.bloomHighColor = bloom.high;
    }

    function deriveBloomStops(hexColor, isLight, hasColor) {
        const c = Qt.color(hexColor);
        const h = c.hslHue >= 0 ? c.hslHue : 0;
        const s = c.hslSaturation;
        if (!hasColor || s < 0.08) {
            return isLight
                ? { ambient2: "#eef1f7", low: "#8f9bb0", mid: "#a6b2c6", high: "#c7d1e0" }
                : { ambient2: "#1c1c20", low: "#52525b", mid: "#71717a", high: "#a1a1aa" };
        }
        const wrap = function (v) { return ((v % 1) + 1) % 1; };
        const sat = isLight ? Math.min(0.42, Math.max(0.18, s * 0.65)) : Math.min(0.72, Math.max(0.28, s * 0.92));
        const lBase = isLight ? 0.72 : 0.44;
        return {
            ambient2: Qt.hsla(wrap(h + 40 / 360), sat * 0.55, isLight ? 0.94 : 0.14, 1.0),
            low: Qt.hsla(h, sat, lBase, 1.0),
            mid: Qt.hsla(wrap(h + 38 / 360), sat * 0.92, lBase + (isLight ? 0.04 : 0.05), 1.0),
            high: Qt.hsla(wrap(h - 36 / 360), sat * 0.88, lBase + (isLight ? 0.07 : 0.08), 1.0)
        };
    }

    function cachePalette(artworkPath, palette) {
        if (!settings.followAlbumCoverColor || !artworkPath || currentTrack?.artworkId !== artworkPath)
            return;
        const next = Object.assign({}, coverPaletteCache);
        delete next[artworkPath];
        next[artworkPath] = /^#[0-9a-f]{6}$/i.test(palette?.accent || "") ? palette : null;
        coverPaletteCache = capCacheMap(next, 80);
        applyTheme();
    }

    function localCoverPalettePath(key) {
        const native = String(key || "").trim().replace(/\\/g, "/");
        return /^(?:[a-z]:\/|\/(?!\/)|\/\/\?\/[a-z]:\/)/i.test(native);
    }

    function loadCoverPalette() {
        if (!settings.followAlbumCoverColor || !currentTrack || !currentTrack.artworkId) {
            applyTheme();
            return;
        }
        const key = currentTrack.artworkId;
        // The index resolves artwork IDs to local, absolute filesystem paths.
        // Never ask the reader to follow a remote URL or network share.
        if (!localCoverPalettePath(key) || Object.prototype.hasOwnProperty.call(coverPaletteCache, key)) {
            applyTheme();
            return;
        }
        const palette = core.coverPalette(key);
        // The native bridge resolves palettes asynchronously via coverPaletteReady.
        // Keep the previous palette until it arrives; only apply immediately if cached/mocked.
        if (palette && palette.accent && !Object.prototype.hasOwnProperty.call(coverPaletteCache, key))
            cachePalette(key, palette);
    }

    // ----- Search -----
    function normalizeSearchText(raw) {
        let text = String(raw || "");
        if (typeof text.normalize === "function")
            text = text.normalize("NFD").replace(/[\u0300-\u036f]/g, "");
        return text.toLowerCase()
            .replace(/[\(\[](?:feat|ft|with|con)\b[^\)\]]*[\)\]]/g, " ")
            .replace(/[\(\[](?:remaster(?:ed)?|live|radio edit|remix|version|versión|en vivo|bonus track)\b[^\)\]]*[\)\]]/g, " ")
            .replace(/\s[-–—]\s(?:remaster(?:ed)?|live|radio edit|remix|version|versión|en vivo)\b.*$/g, " ")
            .replace(/['’`]/g, "")
            .replace(/[^a-z0-9]+/g, " ")
            .trim()
            .replace(/\s+/g, " ");
    }

    function searchFieldRank(field, query) {
        if (!field || !query) return 99;
        if (field === query) return 0;
        if (field.indexOf(query) === 0) return 10;
        if (field.indexOf(" " + query) >= 0) return 20;
        if (field.indexOf(query) >= 0) return 30;
        return 99;
    }

    function searchMatchScore(track, query) {
        const title = normalizeSearchText(track.title);
        const artist = normalizeSearchText((track.artists || []).join(" "));
        const album = normalizeSearchText(track.albumTitle);
        const genre = normalizeSearchText((track.genres || []).join(" "));
        let score = Math.min(
            searchFieldRank(title, query),
            searchFieldRank(artist, query) + 1,
            searchFieldRank(album, query) + 2,
            searchFieldRank(genre, query) + 3
        );
        return score;
    }

    readonly property var localMatchIndex: {
        const index = {};
        const source = tracks || [];
        for (let i = 0; i < source.length; ++i) {
            const track = source[i];
            if (!track || track.id <= 0 || String(track.path || "").startsWith("plugin://")) continue;
            const title = normalizeSearchText(track.title);
            if (!title) continue;
            if (!index[title]) index[title] = [];
            index[title].push(track);
        }
        return index;
    }

    function localMatchForRemote(item) {
        if (!item || (item.kind && item.kind !== "track")) return null;
        const title = normalizeSearchText(item.title || item.name);
        if (!title) return null;
        const candidates = localMatchIndex[title];
        if (!candidates || !candidates.length) return null;
        const remoteArtists = (item.artists || []).map(normalizeSearchText).filter(Boolean);
        const remoteDuration = Math.max(0, Number(item.durationMs) || 0);
        for (const track of candidates) {
            const localArtists = (track.artists || []).map(normalizeSearchText).filter(Boolean);
            const localDuration = Math.max(0, Number(track.durationMs) || 0);
            if (remoteDuration > 0 && localDuration > 0
                    && Math.abs(remoteDuration - localDuration) > 10000) continue;
            if (remoteArtists.length && localArtists.length) {
                const overlaps = remoteArtists.some(function (artist) {
                    return localArtists.some(function (local) {
                        return local === artist
                            || (artist.length >= 3 && local.indexOf(artist) >= 0)
                            || (local.length >= 3 && artist.indexOf(local) >= 0);
                    });
                });
                if (!overlaps) continue;
            } else if (remoteArtists.length && !localArtists.length) {
                const sameAlbum = normalizeSearchText(item.album) !== ""
                    && normalizeSearchText(item.album) === normalizeSearchText(track.albumTitle);
                const closeDuration = remoteDuration > 0 && localDuration > 0
                    && Math.abs(remoteDuration - localDuration) <= 2500;
                if (!sameAlbum && !closeDuration) continue;
            }
            return track;
        }
        return null;
    }

    function searchTracksFor(rawQuery) {
        const query = String(rawQuery || "").trim();
        if (query.length === 0) {
            return [];
        }
        const lower = query.toLowerCase();
        let normalized = normalizeSearchText(query);
        let list = tracks;
        if (lower.startsWith("artist:")) {
            const term = lower.substring(7).trim();
            normalized = normalizeSearchText(term);
            list = tracks.filter(function (track) {
                return normalizeSearchText((track.artists || []).join(" ")).indexOf(normalized) >= 0;
            });
        } else if (lower.startsWith("album:")) {
            const term = lower.substring(6).trim();
            normalized = normalizeSearchText(term);
            list = tracks.filter(function (track) {
                return normalizeSearchText(track.albumTitle || "").indexOf(normalized) >= 0;
            });
        } else if (lower.startsWith("genre:")) {
            const term = lower.substring(6).trim();
            normalized = normalizeSearchText(term);
            list = tracks.filter(function (track) {
                return normalizeSearchText((track.genres || []).join(" ")).indexOf(normalized) >= 0;
            });
        } else {
            list = tracks.filter(function (track) {
                return searchMatchScore(track, normalized) < 99;
            });
        }
        if (!normalized) return [];
        list = list.slice();
        list.sort(function (a, b) {
            const scoreA = lower.startsWith("artist:") || lower.startsWith("album:") || lower.startsWith("genre:")
                ? 0 : searchMatchScore(a, normalized);
            const scoreB = lower.startsWith("artist:") || lower.startsWith("album:") || lower.startsWith("genre:")
                ? 0 : searchMatchScore(b, normalized);
            if (scoreA !== scoreB) return scoreA - scoreB;
            const titleOrder = (a.title || "").localeCompare(b.title || "", "es", { sensitivity: "base" });
            if (titleOrder !== 0) return titleOrder;
            return (a.id || 0) - (b.id || 0);
        });
        return list.slice(0, 50);
    }

    function searchAlbumsFor(rawQuery) {
        const query = String(rawQuery || "").toLowerCase().trim();
        if (query.length === 0 || query.startsWith("artist:") || query.startsWith("genre:")) {
            return [];
        }
        const term = query.startsWith("album:") ? query.substring(6).trim() : query;
        const normalized = normalizeSearchText(term);
        if (!normalized) return [];
        const list = albums.filter(function (album) {
            const title = normalizeSearchText(album.title);
            const artists = normalizeSearchText((album.artists || []).concat(album.albumArtists || []).join(" "));
            const titleScore = searchFieldRank(title, normalized);
            const artistScore = searchFieldRank(artists, normalized) + 1;
            return Math.min(titleScore, artistScore) < 99;
        });
        list.sort(function (a, b) {
            const score = function (album) {
                return Math.min(
                    searchFieldRank(normalizeSearchText(album.title), normalized),
                    searchFieldRank(normalizeSearchText((album.artists || []).concat(album.albumArtists || []).join(" ")), normalized) + 1
                );
            };
            const diff = score(a) - score(b);
            if (diff !== 0) return diff;
            return (a.title || "").localeCompare(b.title || "", "es", { sensitivity: "base" });
        });
        return list.slice(0, 12);
    }

    function searchArtistsFor(rawQuery) {
        const query = String(rawQuery || "").toLowerCase().trim();
        if (query.length === 0 || query.startsWith("album:") || query.startsWith("genre:")) {
            return [];
        }
        const term = query.startsWith("artist:") ? query.substring(7).trim() : query;
        const normalized = normalizeSearchText(term);
        if (!normalized) return [];
        const list = artists.filter(function (artist) {
            return normalizeSearchText(artist.name).indexOf(normalized) >= 0;
        });
        list.sort(function (a, b) {
            const diff = searchFieldRank(normalizeSearchText(a.name), normalized)
                - searchFieldRank(normalizeSearchText(b.name), normalized);
            if (diff !== 0) return diff;
            return (a.name || "").localeCompare(b.name || "", "es", { sensitivity: "base" });
        });
        return list.slice(0, 12);
    }

    function localPlaylistForKey(key) {
        if (!key) return null;
        return customPlaylists.find(item => item.id === key)
            || playlists.find(item => item.path === key) || null;
    }

    function searchPlaylistsFor(rawQuery) {
        const text = String(rawQuery || "").trim();
        if (!text || /^(>|(?:album|artist|genre):)/i.test(text)) return [];
        const query = normalizeSearchText(text);
        if (!query) return [];
        // A saved list and a disk playlist may share a name; keep their own identity.
        return customPlaylists.concat(playlists)
            .filter(item => item && (item.id || item.path))
            .map(item => ({ item: item, rank: searchFieldRank(normalizeSearchText(item.name), query) }))
            .filter(hit => hit.rank < 99)
            .sort((a, b) => a.rank - b.rank || a.item.name.localeCompare(b.item.name, "es", { sensitivity: "base" }))
            .slice(0, 12).map(hit => hit.item);
    }

    // ----- Unified search across local library and active integrations -----
    function unifiedTrackIsLossless(track) {
        if (!track) return false;
        if (track.lossless === true) return true;
        const mime = String(track.mimeType || "").toLowerCase();
        if (mime.indexOf("flac") >= 0 || mime === "audio/wav" || mime === "audio/x-wav"
                || mime === "audio/aiff" || mime === "audio/x-aiff" || mime === "audio/alac"
                || mime === "audio/x-ape" || mime === "audio/wavpack") return true;
        const name = String(track.fileName || track.path || "").toLowerCase();
        if (/\.(flac|wav|wave|aif|aiff|alac|ape|wv|dsf|dff)$/.test(name)) return true;
        return Number(track.bitrate || track.bitRate || 0) >= 700;
    }

    function unifiedTrackIsFlac(track) {
        if (!track) return false;
        const mime = String(track.mimeType || "").toLowerCase();
        if (mime.indexOf("flac") >= 0) return true;
        const name = String(track.fileName || track.path || "").toLowerCase();
        return /\.flac$/.test(name);
    }

    function unifiedSourceIsLossless(source) {
        if (!source) return false;
        if (source.lossless === true || (source.capabilities || []).indexOf("lossless") >= 0)
            return true;
        const label = (String(source.id || "") + " " + String(source.name || "")).toLowerCase();
        return /(^|[^a-z0-9])(tidal|deezer|qobuz|amazon|idagio|primephonic)([^a-z0-9]|$)/.test(label);
    }

    function unifiedLocalQualityLabel(track) {
        if (!unifiedTrackIsLossless(track)) return qsTr("Local");
        const mime = String(track?.mimeType || "").toLowerCase();
        const name = String(track?.fileName || track?.path || "").toLowerCase();
        return mime.indexOf("flac") >= 0 || /\.(flac|alac|ape|wv|dsf|dff)$/.test(name)
            ? qsTr("FLAC local") : qsTr("Lossless local");
    }

    function unifiedCandidateTier(kind, source, item, local) {
        if (kind !== "track" && kind !== "album")
            return local ? 0 : (unifiedSourceIsLossless(source) ? 1 : 3);
        if (!local) {
            if (kind === "track") {
                if (unifiedTrackIsLossless(item)) return 1;
                if (unifiedSourceIsLossless(source) && item?.lossless !== false) return 1;
                return 3;
            }
            return unifiedSourceIsLossless(source) ? 1 : 3;
        }
        if (kind === "track") return unifiedTrackIsLossless(item) ? 0 : 2;
        if (kind === "album" && item?.albumKey) {
            const list = albumTracks(item.albumKey) || [];
            for (let i = 0; i < list.length; ++i) {
                if (unifiedTrackIsLossless(list[i])) return 0;
            }
        }
        return 2;
    }

    function unifiedLocalCandidate(kind, item, order, linkedSources) {
        const tier = unifiedCandidateTier(kind, null, item, true);
        const label = kind === "track" ? unifiedLocalQualityLabel(item)
            : (tier === 0 ? qsTr("Lossless local") : qsTr("Local"));
        const linked = [];
        const input = linkedSources ? (Array.isArray(linkedSources) ? linkedSources : [linkedSources]) : [];
        for (let i = 0; i < input.length; ++i) {
            const source = input[i];
            if (!source?.id || linked.some(entry => entry.id === source.id)) continue;
            linked.push(source);
        }
        const providerNames = linked.map(source => source.name || source.id).filter(Boolean);
        return {
            kind: kind, local: true, media: item, track: kind === "track" ? item : null,
            source: linked[0] || null, providerId: "local",
            providerLabel: providerNames.length
                ? qsTr("Local · %1").arg(providerNames.join(", ")) : qsTr("Local"),
            linkedSourceId: linked[0]?.id || "",
            linkedSources: linked,
            qualityTier: tier, qualityLabel: label, badge: "",
            localMatch: null, preferLocalMatch: true, order: order
        };
    }

    function unifiedRemoteCandidate(kind, source, media, order) {
        const tier = unifiedCandidateTier(kind, source, media, false);
        const label = tier === 1
            ? (unifiedTrackIsFlac(media) ? qsTr("FLAC") : qsTr("Lossless")) : "";
        return {
            kind: kind, local: false, media: media, track: null, source: source,
            providerId: source.id, providerLabel: source.name || source.id,
            linkedSourceId: "", qualityTier: tier,
            qualityLabel: label, badge: "",
            localMatch: null, preferLocalMatch: false, order: order
        };
    }

    function unifiedMetaLabel(row) {
        if (!row) return "";
        if (!row.local) return row.qualityLabel || "";
        const hasSource = (row.linkedSources || []).length > 0;
        const quality = row.qualityLabel && row.qualityLabel !== qsTr("Local") ? row.qualityLabel : "";
        if (hasSource) return [row.providerLabel, quality].filter(Boolean).join(" · ");
        return quality || row.providerLabel || qsTr("Local");
    }

    function unifiedCandidateKey(candidate) {
        const item = candidate?.media || {};
        const kind = candidate?.kind || "";
        if (kind === "artist") {
            if (!candidate.local)
                return candidate.providerId && item.remoteId
                    ? "artist-remote\x1f" + JSON.stringify([candidate.providerId, item.remoteId]) : "";
            const name = normalizeSearchText(item.name || item.title);
            return name ? "artist\x1f" + name : "";
        }
        const title = normalizeSearchText(item.title || item.name);
        if (!title) return "";
        if (kind === "playlist") return "playlist\x1f" + title;
        const names = kind === "album"
            ? (item.artists && item.artists.length ? item.artists : (item.albumArtists || []))
            : (item.artists || []);
        const artists = Array.from(names).map(normalizeSearchText).filter(Boolean).sort().join("|");
        return kind + "\x1f" + title + "\x1f" + artists;
    }

    function unifiedAlbumArtistKeys(candidate) {
        const item = candidate?.media || {};
        const names = item.artists && item.artists.length
            ? item.artists : (item.albumArtists || []);
        return Array.from(names).map(normalizeSearchText).filter(Boolean).sort();
    }

    function unifiedAlbumLooseMergeKey(candidate, best, order) {
        if (candidate?.kind !== "album") return "";
        const item = candidate?.media || {};
        const title = normalizeSearchText(item.title || item.name || "");
        if (!title) return "";
        const artists = unifiedAlbumArtistKeys(candidate);
        let match = "";
        for (let i = 0; i < order.length; ++i) {
            const previous = best[order[i]];
            if (!previous || previous.kind !== "album") continue;
            const previousItem = previous.media || {};
            if (normalizeSearchText(previousItem.title || previousItem.name || "") !== title)
                continue;
            const previousArtists = unifiedAlbumArtistKeys(previous);
            if (artists.length && previousArtists.length) continue;
            if (match) return "";
            match = order[i];
        }
        return match;
    }

    function unifiedCandidateCompare(a, b) {
        if (a.qualityTier !== b.qualityTier) return a.qualityTier - b.qualityTier;
        if (a.local !== b.local) return a.local ? -1 : 1;
        if (a.local && b.local) {
            const linkedA = (a.linkedSources || []).length;
            const linkedB = (b.linkedSources || []).length;
            if (linkedA !== linkedB) return linkedB - linkedA;
        }
        if (a.order !== b.order) return a.order - b.order;
        const titleA = normalizeSearchText(a.media?.title || a.media?.name);
        const titleB = normalizeSearchText(b.media?.title || b.media?.name);
        return titleA.localeCompare(titleB, "es", { sensitivity: "base" });
    }

    function unifiedSearchCandidateCompare(a, b) {
        if (a.qualityTier !== b.qualityTier) return a.qualityTier - b.qualityTier;
        if (a.local !== b.local) return a.local ? -1 : 1;
        if (!a.local && a.providerId !== b.providerId) {
            const sourceOrderA = a.order < 10000 ? 0 : Math.floor(a.order / 10000);
            const sourceOrderB = b.order < 10000 ? 0 : Math.floor(b.order / 10000);
            if (sourceOrderA !== sourceOrderB) return sourceOrderA - sourceOrderB;
        }
        if (a.order !== b.order) return a.order - b.order;
        const titleA = normalizeSearchText(a.media?.title || a.media?.name);
        const titleB = normalizeSearchText(b.media?.title || b.media?.name);
        return titleA.localeCompare(titleB, "es", { sensitivity: "base" });
    }

    function unifiedCatalogRows(kind, providerFilter) {
        const rows = [];
        if (!catalogQuery || catalogQuery !== trimmedQuery) return rows;
        const sources = searchSources || [];
        for (let s = 0; s < sources.length; ++s) {
            const source = sources[s];
            if (providerFilter && source.id !== providerFilter) continue;
            const record = catalogSearchRecords["@" + source.id];
            if (!record) continue;
            const items = Array.from(record.items || []);
            const limit = Math.max(1, Number(record.limit) || 8);
            let matched = 0;
            for (let i = 0; i < items.length; ++i) {
                const media = items[i];
                if (!media || media.kind !== kind) continue;
                rows.push({ source: source, media: media, order: s * 10000 + i });
                if (++matched >= limit) break;
            }
        }
        return rows;
    }

    function unifiedSearchResults(kind, providerFilter) {
        if (["track", "album", "artist", "playlist"].indexOf(kind) < 0) return [];
        const best = {};

        const storeCandidate = function (candidate) {
            const playlistId = kind === "playlist"
                ? (candidate.local ? candidate.media.id || candidate.media.path : candidate.media.remoteId) : "";
            const key = playlistId ? "playlist\x1f" + playlistId : unifiedCandidateKey(candidate);
            if (!key) return "";
            const slot = candidate.local
                ? "l:" + key
                : "r:" + candidate.providerId + ":" + key;
            const previous = best[slot];
            if (!previous || unifiedSearchCandidateCompare(candidate, previous) < 0)
                best[slot] = candidate;
            return slot;
        };

        if (!providerFilter) {
            const localList = kind === "track" ? searchTrackResults
                : kind === "album" ? searchAlbumResults
                : kind === "artist" ? searchArtistResults : searchPlaylistResults;
            const localLimit = Math.min((localList || []).length, 12);
            for (let i = 0; i < localLimit; ++i) {
                const item = localList[i];
                if (!item) continue;
                const candidate = unifiedLocalCandidate(kind, item, i, []);
                storeCandidate(candidate);
            }
        }

        const remoteRows = unifiedCatalogRows(kind, providerFilter || "");
        for (let i = 0; i < remoteRows.length; ++i) {
            const row = remoteRows[i];
            const remote = unifiedRemoteCandidate(kind, row.source, row.media, row.order);
            if (kind === "track") {
                const local = localMatchForRemote(row.media);
                if (local) {
                    const localTier = unifiedCandidateTier("track", null, local, true);
                    remote.localMatch = local;
                    remote.preferLocalMatch = localTier <= remote.qualityTier;
                    remote.badge = remote.preferLocalMatch
                        ? qsTr("En tu biblioteca")
                        : [remote.qualityLabel, qsTr("En tu biblioteca")]
                            .filter(Boolean).join(" · ");
                }
            }
            storeCandidate(remote);
        }

        const merged = [];
        for (const key in best) merged.push(best[key]);
        merged.sort(unifiedSearchCandidateCompare);
        return merged.slice(0, 36);
    }

    readonly property var librarySources: {
        const seen = {};
        const out = [];
        const input = (homeSources || []).concat(searchSources || []);
        for (let i = 0; i < input.length; ++i) {
            const source = input[i];
            if (!source?.id || seen[source.id]) continue;
            seen[source.id] = true;
            out.push(source);
        }
        return out;
    }

    function unifiedLibraryProviders() {
        const localLossless = (tracks || []).some(unifiedTrackIsLossless);
        const remote = (librarySources || []).map(source => ({
            id: source.id, name: source.name || source.id,
            lossless: unifiedSourceIsLossless(source)
        }));
        const local = { id: "local", name: qsTr("Local"), lossless: localLossless };
        return (tracks || []).length > 0 || remote.length === 0
            ? [local].concat(remote) : remote;
    }

    function unifiedMergeLinked(first, second) {
        const out = [];
        const input = (first || []).concat(second || []);
        for (let i = 0; i < input.length; ++i) {
            const source = input[i];
            if (!source?.id || out.some(entry => entry.id === source.id)) continue;
            out.push(source);
        }
        return out;
    }

    function unifiedLibraryCandidateMeta(candidate) {
        if (!candidate) return "";
        if (candidate.local) {
            const names = (candidate.linkedSources || [])
                .map(source => source.name || source.id).filter(Boolean);
            const provider = names.length ? qsTr("Local · %1").arg(names.join(", ")) : qsTr("Local");
            const quality = candidate.qualityLabel && candidate.qualityLabel !== qsTr("Local")
                ? candidate.qualityLabel : "";
            return [provider, quality].filter(Boolean).join(" · ");
        }
        const provider = candidate.source?.name || candidate.providerId || "";
        return [provider, candidate.qualityLabel || ""].filter(Boolean).join(" · ");
    }

    function unifiedArtworkFallback(media, artworkUrl) {
        if (!media || media.artworkId || media.artworkUrl || !artworkUrl) return media;
        return Object.assign({}, media, { artworkUrl: artworkUrl });
    }

    function unifiedLibraryTrackView(candidate) {
        if (!candidate) return null;
        const meta = unifiedLibraryCandidateMeta(candidate);
        if (candidate.local) {
            return Object.assign({}, candidate.media, {
                _unifiedLocal: true, _providerId: "local", _metaLabel: meta,
                _qualityTier: candidate.qualityTier,
                _qualityLabel: candidate.qualityLabel,
                lossless: unifiedTrackIsLossless(candidate.media),
                artworkUrl: candidate.media.artworkUrl || "",
                _linkedSources: candidate.linkedSources || []
            });
        }
        const media = candidate.media || {};
        const source = candidate.source || {};
        const remoteId = String(media.remoteId || "");
        const artists = Array.from(media.artists || []);
        const title = String(media.title || media.name || remoteId);
        return {
            id: 0, remoteId: remoteId,
            path: "plugin://" + source.id + "/" + remoteId,
            fileName: title, title: title, artists: artists,
            albumTitle: String(media.album || ""), album: String(media.album || ""),
            albumArtists: artists, albumKey: "",
            durationMs: Math.max(0, Math.round(Number(media.durationMs) || 0)),
            artworkId: null, artworkUrl: String(media.artworkUrl || ""),
            mimeType: String(media.mimeType || ""),
            bitrate: Math.max(0, Math.round(Number(media.bitrate || media.bitRate || 0))),
            lossless: media.lossless === true,
            love: 0, rating: 0, playCount: 0, year: 0, dateAdded: 0, genres: [],
            _unifiedRemote: true, _pluginId: source.id, _remote: media,
            _providerId: source.id, _providerLabel: source.name || source.id,
            _metaLabel: meta, _qualityTier: candidate.qualityTier,
            _qualityLabel: candidate.qualityLabel,
            _localMatch: candidate.localMatch || null,
            _matchedLocalId: candidate.matchedLocalId || null,
            _linkedSources: candidate.linkedSources || [source]
        };
    }

    function unifiedLibraryTracks(providerFilter) {
        const filter = String(providerFilter || "");
        const best = {};
        const order = [];
        const localSlots = {};
        const remoteSlots = {};
        let remoteSeq = 0;
        const add = function (slot, candidate) {
            if (!best[slot]) order.push(slot);
            best[slot] = candidate;
            return slot;
        };

        if (!filter || filter === "local") {
            const localTracks = tracks || [];
            for (let i = 0; i < localTracks.length; ++i) {
                const item = localTracks[i];
                if (!item) continue;
                const slot = "local:" + (item.id ?? i) + ":" + (item.path || i);
                add(slot, unifiedLocalCandidate("track", item, i, []));
                if (item.id !== undefined && item.id !== null && item.id > 0
                        && !localSlots[String(item.id)])
                    localSlots[String(item.id)] = slot;
            }
        }

        if (filter !== "local") {
            const sources = librarySources || [];
            for (let s = 0; s < sources.length; ++s) {
                const source = sources[s];
                if (!source?.id || (filter && source.id !== filter)) continue;
                const mediaList = [];
                const seen = {};
                const imported = remoteTracks || [];
                for (let i = 0; i < imported.length; ++i) {
                    const row = imported[i];
                    if (!row || row.pluginId !== source.id || !row.remoteId
                            || seen["id:" + row.remoteId]) continue;
                    seen["id:" + row.remoteId] = true;
                    mediaList.push({
                        kind: "track", remoteId: row.remoteId,
                        title: row.title || row.remoteId,
                        artists: Array.from(row.artists || []), album: row.album || "",
                        durationMs: Number(row.durationMs || 0),
                        artworkUrl: row.artworkUrl || "",
                        mimeType: row.mimeType || "",
                        bitrate: Number(row.bitrate || row.bitRate || 0),
                        lossless: row.lossless === true
                    });
                }
                const feed = typeof pluginHomeFor === "function"
                    ? pluginHomeFor(source.id)?.feed : null;
                const shelves = pluginLibraryShelves(feed);
                for (let sh = 0; sh < shelves.length; ++sh) {
                    const items = Array.from(shelves[sh]?.items || []);
                    for (let i = 0; i < items.length; ++i) {
                        const media = items[i];
                        if (!media || (media.kind || "track") !== "track" || !media.remoteId)
                            continue;
                        const existing = mediaList.findIndex(row => row.remoteId === media.remoteId);
                        if (existing >= 0) {
                            const merged = Object.assign({}, mediaList[existing]);
                            for (const key of ["title", "album", "artworkUrl", "mimeType"]) {
                                if (media[key]) merged[key] = media[key];
                            }
                            if (media.artists?.length) merged.artists = Array.from(media.artists);
                            if (Number(media.durationMs) > 0) merged.durationMs = Number(media.durationMs);
                            if (Number(media.bitrate || media.bitRate) > 0)
                                merged.bitrate = Number(media.bitrate || media.bitRate);
                            if (media.lossless === true) merged.lossless = true;
                            mediaList[existing] = merged;
                            continue;
                        }
                        mediaList.push(Object.assign({ kind: "track" }, media));
                    }
                }
                for (let i = 0; i < mediaList.length; ++i) {
                    const media = mediaList[i];
                    const orderIndex = s * 10000 + i;
                    const candidate = unifiedRemoteCandidate("track", source, media, orderIndex);
                    const local = localMatchForRemote(media);
                    if (local) {
                        let slot = localSlots[String(local.id)];
                        if (!slot && filter && filter !== "local") {
                            slot = "matched-local:" + source.id + ":" + local.id;
                            add(slot, unifiedLocalCandidate("track", local, orderIndex, []));
                            localSlots[String(local.id)] = slot;
                        }
                        const base = slot ? best[slot] : null;
                        if (base && slot) {
                            const compare = unifiedCandidateCompare(candidate, base);
                            if (compare < 0) {
                                const linked = unifiedMergeLinked(
                                    base.linkedSources || (base.source ? [base.source] : []), [source]);
                                best[slot] = Object.assign({}, candidate, {
                                    media: unifiedArtworkFallback(candidate.media,
                                        base.media?.artworkUrl),
                                    matchedLocalId: base.matchedLocalId || local.id,
                                    localMatch: base.localMatch || local,
                                    linkedSources: linked
                                });
                                remoteSlots[unifiedCandidateKey(candidate)] = slot;
                            } else if (base.local) {
                                const linked = unifiedMergeLinked(base.linkedSources, [source]);
                                best[slot] = unifiedLocalCandidate("track",
                                    unifiedArtworkFallback(base.media, candidate.media?.artworkUrl),
                                    base.order, linked);
                            } else {
                                best[slot] = Object.assign({}, base, {
                                    media: unifiedArtworkFallback(base.media,
                                        candidate.media?.artworkUrl),
                                    linkedSources: unifiedMergeLinked(
                                        base.linkedSources || (base.source ? [base.source] : []),
                                        [source])
                                });
                            }
                            continue;
                        }
                    }
                    const key = unifiedCandidateKey(candidate);
                    if (!key) continue;
                    const existingSlot = remoteSlots[key];
                    if (existingSlot) {
                        const previous = best[existingSlot];
                        if (unifiedCandidateCompare(candidate, previous) < 0) {
                            best[existingSlot] = Object.assign({}, candidate, {
                                media: unifiedArtworkFallback(candidate.media,
                                    previous.media?.artworkUrl),
                                linkedSources: unifiedMergeLinked(
                                    previous.linkedSources
                                        || (previous.source ? [previous.source] : []),
                                    candidate.linkedSources
                                        || (candidate.source ? [candidate.source] : []))
                            });
                        } else {
                            best[existingSlot] = Object.assign({}, previous, {
                                media: unifiedArtworkFallback(previous.media,
                                    candidate.media?.artworkUrl),
                                linkedSources: unifiedMergeLinked(
                                    previous.linkedSources
                                        || (previous.source ? [previous.source] : []),
                                    candidate.linkedSources
                                        || (candidate.source ? [candidate.source] : []))
                            });
                        }
                    } else {
                        const slot = "remote:" + (remoteSeq++);
                        remoteSlots[key] = slot;
                        add(slot, candidate);
                    }
                }
            }
        }

        const merged = [];
        for (let i = 0; i < order.length; ++i) {
            if (best[order[i]]) merged.push(best[order[i]]);
        }
        merged.sort(unifiedCandidateCompare);
        return merged.map(unifiedLibraryTrackView);
    }

    function unifiedLibraryCollectionView(kind, candidate) {
        if (!candidate) return null;
        const meta = unifiedLibraryCandidateMeta(candidate);
        if (kind === "album") {
            const media = candidate.media || {};
            const remoteSource = candidate.local
                ? (candidate.remoteSource || candidate.source || null)
                : (candidate.source || null);
            const remoteId = String(candidate.remoteId || media.remoteId || "");
            return {
                kind: kind, local: candidate.local === true,
                albumKey: candidate.local ? (media.albumKey || "") : "",
                remoteId: remoteId,
                title: String(media.title || ""), artists: Array.from(media.artists || []),
                albumArtists: Array.from(media.albumArtists || []),
                year: Number(media.year || 0), artworkUrl: String(media.artworkUrl || ""),
                artworkId: media.artworkId || null,
                dateAdded: Number(media.dateAdded || 0),
                durationMs: Number(media.durationMs || 0),
                source: remoteSource,
                remoteSource: remoteSource,
                linkedRemoteId: remoteId,
                localMatch: candidate.localMatch || null,
                _providerId: candidate.local ? "local" : candidate.providerId,
                _providerLabel: candidate.providerLabel || "Local",
                _qualityLabel: candidate.qualityLabel || "",
                _metaLabel: meta, _qualityTier: candidate.qualityTier
            };
        }
        if (kind === "artist") {
            const media = candidate.media || {};
            return {
                kind: kind, local: candidate.local === true,
                remoteId: candidate.local ? "" : String(media.remoteId || ""),
                name: String(media.name || media.title || ""),
                subscriberCount: Number(media.subscriberCount || 0),
                trackCount: Number(media.trackCount || 0),
                albumCount: Number(media.albumCount || 0),
                artworkUrl: String(media.artworkUrl || ""),
                artworkId: media.artworkId || null, source: candidate.source || null,
                localMatch: candidate.localMatch || null,
                _providerId: candidate.local ? "local" : candidate.providerId,
                _providerLabel: candidate.providerLabel || "Local",
                _qualityLabel: candidate.qualityLabel || "",
                _metaLabel: meta, _qualityTier: candidate.qualityTier
            };
        }
        const media = candidate.media || {};
        return {
            kind: "playlist", local: candidate.local === true,
            id: candidate.local ? (media.id ?? media.path ?? "") : "",
            path: candidate.local ? (media.path || "") : "",
            remoteId: candidate.local ? "" : String(media.remoteId || ""),
            name: String(media.name || media.title || ""),
            title: String(media.title || media.name || ""),
            trackCount: Number(media.trackCount || 0),
            artworkUrl: String(media.artworkUrl || ""),
            artworkId: media.artworkId || null, source: candidate.source || null,
            localMatch: candidate.localMatch || null,
            _providerId: candidate.local ? "local" : candidate.providerId,
            _providerLabel: candidate.providerLabel || "Local",
            _qualityLabel: candidate.qualityLabel || "",
            _metaLabel: meta, _qualityTier: candidate.qualityTier
        };
    }

    function unifiedLibraryCollections(kind, providerFilter) {
        if (["album", "artist", "playlist"].indexOf(kind) < 0) return [];
        const filter = String(providerFilter || "");
        const best = {};
        const order = [];
        let seq = 0;
        const store = function (candidate) {
            // Match the local index's case-insensitive identity, not the
            // forgiving search key. Punctuation and non-Latin names are real
            // artist credits and must not disappear or inherit another's art.
            const name = kind === "artist" ? String(candidate.media?.name || candidate.media?.title || "") : "";
            let key = kind === "artist" && candidate.local
                ? (name.trim() ? "artist\x1f" + name.toLowerCase() : "")
                : unifiedCandidateKey(candidate);
            if (!key) return;
            if (!best[key]) {
                const mergeKey = unifiedAlbumLooseMergeKey(candidate, best, order);
                if (mergeKey) key = mergeKey;
            }
            if (!best[key]) order.push(key);
            const previous = best[key];
            const linkedRemote = !candidate.local
                ? { source: candidate.source || null,
                    remoteId: String(candidate.media?.remoteId || "") }
                : candidate.remoteSource && candidate.remoteId
                    ? { source: candidate.remoteSource,
                        remoteId: String(candidate.remoteId) }
                    : previous && !previous.local
                        ? { source: previous.source || null,
                            remoteId: String(previous.media?.remoteId || "") }
                        : previous?.remoteSource && previous.remoteId
                            ? { source: previous.remoteSource,
                                remoteId: String(previous.remoteId) }
                            : null;
            let next = null;
            if (!previous) {
                next = candidate;
            } else if (unifiedCandidateCompare(candidate, previous) < 0) {
                const linked = !candidate.local && !previous.local
                    ? unifiedMergeLinked(
                        previous.linkedSources || (previous.source ? [previous.source] : []),
                        candidate.linkedSources || (candidate.source ? [candidate.source] : []))
                    : previous.local && !candidate.local
                        ? previous.linkedSources || [] : candidate.linkedSources || [];
                next = Object.assign({}, candidate, {
                    media: unifiedArtworkFallback(candidate.media,
                        previous.media?.artworkUrl),
                    localMatch: previous.local ? previous.media
                        : (previous.localMatch || candidate.localMatch || null),
                    linkedSources: linked
                });
            } else if (previous.local && !candidate.local) {
                const linked = unifiedMergeLinked(previous.linkedSources, [candidate.source]);
                next = unifiedLocalCandidate(kind,
                    unifiedArtworkFallback(previous.media, candidate.media?.artworkUrl),
                    previous.order, linked);
            } else if (!previous.local && !candidate.local) {
                const linked = unifiedMergeLinked(
                    previous.linkedSources || (previous.source ? [previous.source] : []),
                    candidate.linkedSources || (candidate.source ? [candidate.source] : []));
                next = Object.assign({}, previous, {
                    media: unifiedArtworkFallback(previous.media,
                        candidate.media?.artworkUrl),
                    linkedSources: linked
                });
            } else {
                next = previous;
            }
            if (next.local && linkedRemote?.source?.id && linkedRemote.remoteId) {
                next = Object.assign({}, next, {
                    remoteId: linkedRemote.remoteId,
                    remoteSource: linkedRemote.source
                });
            }
            best[key] = next;
        };
        const list = kind === "album" ? (albums || [])
            : kind === "artist" ? (artists || []) : (customPlaylists || []);
        for (let i = 0; i < list.length; ++i) {
            const item = list[i];
            if (!item) continue;
            let media = item;
            if (kind === "playlist") {
                media = Object.assign({}, item, {
                    kind: "playlist",
                    title: item.name || item.title || "",
                    name: item.name || item.title || ""
                });
            }
            store(unifiedLocalCandidate(kind, media, i, []));
        }
        if (filter !== "local") {
            const sources = librarySources || [];
            for (let s = 0; s < sources.length; ++s) {
                const source = sources[s];
                if (!source?.id || (filter && source.id !== filter)) continue;
                const feed = typeof pluginHomeFor === "function"
                    ? pluginHomeFor(source.id)?.feed : null;
                const shelves = pluginLibraryShelves(feed);
                let index = 0;
                for (let sh = 0; sh < shelves.length; ++sh) {
                    const items = Array.from(shelves[sh]?.items || []);
                    for (let i = 0; i < items.length; ++i) {
                        const media = items[i];
                        if (!media || media.kind !== kind) continue;
                        store(unifiedRemoteCandidate(kind, source, media,
                            s * 10000 + (index++)));
                    }
                }
            }
        }
        const result = order.map(key => unifiedLibraryCollectionView(kind, best[key]))
            .filter(item => item && (item.title || item.name));
        if (filter && filter !== "local") {
            return result.filter(item => item.local
                ? (item.source?.id === filter || item.remoteSource?.id === filter)
                : item.source?.id === filter);
        }
        return result;
    }

    function runCommand(id) {
        switch (id) {
        case "play":
            if (currentTrack) {
                resume();
            } else if (tracks.length > 0) {
                playTracksList(recentTracks.length > 0 ? recentTracks : sortedTracksForPlayback(), 0);
            } else {
                showToast("La biblioteca está vacía.");
            }
            break;
        case "pause": pause(); break;
        case "next": next(); break;
        case "previous": previous(); break;
        case "shuffle": shuffleAll(); break;
        case "queue":
            if (currentTrack) {
                queueOpen = true;
            } else {
                showToast("La cola está vacía.");
            }
            break;
        case "eq": eqOpen = true; break;
        case "nowplaying": openNowPlaying(); break;
        case "lyrics": go("lyrics"); break;
        case "sources": go("sources"); break;
        case "settings": openSettings(); break;
        case "library": go("library"); break;
        }
        if (id !== "nowplaying" && id !== "settings" && id !== "library" && id !== "queue"
                && id !== "eq" && id !== "sources") {
            showToast("Comando ejecutado.");
        }
    }

    // ----- Library lookups -----
    function albumFor(key) {
        for (let i = 0; i < albums.length; ++i) {
            if (albums[i].albumKey === key) {
                return albums[i];
            }
        }
        return null;
    }

    function albumsFromTracks(list) {
        const seen = [];
        const result = [];
        for (let i = 0; i < list.length; ++i) {
            const key = list[i].albumKey;
            if (!key || seen.indexOf(key) >= 0) {
                continue;
            }
            seen.push(key);
            const album = albumFor(key);
            if (album) {
                result.push(album);
            }
        }
        return result;
    }

    function albumTracks(key) {
        const list = tracks.filter(function (track) { return track.albumKey === key; });
        list.sort(function (a, b) {
            if ((a.discNumber || 0) !== (b.discNumber || 0)) {
                return (a.discNumber || 0) - (b.discNumber || 0);
            }
            return (a.trackNumber || 0) - (b.trackNumber || 0);
        });
        return list;
    }

    function artistTracks(name) {
        const lower = String(name || "").toLowerCase();
        const list = tracks.filter(function (track) {
            return (track.artists || []).some(function (artist) {
                return artist.toLowerCase() === lower;
            });
        });
        list.sort(function (a, b) {
            const albumOrder = (a.albumTitle || "").localeCompare(b.albumTitle || "", "es");
            if (albumOrder !== 0) {
                return albumOrder;
            }
            return (a.trackNumber || 0) - (b.trackNumber || 0);
        });
        return list;
    }

    function albumsForArtist(name) {
        const lower = String(name || "").toLowerCase();
        return albums.filter(function (album) {
            return (album.albumArtists || []).some(function (artist) {
                return artist.toLowerCase() === lower;
            }) || (album.artists || []).some(function (artist) {
                return artist.toLowerCase() === lower;
            });
        });
    }

    function hasArtist(name) {
        const lower = String(name || "").toLowerCase();
        return artists.some(function (artist) {
            return artist.name.toLowerCase() === lower;
        });
    }

    function genreTracks(name) {
        const lower = String(name || "").toLowerCase();
        return tracks.filter(function (track) {
            return (track.genres || []).some(function (genre) {
                return genre.toLowerCase() === lower;
            });
        });
    }

    function tracksInFolder(path, list) {
        if (!path) return [];
        const prefix = path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase() + "/";
        return list.filter(function (track) {
            return track.path && track.path.replace(/\\/g, "/").toLowerCase().startsWith(prefix);
        });
    }

    function folderTrackCount(folder) {
        return folder ? tracksInFolder(folder.path, tracks).length : 0;
    }

    function openFolder(folder) {
        if (!folder || !folder.path) return;
        setLibraryTab("songs");
        selectedFolderPath = folder.path;
    }

    function sortTrackList(list) {
        const copy = list.slice();
        const direction = sortAscending ? 1 : -1;
        copy.sort(function (a, b) {
            let left = "";
            let right = "";
            switch (trackSort) {
            case "artist":
                left = (a.artists || []).join(", ");
                right = (b.artists || []).join(", ");
                break;
            case "album":
                left = a.albumTitle || "";
                right = b.albumTitle || "";
                break;
            case "added":
                return direction * ((a.dateAdded || 0) - (b.dateAdded || 0));
            case "duration":
                return direction * ((a.durationMs || 0) - (b.durationMs || 0));
            case "plays":
                return direction * ((a.playCount || 0) - (b.playCount || 0));
            default:
                left = a.title || "";
                right = b.title || "";
                break;
            }
            return direction * left.localeCompare(right, "es", { sensitivity: "base" });
        });
        return copy;
    }

    function sortAlbumList(list) {
        const copy = list.slice();
        copy.sort(function (a, b) {
            if (albumSort === "year") {
                return (b.year || 0) - (a.year || 0);
            }
            if (albumSort === "added") {
                return (b.dateAdded || 0) - (a.dateAdded || 0);
            }
            return (a.title || "").localeCompare(b.title || "", "es", { sensitivity: "base" });
        });
        return copy;
    }

    // ----- Formatting -----
    function formatTime(milliseconds) {
        const totalSeconds = Math.max(0, Math.floor((milliseconds || 0) / 1000));
        const hours = Math.floor(totalSeconds / 3600);
        const minutes = Math.floor((totalSeconds % 3600) / 60);
        const seconds = totalSeconds % 60;
        if (hours > 0) {
            return hours + ":" + String(minutes).padStart(2, "0") + ":" + String(seconds).padStart(2, "0");
        }
        return minutes + ":" + String(seconds).padStart(2, "0");
    }

    function formatHours(hours) {
        const value = Number(hours) || 0;
        if (value <= 0) {
            return "0 min";
        }
        if (value < 1) {
            return Math.max(1, Math.round(value * 60)) + " min";
        }
        if (value >= 10) {
            return Math.round(value) + " h";
        }
        return value.toFixed(1).replace(".", ",") + " h";
    }

    function formatSampleRate(rate) {
        if (!rate) {
            return "";
        }
        if (rate % 1000 === 0) {
            return (rate / 1000) + " kHz";
        }
        return (rate / 1000).toFixed(1) + " kHz";
    }

    function formatBitrate(bps) {
        return bps ? Math.round(bps / 1000) + " kbps" : "";
    }

    function formatBytes(bytes) {
        if (!bytes) {
            return "0 MB";
        }
        if (bytes > 1024 * 1024 * 1024) {
            return (bytes / (1024 * 1024 * 1024)).toFixed(1) + " GB";
        }
        return Math.round(bytes / (1024 * 1024)) + " MB";
    }

    function fileUrl(path) {
        if (!path) {
            return "";
        }
        const text = String(path);
        if (!internetEnabled && /^https?:/i.test(text)) return "";
        if (text.startsWith("http://") || text.startsWith("https://") || text.startsWith("file:")
                || text.startsWith("qrc:") || text.startsWith("data:")) {
            return text;
        }
        let normalized = text.replace(/\\/g, "/");
        if (normalized.startsWith("//")) {
            return "file:" + normalized;
        }
        if (!normalized.startsWith("/")) {
            normalized = "/" + normalized;
        }
        return "file://" + normalized;
    }

    function genreLabel(track) {
        return track && track.genres && track.genres.length > 0 ? track.genres.join(", ") : "";
    }

    function showToast(message) {
        if (!message || String(message).length === 0) {
            return;
        }
        toastRequested(String(message));
    }

    signal toastRequested(string message)
}
