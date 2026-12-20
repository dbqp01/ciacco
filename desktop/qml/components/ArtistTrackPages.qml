pragma ComponentBehavior: Bound
import QtQuick

// Optional metadata paging by stable artist ID. No requests in local-only
// scope; just one first page per provider and explicit continuation afterward.
Item {
    id: root
    visible: false
    required property var providers
    property var records: ({})
    readonly property var paged: typeof core.requestPluginArtistTracks !== "function" ? []
        : providers.filter(row => row.media.remoteId
            && row.source?.capabilities?.includes("artist_tracks"))
    readonly property string identities: paged.map(identity).join("\\n")
    onIdentitiesChanged: if (identities) start.restart()

    function identity(row) {
        return JSON.stringify([row.providerId, row.media.remoteId]);
    }
    function record(row) {
        return records[identity(row)] || {};
    }
    function save(key, state) {
        const current = Object.assign({}, records);
        current[key] = state;
        records = current;
    }
    function fetch(row, page) {
        const key = identity(row);
        const previous = record(row);
        if (!paged.some(item => identity(item) === key) || previous.loading || !Number.isInteger(page)) return;
        const token = String(core.requestPluginArtistTracks(row.providerId, row.media.remoteId, page) || "");
        save(key, Object.assign({}, previous, { loading: !!token, token, page, failed: !token }));
    }
    function more(row) {
        const current = record(row);
        fetch(row, current.failed ? current.page : current.next);
    }
    Timer {
        id: start
        interval: 240
        onTriggered: {
            const keys = new Set(root.paged.map(root.identity));
            const retained = Object.assign({}, root.records);
            for (const key of Object.keys(retained)) if (!keys.has(key)) delete retained[key];
            root.records = retained;
            for (const row of root.paged) if (!root.record(row).token && !root.record(row).tracks
                    && !root.record(row).failed) root.fetch(row, 0);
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
            const tracks = (page ? (current.tracks || []) : []).slice();
            const seen = new Set(tracks.map(item => item.remoteId));
            for (const item of (result?.tracks || [])) {
                if (tracks.length >= 4000) break;
                if (!item?.remoteId || seen.has(item.remoteId)) continue;
                seen.add(item.remoteId);
                tracks.push(item);
            }
            const next = tracks.length < 4000 && Number.isInteger(result?.nextPage)
                && result.nextPage > page ? result.nextPage : null;
            root.save(root.identity(row), { tracks, next, loading: false, failed: false, page });
        }
    }
}
