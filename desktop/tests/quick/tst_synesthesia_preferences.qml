pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

// Exercise Main's actual transport shortcut, not just an isolated radio card.
FolderCase {
    name: "SynesthesiaPreferences"
    readonly property var app: win.store
    Component { id: neutral; Item {} }

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.saveSettings(Object.assign({}, app.settings, {
            downloadArtistInformation: false, downloadLyricsOnline: false,
            autoCheckUpdates: false, reducedMotion: true, bloomStyle: "bokeh"
        })))
        win.width = 1080
        win.height = 710
        win.requestActivate()
        const folder = fixture.createHighlightsFixture()
        verify(app.addFolder(folder))
        tryVerify(() => app.scanJob?.state === "done" && app.trackCount === 2, 10000)
        const tracks = app.albumTracks(app.albums[0].albumKey)
        app.playTracksList(tracks, 0)
        tryCompare(app, "currentId", tracks[0].id)
        app.pause()
        tryCompare(app, "playing", false)
    }

    function test_space_is_local_only_while_focused() {
        const trackId = app.currentId
        app.openSettings()
        tryVerify(() => !!itemNamed("bloomStyle-bokeh"))
        waitForPolish(win)
        const first = itemNamed("bloomStyle-bokeh")
        const scroll = itemNamed("settingsContent")
        scroll.contentY = Math.max(0, first.mapToItem(scroll.contentItem, 0, 0).y - 135)
        waitForPolish(win)
        compare(first.Accessible.name, "Sinestesia")
        verify(first.Accessible.checked)
        first.forceActiveFocus(Qt.TabFocusReason)
        for (const id of ["lava", "rorschach"]) {
            const option = itemNamed("bloomStyle-" + id)
            keyClick(Qt.Key_Tab)
            tryCompare(option, "activeFocus", true)
            keyClick(Qt.Key_Space)
            tryVerify(() => option.Accessible.checked && app.settings.bloomStyle === id)
            compare(app.currentId, trackId)
            compare(app.playing, false)
        }
        capture("synesthesia-settings")
        app.toggleSettings()
        core.refreshAll()
        compare(app.settings.bloomStyle, "rorschach")
        const other = createTemporaryObject(neutral, win.contentItem)
        other.forceActiveFocus()
        tryCompare(win, "activeFocusItem", other)
        keyClick(Qt.Key_Space)
        tryCompare(app, "playing", true)
        keyClick(Qt.Key_Space)
        tryCompare(app, "playing", false)
        compare(app.currentId, trackId)
    }
}
