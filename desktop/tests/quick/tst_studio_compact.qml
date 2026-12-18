pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "CompactLyricsStudio"

    function openStudio() {
        tryVerify(() => !!itemNamed("lyricsAssistantTrigger"))
        mouseClick(itemNamed("lyricsAssistantTrigger"))
        const options = findChild(win, "lyricsAssistantPanel")
        tryCompare(options, "opened", true)
        const edit = findChild(options.contentItem, "lyricsAssistantAction-studio")
        verify(edit && edit.enabled)
        mouseClick(edit)
        tryVerify(() => !!itemNamed("studioTrackTitle"))
    }

    function test_long_title_and_manual_controls_without_engine() {
        const app = win.store
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("saveLyricsToLrc", false))
        verify(app.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        const folder = fixture.createLongTitleFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        const song = app.tracks.find(track => track.title.endsWith("la ciudad al fondo"))
        verify(!!song)
        app.playTrack(song)
        tryCompare(app, "currentId", song.id)
        mouseClick(itemNamed("dockTitle"))
        tryCompare(app, "nowPlayingOpen", true)
        tryCompare(app, "lyricsLoading", false)
        const stageTitle = itemNamed("nowTrackTitle")
        compare(stageTitle.text, song.title)
        compare(stageTitle.Accessible.name, song.title)
        verify(app.saveLyrics("[00:00.10]Primer acorde\n[00:02.00]Cierre", false))
        app.ensureLyrics(false)
        tryCompare(app, "hasSyncedLyrics", true)
        app.pause()
        tryCompare(app, "paused", true)
        const selection = app.queue[app.currentQueueIndex].entryId
        const position = app.positionMs

        openStudio()
        const title = itemNamed("studioTrackTitle")
        tryVerify(() => !!itemNamed("lyricsStudio").line)
        compare(title.text, song.title)
        tryVerify(() => title.lineCount > 1 && !title.truncated, 1800, "Studio should wrap the full fixture title")
        const close = itemNamed("studioClose")
        verify(title.mapToItem(close, title.width, 0).x <= 0)
        if (app.localAlignStatus.supported === false) {
            verify(!itemNamed("studioAlign"))
            verify(itemNamed("studioEngineHint").text.includes("manualmente"))
        }
        verify(itemNamed("studioAdvanced").enabled)
        capture("studio-titulo-largo")
        mouseClick(itemNamed("studioAdvanced"))
        tryVerify(() => !!itemNamed("studioNudge10"))
        mouseClick(close)
        tryCompare(app, "studioOpen", false)
        verify(app.nowPlayingOpen && app.paused)
        compare(app.positionMs, position)
        compare(app.queue[app.currentQueueIndex].entryId, selection)
    }
}
