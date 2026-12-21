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

    function sourceIdentity(row) {
        return JSON.stringify([row.providerId, row.media.remoteId || ""]);
    }

    function creditKey(name) {
        return String(name || "").trim().toLowerCase().normalize("NFC");
    }
    function candidateCreditKey(name) {
        return creditKey(name).normalize("NFD")
            .replace(/([a-z])[\u0300-\u036f]+/g, "$1")
            .replace(/\s*-\s*topic$/i, "")
            .replace(/[.,·]+/g, " ")
            .replace(/\s+/g, " ").trim()
            .replace(/^(el|la|los|las) (?=\S+ \S)/, "");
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
        if (!key) return false;
        const normalizedTarget = candidateCreditKey(key);
        return Array.from(credits || []).some(credit =>
            evidenceKey(credit) === key || (!!normalizedTarget && candidateCreditKey(credit) === normalizedTarget));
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
        // Query the primary connected catalogue when there is no exact download
        // link. Multi-album artists use strict 2-release corroboration; artists
        // with 0-1 local albums (e.g. a single collaboration) use catalog mode.
        if (returnSources.length) return [];
        const source = available.find(row => row.id === "yt-music" || row.id === "ytm-bridge") || available[0];
        return source ? [source] : [];
    }
    readonly property bool hasCatalogTab: store.internetEnabled !== false
        && (onlineSources.length > 0 || availableArtistSources.length > 0)
    onHasCatalogTabChanged: if (!hasCatalogTab && detailTab !== "library") detailTab = "library"
    readonly property string hybridKey: JSON.stringify([artist, hybridSources.map(source => {
        const auth = store.pluginAuthStates?.[source.id];
        return [source.id, auth?.state || "", auth?.authenticated === true,
            store.localArtistHasMappedSource(source.id, artist)];
    }), Object.keys(releaseEvidence).sort().map(key => [key, Array.from(releaseEvidence[key]).sort()])])
    property var hybridRecords: ({})
    function retryHybridSources() {
        hybridRecords = {};
        onlineVisibleCount = 5;
        if (hybridSources.length) hybridDebounce.restart();
        else hybridDebounce.stop();
    }
    onHybridKeyChanged: retryHybridSources()
    Component.onCompleted: {
        if (hybridSources.length) hybridDebounce.restart();
        Qt.callLater(consumePendingArtistPrime);
    }

    Timer {
        id: hybridDebounce
        interval: 200
        onTriggered: {
            if (typeof core.searchPluginCatalog !== "function"
                    || typeof core.requestPluginArtistLink !== "function") return;
            for (const source of root.hybridSources) {
                const existing = root.activeHybrid(source.id);
                if (existing && existing.searchKind === "primed") continue;
                const token = core.searchPluginCatalog(source.id, root.artist, "artist", 0);
                const mode = root.store.localArtistHasMappedSource(source.id, root.artist)
                    ? "download"
                    : (Object.keys(root.releaseEvidence).length >= 2
                        && typeof core.requestPluginArtistRelease === "function")
                        ? "releases" : "catalog";
                root.rememberHybrid(source.id, { origin: root.hybridKey, token,
                    mode, searchKind: "artist", phase: token > 0 ? "search" : "failed" });
                // Populate ciacco-core's persistent SQLite plugin_artist_cache on catalog/mapped artists
                // (never bypasses strict corroboration for unmapped multi-album artists).
                if ((mode === "catalog" || mode === "download")
                        && typeof root.store.requestArtistCatalog === "function") {
                    root.store.requestArtistCatalog(root.artist, Object.keys(root.releaseEvidence), false);
                }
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
        return record?.origin === hybridKey
            && ((record.searchKind === "primed" && availableArtistSources.some(source => source.id === pluginId))
                || hybridSources.some(source => source.id === pluginId))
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
        const matches = checks.filter(entry => entry.detail && (record.mode === "download"
            ? store.hasVerifiedLocalArtistLink(pluginId, entry.detail.tracks, artist)
            : entry.detail.corroborated === true));
        const valid = checks.filter(entry => entry.detail
            && (entry.detail.tracks.length > 0 || entry.detail.albums.length > 0
                || !!entry.detail.artworkUrl || !!entry.detail.effectiveRemoteId));
        valid.sort((a, b) => {
            const corrDiff = (b.detail.corroborated ? 1 : 0) - (a.detail.corroborated ? 1 : 0);
            if (corrDiff) return corrDiff;
            const score = d => d.tracks.length + d.albums.length * 3 + (d.artworkUrl ? 2 : 0);
            return score(b.detail) - score(a.detail);
        });
        let winner = !checks.some(entry => entry.failed) && matches.length === 1 ? matches[0] : null;
        if (!winner && record.mode === "catalog" && valid.length) {
            winner = valid[0];
        }
        const bestCandidate = !winner && valid.length ? valid[0] : null;
        rememberHybrid(pluginId, Object.assign({}, record, { checks, winner, bestCandidate,
            phase: winner ? "ready" : "unverified" }));
    }
    function acceptUnverifiedCandidate(pluginId) {
        const record = activeHybrid(pluginId);
        const candidate = record?.bestCandidate;
        if (!candidate) return;
        const source = hybridSources.find(row => row.id === pluginId);
        const effectiveId = String(candidate.detail?.effectiveRemoteId || candidate.media?.remoteId || "");
        rememberHybrid(pluginId, Object.assign({}, record, {
            winner: candidate,
            bestCandidate: null,
            phase: "ready"
        }));
        if (source?.capabilities?.includes("artist_tracks") && effectiveId
                && !(candidate.detail?.tracks?.length)
                && typeof core.requestPluginArtistTracks === "function") {
            const pageToken = String(core.requestPluginArtistTracks(pluginId, effectiveId, 0) || "");
            if (pageToken) {
                rememberHybrid(pluginId, Object.assign({}, activeHybrid(pluginId), {
                    catalogProbe: { token: pageToken, artistId: effectiveId, media: candidate.media, detail: candidate.detail }
                }));
            }
        }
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
            const targetKey = root.candidateCreditKey(root.artist);
            const matches = new Map();
            const artistItems = (payload?.items || []).filter(media => media.kind === "artist" && media.remoteId);
            for (const media of artistItems) {
                if (root.candidateCreditKey(media.name) === targetKey)
                    matches.set(media.remoteId, media);
            }
            if (!matches.size && record.mode === "catalog" && targetKey.length >= 4) {
                for (const media of artistItems) {
                    const key = root.candidateCreditKey(media.name);
                    if (key.length >= 4 && ((" " + key + " ").includes(" " + targetKey + " ")
                            || (" " + targetKey + " ").includes(" " + key + " "))) {
                        matches.set(media.remoteId, media);
                        if (matches.size >= 2) break;
                    }
                }
            }
            const source = root.hybridSources.find(row => row.id === pluginId);
            if ((error || !matches.size) && record.searchKind !== "all"
                    && source?.runtime === "http" && source.capabilities?.includes("home")) {
                const retryToken = core.searchPluginCatalog(pluginId, root.artist, "all", 0);
                if (retryToken > 0) {
                    root.rememberHybrid(pluginId, Object.assign({}, record, {
                        token: retryToken, searchKind: "all", phase: "search" }));
                    return;
                }
            }
            const limit = record.mode === "catalog" ? 3 : 2;
            if (error || !matches.size || (record.mode !== "catalog" && matches.size > limit)) {
                root.rememberHybrid(pluginId, Object.assign({}, record, { phase: "unverified" }));
                return;
            }
            const checks = Array.from(matches.values()).slice(0, limit).map(media => {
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
            const same = !error && (record.mode === "catalog"
                ? !!(payload?.artist || payload?.tracks?.length || payload?.albums?.length)
                : payload?.artist?.remoteId === artistId);
            const effectiveRemoteId = same ? String(payload?.artist?.remoteId || artistId) : "";
            const detail = !same ? null : {
                effectiveRemoteId,
                tracks: root.artistTrackEvidence(payload.tracks).slice(0, 120),
                albums: Array.from(payload.albums || []).slice(0, 200),
                playlists: Array.from(payload.playlists || []).slice(0, 24),
                similarArtists: Array.from(payload.similarArtists || []).slice(0, 24),
                subscriberCount: Number(payload.artist?.subscriberCount || 0),
                artworkUrl: String(payload.artist?.artworkUrl || entry.media?.artworkUrl || ""),
                description: String(payload.artist?.description || payload.artist?.bio || payload.description || "").trim(),
                subtitle: String(payload.artist?.subtitle || "").trim()
            };
            if (record.mode === "releases") {
                if (same) root.probeHybridReleases(pluginId, record, entry, detail);
                else root.finishHybridCandidate(pluginId, record, artistId, null, true);
                return;
            }
            if (record.mode === "catalog") {
                if (!same) {
                    root.finishHybridCandidate(pluginId, record, artistId, null, true);
                    return;
                }
                const source = root.availableArtistSources.find(row => row.id === pluginId);
                if (detail.tracks.length === 0 && detail.albums.length === 0
                        && source?.capabilities?.includes("artist_tracks")
                        && effectiveRemoteId
                        && typeof core.requestPluginArtistTracks === "function") {
                    const pageToken = String(core.requestPluginArtistTracks(pluginId, effectiveRemoteId, 0) || "");
                    if (pageToken) {
                        root.rememberHybrid(pluginId, Object.assign({}, record, {
                            catalogProbe: { token: pageToken, artistId: entry.media.remoteId,
                                effectiveRemoteId, detail },
                            phase: "catalog_probe"
                        }));
                        return;
                    }
                }
                const hasContent = detail.tracks.length > 0 || detail.albums.length > 0 || !!detail.artworkUrl;
                let corroborated = false;
                if (record.checks.length === 1) {
                    corroborated = hasContent;
                } else if (hasContent) {
                    const localTitles = new Set();
                    const localAlbums = new Set();
                    const key = root.artist.toLowerCase();
                    for (const t of (root.store.tracks || [])) {
                        if (!root.credited(t.artists, key) && !root.credited(t.albumArtists, key)) continue;
                        const tk = root.evidenceKey(t.title);
                        const ak = root.evidenceKey(t.albumTitle);
                        if (tk.length >= 3) localTitles.add(tk);
                        if (ak.length >= 3) localAlbums.add(ak);
                    }
                    corroborated = detail.tracks.some(item => localTitles.has(root.evidenceKey(item.title)))
                        || detail.albums.some(item => localAlbums.has(root.evidenceKey(item.title)));
                }
                root.finishHybridCandidate(pluginId, record, artistId,
                    Object.assign({}, detail, { corroborated }), false);
                return;
            }
            // Only probe a published page as extra evidence for a singleton.
            // Multiple namesakes must be disambiguated by their detail data.
            if (same && record.checks.length === 1
                    && !root.store.hasVerifiedLocalArtistLink(pluginId, detail.tracks, root.artist)
                    && root.hybridSources.find(source => source.id === pluginId)?.capabilities?.includes("artist_tracks")
                    && typeof core.requestPluginArtistTracks === "function") {
                const pageToken = String(core.requestPluginArtistTracks(pluginId, effectiveRemoteId, 0) || "");
                if (pageToken) {
                    root.rememberHybrid(pluginId, Object.assign({}, record, {
                        pageProbe: { token: pageToken, artistId, effectiveRemoteId, detail }, phase: "probe" }));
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
            if (!record || page !== 0) return;
            const cProbe = record.catalogProbe;
            if (cProbe && cProbe.token === String(token)
                    && (cProbe.effectiveRemoteId === artistId || cProbe.artistId === artistId)) {
                const mergedTracks = cProbe.detail.tracks.concat(root.artistTrackEvidence(result?.tracks).slice(0, 120));
                const detail = Object.assign({}, cProbe.detail, {
                    tracks: mergedTracks,
                    firstArtistPage: !error ? result : undefined,
                    corroborated: mergedTracks.length > 0 || cProbe.detail.albums.length > 0 || !!cProbe.detail.artworkUrl
                });
                if (record.phase === "catalog_probe") {
                    root.finishHybridCandidate(pluginId, Object.assign({}, record, { catalogProbe: null }),
                        cProbe.artistId, detail, !!error && !mergedTracks.length && !cProbe.detail.albums.length);
                } else if (record.winner) {
                    root.rememberHybrid(pluginId, Object.assign({}, record, {
                        catalogProbe: null,
                        winner: Object.assign({}, record.winner, { detail })
                    }));
                }
                return;
            }
            const probe = record.pageProbe;
            if (!probe || record.phase !== "probe" || probe.token !== String(token)
                    || (probe.artistId !== artistId && probe.effectiveRemoteId !== artistId)) return;
            const verified = !error && root.store.hasVerifiedLocalArtistLink(pluginId, root.artistTrackEvidence(result?.tracks), root.artist);
            const detail = verified ? Object.assign({}, probe.detail, {
                tracks: probe.detail.tracks.concat(root.artistTrackEvidence(result.tracks).slice(0, 120)),
                firstArtistPage: result
            }) : null;
            root.finishHybridCandidate(pluginId, record, probe.artistId, detail, !!error);
        }
    }

    readonly property var coreArtistCatalog: {
        if (!artist || store.internetEnabled === false || typeof store.artistCatalogFor !== "function")
            return null;
        const rec = store.artistCatalogFor(artist);
        if (!rec || rec.resolved !== true || !rec.remoteId) return null;
        if (!availableArtistSources.some(source => source.id === rec.pluginId)) return null;
        return rec;
    }
    readonly property var onlineSources: {
        const rows = Array.from(returnSources);
        const seenProviders = new Set(rows.map(row => row.providerId));
        for (const source of availableArtistSources) {
            const winner = activeHybrid(source.id)?.winner;
            if (winner && !seenProviders.has(source.id)) {
                const effectiveId = String(winner.detail?.effectiveRemoteId || winner.media?.remoteId || "");
                const media = effectiveId && effectiveId !== winner.media?.remoteId
                    ? Object.assign({}, winner.media, { remoteId: effectiveId })
                    : winner.media;
                rows.push({ providerId: source.id, providerLabel: source.name || source.id,
                    source, media, initialArtistPage: winner.detail.firstArtistPage });
                seenProviders.add(source.id);
            }
        }
        // Serve persisted SQLite enrichment instantly in catalog/mapped mode (keeping strict
        // homonym corroboration for unmapped multi-album artists intact).
        const cached = coreArtistCatalog;
        if (cached && !seenProviders.has(cached.pluginId)
                && (Object.keys(releaseEvidence).length < 2
                    || (typeof store.localArtistHasMappedSource === "function"
                        && store.localArtistHasMappedSource(cached.pluginId, artist)))) {
            const source = availableArtistSources.find(s => s.id === cached.pluginId);
            if (source) {
                rows.push({
                    providerId: source.id,
                    providerLabel: source.name || source.id,
                    source,
                    media: {
                        kind: "artist",
                        remoteId: cached.remoteId,
                        name: cached.artistName || artist,
                        artworkUrl: cached.artworkUrl || "",
                        subscriberCount: cached.subscriberCount || 0
                    },
                    fromCoreCache: true
                });
            }
        }
        return rows;
    }
    readonly property var unverifiedCandidateSource: {
        for (const source of hybridSources) {
            const rec = activeHybrid(source.id);
            if (rec?.phase === "unverified" && rec.bestCandidate)
                return { source, candidate: rec.bestCandidate };
        }
        return null;
    }
    readonly property bool checkingArtistSources: hybridSources.some(source =>
        ["search", "check", "probe", "catalog_probe"].includes(activeHybrid(source.id)?.phase))
    readonly property bool unverifiedArtistSources: hybridSources.some(source =>
        ["failed", "unverified"].includes(activeHybrid(source.id)?.phase))
    ArtistTrackPages {
        id: onlinePages
        providers: root.onlineSources
    }
    onOnlineContextChanged: onlineVisibleCount = 5
    function verifiedArtistDetail(provider) {
        const live = activeHybrid(provider.providerId)?.winner?.detail;
        if (live) return live;
        const ctx = onlineContext?.details?.[sourceIdentity(provider)];
        if (ctx) return ctx;
        if (provider.fromCoreCache && coreArtistCatalog && coreArtistCatalog.pluginId === provider.providerId) {
            return {
                effectiveRemoteId: coreArtistCatalog.remoteId,
                tracks: Array.from(coreArtistCatalog.tracks || []),
                albums: Array.from(coreArtistCatalog.albums || []),
                playlists: Array.from(coreArtistCatalog.playlists || []),
                similarArtists: Array.from(coreArtistCatalog.similarArtists || []),
                subscriberCount: Number(coreArtistCatalog.subscriberCount || 0),
                artworkUrl: String(coreArtistCatalog.artworkUrl || ""),
                description: String(coreArtistCatalog.description || "")
            };
        }
        return {};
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
            const artwork = verifiedArtistDetail(provider).artworkUrl || provider.media?.artworkUrl || "";
            if (/^https?:\/\//i.test(artwork)) return artwork;
        }
        return "";
    }
    onVerifiedArtistArtworkChanged: {
        if (artist && verifiedArtistArtwork && typeof store.rememberPluginArtistPhoto === "function")
            store.rememberPluginArtistPhoto(artist, verifiedArtistArtwork);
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
            const count = Number(verifiedArtistDetail(provider).subscriberCount || 0);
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
    function artistDedupKey(name) {
        return String(name || "").trim().normalize("NFC").toLowerCase()
            .replace(/[.,·]+/g, " ").replace(/\s+/g, " ").trim();
    }
    readonly property var savedEntries: {
        const raw = typeof store.savedArtistEntries === "function" ? store.savedArtistEntries() : [];
        const out = [], seen = new Map();
        for (const entry of raw) {
            const key = candidateCreditKey(entry?.name) || artistDedupKey(entry?.name);
            if (!key) continue;
            const prevIdx = seen.get(key);
            if (prevIdx !== undefined) {
                // Prefer the local entry if both local and plugin bookmarks exist.
                if (out[prevIdx].local === false && entry.local !== false)
                    out[prevIdx] = entry;
                continue;
            }
            seen.set(key, out.length);
            out.push(entry);
        }
        return out;
    }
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
        const hideCheck = typeof store.isArtistHidden === "function";
        const merged = [];
        const byDedup = new Map();
        const byCredit = new Map();
        for (const raw of (store.artists || [])) {
            if (hideCheck && store.isArtistHidden(raw.name)) continue;
            const key = artistDedupKey(raw.name);
            if (!key) continue;
            const existing = byDedup.get(key);
            if (existing) {
                existing.trackCount = Number(existing.trackCount || 0) + Number(raw.trackCount || 0);
                existing.albumCount = Number(existing.albumCount || 0) + Number(raw.albumCount || 0);
            } else {
                const entry = Object.assign({}, raw, { local: true });
                byDedup.set(key, entry);
                const ck = candidateCreditKey(raw.name);
                if (ck && !byCredit.has(ck)) byCredit.set(ck, entry);
                merged.push(entry);
            }
        }
        for (const entry of savedEntries) {
            if (entry.local !== false) continue;
            const key = artistDedupKey(entry.name);
            const ck = candidateCreditKey(entry.name);
            const match = (key && byDedup.get(key)) || (ck && byCredit.get(ck));
            if (match) {
                if (!match.savedReference && entry.savedReference) match.savedReference = entry.savedReference;
                continue;
            }
            if (key) byDedup.set(key, entry);
            if (ck) byCredit.set(ck, entry);
            merged.push(entry);
        }
        return merged;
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
        const folded = candidateCreditKey(selected);
        return folded ? (store.artists.find(a => candidateCreditKey(a.name) === folded)?.name || "") : "";
    }
    readonly property var info: artist ? store.artistInfoFor(artist) : null
    readonly property string heroBioSummary: {
        if (!artist) return "";
        const rec = info && (!info.name || info.name.toLowerCase() === artist.toLowerCase()) ? info : null;
        let raw = String(rec?.biography || rec?.bio || "").trim();
        if (!raw) {
            for (const provider of onlineSources) {
                const detail = verifiedArtistDetail(provider);
                const candidate = String(detail.description || provider.media?.description
                    || detail.subtitle || provider.media?.subtitle || "").trim();
                if (candidate) { raw = candidate; break; }
            }
        }
        return raw.replace(/\s+/g, " ").trim();
    }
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

    function isLocalAlbumMatch(media) {
        const key = evidenceKey(media?.title);
        if (!key) return false;
        return albumGroups.main.some(a => evidenceKey(a.title) === key)
            || albumGroups.guest.some(a => evidenceKey(a.title) === key);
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
        const prime = store.pendingArtistPrime;
        if (!prime || !artist) return;
        if (candidateCreditKey(prime.localName) !== candidateCreditKey(artist)) return;
        store.pendingArtistPrime = null;
        if (store.internetEnabled === false || typeof core.requestPluginArtistLink !== "function") return;
        const source = availableArtistSources.find(s => s.id === prime.pluginId);
        if (!source) return;
        const media = {
            kind: "artist",
            remoteId: prime.remoteId,
            name: prime.name || artist,
            artworkUrl: prime.artworkUrl || ""
        };
        const token = core.requestPluginArtistLink(prime.pluginId, prime.remoteId);
        if (token > 0) {
            rememberHybrid(prime.pluginId, {
                origin: hybridKey,
                token: token,
                mode: "catalog",
                searchKind: "primed",
                checks: [{ media: media, token: token, done: false, failed: false }],
                phase: "check"
            });
        }
    }

    onArtistChanged: {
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
                if (names.length && typeof core.warmArtistPhotos === "function") {
                    core.warmArtistPhotos(names, Math.min(20, names.length));
                }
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
            color: filterButton.hovered ? Theme.hover : Theme.accentSoft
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
                                text: root.savedOnly ? qsTr("Artistas guardados")
                                    : root.hiddenOnly ? qsTr("Artistas ocultos")
                                    : qsTr("Artistas")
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
            Column {
                id: emptyArtistsBlock
                objectName: "artistCollectionEmpty"
                visible: details.browsing && !root.savedOnly && !root.hiddenOnly && !root.artistEntries.length
                x: details.sideInset
                width: parent.width - x * 2
                topPadding: 20
                bottomPadding: 20
                spacing: 14

                LabelText {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.textSecondary
                    font.pixelSize: 14
                    text: qsTr("Añade carpetas de música para ver tus artistas aquí.")
                }

                Flow {
                    width: parent.width
                    spacing: 10

                    CollectionDiscoveryButton {
                        id: artistDiscoverBtn
                        store: root.store
                        allowed: emptyArtistsBlock.visible
                    }

                    ActionButton {
                        objectName: "artistAddFolder"
                        visible: !root.store.scanning
                        primary: !artistDiscoverBtn.visible
                        icon: "folder"
                        text: qsTr("Añadir música")
                        onClicked: root.store.requestMusicFolder()
                    }
                }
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
                    readonly property string backdropSource: portrait.photo || portrait.sleeveSource
                    source: backdropSource
                    sourceSize: Qt.size(144, 144)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    smooth: true
                    visible: !!backdropSource
                    opacity: Theme.dark ? 0.30 : 0.20
                    layer.enabled: visible && hero.canBlur
                    layer.effect: MultiEffect {
                        blurEnabled: true
                        blur: 1
                        blurMax: 48
                        saturation: Theme.dark ? 0.55 : 0.65
                        brightness: -0.04
                    }
                }
                // Soft readability scrim so hero typography stays crisp over any cover hue.
                Rectangle {
                    anchors.fill: parent
                    Accessible.ignored: true
                    gradient: Gradient {
                        GradientStop { position: 0; color: Theme.dark ? Qt.rgba(0, 0, 0, 0.22) : Qt.rgba(1, 1, 1, 0.28) }
                        GradientStop { position: 1; color: Theme.dark ? Qt.rgba(0, 0, 0, 0.52) : Qt.rgba(1, 1, 1, 0.42) }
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
                    LabelText {
                        id: heroBio
                        objectName: "artistHeroBio"
                        visible: root.heroBioSummary.length > 0
                        opacity: summaryRise.progress
                        width: Math.min(parent.width, 640)
                        text: root.heroBioSummary
                        font.pixelSize: 13
                        lineHeight: 1.4
                        wrapMode: Text.WordWrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        color: Theme.accentWash(Theme.text, Theme.bg, .20, 1)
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
                                id: artistHide
                                objectName: "artistHide"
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
                                visible: root.primary.length > 0 || root.heroBioSummary.length > 0
                                text: compact ? "" : (heroBio.truncated ? qsTr("Leer más") : qsTr("Ver ficha"))
                                glyph: "info"
                                readonly property bool compact: actions.width < 430
                                width: compact ? height : Math.max(122, text.length * 8 + 56)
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
            // Lightweight in-page jump pills for the unified single-scroll Artist Detail
            // (neither pill hides any section — both local music and plugin catalog stay visible).
            Item {
                id: detailTabsBar
                objectName: "artistDetailTabs"
                visible: !details.browsing && !!details.displayArtist && root.hasCatalogTab
                x: details.stacked ? 20 : 32
                width: parent.width - x * 2
                height: visible ? detailTabsRow.implicitHeight + 28 : 0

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
                        height: 32
                        horizontalPadding: 14
                        textCue: false
                        Accessible.role: Accessible.Button
                        onClicked: {
                            root.detailTab = "library";
                            root.scrollDetailToSection("library");
                        }
                        background: Rectangle {
                            radius: 16
                            color: tabLibraryBtn.selected ? Theme.accentSoft
                                : tabLibraryBtn.hovered ? Theme.hover : "transparent"
                            border.width: (!tabLibraryBtn.pointerFocus && tabLibraryBtn.visualFocus) ? 2 : 1
                            border.color: (!tabLibraryBtn.pointerFocus && tabLibraryBtn.visualFocus) ? Theme.focusRing
                                : tabLibraryBtn.selected ? Theme.accentGlow : Theme.border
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
                        height: 32
                        horizontalPadding: 14
                        textCue: false
                        Accessible.role: Accessible.Button
                        onClicked: {
                            root.detailTab = "artist";
                            root.scrollDetailToSection("albums");
                        }
                        background: Rectangle {
                            radius: 16
                            color: tabCatalogBtn.selected ? Theme.accentSoft
                                : tabCatalogBtn.hovered ? Theme.hover : "transparent"
                            border.width: (!tabCatalogBtn.pointerFocus && tabCatalogBtn.visualFocus) ? 2 : 1
                            border.color: (!tabCatalogBtn.pointerFocus && tabCatalogBtn.visualFocus) ? Theme.focusRing
                                : tabCatalogBtn.selected ? Theme.accentGlow : Theme.border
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
                            Loader {
                                width: Math.min(parent.width, 168); height: width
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
                        font.pixelSize: 20; font.bold: true; font.letterSpacing: -0.4
                    }
                    LabelText {
                        id: count
                        x: caption.x + caption.width + 10; y: 18; height: 36
                        text: line.modelData?.list.length || 0
                        font.family: Theme.editorial; font.italic: true; font.pixelSize: 14
                        font.features: { "tnum": 1 }
                        color: Theme.muted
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

                    Rectangle {
                        width: parent.width; height: 1; color: Theme.border
                        visible: true
                        Accessible.ignored: true
                    }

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
                                    id: moreHeading
                                    text: qsTr("Del artista")
                                    font.pixelSize: 20; font.bold: true; font.letterSpacing: -0.4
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
                            spacing: 12
                            visible: root.onlineAlbums.length > 0

                            Row {
                                width: parent.width
                                spacing: 10
                                LabelText {
                                    height: 28
                                    text: qsTr("Discografía y lanzamientos (%1)").arg(root.onlineAlbums.length)
                                    font.pixelSize: 14; font.weight: Font.DemiBold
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
                                spacing: 14
                                readonly property int targetCols: Math.max(2, Math.floor((width + spacing) / (152 + spacing)))
                                readonly property real cardEdge: Math.max(120, Math.min(188,
                                    (width - spacing * (targetCols - 1)) / targetCols))
                                Repeater {
                                    model: !onlineAlbumsSection.visible ? []
                                        : (root.sortOnlineAlbumsByYear ? root.recentOnlineAlbums : root.onlineAlbums)
                                    ArtistButton {
                                        id: albumCard
                                        required property var modelData
                                        readonly property bool inLibrary: root.isLocalAlbumMatch(modelData.media)
                                        objectName: "artistOnlineAlbum-" + modelData.providerId + "-" + modelData.media.remoteId
                                        width: onlineAlbumsGrid.cardEdge
                                        height: onlineAlbumsGrid.cardEdge + 56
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
                                            radius: Theme.radiusSm
                                            color: albumCard.hovered ? Theme.hover : "transparent"
                                            border.width: (!albumCard.pointerFocus && albumCard.visualFocus) ? 2 : 0
                                            border.color: (!albumCard.pointerFocus && albumCard.visualFocus) ? Theme.focusRing : "transparent"
                                        }
                                        contentItem: Column {
                                            spacing: 6
                                            CoverArt {
                                                width: albumCard.width
                                                height: albumCard.width
                                                radius: Theme.coverRadius
                                                masked: true
                                                title: String(albumCard.modelData.media?.title || "")
                                                source: String(albumCard.modelData.media?.artworkUrl || "")
                                            }
                                            LabelText {
                                                width: parent.width
                                                text: String(albumCard.modelData.media?.title || "")
                                                font.pixelSize: 13
                                                font.weight: Font.DemiBold
                                                maximumLineCount: 2
                                                wrapMode: Text.Wrap
                                            }
                                            LabelText {
                                                width: parent.width
                                                readonly property string yearText: Number(albumCard.modelData.media?.year || 0) > 0
                                                    ? String(albumCard.modelData.media?.year) : ""
                                                visible: !!yearText || albumCard.inLibrary
                                                text: albumCard.inLibrary
                                                    ? (yearText ? qsTr("%1 · En tu biblioteca").arg(yearText) : qsTr("En tu biblioteca"))
                                                    : yearText
                                                font.pixelSize: 12
                                                color: albumCard.inLibrary ? root.ink : Theme.muted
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
                            spacing: 6

                            LabelText {
                                visible: root.onlineSongs.length > 0
                                height: 24
                                text: qsTr("Canciones populares")
                                font.pixelSize: 13; font.weight: Font.DemiBold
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
                                color: Theme.textSecondary
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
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
                                        enabled: !page.loading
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
                            spacing: 10
                            visible: root.onlinePlaylists.length > 0

                            LabelText {
                                height: 24
                                text: qsTr("Listas relacionadas")
                                font.pixelSize: 14; font.weight: Font.DemiBold
                                color: Theme.textSecondary
                            }
                            Flow {
                                id: onlinePlaylistsGrid
                                width: parent.width
                                spacing: 14
                                readonly property int targetCols: Math.max(2, Math.floor((width + spacing) / (148 + spacing)))
                                readonly property real cardEdge: Math.max(116, Math.min(172,
                                    (width - spacing * (targetCols - 1)) / targetCols))
                                Repeater {
                                    model: onlinePlaylistsGrid.visible ? root.onlinePlaylists : []
                                    ArtistButton {
                                        id: plCard
                                        required property var modelData
                                        width: onlinePlaylistsGrid.cardEdge
                                        height: onlinePlaylistsGrid.cardEdge + 40
                                        text: String(modelData.media?.title || "")
                                        textCue: false
                                        onClicked: root.openArtistSource(modelData)
                                        contentItem: Column {
                                            spacing: 6
                                            CoverArt {
                                                width: plCard.width; height: plCard.width
                                                radius: Theme.coverRadius; masked: true
                                                title: String(plCard.modelData.media?.title || "")
                                                source: String(plCard.modelData.media?.artworkUrl || "")
                                            }
                                            LabelText {
                                                width: parent.width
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
                            spacing: 10
                            visible: root.onlineSimilarArtists.length > 0

                            LabelText {
                                height: 24
                                text: qsTr("Artistas similares")
                                font.pixelSize: 14; font.weight: Font.DemiBold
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
                                        width: 112; height: 142
                                        text: String(modelData.media?.name || "")
                                        textCue: false
                                        onClicked: root.openArtistSource(modelData)
                                        contentItem: Column {
                                            spacing: 6
                                            CoverArt {
                                                width: 104; height: 104
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                radius: width / 2; masked: true
                                                title: String(simCard.modelData.media?.name || "")
                                                source: String(simCard.modelData.media?.artworkUrl || "")
                                            }
                                            LabelText {
                                                width: parent.width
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

                            Row {
                                width: parent.width
                                spacing: 8
                                LabelText {
                                    id: discoverTitle
                                    text: qsTr("Del artista")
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
                                color: Theme.textSecondary
                                text: root.checkingArtistSources
                                    ? qsTr("Buscando lanzamientos y canciones…")
                                    : root.unverifiedCandidateSource
                                        ? qsTr("Encontramos un perfil coincidente en %1. Cárgalo bajo demanda sin mezclar tu biblioteca.")
                                            .arg(root.unverifiedCandidateSource.source.name || root.unverifiedCandidateSource.source.id)
                                        : root.unverifiedArtistSources
                                            ? qsTr("No se pudo vincular automáticamente este artista. Puedes reintentar o explorar el catálogo.")
                                            : qsTr("Explora lanzamientos adicionales sin mezclar tu biblioteca.")
                            }
                        }

                        Row {
                            id: discoverBtn
                            visible: root.primary.length > 0 || !!root.unverifiedCandidateSource || root.unverifiedArtistSources
                            x: discoverRow.narrow ? 0 : Math.max(0, parent.width - width)
                            y: discoverRow.narrow ? discoverCopy.y + discoverCopy.implicitHeight + 10
                                                  : (parent.height - height) / 2
                            spacing: 8

                            ActionButton {
                                objectName: "artistLoadUnverified"
                                visible: !!root.unverifiedCandidateSource
                                small: true
                                text: qsTr("Cargar perfil")
                                onClicked: {
                                    if (root.unverifiedCandidateSource)
                                        root.acceptUnverifiedCandidate(root.unverifiedCandidateSource.source.id);
                                }
                            }
                            ActionButton {
                                objectName: "artistRetryOnline"
                                visible: !root.checkingArtistSources && root.unverifiedArtistSources && !root.unverifiedCandidateSource
                                small: true
                                icon: "refresh"
                                text: qsTr("Reintentar")
                                onClicked: {
                                    if (typeof root.store.requestArtistCatalog === "function")
                                        root.store.requestArtistCatalog(root.artist, Object.keys(root.releaseEvidence), true);
                                    root.retryHybridSources();
                                }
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
                    artist: details.displayArtist
                    info: details.browsing ? null : root.info
                    onChoose: name => root.choose(name)
                }
            }
        }
    }
}
