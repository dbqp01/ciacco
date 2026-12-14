pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "TrackBrowser"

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
    }

    function test_requested_track_and_queue() {
        const store = win.store
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)

        mouseClick(itemNamed("rail-songs"))
        tryCompare(store, "libraryTab", "songs")
        tryVerify(() => itemNamed("libraryTrack-1") !== null)
        const first = itemNamed("libraryTrack-0").track
        const second = itemNamed("libraryTrack-1").track
        compare(first.title, "Amanecer")
        compare(second.title, "Umbral")
        const queue = [first.id, second.id].join(",")

        mouseClick(itemNamed("libraryTrack-1"), 160, 24)
        tryCompare(store, "currentId", second.id)
        compare(store.queue.map(t => t.trackId).join(","), queue)
        itemNamed("libraryTrack-0").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(store, "currentId", first.id)
        compare(store.queue.map(t => t.trackId).join(","), queue)

        // Space on a focused track plays that row; it must not trigger the
        // window-wide shortcut to pause or resume a different track.
        itemNamed("libraryTrack-1").forceActiveFocus(Qt.TabFocusReason)
        compare(win.activeFocusItem, itemNamed("libraryTrack-1"))
        keyClick(Qt.Key_Space)
        tryCompare(store, "currentId", second.id, 1500)
        compare(store.queue.map(t => t.trackId).join(","), queue)
        verify(store.playing)

        const list = itemNamed("libraryTrack-1").parent
        list.forceActiveFocus()
        compare(win.activeFocusItem, list)
        keyClick(Qt.Key_Space)
        tryCompare(store, "playing", false, 1500)
        compare(store.currentId, second.id)
    }
}
