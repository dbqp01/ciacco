pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "AmbientVolumeControls"

    function verifyLocked(level, saved) {
        const app = win.store
        fuzzyCompare(app.player.volume, level, 0.0001)
        fuzzyCompare(app.settings.volume, saved, 0.0001)
        fuzzyCompare(app.settings.ambientVolume, level, 0.0001)
    }

    function expectVolumeControl(name, muteName) {
        tryVerify(() => !!itemNamed(name) && !!itemNamed(muteName))
        const slider = itemNamed(name)
        const mute = itemNamed(muteName)
        mouseWheel(slider, slider.width / 2, slider.height / 2, 0, 120)
        verifyLocked(0.17, 0.64)
        mouseClick(slider, slider.width - 2, slider.height / 2)
        mouseClick(mute)
        verifyLocked(0.17, 0.64)
        verify(!slider.enabled && !mute.enabled)
        verify(slider.Accessible.description.includes("Ajustes")
            && slider.Accessible.description.includes("Reproducción"))
    }

    function test_ambient_level_is_edited_only_in_settings() {
        const app = win.store
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("internetEnabled", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        app.playTrack(app.tracks[0])
        tryCompare(app, "currentId", app.tracks[0].id)
        app.pause()
        tryCompare(app, "paused", true)

        const original = [app.settings.ambientMode, app.settings.ambientVolume, app.settings.volume]
        try {
            verify(app.setAmbientMode(false))
            app.setVolume(0.64)
            verify(app.setAmbientVolume(0.17))
            verify(app.setAmbientMode(true))
            tryVerify(() => app.settings.ambientMode === true
                         && Math.abs(app.player.volume - 0.17) < 0.0001, 3500,
                      "Wait for the bridge to apply the configured Ambient level")
            verifyLocked(0.17, 0.64)
            const play = itemNamed("dock-play")
            verify(play?.enabled)
            mouseClick(play)
            tryCompare(app, "playing", true)
            mouseClick(play)
            tryCompare(app, "paused", true)
            expectVolumeControl("dock-volume", "dock-mute")
            keyClick(Qt.Key_M)
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            verifyLocked(0.17, 0.64)

            app.openNowPlaying()
            tryCompare(app, "nowPlayingOpen", true)
            expectVolumeControl("nowVolume", "nowMute")
            verify(app.setAmbientMode(false))
            tryCompare(itemNamed("nowVolume"), "enabled", true)
            tryVerify(() => Math.abs(app.player.volume - 0.64) < 0.0001, 3500,
                      "The normal volume is restored when Ambient ends")
            mouseClick(itemNamed("nowMute"))
            fuzzyCompare(app.player.volume, 0, 0.0001)
            mouseClick(itemNamed("nowMute"))
            fuzzyCompare(app.player.volume, 0.64, 0.0001)
            keyClick(Qt.Key_Escape)
            tryCompare(app, "nowPlayingOpen", false)
            const dock = itemNamed("dock-volume")
            verify(dock && dock.enabled)
            mouseWheel(dock, dock.width / 2, dock.height / 2, 0, 120)
            fuzzyCompare(app.player.volume, 0.69, 0.0001)
            fuzzyCompare(app.settings.ambientVolume, 0.17, 0.0001)
        } finally {
            app.setAmbientMode(false)
            app.setVolume(original[2])
            app.setAmbientVolume(original[1])
            app.setAmbientMode(original[0] === true)
        }
    }
}
