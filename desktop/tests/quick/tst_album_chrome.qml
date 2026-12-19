pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "AlbumChromeJourney"

    function test_album_inspector_reserves_window_controls() {
        const app = win.store
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        compare(app.albums.length, 1)
        app.openAlbum(app.albums[0].albumKey)
        win.requestActivate()
        tryCompare(win, "active", true)

        for (const size of [[960, 620], [1400, 850]]) {
            win.width = size[0]
            win.height = size[1]
            tryVerify(() => !!itemNamed("albumTitle") && !!itemNamed("albumTrackList"))
            const chrome = itemNamed("windowControls")
            const title = itemNamed("albumTitle")
            const inset = chrome.mapToItem(win.contentItem, 0, chrome.height).y
            tryVerify(() => title.mapToItem(win.contentItem, 0, 0).y >= inset,
                      1000, "Album metadata must stay below the window controls")
            const trackList = itemNamed("albumTrackList")
            verify(trackList.mapToItem(win.contentItem, 0, 0).y >= inset)

            for (const name of ["windowMinimize", "windowMaximize", "windowClose"]) {
                const button = itemNamed(name)
                verify(button && button.enabled)
                const center = button.mapToItem(win.contentItem, button.width / 2, button.height / 2)
                mousePress(win.contentItem, center.x, center.y)
                try {
                    tryCompare(button, "pressed", true, 1000, name + " must receive the pointer")
                } finally {
                    // Check the hit surface without minimizing or closing the test window.
                    mouseRelease(win.contentItem, center.x, inset + 12)
                }
                tryCompare(button, "pressed", false)
            }
        }
    }
}
