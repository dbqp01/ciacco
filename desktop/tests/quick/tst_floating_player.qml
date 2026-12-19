pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "FloatingPlayerJourney"

    function mini() {
        return findChild(win, "floatingPlayerSlot").item
    }

    function control(name) {
        return findChild(mini().contentItem, name)
    }

    function captureMini(name) {
        if (captureDir.length === 0) return
        wait(60)
        verify(shell.captureWindow(mini(), captureDir + "/" + name + ".png"))
    }

    function test_open_without_music_then_follow_queue_and_restore_app() {
        const app = win.store
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("saveLyricsToLrc", false))
        verify(app.setSetting("reducedMotion", true))
        shell.attachWindow(win)
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        compare(mini(), null)

        app.openSettings(2)
        tryVerify(() => !!itemNamed("settingsFloatingPlayer"))
        const pref = itemNamed("settingsFloatingPlayer")
        const pages = itemNamed("settingsContent")
        pages.contentY = Math.round(pref.mapToItem(pages.contentItem, 0, 0).y - pages.height / 2)
        waitForPolish(win)
        mouseClick(pref)
        tryVerify(() => mini() && mini().visible, 2000, "Settings toggle should open the floating window")
        const floating = mini()
        floating.width = floating.minimumWidth
        compare(control("floatingTrackTitle").text, "Nada en reproducción")
        verify(waitForRendering(control("floatingLyricsToggle")), "mini must finish painting before clicking its controls")
        verify(fixture.clickFloatingControl(control("floatingLyricsToggle")))
        tryCompare(control("floatingLyricLine"), "visible", true)
        compare(control("floatingLyricLine").text, "Reproduce una canción para ver su letra.")
        verify(!control("floatingTime").visible)

        app.toggleSettings()
        const folder = fixture.createLongTitleFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        const album = app.albumTracks(app.albums[0].albumKey)
        app.playTracksList(album, 0)
        tryCompare(app, "currentQueueIndex", 0)
        app.pause()
        tryCompare(app, "paused", true)
        tryCompare(app, "lyricsLoading", false)
        tryCompare(control("floatingTime"), "visible", true, 1500)
        compare(control("floatingLyricLine").text, "Sin letra sincronizada.")
        const title = control("floatingTrackTitle")
        compare(title.text, album[0].title)
        tryVerify(() => title.truncated, 2000, "Only the long track title should elide at minimum width")
        const clock = control("floatingTime")
        // Deliberately give the clock wider metrics than a proportional
        // fallback font, as on a system with a fixed-pitch clock font.
        clock.font.letterSpacing = 2
        tryVerify(() => !clock.truncated, 2000, "Elapsed and total time must fit at the minimum width")
        verify(!control("floatingLyricLine").truncated, "The no-lyrics message should fit")
        captureMini("flotante-sin-letra")

        tryCompare(app, "lyricsTrackId", album[0].id)
        verify(app.saveLyrics("[00:00.10]Primer verso de la toma\n[00:02.00]Cierre", false))
        app.ensureLyrics(false)
        tryCompare(app, "hasSyncedLyrics", true)
        app.seekTo(900)
        tryCompare(control("floatingLyricLine"), "text", "Primer verso de la toma")
        verify(control("floatingTime").visible)
        const queue = app.queue.map(row => row.entryId).join(",")
        app.playQueueIndex(1)
        tryCompare(app, "currentQueueIndex", 1)
        app.pause()
        tryCompare(app, "lyricsLoading", false)
        tryCompare(control("floatingTrackTitle"), "text", album[1].title)
        tryCompare(control("floatingLyricLine"), "text", "Sin letra sincronizada.")
        verify(control("floatingTime").visible)
        verify(fixture.clickFloatingControl(control("floatingLyricsToggle")))
        tryCompare(control("floatingLyricLine"), "visible", false)
        verify(control("floatingTime").visible)

        // Offscreen has no OS tray; this exercises the native fallback
        // (minimize) and explicit restore of the already attached Main.
        shell.hideToTray()
        tryVerify(() => !win.visible || win.visibility === Window.Minimized, 2000, "Main should minimize")
        verify(fixture.clickFloatingControl(control("floatingExpand")), "Click the floating restore control")
        tryVerify(() => win.visible && win.visibility !== Window.Minimized, 2000, "Floating restore should show Main")
        tryCompare(shell, "windowVisible", true)
        compare(app.queue.map(row => row.entryId).join(","), queue)
        compare(app.currentQueueIndex, 1)

        verify(fixture.clickFloatingControl(control("floatingClose")))
        tryCompare(floating, "visible", false)
        verify(!app.settings.floatingPlayerEnabled)
        mouseClick(itemNamed("dockTitle"))
        tryVerify(() => !!itemNamed("nowFloat"))
        mouseClick(itemNamed("nowFloat"))
        tryCompare(floating, "visible", true)
        compare(mini(), floating)
        compare(app.queue.map(row => row.entryId).join(","), queue)
        verify(fixture.clickFloatingControl(control("floatingClose")))
        tryCompare(floating, "visible", false)
    }
}
