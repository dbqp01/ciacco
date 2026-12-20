pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    id: qa
    name: "LocalQueueContinuation"
    readonly property var app: win.store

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
