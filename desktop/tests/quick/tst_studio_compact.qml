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
        // The menu is in the window Overlay, above Studio even while closing.
        tryCompare(options, "visible", false, 2000, "The assistant should close before interacting with Studio")
        return options
    }

    function togglePrecision(studio, precision, options) {
        const events = []
        const record = name => () => events.push([name, precision.pressed, precision.checked, studio.advanced])
        const listeners = [
            [precision.pressedChanged, record("pressed")], [precision.released, record("released")],
            [precision.canceled, record("canceled")], [precision.toggled, record("toggled")],
            [precision.clicked, record("clicked")], [studio.advancedChanged, record("advanced")]
        ]
        const focusName = () => win.activeFocusItem?.objectName || "unnamed"
        const center = precision.mapToItem(win.contentItem, precision.width / 2, precision.height / 2)
        verify(center.x >= 0 && center.y >= 0 && center.x < win.width && center.y < win.height,
               "Precision click center must be in Main: " + JSON.stringify([center.x, center.y, win.width, win.height]))
        const before = [win.active, focusName(), options.visible, studio.arrival, precision.enabled,
                        precision.checked, studio.advanced]
        listeners.forEach(([signal, listener]) => signal.connect(listener))
        try {
            let pointerTrace
            fixture.beginPointerTrace(precision)
            try {
                mouseClick(precision)
            } finally {
                pointerTrace = fixture.endPointerTrace()
            }
            const detail = " center=" + JSON.stringify([center.x, center.y])
                + " before(active,focus,menu,arrival,enabled,checked,advanced)=" + JSON.stringify(before)
                + " after=" + JSON.stringify([win.active, focusName(), options.visible, studio.arrival,
                                                precision.enabled, precision.checked, studio.advanced])
                + " events(name,pressed,checked,advanced)=" + JSON.stringify(events) + " pointer=" + pointerTrace
            tryCompare(studio, "advanced", !before[6], 2000, "Clicking Precision should toggle it without a model." + detail)
        } finally {
            listeners.forEach(([signal, listener]) => signal.disconnect(listener))
        }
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

        const closedAssistant = openStudio()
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
        verify(!studio.advanced, "Precision should be closed on first entry")
        tryCompare(studio, "arrival", 1)
        togglePrecision(studio, precision, closedAssistant)
        compare(studio.advanced, true)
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

        togglePrecision(studio, precision, closedAssistant)
        compare(studio.advanced, false)
        verify(!itemNamed("studioNudge10"))
        mouseClick(close)
        tryCompare(app, "studioOpen", false)
        verify(app.nowPlayingOpen && app.paused)
        compare(app.positionMs, position)
        compare(app.queue[app.currentQueueIndex].entryId, selection)
    }
}
