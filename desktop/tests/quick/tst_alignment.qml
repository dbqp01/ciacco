import QtQuick
import Ciacco.Desktop

FolderCase {
    name: "LyricsAlignmentJourney"

    function test_no_reference_and_word_timed_reference() {
        const store = win.store
        verify(store.isReady, store.bootError)
        store.finishOnboarding()
        Theme.motion = false
        verify(store.setSetting("downloadLyricsOnline", false))
        verify(store.setSetting("localSyncPlan", "lite"))
        verify(store.addFolder(musicFolder))
        tryCompare(store, "trackCount", 1, 10000)
        store.playTrack(store.tracks[0])
        tryCompare(store, "currentId", store.tracks[0].id)
        store.openNowPlaying()
        tryCompare(store, "lyricsLoading", false)
        compare(store.lyricLines.length, 0)

        // The assistant does not advertise an impossible action, but the
        // actual backend contract still rejects an unsupported empty request.
        const assistant = itemNamed("nowLyricsAssistant")
        verify(assistant)
        mouseClick(itemNamed("lyricsAssistantTrigger"))
        const panel = findChild(assistant, "lyricsAssistantPanel")
        tryCompare(panel, "opened", true)
        compare(assistant.offeredActions.map(action => action.id), ["search"])
        panel.close()
        store.requestAlignment(false, false)
        tryCompare(store, "lyricsAlignmentState", "failed")
        verify(store.lyricsAlignmentError.includes("Lite necesita"))
        tryCompare(itemNamed("lyricsAssistantTrigger"), "text", "Revisar letra")
        mouseClick(itemNamed("lyricsAssistantTrigger"))
        tryCompare(assistant, "detailsExpanded", true)
        tryCompare(findChild(assistant, "lyricsAssistantDetails"), "text", store.lyricsAlignmentStatus)
        capture("lyrics-needs-reference")
        keyClick(Qt.Key_Escape)
        tryCompare(assistant, "detailsExpanded", false)
        verify(store.nowPlayingOpen)

        // A response without a matching job must not replace the visible error
        // or install bogus lyric data after the real request has completed.
        core.lyricsResponse(store.currentLyricsAlignment.requestId, store.currentId,
                            "align", { text: "stale response" }, "")
        compare(store.lyricsAlignmentState, "failed")
        verify(store.lyricsData.text !== "stale response")

        // A stored word-timed fixture reuses the legacy ready-reference behavior.
        // This deliberately does not download or execute any alignment models.
        const lrc = "[00:00.10]<00:00.10>Primer <00:00.70>acorde"
        verify(store.saveLyrics(lrc, false))
        store.requestLyrics()
        tryCompare(store, "lyricsLoading", false)
        compare(store.lyricLines[0].words.length, 2)
        // The word-timed menu offers actual repair, not a redundant re-align.
        // Exercise the ready-reference path directly instead of invoking repair.
        store.requestAlignment()
        tryCompare(store, "lyricsAlignmentState", "succeeded")
        compare(store.lyricLines[0].words[1].timeMs, 700)
        capture("lyrics-word-timed")
        tryCompare(itemNamed("lyricsAssistantTrigger"), "text", "Letra sincronizada")
    }
}
