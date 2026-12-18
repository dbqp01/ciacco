pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "LyricsHub"

    function test_reading_is_direct_and_does_not_change_playback() {
        const app = win.store
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        const rail = itemNamed("rail-lyrics")
        verify(rail)
        rail.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(rail, "activeFocus", true)
        keyClick(Qt.Key_Return)
        tryCompare(app, "section", "lyrics")
        tryVerify(() => !!itemNamed("lyricsHubNoTrack"))
        const intro = itemNamed("lyricsHubIntro")
        verify(!intro.truncated)
        verify(!itemNamed("lyricsHubRead"))
        if (app.localAlignStatus.supported === false) {
            const details = itemNamed("lyricsHubModelRequirements")
            verify(details && !itemNamed("lyricsHubEngineChoices"))
            verify(waitForRendering(details))
            mouseClick(details)
            tryVerify(() => !!itemNamed("lyricsHubModelProfiles"))
            for (const profile of ["Lite", "Turbo", "Studio", "Smart"])
                verify(visibleItem(it => it.text?.startsWith(profile + " · "), itemNamed("lyricsHubModelProfiles")))
            verify(!itemNamed("lyricsHubEngineChoices") && !app.localAlignPreparing)
            capture("linux-modelos-informativos-sin-motor")
            mouseClick(details)
            tryVerify(() => !itemNamed("lyricsHubModelProfiles"))
        }
        mouseClick(itemNamed("lyricsHubSources"))
        tryCompare(app, "section", "sources")

        verify(app.addFolder(musicFolder))
        tryCompare(app, "trackCount", 1, 10000)
        app.playTrack(app.tracks[0])
        tryCompare(app, "playing", true)
        app.pause()
        tryCompare(app, "paused", true)
        const selected = app.queue[app.currentQueueIndex].entryId

        // The reader must open the lyrics even if the player remembered Cola.
        mouseClick(itemNamed("dockTitle"))
        tryVerify(() => !!itemNamed("nowTab1"))
        mouseClick(itemNamed("nowTab1"))
        tryVerify(() => itemNamed("nowTab1").Accessible.selected)
        keyClick(Qt.Key_Escape)
        tryCompare(app, "nowPlayingOpen", false)
        app.go("lyrics")
        tryVerify(() => !!itemNamed("lyricsHubRead"))
        mouseClick(itemNamed("lyricsHubRead"))
        tryCompare(app, "nowPlayingOpen", true)
        tryVerify(() => itemNamed("nowTab0").Accessible.selected)
        verify(app.paused)
        compare(app.queue[app.currentQueueIndex].entryId, selected)
        keyClick(Qt.Key_Escape)
        tryCompare(app, "nowPlayingOpen", false)
        compare(app.section, "lyrics")
        verify(!!itemNamed("lyricsHubRead"))
        capture("letras-herramientas")
    }
}
