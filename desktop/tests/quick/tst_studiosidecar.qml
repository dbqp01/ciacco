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
        Theme.motion = false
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
        // Exercise save from the settled dialog, not from its translated entrance.
        tryCompare(editor, "arrival", 1)
        verify(editor.saveSidecar)
        compare(itemNamed("studioNudge10"), null)
        mouseClick(itemNamed("studioAdvanced"))
        tryVerify(() => itemNamed("studioNudge10") !== null)
        const nudge = itemNamed("studioNudge10")
        let viewport = nudge.parent
        while (viewport && viewport.contentY === undefined) viewport = viewport.parent
        verify(!!viewport)
        tryVerify(() => nudge.mapToItem(viewport, 0, nudge.height).y <= viewport.height + 1)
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

        const version = {title: "Primera pista", artist: "QA", album: "Disco QA", durationMs: 4000,
                         lrc: "[00:00.50]Otra versión",
                         lyrics: {isSynced: true, text: "Otra versión", lines: [{timeMs: 500, text: "Otra versión", words: []}]}}
        store.lyricComparisonVersions = [version]
        store.lyricComparisonOpen = true
        tryVerify(() => !!itemNamed("lyricsVersionPicker"))
        capture("studio-compare-versions")
        const toStudio = findChild(win, "lyricsVersionToStudio")
        verify(toStudio && toStudio.enabled)
        mouseClick(toStudio)
        tryCompare(store, "studioOpen", true)
        tryVerify(() => editor.dirty && editor.line?.text === "Otra versión")
        tryCompare(editor, "arrival", 1)
        const listen = itemNamed("studioPreviewLine")
        verify(listen && listen.enabled)
        mouseClick(listen)
        tryCompare(store, "playing", true)
        tryCompare(store, "playing", false, 4500)
        verify(editor.dirty)
        const copy = musicFolder.toString().replace(/\/$/, "") + "/export-copy.lrc"
        verify(store.exportLyricsCopy(copy, editor.buildLrc()))
        verify(!store.exportLyricsCopy(copy, editor.buildLrc()))
        compare(fixture.studioFixtureSidecarHex(false), asciiHex(output))
        compare(fixture.studioFixtureSidecarHex(true), asciiHex(original))

        store.studioOpen = false
        tryCompare(editor, "arrival", 0)
        store.lyricComparisonTrackId = store.currentId
        store.lyricComparisonVersions = [version]
        store.lyricComparisonOpen = true
        const use = findChild(win, "lyricsUseVersion")
        tryVerify(() => use && use.visible && use.enabled)
        mouseClick(use)
        const confirm = findChild(win, "confirmUseLyric")
        tryCompare(confirm, "opened", true)
        confirm.accept()
        tryCompare(store, "lyricComparisonOpen", false)
        tryVerify(() => !store.lyricsLoading && store.lyricsData.text === "Otra versión")
        compare(store.studioOpen, false)
        compare(fixture.studioFixtureSidecarHex(false), asciiHex(output))
        compare(fixture.studioFixtureSidecarHex(true), asciiHex(original))
    }
}
