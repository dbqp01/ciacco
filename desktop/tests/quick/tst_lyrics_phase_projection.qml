import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "LyricsPhaseProjection"
    readonly property var app: win.store

    function test_scopes_sequences_and_completion() {
        verify(app.isReady, app.bootError)
        app.setLyricsAlignment(7, 51, "running", "")
        app.setLyricsAlignment(8, 52, "running", "")
        verify(app.setLyricsAlignmentPhase(7, 51, 1, "preparingAudio"))
        compare(app.lyricsAlignments[7].phase, "preparingAudio")
        verify(!app.setLyricsAlignmentPhase(7, 52, 3, "aligning"))
        verify(!app.setLyricsAlignmentPhase(8, 51, 3, "aligning"))
        verify(!app.setLyricsAlignmentPhase(7, 51, 1, "finalizing"))
        verify(!app.setLyricsAlignmentPhase(7, 51, 0, "aligning"))
        verify(!app.setLyricsAlignmentPhase(7, 51, 2.5, "aligning"))
        compare(app.lyricsAlignments[8].phaseSequence, 0)
        verify(app.setLyricsAlignmentPhase(7, 51, 3, "futurePhase"))
        compare(app.lyricsAlignments[7].phase, "")
        compare(app.lyricsAlignments[7].phaseSequence, 3)
        verify(!app.setLyricsAlignmentPhase(7, 51, 2, "aligning"))
        if (typeof core.lyricsAlignmentPhase === "function") {
            core.lyricsAlignmentPhase(51, 7, 4, "finalizing")
            tryVerify(() => app.lyricsAlignments[7].phase === "finalizing")
        }
        app.setLyricsAlignment(7, 51, "succeeded", "")
        verify(!app.setLyricsAlignmentPhase(7, 51, 5, "aligning"))
        compare(app.lyricsAlignments[7].state, "succeeded")
        app.setLyricsAlignment(7, 65, "running", "")
        verify(!app.setLyricsAlignmentPhase(7, 51, 14, "finalizing"))
        verify(app.setLyricsAlignmentPhase(7, 65, 1, "aligning"))
    }
}
