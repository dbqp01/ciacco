pragma ComponentBehavior: Bound
import QtQuick

// Optional metadata paging by stable artist ID. No requests in local-only
// scope; just one first page per provider and explicit continuation afterward.
Item {
    id: root
    visible: false
    required property var providers
    property int generation: 0
    property bool autoFirstPage: true
    property int availableSlots: 2147483647
    readonly property int inFlight: Object.values(records).filter(page => page.loading).length
    onGenerationChanged: { forgetExcept([]); if (start && paged.length) start.restart(); }
    Component.onDestruction: forgetExcept([])
    property var records: ({})
    readonly property var paged: typeof core.requestPluginArtistTracks !== "function" ? []
        : providers.filter(row => row.media.remoteId
            && row.source?.capabilities?.includes("artist_tracks"))
    readonly property string identities: paged.map(identity).join("\\n")
    function forgetExcept(identitiesToKeep) {
        const keys = new Set(identitiesToKeep);
        const retained = Object.assign({}, records);
        for (const key of Object.keys(retained)) if (!keys.has(key)) {
            const pending = retained[key];
            if (pending.loading && pending.token && typeof core?.cancelArtistBrowse === "function")
                core.cancelArtistBrowse(Number(pending.token));
            delete retained[key];
        }
        records = retained;
    }
    onIdentitiesChanged: {
        forgetExcept(paged.map(identity));
        if (identities) start.restart();
        else start.stop();
    }

    function identity(row) {
        return JSON.stringify([generation, row.providerId, row.media.remoteId]);
    }
    function record(row) {
        return records[identity(row)] || (autoFirstPage ? {} : {next: 0, coverage: "popular", incomplete: true});
    }
    function save(key, state) {
        const current = Object.assign({}, records);
        current[key] = state;
        records = current;
    }
    function fetch(row, page) {
        const key = identity(row);
        const previous = record(row);
        if (!paged.some(item => identity(item) === key) || previous.loading || !Number.isInteger(page)
                || inFlight >= availableSlots) return;
        const token = String(core.requestPluginArtistTracks(row.providerId, row.media.remoteId, page, generation) || "");
        save(key, Object.assign({}, previous, { loading: !!token, token, page, failed: !token }));
    }
    function more(row) {
        const current = record(row);
        fetch(row, current.failed ? current.page : current.next);
    }
    function acceptPage(row, current, page, result) {
        const tracks = (page ? (current.tracks || []) : []).slice();
        const seen = new Set(tracks.map(item => item.remoteId));
        let clipped = false;
        for (const item of (result?.tracks || [])) {
            if (!item?.remoteId || seen.has(item.remoteId)) continue;
            if (tracks.length >= 4000) { clipped = true; break; }
            seen.add(item.remoteId);
            tracks.push(item);
        }
        const next = tracks.length < 4000 && Number.isInteger(result?.nextPage)
            && result.nextPage > page ? result.nextPage : null;
        save(identity(row), { tracks, next, loading: false, failed: false, page,
            coverage: result?.coverage || "", incomplete: result?.incomplete === true || clipped
                || (result?.nextPage != null && next === null) });
    }
    Timer {
        id: start
        interval: 240
        onTriggered: {
            for (const row of root.paged) {
                const current = root.record(row);
                if (current.token || current.tracks || current.failed) continue;
                if (row.initialArtistPage) root.acceptPage(row, current, 0, row.initialArtistPage);
                else if (root.autoFirstPage) root.fetch(row, 0);
            }
        }
    }
    Connections {
        target: core
        ignoreUnknownSignals: true
        function onPluginArtistTracksReady(request, pluginId, artistId, page, result, error) {
            const row = root.paged.find(item => item.providerId === pluginId && item.media.remoteId === artistId);
            if (!row) return;
            const current = root.record(row);
            if (!current.loading || current.token !== String(request) || current.page !== page) return;
            if (error) {
                root.save(root.identity(row), Object.assign({}, current, { loading: false, failed: true }));
                return;
            }
            root.acceptPage(row, current, page, result);
        }
    }
}
