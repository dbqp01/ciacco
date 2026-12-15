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
        property bool nowPlayingOpen: true
        readonly property bool effectsVisible: false
        readonly property string loopMode: "off"
        readonly property int sleepRemainingSec: 0
        readonly property bool playing: false
        readonly property var meters: ({ low: 0, mid: 0, high: 0, level: 0 })
        readonly property int positionMs: 0
        readonly property int durationMs: 4000
        readonly property real progressFraction: 0
        property string playbackInteractionKey: "1"
        property bool remoteLyricsUnavailable: false
        property bool pluginLyricsTrack: false
        readonly property string artistInfoLoading: ""
        property string lyricsError: ""
        property string lyricsAlignmentError: ""
        property string lyricsAlignmentState: "idle"
        property string lyricsAlignmentStatus: ""
        property bool lyricsAligning: false
        property var localAlignStatus: ({})
        property var currentLyricsAlignment: ({requestId: 1, phase: ""})
        property bool localAlignSupported: true
        function go(section) { command = section }
        function openArtist(name) { command = name }
        function artistInfoFor(name) { return null }
        property bool lyricsLoading: false
        readonly property bool hasSyncedLyrics: lyricsData.isSynced === true
        property var lyricsData: ({})
        property bool studioOpen: false
        property string command: ""
        function formatTime(ms) { return ms ? "0:04" : "0:00" }
        function requestAlignment(repair, regenerate) {
            command = repair ? "repair" : regenerate ? "regenerate" : "align"
        }
        function requestLyrics(alsoAlign) { command = alsoAlign ? "implicitAlign" : settings.downloadLyricsOnline ? "search" : "local" }
    }
    NowPlayingView { id: player; store: mock; anchors.fill: parent }

    TestCase {
        name: "LyricsMenuTargets"
        when: windowShown
        readonly property var menu: findChild(player, "lyricsAssistantPanel")
        readonly property var assistant: findChild(player, "nowLyricsAssistant")
        readonly property var trigger: findChild(player, "lyricsAssistantTrigger")
        readonly property var empty: ({ text: "", isSynced: false, hasWordTiming: false, lines: [] })
        readonly property var timed: ({ text: "Nota", isSynced: true, hasWordTiming: false,
                                        lines: [{ text: "Nota", timeMs: 0, words: [] }] })
        readonly property var words: ({ text: "Nota", isSynced: true, hasWordTiming: true,
                                        lines: [{ text: "Nota", timeMs: 0, words: [{ text: "Nota", timeMs: 0 }] }] })

        function activate(target) {
            target.forceActiveFocus(Qt.TabFocusReason)
            tryCompare(target, "activeFocus", true)
        }

        function openPopup(byKey) {
            if (byKey) {
                activate(trigger)
                keyClick(Qt.Key_Return)
            } else {
                mouseClick(trigger)
            }
            tryCompare(menu, "opened", true)
        }

        function row(id) {
            return findChild(menu.contentItem, "lyricsAssistantAction-" + id)
        }

        function test_first_frame_data() {
            const cases = []
            const actions = [
                [words, "studio", "edit"],
                [words, "search", "implicitAlign"],
                [words, "repair", "repair"],
                [words, "generate", "regenerate"],
                [timed, "sync", "align"],
                [empty, "generate", "align"]
            ]
            for (const motion of [true, false]) {
                for (const keyboard of [true, false]) {
                    for (const [lyrics, target, command] of actions) {
                        const tag = [motion ? "motion" : "reduced", keyboard ? "key" : "click",
                                     lyrics === empty ? "generate" : (command === "regenerate" ? "replace" : command)].join("-")
                        cases.push({tag, motion, keyboard, lyrics, target, command})
                    }
                }
            }
            return cases
        }

        function test_first_frame(example) {
            failOnWarning(/TypeError:/)
            Theme.motion = example.motion
            mock.command = ""
            mock.lyricsData = empty
            mock.lyricsData = example.lyrics
            openPopup(example.keyboard)
            const index = assistant.offeredActions.findIndex(a => a.id === example.target)
            const target = row(example.target)
            verify(index >= 0 && target && target.visible && target.enabled)
            const earlier = index > 0 ? row(assistant.offeredActions[index - 1].id) : null
            if (earlier) verify(target.y >= earlier.y + earlier.height)
            if (example.keyboard) {
                for (let i = 0; i <= index; ++i) keyClick(Qt.Key_Down)
                tryCompare(target, "activeFocus", true)
                keyClick(Qt.Key_Return)
            } else {
                mouseClick(target)
            }
            tryCompare(menu, "opened", false)
            compare(mock.studioOpen, example.command === "edit")
            compare(mock.command, mock.studioOpen ? "" : example.command)
        }

        function test_status_keeps_verse_fixed_data() {
            return [{tag: "amplio", width: 1400, height: 926, motion: true, light: true},
                    {tag: "compacto-reducido", width: 960, height: 620, motion: false, light: false}]
        }

        function test_status_keeps_verse_fixed(example) {
            player.width = example.width
            player.height = example.height
            Theme.motion = example.motion
            Theme.light = example.light
            mock.lyricsData = words
            const lyrics = findChild(player, "nowLyrics")
            const pane = findChild(player, "nowPane")
            const tools = findChild(player, "nowPaneTools")
            verify(waitForPolish(player))
            const y = lyrics.mapToItem(player, 0, 0).y
            const band = lyrics.focusBand
            const height = lyrics.height
            const header = trigger.mapToItem(pane, 0, 0).y
            verify(trigger.visible && trigger.enabled)
            tryCompare(findChild(player, "nowPaneIndicator"), "visible", true)
            verify(assistant.x >= tools.x + tools.width + 6)
            verify(Math.abs(header - (tools.y + (tools.height - trigger.height) / 2)) < 1)
            const stable = () => {
                compare(lyrics.mapToItem(player, 0, 0).y, y)
                compare(lyrics.focusBand, band)
                compare(lyrics.height, height)
                verify(lyrics.visible)
                compare(trigger.mapToItem(pane, 0, 0).y, header)
            }
            const clock = findChild(player, "lyricsElapsedClock")
            mock.lyricsAligning = true
            mock.lyricsAlignmentState = "running"
            tryCompare(trigger, "text", trigger.width <= 164 ? "En curso" : "Procesando letra…")
            compare(clock.running, false)
            const pulse = findChild(player, "lyricsSpinnerMotion")
            const orb = findChild(player, "lyricsPhaseSpinner")
            verify(orb.visible)
            const angle = findChild(player, "lyricsSpinnerRotation")
            if (assistant.spinnerMayRun) {
                const firstAngle = angle.angle
                tryVerify(() => Math.abs(angle.angle - firstAngle) > 1)
            }
            if (!example.motion) {
                compare(Theme.durFast, 0)
                compare(pulse.running, false)
                compare(angle.angle, 0)
            }
            mouseMove(trigger, trigger.width / 2, trigger.height / 2)
            tryCompare(trigger, "hovered", true)
            stable()
            activate(trigger)
            keyClick(Qt.Key_Return)
            tryCompare(assistant, "detailsExpanded", true)
            compare(menu.opened, false)
            tryCompare(clock, "running", true)
            const details = findChild(player, "lyricsAssistantDetails")
            const elapsed = findChild(player, "lyricsAssistantElapsed")
            const rail = findChild(player, "lyricsAssistantRail")
            verify(elapsed.text.includes("Tiempo observado"))
            verify(!details.text.includes("%"))
            verify(rail.mapToItem(player, 0, rail.height).y <= lyrics.mapToItem(player, 0, 0).y)
            verify(!findChild(player, "lyricsAssistantRailAction").visible)

            assistant.phaseObservedAt = Date.now() - 17500
            tryVerify(() => elapsed.text.includes("Sin avance nuevo reportado"))
            mock.localAlignStatus = {state: "downloading", downloadedBytes: 42, totalBytes: 100}
            tryVerify(() => elapsed.text.includes("Instalación general") && elapsed.text.includes("42 %"))
            verify(!details.text.includes("%"))
            mock.localAlignStatus = {state: "extracting", downloadedBytes: 100, totalBytes: 100}
            tryVerify(() => elapsed.text.includes("Extrayendo"))
            verify(!elapsed.text.includes("%"))
            mock.localAlignStatus = ({})
            mock.currentLyricsAlignment = {requestId: 1, phase: "whisperLoadingAndTranscribing"}
            tryVerify(() => details.text.includes("Cargando Whisper y transcribiendo"))
            verify(elapsed.text.includes("En esta fase"))
            mock.currentLyricsAlignment = {requestId: 1, phase: "future"}
            tryVerify(() => details.text.includes("Procesando letra"))
            keyClick(Qt.Key_Escape)
            tryCompare(assistant, "detailsExpanded", false)
            tryCompare(clock, "running", false)
            tryCompare(trigger, "activeFocus", true)
            tryCompare(pulse, "running", assistant.spinnerMayRun)
            assistant.visible = false
            tryCompare(pulse, "running", false)
            assistant.visible = true
            tryCompare(pulse, "running", assistant.spinnerMayRun)
            stable()

            mock.lyricsAligning = false
            mock.lyricsAlignmentState = "succeeded"
            tryCompare(trigger, "text", "Letra sincronizada")
            tryCompare(pulse, "running", false)
            compare(orb.visible, false)
            stable()
            tryCompare(assistant, "successVisible", false, 4700)
            stable()

            mock.lyricsAlignmentState = "failed"
            mock.lyricsAlignmentError = "El modelo no está listo. Prepara el modelo en Letras IA y reintenta."
            tryCompare(trigger, "text", "Revisar letra")
            activate(trigger)
            keyClick(Qt.Key_Return)
            tryCompare(assistant, "detailsExpanded", true)
            compare(menu.opened, false)
            tryCompare(details, "text", mock.lyricsAlignmentError)
            compare(assistant.successVisible, false)
            keyClick(Qt.Key_Escape)
            tryCompare(assistant, "detailsExpanded", false)
            stable()
        }

        function test_glass_ink_bounds() {
            const savedLight = Theme.light
            const savedTone = Theme.ambientColor
            const savedGlass = Theme.glassBlur
            const savedMotion = Theme.motion
            Theme.motion = true
            Theme.glassBlur = true
            for (const light of [false, true]) {
                Theme.light = light
                for (const tone of ["#5828a5", "#ff4900", "#f5e224", "#1c263e"]) {
                    Theme.ambientColor = tone
                    verify(Theme.luminance(assistant.menuTop) > (light ? 0.7 : 0.025),
                           "The tint must not collapse to a black backing")
                    const over = (fg,bg)=>Qt.rgba(fg.r*fg.a+bg.r*(1-fg.a),fg.g*fg.a+bg.g*(1-fg.a),fg.b*fg.a+bg.b*(1-fg.a),1);
                    const contrast = (fore,back) => {
                        const a=Theme.luminance(fore), b=Theme.luminance(back);
                        return (Math.max(a,b)+.05)/(Math.min(a,b)+.05);
                    };
                    for (const panel of [assistant.menuTop, assistant.menuBase]) {
                        for (const scene of [Qt.rgba(0,0,0,1), Qt.rgba(1,1,1,1)]) {
                            const background=over(panel,scene);
                            for (const surface of [background, over(assistant.menuHover,background)]) {
                                verify(contrast(assistant.menuTextInk,surface) >= 4.5);
                                verify(contrast(assistant.menuGlyphInk,surface) >= 3);
                                verify(contrast(assistant.menuFocusInk,surface) >= 3);
                            }
                        }
                    }
                    if (!assistant.glassy) compare(assistant.menuTop.a, 1)
                    if (assistant.glassy) verify(assistant.menuTop.a < 1 && assistant.menuBase.a < 1)
                }
            }
            Theme.motion = false
            compare(assistant.glassy, false)
            compare(assistant.menuTop.a, 1)
            compare(assistant.menuBase.a, 1)
            Theme.light = savedLight
            Theme.ambientColor = savedTone
            Theme.glassBlur = savedGlass
            Theme.motion = savedMotion
        }

        function test_retry_policy_and_track_switch() {
            Theme.motion = false
            mock.lyricsData = timed
            openPopup(true)
            keyClick(Qt.Key_Down)
            tryCompare(row("sync"), "activeFocus", true)
            keyClick(Qt.Key_Return)
            compare(mock.command, "align")
            mock.lyricsAlignmentState = "failed"
            mock.lyricsAlignmentError = "Instala el modelo."
            mouseClick(trigger)
            tryCompare(assistant, "detailsExpanded", true)
            mouseClick(findChild(player, "lyricsAssistantRailAction"))
            tryCompare(menu, "opened", true)
            verify(row("sync").text.startsWith("Reintentar: "))
            mock.playbackInteractionKey = "2"
            tryCompare(menu, "opened", false)
            compare(assistant.lastAction, null)
            mock.lyricsAlignmentError = ""
            mock.lyricsAlignmentState = "idle"
            mock.settings = Object.assign({}, mock.settings, {localSyncPlan: "lite", downloadLyricsOnline: false})
            mock.lyricsData = empty
            openPopup(false)
            verify(!assistant.offeredActions.some(a=>a.id==="generate"))
            compare(row("search").text, "Actualizar letra local")
            mouseClick(row("search"))
            compare(mock.command, "local")
        }

        function test_streaming_lyrics_stay_readonly() {
            mock.currentTrack = { id: 0, path: "plugin://fixture/entry", title: "Fuente" }
            mock.remoteLyricsUnavailable = true
            mock.pluginLyricsTrack = true
            mock.lyricsData = { text: "Voz de la fuente", source: "plugin", isSynced: false, lines: [] }
            const lyrics = findChild(player, "nowLyrics")
            compare(lyrics.hasText, true)
            verify(lyrics.sourceLabel.includes("Letra de la fuente") || lyrics.sourceLabel.includes("Letra local"))
            const info = findChild(player, "lyricsMetadataTrigger")
            mouseClick(info)
            const source = findChild(info, "lyricsMetadataPanel")
            tryCompare(source, "opened", true)
            keyClick(Qt.Key_Escape)
            tryCompare(source, "opened", false)

            openPopup(false)
            compare(assistant.offeredActions.map(x=>x.id).join(","), "search")
            compare(row("search").text, "Actualizar letra de la fuente")
            mouseClick(row("search"))
            tryCompare(menu, "opened", false)
            // The command is only a fetch. No implicit align or local write.
            compare(mock.command, "search")

            mock.lyricsError = "Respuesta temporal de la fuente"
            mouseClick(trigger)
            tryCompare(assistant, "detailsExpanded", true)
            compare(findChild(player, "lyricsAssistantDetails").text, mock.lyricsError)
            activate(trigger)
            keyClick(Qt.Key_Escape)
            tryCompare(assistant, "detailsExpanded", false)
        }

        function cleanup() {
            if (menu.visible) menu.close()
            Theme.light = false
            player.dismissLyricsAssistant()
            mock.remoteLyricsUnavailable = false
            mock.pluginLyricsTrack = false
            mock.lyricsAligning = false
            mock.lyricsLoading = false
            mock.localAlignStatus = ({})
            mock.lyricsAlignmentState = "idle"
            mock.lyricsAlignmentStatus = ""
            mock.lyricsAlignmentError = ""
            mock.lyricsError = ""
            mock.currentLyricsAlignment = {requestId: 1, phase: ""}
            mock.playbackInteractionKey = "1"
            mock.settings = Object.assign({}, mock.settings, {localSyncPlan: "turbo", downloadLyricsOnline: true})
            mock.studioOpen = false
            mock.nowPlayingOpen = true
            mock.currentTrack = {id: 1, title: "Prueba", artists: []}
            player.width = 1280
            player.height = 800
        }
    }
}
