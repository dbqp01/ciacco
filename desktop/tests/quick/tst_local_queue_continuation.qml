pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "LocalQueueContinuation"
    readonly property var app: win.store

    Component {
        id: projectionFixture
        QtObject {
            id: source
            property var library: ({tracks: []})
            readonly property TrackCatalog catalog: TrackCatalog { librarySource: source }
            readonly property TrackListingModel listing: TrackListingModel {
                catalog: source.catalog
                sortMode: "year"
            }
        }
    }

    function localTrack(title) {
        return app.tracks.find(track => track.title === title)
    }

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("internetEnabled", false))
        verify(app.setSetting("reducedMotion", true))
        const folder = fixture.createCuartetoSearchFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 4, 10000)
        tryVerify(() => app.scanJob?.state === "done", 10000)
        win.width = 1410
        win.height = 870
        win.requestActivate()
        tryCompare(win, "active", true)
    }

    function init() {
        app.closeOverlays()
        app.closeSearch()
        app.queueClear()
        app.sleepOff()
        verify(core.command({kind: "set_loop", mode: "off"}))
        verify(core.command({kind: "set_shuffle", enabled: false}))
        tryCompare(app, "queue", [])
    }

    function test_search_top_single_local_song_starts_radio_offline() {
        app.go("home")
        win.focusSearch()
        tryVerify(() => itemNamed("railSearchField")?.activeFocus)
        app.searchQuery = "Patio de papel"
        tryVerify(() => itemNamed("SearchTopResult")?.row?.local
            && itemNamed("SearchTopResult").row.media.title === "Patio de papel")
        tryCompare(app, "searchTrackResults", [localTrack("Patio de papel")])

        let action = itemNamed("SearchTopAction")
        verify(action && action.enabled)
        action.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(action, "activeFocus", true)
        keyClick(Qt.Key_Return)
        const seed = localTrack("Patio de papel")
        tryVerify(() => app.playing && app.currentId === seed.id)
        tryVerify(() => app.queue.length > 1, 5000,
                  "Playing one local result must fill the queue without the Bridge")
        compare(app.queue[app.currentQueueIndex].trackId, seed.id)
        const next = app.queue[app.currentQueueIndex + 1]
        verify(next.trackId > 0 && next.trackId !== seed.id && !next.path.includes("://"))
        verify(app.next())
        tryVerify(() => app.playing && app.currentId === next.trackId)
    }

    function test_dislike_playing_song_advances_once_without_changing_the_manual_queue() {
        const first = localTrack("Patio de papel")
        const second = localTrack("Circuito abierto")
        const third = localTrack("Vuelta lenta")
        app.playTracksList([first, second, third], 0)
        tryVerify(() => app.currentId === first.id && app.playing)
        try {
            verify(app.setLocalTrackDisliked(first, true))
            tryVerify(() => app.currentId === second.id && app.playing)
            verify(app.setLocalTrackDisliked(first, true))
            compare(app.currentId, second.id)
            compare(app.queue.map(row => row.trackId).slice(0, 3), [first.id, second.id, third.id])
        } finally {
            verify(app.setLocalTrackDisliked(first, false))
        }
    }

    function test_exclusions_apply_to_automatic_additions_not_explicit_play() {
        const seed = localTrack("Patio de papel")
        const disliked = localTrack("Circuito abierto")
        const dislikedArtistTrack = localTrack("Doble reflejo")
        const other = localTrack("Vuelta lenta")
        const artist = dislikedArtistTrack.artists[0]
        verify(artist && other.artists.includes(artist))
        verify(app.setLocalTrackDisliked(disliked, true))
        try {
            verify(app.isLocalTrackDisliked(disliked))
            app.playLocalRow([seed], 0)
            tryVerify(() => app.currentId === seed.id && app.queue.length > 1)
            const automatic = app.queue.slice(app.currentQueueIndex + 1).map(row => row.trackId)
            verify(automatic.includes(other.id))
            verify(!automatic.includes(disliked.id))

            verify(app.setArtistDisliked(artist, "", "", true))
            verify(app.isArtistDisliked(artist, "", ""))
            app.queueClear()
            app.playLocalRow([seed], 0)
            tryVerify(() => app.currentId === seed.id && app.playing)
            compare(app.queue.map(row => row.trackId), [seed.id])

            app.queueClear()
            app.playTracksList([seed, disliked, dislikedArtistTrack], 0)
            tryVerify(() => app.currentId === seed.id)
            compare(app.queue.map(row => row.trackId), [seed.id, disliked.id, dislikedArtistTrack.id])
            verify(app.next())
            tryVerify(() => app.currentId === disliked.id)
        } finally {
            verify(app.setLocalTrackDisliked(disliked, false))
            verify(app.setArtistDisliked(artist, "", "", false))
        }
        app.queueClear()
        app.playLocalRow([seed], 0)
        tryVerify(() => app.currentId === seed.id && app.queue.some(row => row.trackId === disliked.id)
            && app.queue.some(row => row.trackId === dislikedArtistTrack.id))
    }

    function test_last_context_row_refills_without_losing_the_prefix() {
        const first = localTrack("Patio de papel")
        const last = localTrack("Vuelta lenta")
        verify(first && last)
        app.playLocalRow([first, last], 1)
        tryVerify(() => app.playing && app.currentId === last.id)
        compare(app.queue.slice(0, 2).map(row => row.trackId), [first.id, last.id])
        tryCompare(app, "currentQueueIndex", 1)
        tryVerify(() => app.queue.length > 2, 5000,
                  "The last clicked row should offer a local successor")
        const next = app.queue[2]
        verify(next.trackId > 0 && next.trackId !== last.id && !next.path.includes("://"))
        verify(app.next())
        tryVerify(() => app.playing && app.currentId === next.trackId)
    }

    function test_context_row_preserves_existing_manual_successors() {
        const first = localTrack("Patio de papel")
        const queued = localTrack("Vuelta lenta")
        const context = localTrack("Circuito abierto")
        const selected = localTrack("Doble reflejo")
        verify(first && queued && context && selected)
        app.playTracksList([first, queued], 0)
        tryVerify(() => app.playing && app.currentId === first.id)
        const manualEntry = app.queue[1].entryId

        app.playLocalRow([context, selected], 1)
        tryVerify(() => app.playing && app.currentId === selected.id)
        const manualNext = app.queue[app.currentQueueIndex + 1]
        verify(manualNext, "The existing manual row must remain upcoming")
        compare(manualNext.trackId, queued.id)
        compare(manualNext.entryId, manualEntry)
        verify(app.next())
        tryVerify(() => app.playing && app.currentId === queued.id)
    }

    function test_native_radio_pool_ranks_local_credits_and_caps_after_exclusions() {
        const source = createTemporaryObject(projectionFixture, win.contentItem)
        verify(source)
        const make = (id, artists, love, path = "synthetic/" + id) => ({id, artists, love, path})
        const seed = make(1, ["  ÁRBOL "], 0)
        const rows = [seed, make(2, ["other"], 0), make(3, ["other"], 1),
            make(4, ["árbol"], 0), make(5, ["Árbol", "blocked"], 1),
            make(6, ["Árbol"], 1, "plugin://synthetic/6"), make(7, ["Árbol"], 1),
            make(8, ["Árbol"], 1)]
        // V4 trim removes the BOM: this hidden collaborator must not enter any radio pool.
        rows.push(make(100, ["other", "\uFEFFBlocked\uFEFF"], 1))
        const exclusions = {artists: ["blocked"], tracks: [rows[6].path]}
        source.library = {tracks: rows}
        compare(source.catalog.stationCandidates(seed, exclusions), [8, 4, 3, 2])
        for (let i = 9; i <= 30; ++i) rows.push(make(i, ["Árbol"], 1))
        source.library = {tracks: rows.slice()}
        compare(source.catalog.stationCandidates(seed, exclusions),
                Array.from({length: 15}, (_, i) => i + 8))
    }

    function test_native_row_projection_keeps_large_queue_and_filtered_context_semantics() {
        const first = localTrack("Patio de papel"), last = localTrack("Vuelta lenta")
        const manual = localTrack("Circuito abierto")
        const source = createTemporaryObject(projectionFixture, win.contentItem)
        verify(source && first && last && manual)
        // Three real WAVs keep this cheap: stale library records are allowed
        // between a UI snapshot and SQL resolution. Only valid IDs may reach the queue.
        const rows = [Object.assign({}, last, {title: "kept last", year: 4991})]
        for (let i = 1; i < 4991; ++i)
            rows.push({id: 1000000 + i, path: "synthetic/" + i, title: "stale", year: i})
        rows.push(Object.assign({}, first, {title: "kept first", year: 0}))
        source.library = {tracks: rows}
        compare(source.listing.count, 4992)
        compare(source.listing.at(4991).id, last.id)
        const infinite = app.infiniteQueue
        try {
            // Isolate queue replacement from the separate automatic tail extension.
            verify(app.setInfiniteQueue(false))
            app.playTracksList([first, manual], 0)
            verify(app.tryPlayLocalListing(source.listing, 4991))
            tryCompare(app, "currentId", last.id)
            // >4000 uses ordinary replacement, NOT the bounded local-radio context.
            compare(app.queue.map(row => row.trackId), [first.id, last.id])
            compare(app.currentQueueIndex, 1)
        } finally {
            verify(app.setInfiniteQueue(infinite))
        }

        app.playTracksList([first, manual], 0)
        const manualEntry = app.queue[1].entryId
        source.listing.filter = "kept"
        source.listing.ascending = false
        compare(source.listing.count, 2)
        compare(source.listing.at(0).id, last.id)
        verify(app.tryPlayLocalListing(source.listing, 0))
        tryCompare(app, "currentId", last.id)
        const next = app.queue[app.currentQueueIndex + 1]
        verify(next)
        compare(next.entryId, manualEntry)
        compare(next.trackId, manual.id)

        // A disabled source can leave a provider URI in a local-looking list.
        // Its presence must defer to the mixed dispatcher without changing transport.
        const unchanged = app.queue.map(row => row.entryId)
        source.library = {tracks: [first, {id: 999, title: "remote", path: "plugin://unit/1"}]}
        source.listing.filter = ""
        verify(!app.tryPlayLocalListing(source.listing, 0))
        compare(app.queue.map(row => row.entryId), unchanged)
    }

    function test_queue_menu_play_only_remains_a_single_track() {
        const seed = localTrack("Patio de papel")
        verify(seed)
        // The row action "Reproducir solo esta pista" uses this entry point
        // when the queue is empty, rather than asking for a station.
        app.enqueueTrack(seed)
        tryVerify(() => app.playing && app.currentId === seed.id)
        compare(app.queue.map(row => row.trackId), [seed.id])
        verify(app.next())
        tryCompare(app, "playing", false)
        compare(app.queue.length, 1)
    }
}
