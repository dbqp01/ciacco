import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "ListeningStage"
    readonly property var app: win.store
    readonly property string timed:
        "[00:00.20]<00:00.20>Enciende <00:00.33>la <00:00.48>luz <00:00.60>del <00:00.80>andén\n"
        + "[00:01.05]<00:01.05>Camina <00:01.22>despacio, <00:01.50>mi <00:01.67>corazón\n"
        + "[00:02.14]<00:02.14>La <00:02.18>mañana <00:02.20>dejó <00:02.35>una <00:02.45>canción <00:02.55>en <00:02.59>la <00:02.68>ventana <00:02.90>que <00:02.96>mira <00:03.06>hacia <00:03.20>el <00:03.30>río\n"
        + "[00:03.67]<00:03.67>Brilla <00:03.81>el <00:03.93>día"
    property var pair: []

    SignalSpy { id: frames; target: qa.win; signalName: "frameSwapped" }

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("saveLyricsToLrc", false))
        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        tryVerify(() => app.scanJob?.state === "done", 10000)
        pair = app.albumTracks(app.albums[0].albumKey)
        app.playTracksList([pair[0], pair[1], pair[0], pair[1]], 0)
        tryCompare(app, "currentQueueIndex", 0)
        app.pause()
        tryCompare(app, "paused", true)
        app.openNowPlaying()
        tryCompare(app, "lyricsTrackId", pair[0].id)
        tryCompare(app, "lyricsLoading", false)
        verify(app.saveLyrics(timed, false))
        app.ensureLyrics(false)
        tryVerify(() => app.lyricLines.length === 4)
        // The fixture's "saved" toast expires on its own. It is not part of
        // the transport and must not contribute frames to the resting window.
        wait(3100)
    }

    function init() {
        verify(app.setSetting("reducedMotion", false))
        app.openNowPlaying()
        tryVerify(() => !!itemNamed("nowScene"))
        const v = itemNamed("nowScene")
        verify(v !== null)
        v.selectPane(0)
        v.forceActiveFocus()
        win.requestActivate()
        mouseMove(win.contentItem, 2, 44)
        v.wakeChrome()
    }

    function cleanup() {
        if (app.playing) app.pause()
        if (app.nowPlayingOpen) app.nowPlayingOpen = false
    }

    function point(item) { return item.mapToItem(win.contentItem, item.width / 2, item.height / 2) }

    function test_chrome_data() {
        return [{tag: "amplio_claro", w:1400, h:926, theme:"light"},
                {tag: "compacto_oscuro", w:960, h:620, theme:"dark"}]
    }

    function test_chrome(data) {
        win.width = data.w
        win.height = data.h
        verify(app.setSetting("theme", data.theme))
        app.seekTo(1280)
        tryCompare(app, "positionMs", 1280)
        const scene = itemNamed("nowScene")
        const cover = itemNamed("nowCover")
        const play = itemNamed("nowPlay")
        const seek = itemNamed("nowSeek")
        const field = itemNamed("nowSynesthesia")
        verify(cover && play && seek && field)
        verify(cover.Accessible.role !== Accessible.Button)
        const line = itemNamed("lyricLine-1")
        verify(line !== null)
        tryCompare(itemNamed("nowLyrics"), "activeLineIndex", 1)
        wait(410)
        const visibleWidth = cover.width
        const origin = point(line)
        const target = point(seek)
        if (scene.mayRest) {
            tryCompare(scene, "resting", true, 2800)
            tryVerify(() => cover.scale > 1.18 && !scene.chromeAnimating)
            verify(Math.abs(point(line).y - origin.y) < 0.6)
            compare(point(seek), target)
            compare(scene.restPending, false)
            compare(play.enabled, false)
            capture("reposo-" + data.tag)
            wait(130)
            frames.clear()
            wait(440)
            compare(frames.count, 0, "paused listening stage still produces frames at rest")

            // No prior mouse move to the hidden seek. The first click wakes;
            // the second click dispatches to the originally visible control.
            mousePress(win.contentItem, target.x, target.y)
            mouseRelease(win.contentItem, target.x, target.y)
            tryCompare(scene, "chromeShown", true)
            compare(app.positionMs, 1280)
            tryCompare(cover, "scale", 1)
            compare(cover.width, visibleWidth)
            verify(Math.abs(point(line).y - origin.y) < 0.6)
            compare(itemNamed("nowSynesthesia"), field)
            capture("controles-" + data.tag)

            mouseMove(win.contentItem, 2, 44)
            scene.forceActiveFocus()
            tryCompare(scene, "resting", true, 2800)
            keyClick(Qt.Key_Tab)
            tryCompare(play, "activeFocus", true)
            wait(1680)
            compare(scene.chromeShown, true)
        }

        verify(app.setSetting("reducedMotion", true))
        tryCompare(scene, "mayRest", false)
        compare(cover.scale, 1)
        compare(scene.chromeShown, true)
        compare(scene.restPending, false)
        compare(itemNamed("nowSynesthesia"), field)

        // While dragging, the playback position remains unchanged until
        // release, and the control cannot fade even if the pointer wanders.
        verify(app.setSetting("reducedMotion", false))
        const p = point(seek)
        mouseMove(win.contentItem, p.x, p.y)
        mousePress(win.contentItem, p.x, p.y)
        const outside = point(itemNamed("nowPane"))
        mouseMove(win.contentItem, outside.x, outside.y)
        verify(seek.dragging)
        wait(1680)
        verify(scene.chromeShown)
        compare(app.positionMs, 1280)
        mouseMove(win.contentItem, p.x + 36, p.y)
        mouseRelease(win.contentItem, p.x + 36, p.y)
        tryVerify(() => app.positionMs > 1500)
        compare(itemNamed("nowSynesthesia"), field)
    }

    function test_input_modality_data() {
        return [{tag: "compacto", w:960, h:620, theme:"dark"},
                {tag: "amplio", w:1400, h:926, theme:"light"}]
    }

    function test_input_modality(data) {
        win.width = data.w
        win.height = data.h
        verify(app.setSetting("theme", data.theme))
        const scene = itemNamed("nowScene")
        const cover = itemNamed("nowCover")
        const controls = itemNamed("nowControls")
        const repeat = itemNamed("nowRepeat")
        const volume = itemNamed("nowVolume")
        const play = itemNamed("nowPlay")
        const pane = itemNamed("nowPane")
        tryCompare(win, "width", data.w)
        tryCompare(win, "height", data.h)
        verify(waitForPolish(scene))
        const hover = item => {
            const p = point(item);
            mouseMove(win.contentItem, p.x, p.y);
        }
        const initialMode = app.loopMode
        const initialVolume = app.player.volume

        hover(volume)
        tryCompare(controls, "enabled", true)
        mouseClick(volume)
        tryCompare(volume, "activeFocus", true)
        compare(volume.focusReason, Qt.MouseFocusReason)
        tryVerify(() => Math.abs(app.player.volume - 0.5) < 0.04)
        const afterClick = app.player.volume
        mouseWheel(volume, volume.width / 2, volume.height / 2, 0, 120)
        tryVerify(() => app.player.volume >= afterClick + 0.015)
        hover(pane)
        tryCompare(scene, "resting", true, 3200)
        tryVerify(() => cover.scale > 1.18 && !scene.chromeAnimating)
        compare(volume.keyboardFocus, false)
        compare(findChild(volume, "keyboardCue").visible, false)
        capture("pointer-returns-" + data.tag)

        hover(repeat)
        tryCompare(controls, "enabled", true)
        mouseClick(repeat)
        tryCompare(repeat, "activeFocus", true)
        compare(repeat.focusReason, Qt.MouseFocusReason)
        tryVerify(() => app.loopMode !== initialMode, 1000, "visible Repetir absorbed the first click")
        compare(repeat.keyboardFocus, false)
        hover(pane)
        tryCompare(scene, "resting", true, 3200)

        // Reach the controls and volume through real Tab traversal. Merely
        // moving the pointer to the lyrics must not lose keyboard ownership.
        scene.forceActiveFocus(Qt.ShortcutFocusReason)
        keyClick(Qt.Key_Tab)
        tryCompare(play, "keyboardFocus", true)
        for (let i = 0; i < 15 && !volume.activeFocus; ++i) keyClick(Qt.Key_Tab)
        tryCompare(volume, "keyboardFocus", true)
        compare(volume.focusReason, Qt.TabFocusReason)
        const keyboardReason = volume.focusReason
        const cue = findChild(volume, "keyboardCue")
        verify(cue?.visible && cue.height >= 2 && cue.width <= 14)
        // Exercise the stronger indicator without changing the host OS theme.
        volume.strongFocusCue = true
        compare(cue.height, 3)
        compare(cue.color, Theme.focusRing)
        volume.strongFocusCue = Qt.binding(() => Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast)
        const keyboardVolume = app.player.volume
        keyClick(Qt.Key_Right)
        tryVerify(() => app.player.volume >= keyboardVolume + 0.04)
        hover(pane)
        compare(scene.restPending, false)
        compare(scene.chromeShown, true)
        capture("keyboard-cue-" + data.tag)

        // The wheel may take precedence without changing focus item. Use the
        // same keyboard-focused slider and verify that the cue and pin release.
        hover(volume)
        const beforeWheel = app.player.volume
        mouseWheel(volume, volume.width / 2, volume.height / 2, 0, -120)
        tryVerify(() => app.player.volume <= beforeWheel - 0.015)
        compare(volume.activeFocus, true)
        compare(volume.focusReason, keyboardReason)
        compare(volume.keyboardFocus, false)
        compare(cue.visible, false)
        hover(pane)
        tryCompare(scene, "resting", true, 3200)

        if (app.loopMode !== initialMode) {
            for (let i = 0; i < 3 && app.loopMode !== initialMode; ++i) app.cycleLoop()
        }
        app.setVolume(initialVolume)
        verify(app.setSetting("reducedMotion", true))
        tryCompare(scene, "mayRest", false)
        compare(scene.chromeShown, true)
        compare(scene.restPending, false)
        keyClick(Qt.Key_Escape)
        tryCompare(app, "nowPlayingOpen", false)
    }

    function test_shared_pane() {
        win.width = 960
        win.height = 620
        verify(app.setSetting("reducedMotion", true))
        app.seekTo(2260)
        tryCompare(app, "positionMs", 2260)
        const scene = itemNamed("nowScene")
        const lyrics = itemNamed("nowLyrics")
        const viewport = itemNamed("syncedViewport")
        const field = itemNamed("nowSynesthesia")
        const pane = itemNamed("nowPane")
        tryCompare(lyrics, "activeLineIndex", 2)
        verify(lyrics.width > 350 && itemNamed("nowCover").width >= 270)
        const current = app.queue[app.currentQueueIndex].entryId
        const occurrences = app.queue.map(t => t.entryId)
        const line = itemNamed("lyricLine-2")
        verify(line.height > 48)
        compare(lyrics.lines[2].words[0].timeMs, 2140)
        wait(420)
        const marker = point(line)
        mouseClick(itemNamed("nowTab1"))
        tryCompare(scene, "tab", 1)
        compare(itemNamed("nowPane"), pane)
        const queue = itemNamed("nowInlineQueue")
        verify(queue && !itemNamed("queueDrawer") && !app.queueOpen)
        const rows = itemNamed("queueTracks")
        verify(rows.count === 4)
        compare(app.queue[app.currentQueueIndex].entryId, current)
        capture("cola-contextual")
        mouseClick(itemNamed("queueInlineEdit"))
        tryCompare(queue, "editingQueue", true)
        verify(itemNamed("queueSaveToggle"))
        keyClick(Qt.Key_Escape)
        tryCompare(queue, "editingQueue", false)
        keyClick(Qt.Key_Escape)
        tryCompare(scene, "tab", 0)
        tryCompare(itemNamed("nowTab0"), "activeFocus", true)
        tryCompare(itemNamed("nowLyrics"), "activeLineIndex", 2)
        compare(itemNamed("syncedViewport"), viewport)
        tryCompare(itemNamed("nowLyrics"), "clockActive", false)
        tryVerify(() => Math.abs(point(itemNamed("lyricLine-2")).y - marker.y) < 1)
        compare(itemNamed("nowSynesthesia"), field)
        compare(app.queue.map(t => t.entryId), occurrences)
        compare(app.positionMs, 2260)

        // The collection/command route opens a drawer only outside the scene.
        app.runCommand("queue")
        tryCompare(scene, "tab", 1)
        compare(app.queueOpen, false)
        keyClick(Qt.Key_Escape)
        tryCompare(scene, "tab", 0)
        keyClick(Qt.Key_Escape)
        tryCompare(app, "nowPlayingOpen", false)
        app.runCommand("queue")
        tryCompare(app, "queueOpen", true)
        tryVerify(() => !!itemNamed("queueDrawer"))
        keyClick(Qt.Key_Escape)
        tryCompare(app, "queueOpen", false)
    }

    function test_stable_cover_hover_only() {
        win.width = 1400
        win.height = 926
        const scene = itemNamed("nowScene")
        if (!scene.mayRest) skip("Window/system motion is reduced")
        const cover = itemNamed("nowCover")
        const hit = itemNamed("nowCoverHit")
        const play = itemNamed("nowPlay")
        const lyrics = itemNamed("nowLyrics")
        const slot = itemNamed("nowControlsHit")
        app.seekTo(1280)
        tryCompare(app, "positionMs", 1280)
        tryCompare(scene, "resting", true, 3200)
        tryVerify(() => !scene.chromeAnimating)
        const target = point(hit)
        const fixed = point(slot)
        const highCover = cover.y
        const lyric = point(lyrics)
        for (const p of [Qt.point(lyric.x - 30, lyric.y - 30), lyric, Qt.point(2, 400)]) {
            mouseMove(win.contentItem, p.x, p.y)
            wait(225)
            verify(scene.resting, "right pane or background unexpectedly woke the cover")
            compare(cover.y, highCover)
        }
        capture("cover-hover-resting")
        mouseMove(win.contentItem, target.x, target.y)
        tryCompare(scene, "resting", false)
        tryVerify(() => !scene.chromeAnimating)
        verify(cover.y > highCover, "the active cover does not lower")
        compare(point(hit), target)
        compare(point(slot), fixed)
        compare(point(lyrics), lyric)
        wait(1840)
        verify(scene.chromeShown)
        capture("cover-hover-awake")
        const p = point(play)
        mouseMove(win.contentItem, p.x, p.y)
        wait(1840)
        verify(scene.chromeShown, "hover over control must keep it usable")
        mouseClick(win.contentItem, p.x, p.y)
        tryCompare(app, "playing", true)
        app.pause()
        mouseMove(win.contentItem, lyric.x, lyric.y)
        scene.forceActiveFocus()
        tryCompare(scene, "resting", true, 3000)
        compare(point(hit), target)
    }

    function test_zz_long_queue() {
        verify(app.setSetting("reducedMotion", true))
        const count = 2000
        // Identical track IDs intentionally repeat; each slot is a separate
        // occurrence and the existing queue editor should address only it.
        app.playTracksList(Array.from({length: count}, (_, i) => pair[i % 2]), 0)
        tryCompare(app, "currentQueueIndex", 0)
        tryVerify(() => app.queue.length === count, 10000)
        app.pause()
        const scene = itemNamed("nowScene")
        scene.showQueue(true)
        const inline = itemNamed("nowInlineQueue")
        const list = itemNamed("queueTracks")
        tryCompare(list, "count", count)
        verify(list.contentItem.children.length < 100)
        list.positionViewAtIndex(1860, ListView.Beginning)
        list.forceLayout()
        tryVerify(() => !!list.itemAtIndex(1862), 1800)
        verify(list.contentItem.children.length < 100)
        const destination = app.queue[1862].entryId
        const previous = app.queue[1861].entryId
        verify(destination !== previous)
        inline.editingQueue = true
        list.itemAtIndex(1862).entryControl.forceActiveFocus(Qt.TabFocusReason)
        const up = itemNamed("queueUp-1862")
        verify(up && up.visible && up.enabled)
        mouseClick(up)
        tryVerify(() => app.queue[1861].entryId === destination
                   && app.queue[1862].entryId === previous)
        compare(app.queue.length, count)
        compare(app.currentQueueIndex, 0)
        compare(app.queueOpen, false)
    }
}
