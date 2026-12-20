import QtQuick
import Ciacco.Desktop

FolderCase {
    name: "LyricsAlignmentJourney"

    function openAlignmentAction(actionId) {
        tryVerify(() => itemNamed("lyricsAssistantTrigger") !== null, 1500)
        const trigger = itemNamed("lyricsAssistantTrigger")
        verify(trigger.visible && trigger.enabled)
        mouseClick(trigger)
        const assistantPanel = findChild(win, "lyricsAssistantPanel")
        tryCompare(assistantPanel, "opened", true)
        tryVerify(() => !!findChild(assistantPanel.contentItem,
                                    "lyricsAssistantAction-" + actionId))
        const action = findChild(assistantPanel.contentItem,
                                 "lyricsAssistantAction-" + actionId)
        tryCompare(action, "visible", true)
        verify(action.enabled)
        capture("lyrics-menu")
        mouseClick(action)
        return assistantPanel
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
        win.requestActivate()
        tryCompare(win, "active", true)

        // Generation is a proposal from audio, never an automatic model
        // installation. On unsupported hosts there must be an explanation
        // instead of a dead activation target.
        const supportsGeneration = Qt.platform.os === "windows"
        tryVerify(() => store.localAlignStatus.supported === supportsGeneration)
        if (supportsGeneration) {
            verify(!store.localAlignReady, "The temporary profile must not depend on installed lyric models")
            tryVerify(() => itemNamed("nowGenerationAction")?.text === "Descargar modelo de voz")
            const panel = openAlignmentAction("generate")
            verify(!store.localAlignPreparing)
            compare(store.lyricsAlignmentState, "idle")
            tryVerify(() => !!findChild(panel.contentItem, "lyricsAssistantAction-download-model"))
            keyClick(Qt.Key_Escape)
            tryCompare(panel, "opened", false)
        } else {
            tryVerify(() => itemNamed("nowGenerationHint")?.text.includes("solo en Windows"))
            verify(!itemNamed("nowGenerationAction"))
            verify(!store.localAlignPreparing)
            compare(store.lyricsAlignmentState, "idle")
        }

        // The native backend also rejects a direct request without an engine.
        store.requestAlignment(false, true, false)
        tryCompare(store, "lyricsAlignmentState", "failed")
        if (supportsGeneration) {
            verify(store.lyricsAlignmentError.includes("Prepara el motor")
                   || store.lyricsAlignmentError.includes("Prepara el modelo"), store.lyricsAlignmentError)
        } else {
            verify(store.lyricsAlignmentError.includes("Windows"), store.lyricsAlignmentError)
        }
        capture("lyrics-needs-reference")
        mouseClick(itemNamed("lyricsAssistantTrigger"))
        tryVerify(() => withText(store.lyricsAlignmentStatus) !== null, 1500)
        keyClick(Qt.Key_Escape)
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
        const assistant = itemNamed("nowLyricsAssistant")
        tryCompare(assistant, "successVisible", true)
        tryCompare(itemNamed("lyricsAssistantTrigger"), "text", "Letra sincronizada")
        capture("lyrics-word-timed")
    }
}
