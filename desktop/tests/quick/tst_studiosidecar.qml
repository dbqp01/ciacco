import QtQuick
import Ciacco.Desktop

FolderCase {
    name: "StudioSidecarJourney"

    function asciiHex(value) {
        let hex = ""
        for (let i = 0; i < value.length; ++i)
            hex += value.charCodeAt(i).toString(16).padStart(2, "0")
        return hex
    }

    function test_studio_save_preserves_existing_sidecar_bytes() {
        const store = win.store
        verify(store.isReady, store.bootError)
        store.finishOnboarding()
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(store.setSetting("reducedMotion", true))
        verify(store.setSetting("downloadLyricsOnline", false))
        verify(store.setSetting("saveLyricsToLrc", true))
        verify(store.addFolder(musicFolder))
        tryCompare(store, "trackCount", 1, 10000)
        store.playTrack(store.tracks[0])
        tryCompare(store, "currentId", store.tracks[0].id)
        store.pause()
        store.openNowPlaying()
        tryCompare(store, "lyricsLoading", false)

        const original = "[00:00.10]<00:00.10>Primer <00:00.70>acorde\r\n[00:02.00]Cierre"
        verify(store.saveLyrics(original, true))
        compare(fixture.studioFixtureSidecarHex(false), asciiHex(original))
        compare(fixture.studioFixtureSidecarHex(true), "")
        store.ensureLyrics(false)
        tryCompare(store, "lyricsLoading", false)
        compare(store.lyricLines[0].words[0].timeMs, 100)

        // Menu hit targets have their own inert regression test. No possible
        // mouse misclick in this journey can start the local alignment model.
        store.studioOpen = true
        tryVerify(() => itemNamed("lyricsStudio") !== null)
        const editor = itemNamed("lyricsStudio")
        tryCompare(editor, "activeFocus", true)
        tryVerify(() => editor.line !== null)
        verify(editor.saveSidecar)
        const nudge = itemNamed("studioNudge10")
        tryVerify(() => nudge && nudge.enabled && nudge.width > 0)
        waitForPolish(win)
        mouseClick(nudge)
        compare(editor.selectedTime, 110)
        const output = editor.buildLrc()
        const revision = store.lyricsRevision
        capture("studio-sidecar-before-save")
        mouseClick(itemNamed("studioSave"))
        tryCompare(store, "studioOpen", false)
        tryVerify(() => store.lyricsRevision > revision && !store.lyricsLoading)
        compare(store.lyricLines[0].words[0].timeMs, 110)
        compare(fixture.studioFixtureSidecarHex(false), asciiHex(output))
        compare(fixture.studioFixtureSidecarHex(true), asciiHex(original))
    }
}
