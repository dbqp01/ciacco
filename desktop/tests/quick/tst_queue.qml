pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "QueueJourney"
    property var tracks: []

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("downloadArtistInformation", false))
        verify(win.store.setSetting("downloadLyricsOnline", false))
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 1400
        win.height = 926
        win.requestActivate()
        tryCompare(win.store, "onboardingOpen", false)
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && win.store.addFolder(folder))
        tryCompare(win.store, "trackCount", 2, 10000)
        tryVerify(() => win.store.scanJob?.state === "done", 10000)
        tracks = win.store.albumTracks(win.store.albums[0].albumKey)
    }

    function init() {
        const store = win.store
        store.go("home")
        if (store.shuffle) store.toggleShuffle()
        store.playTracksList([tracks[0], tracks[1], tracks[0], tracks[1]], 2)
        tryCompare(store, "currentQueueIndex", 2)
        store.pause()
        tryCompare(store, "paused", true)
        store.seekTo(1234)
        tryCompare(store, "positionMs", 1234)
        store.queueOpen = true
        tryVerify(() => itemNamed("queueTrack-3") !== null)
        waitForPolish(win)
    }

    function cleanup() {
        win.store.queueOpen = false
    }

    function entries() {
        return win.store.queue.map(t => t.entryId)
    }

    function press(name) {
        tryVerify(() => itemNamed(name) !== null, 1500, name)
        const action = itemNamed(name)
        verify(action.enabled)
        waitForPolish(win)
        mouseClick(action)
    }

    function test_clear_except_current() {
        const store = win.store
        const current = entries()[2]
        verify(current && current !== entries()[0])
        press("queueClearRest")
        tryCompare(store, "currentQueueIndex", 0)
        compare(entries().join(","), current)
        compare(store.currentId, tracks[0].id)
        verify(store.paused && !store.playing)
        compare(store.positionMs, 1234)
        verify(store.queueOpen)
        compare(itemNamed("queueClearRest"), null)
        capture("queue-kept")
    }

    function test_move_and_remove() {
        const store = win.store
        const original = entries()
        compare(new Set(original).size, 4)
        verify(!itemNamed("queueUp-0").enabled && !itemNamed("queueDown-3").enabled)
        press("queueUp-2")
        const moved = [original[0], original[2], original[1], original[3]]
        tryCompare(store, "currentQueueIndex", 1)
        compare(entries().join(","), moved.join(","))
        press("queueDown-0")
        compare(store.currentQueueIndex, 0)
        compare(entries()[0], original[2])
        press("queueRemove-1")
        compare(entries().join(","), [original[2], original[1], original[3]].join(","))
        compare(store.currentQueueIndex, 0)
        compare(store.positionMs, 1234)
        verify(store.paused)
        tryVerify(() => itemNamed("queueTrack-2") !== null)
        const row = itemNamed("queueTrack-2")
        row.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(store, "currentQueueIndex", 2)
        compare(store.currentId, tracks[1].id)
        verify(store.playing)
        store.pause()
    }

    function test_shuffle_keeps_occurrence() {
        const store = win.store
        const current = entries()[2]
        store.toggleShuffle()
        tryCompare(store, "shuffle", true)
        compare(entries()[store.currentQueueIndex], current)
        press("queueClearRest")
        compare(entries().join(","), current)
        compare(store.currentQueueIndex, 0)
        verify(store.shuffle && store.paused)
        store.toggleShuffle()
        tryCompare(store, "shuffle", false)
        compare(entries().join(","), current)
        compare(store.positionMs, 1234)
    }

    function test_empty_queue() {
        // Full clear remains an independent transport operation. There is
        // nothing to save, and the drawer must not create an empty playlist.
        const count = win.store.customPlaylists.length
        verify(core.queueClear())
        compare(win.store.queue.length, 0)
        compare(itemNamed("queueSaveToggle"), null)
        compare(itemNamed("queueClearRest"), null)
        compare(win.store.saveQueueAsPlaylist("Empty"), "")
        compare(win.store.customPlaylists.length, count)
    }

    function openSave() {
        press("queueSaveToggle")
        const field = itemNamed("queueSaveName")
        tryCompare(field, "activeFocus", true)
        return field
    }

    function test_save_order_and_identity() {
        const store = win.store
        const prior = core.createPlaylistRecord("Anterior", [])
        verify(!!prior.id)
        store.openPlaylist(prior)
        const original = entries().join(",")
        const count = store.customPlaylists.length
        let field = openSave()
        field.text = "..."
        keyClick(Qt.Key_Return)
        compare(store.customPlaylists.length, count)
        compare(field.text, "...")
        verify(field.activeFocus && store.queueOpen)
        field.text = " Noche: azul... "
        capture("queue-save")
        keyClick(Qt.Key_Return)
        compare(store.customPlaylists.length, count + 1)
        const first = store.customPlaylists.find(p => p.name === "Noche- azul")
        verify(first && !!first.id)
        compare(first.trackPaths.join("|"), tracks.map(t => t.path).join("|"))
        compare(itemNamed("queueSaveName"), null)
        field = openSave()
        compare(field.text, "")
        field.text = "Noche: azul"
        press("queueSaveSubmit")
        const second = store.customPlaylists.find(p => p.name === "Noche- azul (2)")
        verify(second && second.id !== first.id)
        compare(store.customPlaylists.length, count + 2)
        compare(store.selectedPlaylistPath, prior.id)
        compare(store.selectedPlaylistName, "Anterior")
        compare(store.libraryTab, "playlists")
        compare(entries().join(","), original)
        compare(store.currentQueueIndex, 2)
        compare(store.positionMs, 1234)
        verify(store.queueOpen && store.paused)
    }

    function test_save_unindexed_and_mixed() {
        const store = win.store
        const outside = shell.localFolderPath(musicFolder).replace(/\\/g, "/") + "/Primer acorde.wav"
        verify(core.openPaths([tracks[1].path, outside, tracks[0].path, outside]))
        store.pause()
        tryCompare(store, "paused", true)
        compare(store.queue.length, 4)
        compare(store.queue[1].trackId, 0)
        compare(store.trackCount, 2)
        store.toggleShuffle()
        tryCompare(store, "shuffle", true)
        const original = entries().join(",")
        const expected = [...new Set(store.queue.map(t => t.path))]
        compare(expected.length, 3)
        const savedId = store.saveQueueAsPlaylist("  ")
        verify(!!savedId)
        const saved = store.customPlaylists.find(p => p.id === savedId)
        verify(!!saved && saved.name.startsWith("Queue ") && saved.name.length > 6)
        compare(saved.trackPaths.join("|"), expected.join("|"))
        compare(entries().join(","), original)
        verify(store.shuffle && store.paused)
        core.refreshAll()
        const copy = store.customPlaylists.find(p => p.id === savedId)
        compare(copy.trackPaths.join("|"), expected.join("|"))
        compare(store.trackCount, 2)
    }
}
