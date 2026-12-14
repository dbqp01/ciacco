import QtQuick
import QtTest
import Ciacco.Desktop

// Real menu, inert commands. No combination of keystrokes or overlapping
// hit targets in this test can invoke an aligner, network or a user profile.
Item {
    width: 1280
    height: 800

    QtObject {
        id: mock
        readonly property var currentTrack: ({ id: 1, title: "Prueba", artists: [] })
        readonly property var settings: ({ karaokeHeuristic: true, liteMode: false,
                                            downloadLyricsOnline: true, localSyncPlan: "turbo" })
        readonly property var queue: []
        readonly property int currentQueueIndex: 0
        readonly property bool shuffle: false
        readonly property bool queueOpen: false
        readonly property bool nowPlayingOpen: true
        readonly property bool effectsVisible: false
        readonly property string loopMode: "off"
        readonly property int sleepRemainingSec: 0
        readonly property bool playing: false
        readonly property var meters: ({ low: 0, mid: 0, high: 0, level: 0 })
        readonly property int positionMs: 0
        readonly property int durationMs: 4000
        readonly property real progressFraction: 0
        readonly property string playbackInteractionKey: "1"
        readonly property string artistInfoLoading: ""
        readonly property string lyricsError: ""
        readonly property string lyricsAlignmentState: "idle"
        readonly property string lyricsAlignmentStatus: ""
        readonly property bool lyricsAligning: false
        readonly property bool lyricsLoading: false
        readonly property bool hasSyncedLyrics: lyricsData.isSynced === true
        property var lyricsData: ({})
        property bool studioOpen: false
        property string command: ""
        function formatTime(ms) { return ms ? "0:04" : "0:00" }
        function requestAlignment(repair, regenerate) {
            command = repair ? "repair" : regenerate ? "regenerate" : "align"
        }
        function requestLyrics(online) { command = online ? "search" : "local" }
    }
    NowPlayingView { id: player; store: mock; anchors.fill: parent }

    TestCase {
        name: "LyricsMenuTargets"
        when: windowShown
        readonly property var menu: findChild(player, "lyricsMenu")
        readonly property var trigger: findChild(player, "lyricsMenuTrigger")
        readonly property var empty: ({ text: "", isSynced: false, hasWordTiming: false, lines: [] })
        readonly property var timed: ({ text: "Nota", isSynced: true, hasWordTiming: false,
                                        lines: [{ text: "Nota", timeMs: 0, words: [] }] })
        readonly property var words: ({ text: "Nota", isSynced: true, hasWordTiming: true,
                                        lines: [{ text: "Nota", timeMs: 0, words: [{ text: "Nota", timeMs: 0 }] }] })

        function test_first_frame_data() {
            const cases = []
            const actions = [
                [words, "openCurrentLyricsStudio", "edit"],
                [words, "refreshCurrentLyrics", "search"],
                [words, "repairCurrentLyrics", "repair"],
                [words, "regenerateCurrentLyrics", "regenerate"],
                [timed, "alignCurrentLyrics", "align"],
                [empty, "alignCurrentLyrics", "align"]
            ]
            for (const motion of [true, false]) {
                for (const keyboard of [true, false]) {
                    for (const [lyrics, target, command] of actions) {
                        const tag = [motion ? "motion" : "reduced", keyboard ? "key" : "click",
                                     lyrics === empty ? "generate" : command].join("-")
                        cases.push({ tag, motion, keyboard, lyrics, target, command })
                    }
                }
            }
            return cases
        }

        function test_first_frame(example) {
            failOnWarning(/TypeError:/)
            Theme.motion = example.motion
            mock.studioOpen = false
            mock.command = ""
            // Simulate a result arriving just before opening an empty menu.
            mock.lyricsData = empty
            menu.contentItem.forceLayout()
            mock.lyricsData = example.lyrics
            mouseClick(trigger)
            verify(menu.opened)
            let bottom = 0
            let target = null
            let keys = 0
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (!item.visible) continue
                verify(item.y >= bottom, item.objectName + " overlaps the preceding action")
                bottom = item.y + item.height
                if (!target) ++keys
                if (item.objectName === example.target) target = item
            }
            verify(target && target.enabled)
            if (example.keyboard) {
                for (let i = 0; i < keys; ++i) keyClick(Qt.Key_Down)
                compare(menu.itemAt(menu.currentIndex), target)
                keyClick(Qt.Key_Return)
            } else {
                mouseClick(target)
            }
            verify(!menu.visible)
            compare(mock.studioOpen, example.command === "edit")
            compare(mock.command, mock.studioOpen ? "" : example.command)
        }

        function cleanup() {
            if (menu.visible) menu.close()
        }
    }
}
