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
    property string selectedGenre: ""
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
    readonly property var plugins: core.plugins
    readonly property var marketplacePlugins: core.marketplacePlugins
    readonly property var marketplaceRepositories: core.marketplaceRepositories || []
    readonly property bool pluginCatalogueOnline: settings.pluginCatalogueOnline !== false
    readonly property string marketplaceNotice: {
        if (!pluginCatalogueOnline) {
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
    readonly property var localAlignStatus: core.localAlignStatus || ({})
    readonly property bool localAlignSupported: localAlignStatus.supported === true
    readonly property string localAlignState: localAlignStatus.state || "idle"
    readonly property bool localAlignReady: localAlignStatus.ready === true
    readonly property bool localAlignBusy: localAlignState === "downloading" || localAlignState === "extracting"
    readonly property real localAlignProgress: localAlignStatus.totalBytes > 0
        ? Math.min(1, (localAlignStatus.downloadedBytes || 0) / localAlignStatus.totalBytes) : 0
    readonly property var localAlignModels: localAlignStatus.whisperModels || []
    property bool localAlignPreparing: false
    property bool localAlignRemoving: false
    property string localAlignActionError: ""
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

    // ----- Playback -----
    readonly property bool playing: player.playing === true && player.paused !== true
    readonly property bool paused: player.paused === true
    readonly property int currentId: player.trackId !== undefined && player.trackId !== null ? player.trackId : -1
    readonly property real positionMs: progress.positionMs !== undefined ? progress.positionMs : (player.positionMs || 0)
    readonly property var currentTrack: {
        if (currentId < 0) {
            return null;
        }
        for (let i = 0; i < tracks.length; ++i) {
            if (tracks[i].id === currentId) {
                return tracks[i];
            }
        }
        const indexed = currentQueueIndex >= 0 ? queue[currentQueueIndex] : null;
        // Remote entries may share trackId 0. Only the active slot identifies them.
        const entry = indexed && indexed.trackId === currentId
                    ? indexed : (currentId === 0 ? null : queue.find(item => item.trackId === currentId));
        if (!entry) return null;
        return {
            id: entry.trackId,
            path: entry.path,
            sessionOnly: entry.sessionOnly === true,
            title: entry.title,
            artists: entry.artist ? entry.artist.split(", ") : [],
            albumTitle: entry.album || "",
            albumKey: "",
            durationMs: entry.durationMs || 0,
            artworkId: entry.artworkId || null,
            love: 0,
            rating: 0
        };
    }
    readonly property string playbackInteractionKey: currentId === 0
                                                        ? "0:" + (currentTrack ? currentTrack.path || currentTrack.title : "")
                                                        : String(currentId)
    readonly property real durationMs: currentTrack && currentTrack.durationMs > 0
                                        ? currentTrack.durationMs
                                        : (player.durationMs || 0)
    readonly property real progressFraction: durationMs > 0 ? Math.max(0, Math.min(1, positionMs / durationMs)) : 0
    readonly property var meters: {
        const p = progress || {};
        const m = p.meters || {};
        return {
            low: p.levelLow || m.levelLow || 0,
            mid: p.levelMid || m.levelMid || 0,
            high: p.levelHigh || m.levelHigh || 0,
            level: p.level || m.level || 0,
            kick: p.kickImpulse || m.kickImpulse || 0,
            pan: p.stereoPan || m.stereoPan || 0,
            centroid: m.spectralCentroid || 0
        };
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
    // The lyrics engine is keyed by an indexed local track. Plugin URIs
    // share the sentinel ID 0 and do not identify a local reference.
    function pluginWithoutLyrics(track) {
        return track?.id === 0 && String(track.path || "").startsWith("plugin://");
    }
    readonly property bool remoteLyricsUnavailable: pluginWithoutLyrics(currentTrack)
    readonly property var pluginLyricRef: remoteLyricsUnavailable ? pluginReferenceForPath(currentTrack.path) : null
    readonly property bool pluginLyricsTrack: pluginLyricRef !== null
    readonly property string pluginLyricsUnavailableMessage: {
        const info = pluginLyricRef ? pluginById(pluginLyricRef.pluginId) : null;
        return info && !info.enabled && info.manifest?.capabilities?.includes("lyrics")
            ? qsTr("Activa la fuente para ver sus letras.")
            : qsTr("Esta fuente no ofrece letras");
    }
    readonly property bool pluginLyricsSupported: {
        if (!pluginLyricRef || typeof core.requestPluginLyrics !== "function") return false;
        const info = pluginById(pluginLyricRef.pluginId);
        return !!info?.enabled && !!info.manifest?.capabilities?.includes("lyrics");
    }
    onPluginLyricsSupportedChanged: {
        if (pluginLyricsTrack && nowPlayingOpen) {
            forgetPluginLyricsRequest();
            if (!pluginLyricsSupported) {
                lyricsData = ({});
                if (pluginLyricRef) invalidatePluginLyrics(pluginLyricRef.pluginId);
            }
            ensureLyrics(false);
        }
    }
    property string pluginLyricPath: ""
    property int pluginLyricRequestId: 0
    property var pluginLyricsCache: ({})
    property var lyricsData: ({})
    property var lyricsCache: ({})
    property bool lyricsLoading: false
    property var lyricsFetches: ({})
    property var lyricsAlignments: ({})
    readonly property var currentLyricsAlignment: remoteLyricsUnavailable ? ({}) : lyricsAlignments[currentId] || ({})
    readonly property string lyricsAlignmentState: currentLyricsAlignment.state || "idle"
    readonly property string lyricsAlignmentError: currentLyricsAlignment.error || ""
    readonly property string lyricsAlignmentStatus: {
        if (remoteLyricsUnavailable) return pluginLyricsSupported ? "" : pluginLyricsUnavailableMessage;
        if (lyricsAlignmentState === "running") return qsTr("Alineando letra…");
        if (lyricsAlignmentState === "succeeded") return qsTr("Letra sincronizada.");
        return lyricsAlignmentError;
    }
    readonly property bool lyricsAligning: lyricsAlignmentState === "running"
    property string lyricsError: ""
    property int lyricsTrackId: -1
    property int lyricsRevision: 0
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
    property bool moodInstalling: false

    // ----- Plugins -----
    property bool marketplaceLoading: false
    property string marketplaceError: ""
    property bool pluginInstalling: false
    property string pluginInstallingId: ""
    property var bundledPlugins: []
    readonly property var searchSources: (plugins || []).filter(p => p.enabled && p.manifest
        && (p.manifest.capabilities || []).includes("search")).map(p => p.manifest)
    readonly property var homeSources: (plugins || []).filter(p => p.enabled && p.manifest
        && (p.manifest.capabilities || []).includes("home")).map(p => p.manifest)
    readonly property var streamingSources: (plugins || []).filter(p => p.enabled && p.manifest
        && (p.manifest.capabilities || []).some(c => c === "home" || c === "search" || c === "stream" || c === "download" || c === "import_playlists" || c === "import_likes")).map(p => p.manifest)
    readonly property var likesImportSources: (plugins || []).filter(p => p.enabled && p.manifest
        && (p.manifest.capabilities || []).includes("import_likes")).map(p => p.manifest)
    readonly property var activeSource: searchSources.find(p => p.id === pluginSearchPluginId) || null
    property var pluginSearchResults: []
    onTrimmedQueryChanged: { clearSourceResults(); clearCatalogSearch(); }
    onSearchOpenChanged: if (!searchOpen) { clearSourceResults(); clearCatalogSearch(); catalogBrowseKind = ""; }
    onSearchSourcesChanged: {
        if (pluginSearchPluginId && !searchSources.some(p => p.id === pluginSearchPluginId))
            clearSourceResults();
        const copy = {};
        for (const source of searchSources) {
            const key = "@" + source.id;
            if (catalogSearchRecords[key]) copy[key] = catalogSearchRecords[key];
        }
        catalogSearchRecords = copy;
    }


    // These results are a transient extension of search, not library rows.
    // The provider id and remote id remain separate throughout.
    property string catalogQuery: ""
    property string catalogKind: "track"
    property string catalogBrowseKind: ""
    property var catalogSearchRecords: ({})
    property var catalogSearchRequests: ({})

    function clearCatalogSearch() {
        catalogQuery = "";
        catalogSearchRecords = ({});
    }

    function catalogRecord(pluginId) {
        return catalogSearchRecords["@" + pluginId] || null;
    }

    function setCatalogRecord(pluginId, record) {
        const copy = Object.assign({}, catalogSearchRecords);
        copy["@" + pluginId] = record;
        catalogSearchRecords = copy;
    }

    function beginCatalogSearch(raw, kind) {
        const query = String(raw || "").trim();
        const type = ["track", "album", "artist", "playlist"].includes(kind) ? kind : "track";
        // Only the explicit search gesture calls this function. Input updates,
        // local field filters and app commands never pass through it.
        if (!query || /^(>|(?:artist|album|genre):)/i.test(query)
                || encodeURIComponent(query).replace(/%[0-9A-F]{2}/gi, "x").length > 512
                || typeof core.searchPluginCatalog !== "function") return false;
        if (catalogQuery === query && catalogKind === type && Object.keys(catalogSearchRecords).length) return false;
        catalogQuery = query;
        catalogKind = type;
        const records = {};
        for (const source of searchSources) {
            // Search-only adapters need not implement collection kinds.
            if (type !== "track" && !(source.capabilities || []).includes("home")) continue;
            records["@" + source.id] = { phase: "queued", page: 0, items: [], error: "", next: null };
        }
        catalogSearchRecords = records;
        drainCatalogRequests();
        return Object.keys(records).length > 0;
    }

    function drainCatalogRequests() {
        if (!catalogQuery || !searchOpen) return;
        let pending = Object.assign({}, catalogSearchRequests);
        let budget = 4 - Object.keys(pending).length;
        for (const source of searchSources) {
            if (budget <= 0) break;
            const key = "@" + source.id;
            const record = catalogSearchRecords[key];
            if (!record || record.phase !== "queued" || pending[key]) continue;
            const request = core.searchPluginCatalog(source.id, catalogQuery, catalogKind, record.page);
            if (request > 0) {
                pending[key] = { request: request };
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
        if (catalogSearchRequests[key]?.request !== request) return;
        const pending = Object.assign({}, catalogSearchRequests);
        delete pending[key];
        catalogSearchRequests = pending;
        const record = catalogRecord(pluginId);
        if (record?.request === request && searchSources.some(p => p.id === pluginId) && searchOpen) {
            const message = error ? pluginConnectionMessage(pluginId, error) : "";
            const nextPage = Number.isInteger(result?.nextPage) && result.nextPage > record.page ? result.nextPage : null;
            const items = error ? record.items : appendCatalogItems(record.items, result?.items);
            setCatalogRecord(pluginId, Object.assign({}, record, {
                phase: error ? "error" : "ready", items: items,
                next: !error ? nextPage : record.next, error: message
            }));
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
        if (!record || catalogQuery !== trimmedQuery || record.phase === "queued"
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

    function pluginConnectionMessage(pluginId, rawError) {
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
            return qsTr("La fuente limitó las consultas. Inténtalo más tarde.");
        return qsTr("La fuente no respondió. Puedes reintentarlo.");
    }

    function clearSourceResults() {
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
    readonly property var sortedTracks: sortTrackList(tracks)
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
    readonly property var selectedGenreTracks: selectedGenre.length > 0 ? genreTracks(selectedGenre) : []

    // ----- Search -----
    readonly property string trimmedQuery: searchQuery.trim()
    readonly property bool commandQuery: trimmedQuery.startsWith(">")
    readonly property var searchTrackResults: searchTracksFor(trimmedQuery)
    readonly property var searchAlbumResults: searchAlbumsFor(trimmedQuery)
    readonly property var searchArtistResults: searchArtistsFor(trimmedQuery)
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
        { id: "play", title: "Reproducir", subtitle: "Reanudar o iniciar la biblioteca" },
        { id: "pause", title: "Pausa", subtitle: "Pausar la reproducción" },
        { id: "next", title: "Siguiente", subtitle: "Saltar a la pista siguiente" },
        { id: "previous", title: "Anterior", subtitle: "Volver a la pista anterior" },
        { id: "shuffle", title: "Aleatorio", subtitle: "Reproducir toda la biblioteca en orden aleatorio" },
        { id: "queue", title: "Cola", subtitle: "Abrir la cola de reproducción" },
        { id: "eq", title: "Ecualizador", subtitle: "Abrir el ecualizador" },
        { id: "nowplaying", title: "Ahora suena", subtitle: "Abrir la pista actual con letras" },
        { id: "lyrics", title: "Letras e IA", subtitle: "Motores de letras sincronizadas y análisis local" },
        { id: "sources", title: "Fuentes", subtitle: "Radio y plugins" },
        { id: "settings", title: "Ajustes", subtitle: "Abrir los ajustes" },
        { id: "library", title: "Biblioteca", subtitle: "Abrir la biblioteca" }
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
    readonly property string greeting: {
        const hour = new Date().getHours();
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
        const now = new Date();
        return days[now.getDay()] + ", " + now.getDate() + " DE " + months[now.getMonth()];
    }
    readonly property string librarySummary: trackCount + (trackCount === 1 ? " canción" : " canciones")
                                            + "  /  " + albumCount + (albumCount === 1 ? " álbum" : " álbumes")
                                            + "  /  " + artistCount + (artistCount === 1 ? " artista" : " artistas")

    Timer {
        id: paletteTimer
        interval: 280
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
            store.refreshLocalAlignStatus();
        }

        function onPlayerChanged() {
            store.applyTheme();
        }

        function onSystemDarkChanged() {
            store.applyTheme();
        }

        function onLyricsResponse(requestId, trackId, kind, lyrics, error) {
            if (kind === "align") {
                const job = store.lyricsAlignments[trackId];
                if (!job || job.requestId !== requestId || job.state !== "running") {
                    return;
                }
                store.setLyricsAlignment(trackId, requestId, error ? "failed" : "succeeded", error);
                if (!error) {
                    store.cacheLyricsResult(trackId, lyrics);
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
                store.cacheLyricsResult(trackId, lyrics);
                // Only the explicit online menu action opts into the legacy
                // search-then-align workflow, never background lyric loads.
                if (fetch.alignAfterSearch && store.currentId === trackId) {
                    if (!lyrics.text || !lyrics.text.trim()) {
                        store.lyricsError = qsTr("LRCLIB no tiene una letra para esta canción.");
                    } else if (!lyrics.hasWordTiming && (store.settings.localSyncPlan || "lite") !== "lite") {
                        store.requestAlignment();
                    }
                }
            }
        }

        function onLyricsSaved(trackId, savedPath) {
            // A response queued before a manual save must not replace that edit.
            store.forgetLyricsFetch(trackId)
            store.showToast(savedPath.length > 0
                            ? "Letra guardada en " + savedPath
                            : "Letra guardada en la biblioteca");
            if (store.currentId === trackId) {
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
            }
        }

        function onArtistInfoReady(artist, info) {
            const key = artist.toLowerCase();
            const next = Object.assign({}, store.artistInfoCache);
            next[key] = info;
            store.artistInfoCache = next;
            store.finishArtistPrefetch(artist);
            if (store.artistInfoLoading.toLowerCase() === key) {
                store.artistInfoLoading = "";
            }
        }

        function onArtistInfoFailed(artist, error) {
            const key = artist.toLowerCase();
            const background = !!store.artistPrefetchPending[key];
            if (background) {
                const failed = Object.assign({}, store.artistPrefetchFailed);
                failed[key] = true;
                store.artistPrefetchFailed = failed;
            }
            store.finishArtistPrefetch(artist);
            if (store.artistInfoLoading.toLowerCase() === key) {
                store.artistInfoLoading = "";
                store.showToast(error);
            } else if (!background) {
                store.showToast(error);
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
            const label = info && info.manifest && info.manifest.name
                          ? info.manifest.name
                          : (info && info.id ? info.id : "");
            store.showToast("Plugin instalado: " + label);
            if (info?.manifest?.id) store.invalidatePluginLyrics(info.manifest.id);
            if (info?.manifest?.id === store.pluginHomeSourceId)
                store.refreshPluginHome(true);
        }

        function onPluginInstallFailed(error) {
            store.pluginInstalling = false;
            store.pluginInstallingId = "";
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
            if (kind === "likes") {
                const localCount = summary && summary.lovedLocal ? summary.lovedLocal : 0;
                const remoteCount = summary && summary.remoteOnly ? summary.remoteOnly : 0;
                store.showToast("Me gusta importados (" + localCount + " locales, " + remoteCount + " remotos).");
            } else {
                const name = summary && summary.playlistName ? summary.playlistName : "playlist";
                store.showToast("Playlist importada: " + name);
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
            store.acceptCatalogReply(request, pluginId, result, error);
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
        target: typeof core.playPluginTracks === "function" ? core : null

        function onPluginPlayFinished(pluginId, error, result) {
            const pending = store.pendingPluginPlayback;
            if (!pending || pending.pluginId !== pluginId) return;
            store.pendingPluginPlayback = null;
            if (error) {
                store.failedPluginPlayback = Object.assign({}, pending, { message: error });
            } else if (result?.covers) {
                store.currentPluginCovers = result.covers;
            }
        }

        function onPluginPlayPendingChanged() {
            if (!core.pluginPlayPending || store.pluginNextPending) store.pendingPluginPlayback = null;
        }

        function onPluginQueuePlaybackWarning(entryId, pluginId, title, skipped) {
            const row = Array.from(store.queue || []).find(item => item.entryId === entryId);
            const ref = store.pluginReferenceForPath(row?.path);
            if (!row || !ref || ref.pluginId !== pluginId) return;
            const message = skipped
                ? qsTr("No se pudo reproducir «%1». Se pasó a la siguiente pista local.").arg(title)
                : qsTr("La fuente no pudo reproducir «%1». Puedes reintentar o elegir otra pista.").arg(title);
            store.failedPluginPlayback = { pluginId: pluginId, entryId: entryId,
                                             remoteId: ref.remoteId, title: title, message: message };
            store.showToast(message);
        }
    }

    Connections {
        target: typeof core.requestPluginLyrics === "function" ? core : null

        function onPluginLyricsReady(requestId, trackPath, result, error) {
            if (requestId !== store.pluginLyricRequestId || trackPath !== store.pluginLyricPath
                    || trackPath !== store.currentTrack?.path || !store.pluginLyricsSupported) return;
            store.forgetPluginLyricsRequest();
            if (error) {
                store.lyricsError = error;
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
            store.displayProviderLyrics(lyric);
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
        refreshLocalAlignStatus();
        loadBundledCatalog();
        Qt.callLater(reconcilePluginHomeSource);
    }

    onIsReadyChanged: if (isReady) {
        loadBundledCatalog();
        Qt.callLater(reconcilePluginHomeSource);
    }

    onCurrentTrackChanged: {
        if (settings.followAlbumCoverColor) applyTheme();
        paletteTimer.restart();
        if (pluginLyricPath && currentTrack?.path !== pluginLyricPath) {
            forgetPluginLyricsRequest();
            pluginLyricPath = "";
            lyricsData = ({});
            lyricsTrackId = -1;
            lyricsError = "";
        }
        if (nowPlayingOpen || studioOpen) {
            ensureLyrics(false);
        } else if (pluginWithoutLyrics(currentTrack)) {
            forgetPluginLyricsRequest();
            lyricsData = ({});
            lyricsTrackId = -1;
            lyricsError = "";
        }
    }

    onNowPlayingOpenChanged: {
        if (nowPlayingOpen && currentTrack) {
            ensureLyrics(false);
        }
    }

    // ----- Navigation -----
    function go(target) {
        previousSection = section;
        section = target;
        searchOpen = false;
        nowPlayingOpen = false;
        similarOpen = false;
    }

    function openPluginSource(pluginId) {
        const hasSearch = searchSources.some(p => p.id === pluginId);
        const hasHome = homeSources.some(p => p.id === pluginId);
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

    function openArtist(name) {
        selectedArtist = name;
        section = "artists";
        nowPlayingOpen = false;
        searchOpen = false;
        loadArtistInfo(name, false);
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
        selectedFolderPath = "";
        libraryTab = tab;
        selectedAlbumKey = "";
        selectedPlaylistPath = "";
        selectedPlaylistName = "";
        playlistTracks = [];
        section = "library";
        nowPlayingOpen = false;
        searchOpen = false;
    }

    // ----- Playback commands -----
    function playTrack(track) {
        if (!track) {
            return;
        }
        core.playTracks([track.id], 0);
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
        playTracksList(entries, 0);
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

    function seekFraction(fraction) {
        const target = Math.round(Math.max(0, Math.min(1, fraction)) * durationMs);
        core.command({ kind: "seek", position_ms: target });
    }

    function seekTo(ms) {
        core.command({ kind: "seek", position_ms: Math.max(0, Math.round(ms)) });
    }

    property real lastNonZeroVolume: 0.75

    function setVolume(value) {
        const clamped = Math.max(0, Math.min(1, value));
        // Match the engine and 4.6.2: only zero is muted. Remember even
        // very low levels, including a direct slider jump to silence.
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
        if (track) {
            core.enqueueTracks([track.id]);
            showToast("Añadida a la cola: " + track.title);
        }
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

    function removeFromPlaylist(playlistPath, track) {
        if (!track?.path || !customPlaylists.some(p => p.id === playlistPath)) return false;
        // Pass the raw library path with its ID; only the backend edits the
        // source, including entries this library cannot resolve.
        if (!core.removePlaylistTrack(playlistPath, track.id, track.path)) return false;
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
        if (!finishOnboarding()) return;
        if (trackCount === 0 && !pluginHomeSourceId) {
            openSettings(0);
        }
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
            health: "Estado de la fuente",
            lyrics: "Letras de la fuente",
            search: "Buscar",
            stream: "Escuchar en streaming",
            download: "Descargar",
            import_playlists: "Importar listas",
            import_likes: "Importar Me gustos",
            auth: "Conectar cuenta"
        };
        return (capabilities || []).map(function (cap) {
            return labels[cap] || String(cap);
        });
    }

    function installBundledPlugin(pluginId) {
        if (pluginInstalling) return false;
        if (typeof core.installBundledPlugin !== "function") {
            showToast("Esta versión no permite instalar fuentes incluidas.");
            return false;
        }
        pluginInstalling = true;
        pluginInstallingId = pluginId;
        if (core.installBundledPlugin(pluginId) < 0) {
            pluginInstalling = false;
            pluginInstallingId = "";
            showToast("No se pudo instalar la fuente.");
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
            showToast("Esta versión no permite instalar fuentes locales.");
            return false;
        }
        pluginInstalling = true;
        pluginInstallingId = cleanPath;
        if (core.installPluginPath(cleanPath) < 0) {
            pluginInstalling = false;
            pluginInstallingId = "";
            showToast("No se pudo instalar la fuente.");
            return false;
        }
        return true;
    }

    function setPluginEnabled(pluginId, enabled) {
        const info = pluginById(pluginId);
        if (!info) return false;
        // Readback masks secrets. Toggling must patch only the enabled bit,
        // never write the masked values back into the provider's configuration.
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
        const policy = pluginCatalogueOnline ? (mode || "refresh") : "cache";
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
        if (core.setPluginConfig(pluginId, enabled === true, config || ({}))) {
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
        if (core.openPluginDetail(pluginId, cleanKind, cleanRemote) < 0) {
            pluginDetailLoading = false;
            pluginDetailError = qsTr("No se pudo abrir el detalle. Vuelve a intentarlo.");
            const next = Object.assign({}, pluginDetail);
            next.loading = false;
            pluginDetail = next;
            return false;
        }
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
                          ? qsTr("Radio del artista · generada por la fuente")
                          : qsTr("Radio de la pista · generada por la fuente"),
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
        if (!ref || pluginById(ref.pluginId)?.enabled !== true) return "";
        return currentPluginCovers[row.path] || "";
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

    function openPluginArtistSearchForCurrentTrack() {
        const ref = pluginReferenceForPath(currentTrack?.path);
        const name = currentTrack?.artists?.[0] || "";
        if (!ref || !name || !preparePluginSource(ref.pluginId)) return;
        searchPlugin(ref.pluginId, name, "artist", 0);
    }

    function pluginReferenceForPath(path) {
        if (typeof path !== "string" || !path.startsWith("plugin://")) return null;
        const ref = path.slice("plugin://".length);
        const separator = ref.indexOf("/");
        if (separator <= 0 || separator >= ref.length - 1) return null;
        return { pluginId: ref.slice(0, separator), remoteId: ref.slice(separator + 1) };
    }

    function playPluginTrack(pluginId, item) {
        return !!item && playPluginTracks(pluginId, [item], 0);
    }

    function playPluginTracks(pluginId, items, startIndex) {
        const list = items ? Array.from(items) : [];
        if (!list.length || list.length > 4000 || !Number.isInteger(startIndex)
                || startIndex < 0 || startIndex >= list.length) return false;
        const rows = list.map(item => {
            if (!item?.remoteId || (item.kind && item.kind !== "track")) return null;
            return { remoteId: String(item.remoteId), title: String(item.title || item.remoteId),
                     artists: Array.from(item.artists || []), album: String(item.album || ""),
                     durationMs: Math.max(0, Math.round(item.durationMs || 0)),
                     artworkUrl: String(item.artworkUrl || "") };
        });
        if (rows.some(row => !row)) return false;
        const row = rows[startIndex];
        return startPluginPlayback({ pluginId: pluginId, remoteId: row.remoteId,
                                     title: row.title, rows: rows, startIndex: startIndex });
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
            started = core.playPluginTracks(selection.pluginId, selection.rows, selection.startIndex);
        } else if (selection.rows.length === 1) {
            const row = selection.rows[0];
            started = core.playPluginTrack(selection.pluginId, row.remoteId, row.title,
                                           row.artists.join(", "), row.album, row.durationMs, "");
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
        if (!isReady || !manifest) return false;
        const prior = pluginHomeFor(id);
        if (replaceInFlight !== true && (prior.loading || (!force && prior.checked))) return false;
        const health = manifest.capabilities?.includes("health") && typeof core.checkPluginHealth === "function";
        setPluginHomeRecord(id, { loading: true, error: "", health: health ? "checking" : "unsupported" });
        if (health && core.checkPluginHealth(id) < 0) setPluginHomeRecord(id, { health: "unavailable" });
        if (typeof core.fetchPluginHome !== "function" || core.fetchPluginHome(id) < 0) {
            setPluginHomeRecord(id, { loading: false, checked: true,
                error: qsTr("No se pudo iniciar la carga de la fuente.") });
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
                     durationMs: item.durationMs || 0, artworkUrl: item.artworkUrl || "" };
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
                items: items
            });
        }
        return { pluginId: pluginId, shelves: shelves };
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

    function downloadPluginTrack(pluginId, item) {
        if (!item) {
            return;
        }
        if (core.downloadPluginTrack(
                pluginId,
                item.remoteId || "",
                item.title || "",
                (item.artists || []).join(", "),
                item.album || "",
                item.durationMs || 0,
                item.artworkUrl || "") >= 0) {
            showToast("Descarga iniciada en segundo plano.");
        }
    }

    function importPluginPlaylist(pluginId, remoteId) {
        if (core.importPluginPlaylist(pluginId, remoteId) >= 0) {
            showToast("Importando playlist…");
        }
    }

    function importPluginLikes(pluginId) {
        if (core.importPluginLikes(pluginId) >= 0) {
            showToast("Importando Me gusta…");
        }
    }

    function hasPinnedCataloguePackage(entry) {
        return /^[0-9a-fA-F]{64}$/.test(String(entry?.sha256 || ""));
    }

    function catalogueRequiresService(manifest) {
        return manifest?.runtime === "http" && manifest.allowLocalhost === true
            && (manifest.allowedDomains || []).length === 0;
    }

    function installMarketplacePlugin(entry) {
        if (!pluginCatalogueOnline || pluginInstalling || !entry?.id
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

    function prepareLocalAlignModel(plan) {
        if (localAlignPreparing) return false;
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
    function setLyricsAlignment(trackId, requestId, state, error) {
        const next = Object.assign({}, lyricsAlignments);
        if (state === "idle") {
            delete next[trackId];
        } else {
            next[trackId] = { requestId: requestId, state: state, error: error || "" };
        }
        lyricsAlignments = next;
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
        next[trackId] = lyrics;
        lyricsCache = next;
        displayLyrics(trackId, lyrics);
    }

    function ensureLyrics(force, alignAfterSearch) {
        const track = currentTrack;
        // Provider content stays tied to its case-sensitive path, not the
        // sentinel id shared by all remote tracks. Never invoke local models.
        if (pluginWithoutLyrics(track)) {
            ensurePluginLyrics(track, pluginReferenceForPath(track.path), force === true);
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
        if (!force && lyricsCache[track.id]) {
            displayLyrics(track.id, lyricsCache[track.id]);
            lyricsLoading = lyricsFetches[track.id] !== undefined;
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
        next[track.id] = { requestId: requestId, alignAfterSearch: alignAfterSearch === true };
        lyricsFetches = next;
        lyricsLoading = true;
        lyricsError = "";
    }

    function ensurePluginLyrics(track, ref, force) {
        if (pluginLyricPath !== track.path) {
            forgetPluginLyricsRequest();
            pluginLyricPath = track.path;
            lyricsData = ({});
            lyricsTrackId = 0;
            lyricsError = "";
        }
        if (!ref || !pluginLyricsSupported) {
            lyricsData = ({});
            forgetPluginLyricsRequest();
            lyricsError = "";
            return;
        }
        if (!force && pluginLyricsCache[track.path]) {
            displayProviderLyrics(pluginLyricsCache[track.path]);
            return;
        }
        if (!force && pluginLyricRequestId > 0) return;
        const requestId = core.requestPluginLyrics(ref.pluginId, ref.remoteId);
        if (requestId <= 0) {
            forgetPluginLyricsRequest();
            lyricsError = qsTr("No se pudo solicitar la letra a la fuente.");
            return;
        }
        pluginLyricRequestId = requestId;
        lyricsLoading = true;
        lyricsError = "";
    }

    function forgetPluginLyricsRequest() {
        pluginLyricRequestId = 0;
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
            lyricsData = ({});
            if (nowPlayingOpen && currentTrack?.path === pluginLyricPath) ensureLyrics(false);
        }
    }

    function displayProviderLyrics(lyric) {
        lyricsData = lyric;
        lyricsTrackId = 0;
        lyricsError = lyric.text ? "" : qsTr("La fuente no tiene letra para esta pista.");
        lyricsRevision += 1;
    }

    function requestLyrics(alignAfterSearch) {
        if (!currentTrack || lyricsAligning) return;
        if (pluginLyricsTrack) {
            if (pluginLyricsSupported) ensureLyrics(true);
            return;
        }
        if (remoteLyricsUnavailable) return;
        setLyricsAlignment(currentTrack.id, -1, "idle", "");
        ensureLyrics(true, alignAfterSearch === true && settings.downloadLyricsOnline === true);
    }

    // Keep the three legacy actions distinct: align the reference, repair its
    // timings, or regenerate text from the audio.
    function requestAlignment(repairTiming, regenerate) {
        const track = currentTrack;
        if (!track || remoteLyricsUnavailable || lyricsAligning) {
            return;
        }
        const status = core.requestAlignment(track.id, JSON.stringify({
            reference: lyricsTrackId === track.id && lyricsData.text ? lyricsData : null,
            repairTiming: repairTiming === true,
            regenerate: regenerate === true
        }));
        if (!(status.requestId > 0)) {
            setLyricsAlignment(track.id, -1, "failed",
                               status.error || qsTr("No se pudo iniciar la sincronización."));
            return;
        }
        // Ignore an older, overlapping lookup; its response must not overwrite karaoke timings.
        forgetLyricsFetch(track.id);
        lyricsLoading = false;
        setLyricsAlignment(track.id, status.requestId, "running", "");
    }

    function saveLyrics(lrc, sidecar) {
        if (!currentTrack || currentTrack.id <= 0 || lyricsTrackId !== currentTrack.id || lyricsAligning) {
            showToast(qsTr("La letra todavía no está lista para guardar en esta pista."));
            return false;
        }
        return core.saveLyrics(currentTrack.id, lrc, sidecar === true);
    }

    // ----- Artist info / AutoEQ -----
    function loadArtistInfo(name, force) {
        // Visiting an artist is not permission to fetch their profile.
        // Keep cached entries available; only an explicit refresh opts in.
        const manual = force === true;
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
            artistInfoLoading = "";
        }
    }

    function artistInfoFor(name) {
        return name ? (artistInfoCache[name.toLowerCase()] || null) : null;
    }

    // Portraits for the artists on screen, two at a time. Each call replaces
    // the pending window so fast scrolling never queues every artist passed.
    function prefetchArtistPhotos(names) {
        if (settings.downloadArtistInformation !== true) {
            return;
        }
        const pending = Object.assign({}, artistPrefetchPending);
        for (const queued of artistPrefetchQueue) {
            delete pending[queued.toLowerCase()];
        }
        const queue = [];
        for (const raw of names || []) {
            const name = String(raw || "").trim();
            const key = name.toLowerCase();
            if (!key || artistInfoCache[key] || pending[key] || artistPrefetchFailed[key]) {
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
                failed[key] = true;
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
        // In v4 the fallback belongs to follow mode, not to the light theme.
        let accent = (config.followAlbumCoverColor ? config.fallbackAccentColor : config.accentColor)
                     || String(Theme.defaultAccent);
        let ambient = Theme.light ? "#e6e6eb" : "#18181b";
        let hasAmbient = false;
        if (currentTrack && currentTrack.artworkId) {
            const cached = coverPaletteCache[currentTrack.artworkId];
            if (cached && cached.accent) {
                ambient = cached.accent;
                hasAmbient = true;
                if (config.followAlbumCoverColor) {
                    accent = cached.accent;
                }
            }
        }
        Theme.accentColor = accent;
        Theme.accentTextColor = Theme.readableInk(Theme.accent);
        Theme.ambientColor = ambient;
        Theme.hasAmbientColor = hasAmbient;

        // Derive v4.6.2-style interpreted palette stops (bloomLow/Mid/High + ambient2) from the cover color.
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
        next[artworkPath] = /^#[0-9a-f]{6}$/i.test(palette?.accent || "") ? palette : null;
        coverPaletteCache = next;
        applyTheme();
    }

    function loadCoverPalette() {
        if (!settings.followAlbumCoverColor || !currentTrack || !currentTrack.artworkId) {
            applyTheme();
            return;
        }
        const key = currentTrack.artworkId;
        // The index resolves artwork IDs to local, absolute filesystem paths.
        // Never ask the reader to follow a remote URL or network share.
        const native = String(key).trim().replace(/\\/g, "/");
        if (!/^(?:[a-z]:\/|\/(?!\/)|\/\/\?\/[a-z]:\/)/i.test(native)
                || Object.prototype.hasOwnProperty.call(coverPaletteCache, key)) {
            applyTheme();
            return;
        }
        const palette = core.coverPalette(key);
        // The native bridge normally emits coverPaletteReady synchronously.
        if (!Object.prototype.hasOwnProperty.call(coverPaletteCache, key))
            cachePalette(key, palette);
    }

    // ----- Search -----
    function searchTracksFor(rawQuery) {
        const query = String(rawQuery || "").trim();
        if (query.length === 0) {
            return [];
        }
        const lower = query.toLowerCase();
        let list = tracks;
        if (lower.startsWith("artist:")) {
            const term = lower.substring(7).trim();
            list = tracks.filter(function (track) {
                return (track.artists || []).join(" ").toLowerCase().indexOf(term) >= 0;
            });
        } else if (lower.startsWith("album:")) {
            const term = lower.substring(6).trim();
            list = tracks.filter(function (track) {
                return (track.albumTitle || "").toLowerCase().indexOf(term) >= 0;
            });
        } else if (lower.startsWith("genre:")) {
            const term = lower.substring(6).trim();
            list = tracks.filter(function (track) {
                return (track.genres || []).join(" ").toLowerCase().indexOf(term) >= 0;
            });
        } else {
            list = tracks.filter(function (track) {
                const haystack = [
                    track.title || "",
                    (track.artists || []).join(" "),
                    track.albumTitle || "",
                    (track.genres || []).join(" ")
                ].join(" ").toLowerCase();
                return haystack.indexOf(lower) >= 0;
            });
        }
        list = list.slice();
        list.sort(function (a, b) {
            return (a.title || "").localeCompare(b.title || "", "es", { sensitivity: "base" });
        });
        return list.slice(0, 50);
    }

    function searchAlbumsFor(rawQuery) {
        const query = String(rawQuery || "").toLowerCase().trim();
        if (query.length === 0 || query.startsWith("artist:") || query.startsWith("genre:")) {
            return [];
        }
        const term = query.startsWith("album:") ? query.substring(6).trim() : query;
        const list = albums.filter(function (album) {
            return (album.title || "").toLowerCase().indexOf(term) >= 0
                    || (album.artists || []).join(" ").toLowerCase().indexOf(term) >= 0;
        });
        return list.slice(0, 12);
    }

    function searchArtistsFor(rawQuery) {
        const query = String(rawQuery || "").toLowerCase().trim();
        if (query.length === 0 || query.startsWith("album:") || query.startsWith("genre:")) {
            return [];
        }
        const term = query.startsWith("artist:") ? query.substring(7).trim() : query;
        const list = artists.filter(function (artist) {
            return (artist.name || "").toLowerCase().indexOf(term) >= 0;
        });
        return list.slice(0, 12);
    }

    function runCommand(id) {
        switch (id) {
        case "play":
            if (currentTrack) {
                resume();
            } else if (tracks.length > 0) {
                playTracksList(recentTracks.length > 0 ? recentTracks : sortedTracks, 0);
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
    function trackById(id) {
        for (let i = 0; i < tracks.length; ++i) {
            if (tracks[i].id === id) {
                return tracks[i];
            }
        }
        return null;
    }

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
        if (hours >= 10) {
            return Math.round(hours) + " h";
        }
        return hours.toFixed(1).replace(".", ",") + " h";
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
