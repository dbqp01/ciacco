pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "RetainedPages"
    readonly property var app: win.store

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
    }

    function test_recent_collection_views_unload_without_capturing_input() {
        app.setLibraryTab("songs")
        tryVerify(() => !!visibleItem(item => item instanceof LibraryView))
        app.go("artists")
        tryVerify(() => !!itemNamed("artistsView"))
        verify(!visibleItem(item => item instanceof LibraryView),
               "Inactive library view unloads cleanly and cannot capture input")

        app.go("highlights")
        tryVerify(() => !!itemNamed("highlightsView"))
        verify(!itemNamed("artistsView"),
               "Inactive artist view unloads cleanly and cannot capture input")

        app.setLibraryTab("songs")
        tryVerify(() => !!visibleItem(item => item instanceof LibraryView))
        app.go("artists")
        tryVerify(() => !!itemNamed("artistsView"))
        app.go("highlights")
        tryVerify(() => !!itemNamed("highlightsView"))
        app.go("home")
    }

    function test_remote_lyric_cache_stays_bounded_by_track_path() {
        for (let i = 0; i < 90; ++i)
            app.setRemoteLyricsCache("plugin://fixture/" + i, {text: "Verso " + i})
        compare(Object.keys(app.remoteLyricsCache).length, 80)
        verify(!Object.prototype.hasOwnProperty.call(app.remoteLyricsCache, "plugin://fixture/0"))
        compare(app.remoteLyricsCache["plugin://fixture/89"].text, "Verso 89")
        compare(app.remoteLyricsCache["plugin://fixture/88"].text, "Verso 88")
    }
}
