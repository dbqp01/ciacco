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
        property var currentTrack: ({ id: 1, title: "Prueba", artists: [] })
        property var settings: ({ karaokeHeuristic: true, liteMode: false,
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
        property string lyricsAlignmentState: "idle"
        property string lyricsAlignmentStatus: ""
        property bool lyricsAligning: false
        property bool localAlignBusy: false
        property bool localAlignSupported: true
        property real localAlignProgress: 0
        function cancelLocalAlignDownload() { command = "cancelDownload" }
        function openArtist(name) { command = name }
        function artistInfoFor(name) { return null }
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
                if (!target && item.enabled) ++keys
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

        function test_context_actions_are_explicit() {
            const action = findChild(player, "lyricsPrimaryAction")
            mock.command = ""
            mock.lyricsData = empty
            tryCompare(action, "text", "Generar letra")
            compare(mock.command, "")
            mouseClick(action)
            compare(mock.command, "align")
            mock.lyricsData = {text: "Solo texto", lines: [], isSynced: false}
            tryCompare(action, "text", "Sincronizar")
            mock.command = ""
            mouseClick(action)
            compare(mock.command, "align")
            mock.lyricsData = words
            tryCompare(action, "visible", false)
            const lyrics = findChild(player, "nowLyrics")
            verify(lyrics.visible && lyrics.hasText)
            mock.lyricsAligning = true
            tryCompare(findChild(player, "lyricsFeedback"), "text", "Alineando letra…")
            verify(lyrics.visible)
            mock.localAlignBusy = true
            mock.localAlignProgress = 0.42
            tryCompare(findChild(player, "lyricsFeedback"), "text", "Preparando el motor de letras… 42 %")
            const cancel = findChild(player, "lyricsCancelModel")
            tryVerify(() => cancel.visible && cancel.width > 40)
            waitForPolish(cancel.parent)
            mouseClick(cancel)
            tryCompare(mock, "command", "cancelDownload")
            mock.localAlignBusy = false
            mock.lyricsAligning = false
            mock.lyricsAlignmentState = "failed"
            mock.lyricsAlignmentStatus = "Cambiar a Studio y reintentar"
            tryCompare(findChild(player, "lyricsFeedback"), "text", "Cambiar a Studio y reintentar")
            verify(trigger.enabled && trigger.visible)
            verify(!findChild(player, "lyricsSource").visible)
            mock.lyricsAlignmentState = "idle"
            mock.lyricsAlignmentStatus = ""
            mock.lyricsData = empty
            mock.settings = Object.assign({}, mock.settings, {localSyncPlan: "lite"})
            tryCompare(action, "text", "Buscar letra")
            mock.command = ""
            mouseClick(action)
            compare(mock.command, "search")
            mock.settings = Object.assign({}, mock.settings, {localSyncPlan: "turbo"})
        }

        function test_centered_credits_and_long_title() {
            let names = ["Lucía Núñez", "María del Río", "Martín Vásquez", "Óscar Céspedes"]
            const title = "El larguísimo viaje nocturno de una canción que no cabe en el primer renglón ni debe tapar los controles"
            for (const width of [960, 1400]) {
                player.width = width
                player.height = width === 960 ? 620 : 926
                player.wakeChrome()
                mock.currentTrack = {id: 1, title: title, artists: names}
                const play = findChild(player, "nowPlay")
                tryVerify(() => play.enabled)
                const heading = findChild(player, "nowTrackTitle")
                verify(heading.lineCount <= 2)
                compare(heading.text, title)
                const hero = findChild(player, "nowHero")
                verify(play.mapToItem(hero, 0, play.height).y <= hero.height,
                       "alargar un título no empuja Play fuera de la columna")
                for (let index = 0; index < names.length; ++index) {
                    const credit = findChild(player, "nowArtist" + index)
                    verify(credit)
                    compare(credit.Accessible.name, names[index])
                    credit.forceActiveFocus(Qt.TabFocusReason)
                    keyClick(Qt.Key_Return)
                    compare(mock.command, names[index])
                }
            }
            names = Array.from({length: 10}, (_, i) => "Artista de crédito con acento °" + i)
            mock.currentTrack = {id: 1, title: title, artists: names}
            const more = findChild(player, "nowMoreCredits")
            tryVerify(() => more && more.visible)
            waitForPolish(more.parent)
            mouseClick(more)
            const credits = findChild(player, "nowCreditsMenu")
            tryVerify(() => credits.opened, 1000, "the overflow menu did not open")
            compare(credits.count, 10)
            verify(credits.itemAt(8).enabled)
            credits.itemAt(8).triggered()
            compare(mock.command, names[8])
            credits.close()
            mock.currentTrack = {id: 1, title: "Prueba", artists: []}
            player.width = 1280
            player.height = 800
        }

        function cleanup() {
            if (menu.visible) menu.close()
            const credits = findChild(player, "nowCreditsMenu")
            if (credits.visible) credits.close()
            mock.lyricsAligning = false
            mock.localAlignBusy = false
            mock.lyricsAlignmentState = "idle"
            mock.lyricsAlignmentStatus = ""
            mock.currentTrack = {id: 1, title: "Prueba", artists: []}
            player.width = 1280
            player.height = 800
        }
    }
}
