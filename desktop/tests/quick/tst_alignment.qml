import QtQuick
import Ciacco.Desktop

FolderCase {
    name: "LyricsAlignmentJourney"

    function clickAlignment() {
        tryVerify(() => itemNamed("lyricsMenuTrigger") !== null, 1500)
        const trigger = itemNamed("lyricsMenuTrigger")
        verify(trigger.visible && trigger.enabled)
        mouseClick(trigger)
        const action = findChild(win, "alignCurrentLyrics")
        verify(action !== null)
        tryCompare(action, "visible", true)
        verify(action.enabled)
        capture("lyrics-menu")
        mouseClick(action)
    }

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

        // A true click races no network or model: Lite rejects an empty reference.
        clickAlignment()
        tryCompare(store, "lyricsAlignmentState", "failed")
        verify(store.lyricsAlignmentError.includes("Lite necesita"))
        capture("lyrics-needs-reference")
        tryVerify(() => withText(store.lyricsAlignmentStatus) !== null, 1500)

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
        tryVerify(() => withText(store.lyricsAlignmentStatus) !== null, 1500)
    }
}
