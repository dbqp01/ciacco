pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

FolderCase {
    name: "LyricsStudioJourney"

    function openEditor() {
        tryVerify(() => itemNamed("lyricsStudio") === null)
        tryVerify(() => itemNamed("lyricsAssistantTrigger") !== null)
        mouseClick(itemNamed("lyricsAssistantTrigger"))
        const assistantPanel = findChild(win, "lyricsAssistantPanel")
        tryCompare(assistantPanel, "opened", true)
        tryVerify(() => !!findChild(assistantPanel.contentItem, "lyricsAssistantAction-studio"))
        const edit = findChild(assistantPanel.contentItem, "lyricsAssistantAction-studio")
        verify(edit.enabled)
        tryCompare(edit, "visible", true)
        const repair = findChild(assistantPanel.contentItem, "lyricsAssistantAction-repair")
        if (win.store.localAlignStatus.supported === false) verify(!repair)
        else {
            verify(repair && (repair.y >= edit.y + edit.height || edit.y >= repair.y + repair.height),
                   "Repair and Edit must not overlap on open")
            const label = findChild(repair, "lyricsAssistantActionLabel")
            compare(label.text, "Corregir tiempos")
            verify(!label.truncated, "Automatic repair label must fit")
            verify(repair.Accessible.description.includes("sin cambiar la letra"))
        }
        // Exercise this action without making a misdirected click capable
        // of starting alignment. Mouse/keyboard targets use a separate stub.
        edit.clicked()
        assistantPanel.close()
        tryVerify(() => itemNamed("lyricsStudio") !== null)
        const panel = itemNamed("lyricsStudio")
        tryCompare(panel, "activeFocus", true)
        tryVerify(() => panel.line !== null)
        verify(waitForRendering(panel))
        // The fixture opts out of sidecars: exercise only its private DB.
        compare(panel.saveSidecar, false)
        return panel
    }

    function test_edited_words_survive_save_reopen_and_escape() {
        const store = win.store
        verify(store.isReady, store.bootError)
        store.finishOnboarding()
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(store.setSetting("downloadLyricsOnline", false))
        verify(store.setSetting("saveLyricsToLrc", false))
        Theme.motion = false
        verify(store.addFolder(musicFolder))
        tryCompare(store, "trackCount", 1, 10000)
        store.playTrack(store.tracks[0])
        tryCompare(store, "currentId", store.tracks[0].id)
        store.pause()
        store.openNowPlaying()
        tryCompare(store, "lyricsLoading", false)
        verify(store.saveLyrics("[00:00.10]<00:00.10>Primer <00:00.70>acorde\n[00:02.00]Cierre", false))
        store.ensureLyrics(false)
        tryCompare(store, "lyricsLoading", false)
        compare(store.lyricLines.length, 2)

        const panel = openEditor()
        compare(panel.selectedWord, 0)
        const field = itemNamed("studioText")
        compare(field.text, "Primer")
        mouseClick(field)
        tryCompare(field, "activeFocus", true)
        keyClick(Qt.Key_A, Qt.ControlModifier)
        for (const ch of "Nuevo") keyClick(ch)
        compare(panel.line.text, "Nuevo acorde")
        compare(store.lyricLines[0].text, "Primer acorde")
        compare(itemNamed("studioNudge10"), null)
        mouseClick(itemNamed("studioAdvanced"))
        tryVerify(() => itemNamed("studioNudge10") !== null)
        mouseClick(itemNamed("studioNudge10"))
        compare(panel.selectedTime, 110)
        compare(panel.buildLrc(), "[00:00.11]<00:00.11>Nuevo <00:00.70>acorde\n[00:02.00]Cierre")
        capture("studio-edited")
        const revision = store.lyricsRevision
        mouseClick(itemNamed("studioSave"))
        tryCompare(store, "studioOpen", false)
        tryVerify(() => store.lyricsRevision > revision && !store.lyricsLoading)
        compare(store.lyricLines[0].text, "Nuevo acorde")
        compare(store.lyricLines[0].timeMs, 110)
        compare(store.lyricLines[0].words.length, 2)
        verify(store.lyricLines[0].words[0].endInferred)
        compare(store.lyricLines[0].words[0].endMs, 700)
        compare(store.lyricLines[0].words[1].timeMs, 700)
        verify(store.lyricLines[0].words[1].endMs == null)
        compare(store.lyricLines[1].timeMs, 2000)

        const reopened = openEditor()
        compare(reopened.marker.text, "Nuevo")
        compare(reopened.selectedTime, 110)
        verify(!reopened.dirty)
        mouseClick(itemNamed("studioText"))
        keyClick(Qt.Key_Space)
        verify(store.typing && reopened.dirty)
        keyClick(Qt.Key_Escape)
        const confirm = findChild(win, "studioConfirmDiscard")
        tryCompare(confirm, "opened", true)
        verify(store.studioOpen && store.nowPlayingOpen)
        mouseClick(findChild(win, "studioCancel"))
        tryCompare(confirm, "opened", false)
        verify(store.studioOpen && reopened.dirty)
        keyClick(Qt.Key_Escape)
        tryCompare(confirm, "opened", true)
        mouseClick(findChild(win, "studioDiscard"))
        tryCompare(store, "studioOpen", false)
        verify(!store.typing && store.nowPlayingOpen)
        compare(store.lyricLines[0].text, "Nuevo acorde")
        // The global Escape still closes the underlying view after Studio.
        keyClick(Qt.Key_Escape)
        tryCompare(store, "nowPlayingOpen", false)
    }

    // A second small in-memory store exercises two tracks and out-of-order
    // revisions without sharing the folder runner's real playback timeline.
    QtObject {
        id: fake
        property var settings: ({ saveLyricsToLrc: false })
        property var currentTrack: ({ id: 10, title: "Uno" })
        property int lyricsTrackId: 10
        property int lyricsRevision: 1
        property bool studioOpen: false
        property bool playing: false
        property bool typing: false
        property int positionMs: 1200
        property int durationMs: 6500
        property bool lyricsLoading: false
        property bool lyricsAligning: false
        property string lyricsError: ""
        property string lyricsAlignmentState: "idle"
        property string lyricsAlignmentStatus: ""
        readonly property var first: ({
            hasWordTiming: true,
            lines: [{ text: "Sol y mar", timeMs: 1000, words: [
                        { text: "Sol", timeMs: 1000 }, { text: "y", timeMs: 1400 }, { text: "mar", timeMs: 1600 }
                    ] }, { text: "Final", timeMs: 2500, words: [] }]
        })
        property var stagedLyricVersion: null
        property var lyricsData: first
        readonly property var lyricLines: lyricsData.lines
        property int saves: 0
        function formatTime(ms) { return "0:06" }
        function seekTo(ms) { positionMs = ms }
        function saveLyrics(lrc, sidecar) { ++saves; return false }
    }
    Component { id: editor; LyricsStudio { store: fake; anchors.fill: parent } }

    function test_end_keeps_gap_and_is_bounded_by_next_word() {
        fake.currentTrack = {id: 10, title: "Uno"}
        fake.lyricsTrackId = 10
        fake.lyricsData = fake.first
        fake.positionMs = 1200
        ++fake.lyricsRevision
        const panel = createTemporaryObject(editor, win.contentItem, {z: 500})
        verify(panel)
        fake.studioOpen = true
        tryCompare(panel, "selectedTime", 1000)
        panel.moveEnd(1280)
        compare(panel.marker.endMs, 1280)
        compare(panel.words[1].timeMs, 1400)
        verify(panel.buildLrc().includes("Sol<00:01.28> <00:01.40>y"))
        panel.moveEnd(1500)
        compare(panel.marker.endMs, 1400)
        fake.studioOpen = false
    }

    function test_segments_preserve_whitespace_boundaries_and_precision() {
        const old = fake.lyricsData
        fake.lyricsData = { lines: [
            {timeMs: 999, text: "Mi canción", words: [
                {timeMs: 1000, endMs: 1289, text: "Mi"},
                {timeMs: 1400, endMs: 1672, text: "can"},
                {timeMs: 1672, endMs: 2499, text: "ción"}]},
            {timeMs: 3712, text: "Solo línea", words: [
                {timeMs: 3712, text: "Solo", synthetic: true},
                {timeMs: 3800, text: "línea", synthetic: true}]}
        ] }
        const panel = createTemporaryObject(editor, win.contentItem, { z: 500 })
        verify(panel)
        fake.studioOpen = true
        tryCompare(panel, "selectedTime", 1000)
        const original = "[00:00.999]<00:01.00>Mi<00:01.289> <00:01.40>can<00:01.672><00:01.672>ción<00:02.499>\n[00:03.712]Solo línea"
        compare(panel.buildLrc(), original)
        panel.editText("Tu")
        compare(panel.line.text, "Tu canción")
        compare(panel.buildLrc(), original.replace("Mi", "Tu"))
        panel.editText("Mi")
        verify(!panel.dirty)
        panel.nudge(10)
        panel.nudge(-10)
        compare(panel.buildLrc(), original)
        verify(!panel.dirty)
        panel.selectedWord = 2
        panel.nudge(10)
        compare(panel.words[1].endMs, 1672) // Editing a start does not fill the new gap.
        compare(panel.words[2].endMs, 2499)
        panel.nudge(-10)
        compare(panel.buildLrc(), original)
        panel.selectedWord = 1
        panel.removeWord()
        compare(panel.line.text, "Mi ción")
        panel.shiftFollowing(-100)
        compare(panel.words[0].endMs, 1189)
        fake.studioOpen = false
        fake.lyricsData = old
    }

    function test_drag_clamps_and_track_change_keeps_drafts_separate() {
        const panel = createTemporaryObject(editor, win.contentItem, { z: 500 })
        verify(panel)
        fake.studioOpen = true
        tryCompare(panel, "selectedTime", 1000)
        const grip = findChild(panel, "studioMarker1")
        verify(grip)
        verify(waitForRendering(panel))
        mouseDrag(grip, 7, 30, 180, 0)
        compare(panel.selectedWord, 1)
        compare(panel.selectedTime, 1570)
        verify(panel.dirty && !panel.dragging)
        panel.moveMarker(0)
        compare(panel.selectedTime, 1030)
        fake.positionMs = 1480
        panel.markNow()
        compare(panel.selectedWord, 2)
        compare(panel.words[1].timeMs, 1480)
        compare(fake.lyricLines[0].words[1].timeMs, 1400)
        panel.save()
        compare(fake.saves, 1)
        verify(panel.dirty && fake.studioOpen)
        fake.currentTrack = { id: 11, title: "Dos" }
        panel.save()
        compare(fake.saves, 1)
        fake.lyricsTrackId = 11
        fake.lyricsData = { lines: [{ text: "Una vez", timeMs: 2000, words: [] }] }
        ++fake.lyricsRevision
        tryCompare(panel, "selectedTime", 2000)
        compare(panel.selectedWord, -1)
        verify(!panel.dirty)
        panel.splitWords()
        compare(panel.words.length, 2)
        compare(panel.words[1].timeMs, 4000)
        panel.removeWord()
        compare(panel.line.text, "vez")
        compare(panel.line.timeMs, 4000)

        fake.currentTrack = { id: 10, title: "Uno" }
        fake.lyricsTrackId = 10
        fake.lyricsData = fake.first
        ++fake.lyricsRevision
        tryCompare(panel, "selectedWord", 2)
        compare(panel.words[1].timeMs, 1480)
        verify(panel.dirty && panel.editable)
        fake.lyricsData = { lines: [{ text: "Versión distinta", timeMs: 1200, words: [] }] }
        ++fake.lyricsRevision
        tryCompare(panel, "stale", true)
        panel.save()
        compare(fake.saves, 1)
        fake.studioOpen = false
    }
}
