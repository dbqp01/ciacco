import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "PluginSelection"
    SignalSpy { id: failures; target: core; signalName: "errorOccurred" }

    function test_unavailable_source_keeps_local_selection() {
        const store = win.store
        verify(store.isReady, store.bootError)
        store.finishOnboarding()
        verify(store.setSetting("downloadArtistInformation", false))
        verify(store.setSetting("downloadLyricsOnline", false))
        verify(store.setSetting("reducedMotion", true))
        verify(store.setSetting("infiniteQueue", false))
        const folder = fixture.createHighlightsFixture()
        verify(store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        const local = store.albumTracks(store.albums[0].albumKey)
        store.playTracksList([local[0], local[1], local[0]], 2)
        tryCompare(store, "currentQueueIndex", 2)
        store.pause()
        tryCompare(store, "paused", true)
        store.seekTo(1234)
        tryCompare(store, "positionMs", 1234)
        const before = store.queue.map(row => row.entryId).join(",")
        // This plugin is not installed in the runner's fresh, offline profile.
        // Read the actual queue back; a stale UI could otherwise hide a failure.
        failures.clear()
        const accepted = store.playPluginTrack("fixture-source-absent", {
            remoteId: "not-available", title: "Unavailable", durationMs: 85000
        })
        tryVerify(() => failures.count > 0, 5000, "No provider error was reported")
        core.refreshAll()
        compare(store.queue.length, 3)
        compare(store.queue.map(row => row.entryId).join(","), before)
        compare(store.currentQueueIndex, 2)
        compare(store.currentId, local[0].id)
        verify(store.paused && !store.playing)
        compare(store.positionMs, 1234)
        verify(accepted, "The valid request must be dispatched asynchronously")
    }
}
