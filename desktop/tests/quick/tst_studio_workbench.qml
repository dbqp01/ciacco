import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "StudioWorkbenchContinuity"

    QtObject {
        id: fake
        property var settings: ({ saveLyricsToLrc: false })
        property var currentTrack: ({ id: 10, title: "Prueba" })
        property int lyricsTrackId: 10
        property int lyricsRevision: 1
        property bool studioOpen: false
        property bool playing: false
        property bool typing: false
        property int positionMs: 1000
        property int durationMs: 6500
        property bool lyricsLoading: false
        property bool lyricsAligning: false
        property string lyricsError: ""
        property string lyricsAlignmentState: "idle"
        property string lyricsAlignmentStatus: ""
        property var stagedLyricVersion: null
        property var lyricsData: ({ hasWordTiming: true, lines: [
            { text: "Sol mar", timeMs: 1000, words: [
                { text: "Sol", timeMs: 1000 }, { text: "mar", timeMs: 1010 }
            ] }, { text: "Final", timeMs: 2500, words: [] }
        ] })
        readonly property var lyricLines: lyricsData.lines
        function formatTime(ms) { return "0:06" }
        function seekTo(ms) { positionMs = ms }
        function saveLyrics(lrc, sidecar) { return false }
    }
    Component { id: editor; LyricsStudio { store: fake; anchors.fill: parent } }

    function test_close_markers_are_keyboard_selectable() {
        win.requestActivate()
        tryCompare(win, "active", true)
        const panel = createTemporaryObject(editor, win.contentItem, {z: 500})
        verify(panel)
        fake.studioOpen = true
        tryCompare(panel, "selectedTime", 1000)
        panel.advanced = true
        const first = findChild(panel, "studioMarker0")
        const second = findChild(panel, "studioMarker1")
        verify(first && second)
        first.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(first, "activeFocus", true)
        compare(panel.selectedWord, 0)
        second.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(second, "activeFocus", true)
        compare(panel.selectedWord, 1)
        compare(panel.selectedTime, 1010)
        compare(second.Accessible.role, Accessible.Slider)
        verify(second.Accessible.name.length > 0)
        keyClick(Qt.Key_Right)
        compare(panel.selectedTime, 1030) // Markers keep the minimum 30 ms gap.
        compare(panel.words[0].timeMs, 1000)
        fake.studioOpen = false
    }

    function test_precision_receives_first_click_after_draft_arrives() {
        win.requestActivate()
        tryCompare(win, "active", true)
        const previousLyrics = fake.lyricsData
        const previousMotion = Theme.motion
        Theme.motion = false
        fake.lyricsData = { hasWordTiming: false, lines: [] }
        try {
            const panel = createTemporaryObject(editor, win.contentItem, {z: 500})
            verify(panel)
            fake.studioOpen = true
            const precision = findChild(panel, "studioAdvanced")
            verify(precision && !precision.visible)
            compare(panel.line, null)
            // Settle the empty editor, then deliver the first click in the
            // same turn as the loaded draft, without another layout pass.
            waitForPolish(precision.parent)
            if (typeof precision.parent.forceLayout === "function") precision.parent.forceLayout()
            fake.lyricsData = previousLyrics
            panel.loadDraft()
            verify(precision.visible && precision.enabled)
            mouseClick(precision)
            compare(panel.advanced, true, "A newly visible Precision must accept its first click")
        } finally {
            fake.studioOpen = false
            fake.lyricsData = previousLyrics
            Theme.motion = previousMotion
        }
    }

    function test_precision_nudge_is_ready_when_opened() {
        win.requestActivate()
        tryCompare(win, "active", true)
        const previousLyrics = fake.lyricsData
        const previousMotion = Theme.motion
        Theme.motion = false
        fake.lyricsData = { hasWordTiming: false, lines: [] }
        try {
            const panel = createTemporaryObject(editor, win.contentItem, {z: 500})
            verify(panel)
            fake.studioOpen = true
            const precision = findChild(panel, "studioAdvanced")
            const viewport = findChild(panel, "studioEditorViewport")
            verify(precision && viewport)
            // Start with no draft, then open Precision before a frame lays out
            // the newly visible editor. The line leaves room for both nudges.
            fake.lyricsData = { hasWordTiming: false, lines: [
                { text: "Primer acorde", timeMs: 1000, words: [] },
                { text: "Cierre", timeMs: 2500, words: [] }
            ] }
            panel.loadDraft()
            const selected = panel.selectedTime
            mouseClick(precision)
            compare(panel.advanced, true)
            const plus = findChild(panel, "studioNudge10")
            const minus = findChild(panel, "studioNudge-10")
            verify(plus && minus && plus.enabled && minus.enabled)
            const top = plus.mapToItem(viewport, 0, 0).y
            verify(top >= 0 && top + plus.height <= viewport.height)
            // The geometry and mouse delivery must agree as soon as it opens.
            mouseClick(plus)
            compare(panel.selectedTime, selected + 10)
            mouseClick(minus)
            compare(panel.selectedTime, selected)
            verify(!panel.dirty)
        } finally {
            fake.studioOpen = false
            fake.lyricsData = previousLyrics
            Theme.motion = previousMotion
        }
    }
}
