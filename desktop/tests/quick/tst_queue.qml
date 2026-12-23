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
        win.width = 1400
        win.height = 926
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
        const field = itemNamed("queueSaveName")
        if (field) {
            field.clear()
            press("queueSaveToggle")
        }
        win.store.queueOpen = false
        win.store.nowPlayingOpen = false
    }

    function entries() {
        return win.store.queue.map(t => t.entryId)
    }

    function press(name) {
        tryVerify(() => itemNamed(name) !== null, 1500, name)
        const action = itemNamed(name)
        verify(action.enabled)
        waitForPolish(win)
        mouseMove(action, action.width / 2, action.height / 2)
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
        // Inactive arrows are not part of the adjacent play target.
        for (const name of ["queueUp-0", "queueDown-3"]) {
            const arrow = itemNamed(name)
            mouseMove(arrow, arrow.width / 2, arrow.height / 2)
            mouseClick(arrow)
            compare(store.currentQueueIndex, 2)
            verify(store.paused)
        }
        press("queueUp-2")
        const moved = [original[0], original[2], original[1], original[3]]
        tryCompare(store, "currentQueueIndex", 1)
        compare(entries().join(","), moved.join(","))
        tryCompare(itemNamed("queueTrack-1"), "activeFocus", true)
        press("queueDown-0")
        compare(store.currentQueueIndex, 0)
        compare(entries()[0], original[2])
        press("queueRemove-1")
        tryCompare(itemNamed("queueTrack-1"), "activeFocus", true)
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
        press("queueCover-1")
        tryCompare(store, "currentQueueIndex", 1)
        compare(entries()[1], original[1])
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
        press("queueClose")
        win.store.setLibraryTab("favorites")
        press("dockQueue")
        verify(itemNamed("queueEmpty") !== null)
        capture("queue-empty")
        compare(itemNamed("queueLibrary").text, "Ver canciones")
        compare(itemNamed("queueAddFolder"), null)
        press("queueLibrary")
        tryCompare(win.store, "libraryTab", "songs")
        verify(!win.store.queueOpen)
        press("libraryTrack-0")
        tryCompare(win.store, "playing", true)
        verify(win.store.queue.length > 0)
    }

    function test_drawer_and_dock_data() {
        return [{tag: "compact", w: 960, h: 620}, {tag: "normal", w: 1400, h: 926}]
    }

    function test_drawer_and_dock(data) {
        const store = win.store
        win.width = data.w
        win.height = data.h
        waitForPolish(win)
        press("queueClose")
        press("dockQueue")
        const drawer = itemNamed("queueDrawer")
        tryCompare(itemNamed("queueClose"), "activeFocus", true)
        compare(drawer.width, 326)
        compare(drawer.x + drawer.width, win.width)
        compare(drawer.y, 0)
        compare(drawer.y + drawer.height, win.height - Theme.footerHeight)
        const heading = itemNamed("queueHeading")
        verify(!heading.truncated && heading.text === "A continuación")
        compare(itemNamed("queueSubtitle").text, "4 canciones")
        compare(itemNamed("queueTrack-2").height, 48)
        compare(itemNamed("queueCover-2").width, 36)
        compare(itemNamed("queueTrack-3").y - itemNamed("queueTrack-2").y, 50)
        verify(itemNamed("queueTrack-2").current && !itemNamed("queueTrack-0").current)
        capture("queue-" + data.tag)

        // The drawer must not consume actions on the bar below it.
        const volume = store.player.volume
        verify(volume > 0)
        press("dock-mute")
        compare(store.player.volume, 0)
        verify(store.queueOpen)
        press("dock-mute")
        compare(store.player.volume, volume)
        press("dockQueue")
        verify(!store.queueOpen)
        const prior = itemNamed("rail-home")
        prior.forceActiveFocus(Qt.OtherFocusReason)
        tryCompare(win, "activeFocusItem", prior)
        press("dockQueue")
        const field = openSave()
        keyClick(Qt.Key_M)
        compare(field.text, "m")
        compare(store.player.volume, volume)
        keyClick(Qt.Key_Escape)
        tryCompare(store, "queueOpen", false)
        // A mouse click on the dock doesn't capture keyboard focus.
        // Closing the drawer must restore its prior owner instead of the dock.
        tryCompare(win, "activeFocusItem", prior)
        verify(!itemNamed("dockQueue").activeFocus)
        press("dockQueue")
        tryVerify(() => itemNamed("queueClose") !== null)
        compare(itemNamed("queueSaveName"), null)
        press("dockCover")
        tryCompare(store, "nowPlayingOpen", true)
        verify(!store.queueOpen)
        press("nowTab1")
        press("nowFullQueue")
        tryCompare(itemNamed("queueClose"), "activeFocus", true)
        verify(store.queueOpen && store.nowPlayingOpen)
        compare(drawer.y + drawer.height, win.height)
        verify(drawer.z > itemNamed("nowLayer").z)
        if (data.w === 960) capture("queue-now")
        keyClick(Qt.Key_Escape)
        tryCompare(store, "queueOpen", false)
        verify(store.nowPlayingOpen && itemNamed("nowTab1").Accessible.selected)
        tryCompare(itemNamed("nowFullQueue"), "activeFocus", true)
        keyClick(Qt.Key_Escape)
        tryCompare(store, "nowPlayingOpen", false)

        // The exposed part of Home must still accept a click through the
        // overlay, dismiss the drawer, and play the actual selected row.
        press("dockQueue")
        const row = itemNamed("homeRecent0")
        const exposed = drawer.x - row.mapToItem(win.contentItem, 0, 0).x
        verify(exposed > 10)
        const wanted = row.track.id
        mouseClick(row, Math.min(row.width, exposed) / 2, row.height / 2)
        tryVerify(() => store.playing && store.currentId === wanted)
        verify(!store.queueOpen)
    }

    function test_fly_and_focus() {
        const store = win.store
        const drawer = itemNamed("queueDrawer")
        verify(store.setSetting("reducedMotion", false))
        try {
            verify(Theme.motion)
            press("queueClose")
            tryCompare(drawer, "visible", false)
            tryCompare(drawer, "slide", 36)
            itemNamed("dockQueue").forceActiveFocus(Qt.TabFocusReason)
            tryCompare(itemNamed("dockQueue"), "activeFocus", true)
            press("dockQueue")
            tryCompare(drawer, "slide", 0)
            tryCompare(drawer, "opacity", 1)
            press("queueClose")
            tryCompare(itemNamed("dockQueue"), "activeFocus", true)
            tryCompare(drawer, "visible", false)
        } finally {
            verify(store.setSetting("reducedMotion", true))
        }
    }

    function test_virtual_rows() {
        const store = win.store
        const list = itemNamed("queueTracks")
        const songs = Array.from({length: 48}, (_, i) => tracks[i % 2])
        store.playTracksList(songs, 0)
        store.pause()
        tryCompare(list, "count", 48)
        waitForPolish(list)
        compare(list.itemAtIndex(47), null)
        list.positionViewAtIndex(47, ListView.Contain)
        tryVerify(() => itemNamed("queueTrack-47") !== null)
        const last = entries()[47]
        verify(!itemNamed("queueDown-47").enabled)
        press("queueUp-47")
        compare(entries()[46], last)
        tryCompare(itemNamed("queueTrack-46"), "activeFocus", true)
        compare(store.currentQueueIndex, 0)
        list.positionViewAtBeginning()
    }

    function openSave() {
        press("queueSaveToggle")
        const field = itemNamed("queueSaveName")
        tryCompare(field, "activeFocus", true)
        return field
    }

    SignalSpy { id: catalogUpdates; target: core; signalName: "libraryCatalogChanged" }
    SignalSpy { id: listUpdates; target: core; signalName: "libraryCustomPlaylistsChanged" }

    function test_playlist_patch_does_not_invalidate_local_catalog() {
        const store = win.store
        const before = store.tracks
        const original = entries().join(",")
        const oldCount = store.customPlaylists.length
        catalogUpdates.clear()
        listUpdates.clear()
        const record = core.createPlaylistRecord("Independent list", [])
        verify(!!record.id)
        compare(listUpdates.count, 1)
        compare(catalogUpdates.count, 0)
        compare(store.customPlaylists.length, oldCount + 1)
        verify(store.tracks === before)
        compare(entries().join(","), original)
        verify(core.deletePlaylist(record.id))
        compare(listUpdates.count, 2)
        compare(catalogUpdates.count, 0)
        compare(store.customPlaylists.length, oldCount)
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
        store.setInfiniteQueue(false)
        try {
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
        } finally {
            store.setInfiniteQueue(true)
        }
    }

    function test_infinite_queue_toggle_persists() {
        const store = win.store
        verify(store.infiniteQueue === true)
        const toggle = itemNamed("queueInfiniteToggle")
        verify(toggle !== null)
        compare(toggle.checked, true)
        press("queueInfiniteToggle")
        tryCompare(store, "infiniteQueue", false)
        compare(toggle.checked, false)
        compare(store.settings.infiniteQueue, false)
        press("queueInfiniteToggle")
        tryCompare(store, "infiniteQueue", true)
        compare(toggle.checked, true)
        compare(store.settings.infiniteQueue, true)
    }
}
