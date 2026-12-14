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

        // A playlist update rebuilds the picker's delegates. Closing the menu
        // must not depend on the old delegate surviving that refresh.
        store.createPlaylistWithTracks("Para luego", [first])
        tryVerify(() => store.customPlaylists.length === 1)
        const target = store.customPlaylists[0].id
        compare(core.playlistEntries(target).map(t => t.id).join(","), String(first.id))
        tryVerify(() => itemNamed("libraryTrack-1") !== null)
        const row = itemNamed("libraryTrack-1")
        const more = visibleItem(i => i.tooltip === "Acciones de la pista", row)
        verify(more)
        more.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => withText("Añadir a una lista…") !== null, 1000)
        mouseClick(withText("Añadir a una lista…"))
        const picker = findChild(row, "trackPlaylistPicker")
        verify(picker)
        tryCompare(picker, "visible", true)
        const choice = visibleItem(i => i.text === "Para luego", picker.contentItem)
        verify(choice)
        mouseClick(choice)
        tryCompare(picker, "visible", false, 1000)
        compare(core.playlistEntries(target).map(t => t.id).join(","), queue)
        compare(store.queue.map(t => t.trackId).join(","), queue)
        compare(store.currentId, second.id)
    }
}
