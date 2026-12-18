pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "CompactLyricsStudio"

    function openStudio() {
        tryVerify(() => !!itemNamed("lyricsAssistantTrigger"), 2000, "Now Playing should offer lyric actions")
        mouseClick(itemNamed("lyricsAssistantTrigger"))
        const options = findChild(win, "lyricsAssistantPanel")
        tryCompare(options, "opened", true)
        const edit = findChild(options.contentItem, "lyricsAssistantAction-studio")
        verify(edit && edit.enabled, "The lyric menu should offer manual editing")
        mouseClick(edit)
        tryVerify(() => !!itemNamed("studioTrackTitle"), 2000, "Studio should open from the lyric menu")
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
        tryVerify(() => !!itemNamed("lyricsStudio").line, 2000, "Studio should load the timed lyric fixture")
        compare(title.text, song.title)
        tryVerify(() => title.lineCount > 1 && !title.truncated, 1800, "Studio should wrap the full fixture title")
        const close = itemNamed("studioClose")
        verify(title.mapToItem(close, title.width, 0).x <= 0, "Wrapped title must not overlap Close")
        if (app.localAlignStatus.supported === false) {
            verify(!itemNamed("studioAlign"))
            verify(itemNamed("studioEngineHint").text.includes("manualmente"))
        }
        const studio = itemNamed("lyricsStudio")
        const viewport = itemNamed("studioEditorViewport")
        const precision = itemNamed("studioAdvanced")
        verify(precision && precision.enabled)
        verify(precision.mapToItem(viewport, 0, precision.height).y <= 0,
               "Precision must not be inside the scrolling notices")
        capture("studio-titulo-largo")
        mouseClick(precision)
        tryCompare(studio, "advanced", true, 2000, "Clicking Precision should open it without a model")
        tryVerify(() => {
            const step = itemNamed("studioNudge10")
            if (!step?.enabled) return false
            const y = step.mapToItem(viewport, 0, 0).y
            return y >= 0 && y + step.height <= viewport.height
        }, 2000, "The precision control must scroll fully into view")
        const selected = studio.selectedTime
        mouseClick(itemNamed("studioNudge10"))
        tryCompare(studio, "selectedTime", selected + 10)
        mouseClick(itemNamed("studioNudge-10"))
        tryCompare(studio, "selectedTime", selected)
        verify(!studio.dirty)

        mouseClick(itemNamed("studioAdvanced"))
        tryCompare(studio, "advanced", false)
        verify(!itemNamed("studioNudge10"))
        mouseClick(close)
        tryCompare(app, "studioOpen", false)
        verify(app.nowPlayingOpen && app.paused)
        compare(app.positionMs, position)
        compare(app.queue[app.currentQueueIndex].entryId, selection)
    }
}
