import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

// Real menu, inert commands. No combination of keystrokes or overlapping
// hit targets in this test can invoke an aligner, network or a user profile.
Item {
    id: scene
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
        property int positionMs: 0
        property int lastSeek: -1
        function seekTo(ms) { lastSeek = ms }
        readonly property int durationMs: 4000
        readonly property real progressFraction: 0
        property string playbackInteractionKey: "1"
        property bool remoteLyricsUnavailable: false
        property bool pluginLyricsTrack: false
        property bool pluginLyricsSupported: false
        property bool canCompareRemoteLyrics: false
        readonly property string artistInfoLoading: ""
        property string lyricsError: ""
        property string lyricsAlignmentError: ""
        property string lyricsAlignmentState: "idle"
        property string lyricsAlignmentStatus: ""
        property bool lyricsAligning: false
        property var localAlignStatus: ({supported: true, ready: true})
        property bool lyricsSourceHasAudio: true
        property int alignmentStarts: 0
        property var studioProposals: ({})
        function discardAlignmentProposal() {
            studioProposals = {1: {discarded: true}}
            command = "discard"
        }
        property bool internetEnabled: true
        property bool localAlignPreparing: false
        property string localAlignActionError: ""
        function compareCurrentLyrics() { command = "compare-draft" }
        function prepareLocalAlignModel() { command = "download"; localAlignPreparing = true }
        function cancelLocalAlignDownload() { command = "cancel"; localAlignPreparing = false }
        function openInternetSettings() { command = "internet" }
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
            alignmentStarts++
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

        function test_preview_offset_is_reversible_and_does_not_edit_lyrics() {
            const prior = mock.lyricsData;
            const priorMotion = Theme.motion;
            try {
                Theme.motion = false;
                mock.positionMs = 80;
                mock.lyricsData = {isSynced:true, lines:[{timeMs:100, text:"Nota de prueba", words:[]}]};
                const lyrics = findChild(player, "nowLyrics");
                const metadata = findChild(player, "lyricsMetadataPanel");
                const origin = findChild(player, "lyricsMetadataTrigger");
                verify(!!lyrics && !!metadata && !!origin);
                compare(lyrics.activeLineIndex, -1);
                tryCompare(origin, "visible", true);
                activate(origin);
                keyClick(Qt.Key_Return);
                tryCompare(metadata, "opened", true);
                const advance = findChild(metadata.contentItem, "lyricPreviewShift50");
                const reset = findChild(metadata.contentItem, "lyricPreviewShift0");
                verify(!!advance && !!reset);
                mouseClick(advance);
                compare(player.lyricPreviewOffsetMs, 50);
                compare(mock.lyricsData.lines[0].timeMs, 100);
                compare(lyrics.activeLineIndex, 0);
                mouseClick(reset);
                compare(player.lyricPreviewOffsetMs, 0);
                compare(lyrics.activeLineIndex, -1);
                mouseClick(advance);
                metadata.close();
                tryCompare(metadata, "opened", false);
                lyrics.seek(100);
                compare(mock.lastSeek, 50);
                mock.playbackInteractionKey = "next";
                compare(player.lyricPreviewOffsetMs, 0);
                compare(mock.lyricsData.lines[0].timeMs, 100);
            } finally {
                mock.playbackInteractionKey = "1";
                mock.lastSeek = -1;
                mock.positionMs = 0;
                mock.lyricsData = prior;
                Theme.motion = priorMotion;
            }
        }

        function test_line_only_reading_does_not_edit_timing_and_reports_coverage_honestly() {
            const prior = mock.lyricsData;
            const priorMotion = Theme.motion;
            try {
                Theme.motion = false;
                mock.positionMs = 125;
                mock.lyricsData = {isSynced:true, hasWordTiming:true, alignmentQuality:1,
                    lines:[{timeMs:100, text:"Nota de prueba",
                        words:[{text:"Nota", timeMs:100}, {text:"de", timeMs:145}, {text:"prueba", timeMs:210}]}]};
                const lyrics = findChild(player, "nowLyrics");
                const metadata = findChild(player, "lyricsMetadataPanel");
                const origin = findChild(player, "lyricsMetadataTrigger");
                compare(lyrics.activeLineIndex, 0);
                compare(lyrics.activeWordIndex, 0);
                activate(origin);
                keyClick(Qt.Key_Return);
                tryCompare(metadata, "opened", true);
                const note = findChild(metadata.contentItem, "lyricsMetadataCoverage");
                const reading = findChild(metadata.contentItem, "lyricsLineReadingToggle");
                verify(note.visible && reading.visible);
                compare(note.text, "100 % de palabras ancladas. No mide la precisión.");
                compare(reading.text, "Leer por línea");
                activate(reading);
                keyClick(Qt.Key_Space);
                compare(player.lyricLineOnly, true);
                compare(lyrics.activeLineIndex, 0);
                compare(lyrics.activeWordIndex, -1);
                compare(mock.lyricsData.lines[0].words[2].timeMs, 210);
                compare(reading.text, "Volver a resaltar palabras");
                mouseClick(reading);
                compare(lyrics.activeWordIndex, 0);
                activate(reading);
                keyClick(Qt.Key_Space);
                compare(player.lyricLineOnly, true);
                mock.playbackInteractionKey = "next";
                compare(player.lyricLineOnly, false);
                mock.lyricsData = Object.assign({}, mock.lyricsData, {alignmentQuality: null});
                compare(lyrics.anchorCoverageLabel, "");
                mock.lyricsData = Object.assign({}, mock.lyricsData, {alignmentQuality: 1.5});
                compare(lyrics.anchoredPercent, -1);
            } finally {
                mock.playbackInteractionKey = "1";
                mock.positionMs = 0;
                mock.lyricsData = prior;
                Theme.motion = priorMotion;
            }
        }

        function test_long_title_and_credits() {
            const artists = ["Sol", "Ana & Los Robles", "Mar", "Cielo", "Nube y Sol"];
            const name = "La canción interminable que sí conserva su paréntesis (Directo)";
            const original = name + " (feat. Ana & Los Robles, Mar, Cielo & Nube y Sol)";
            compare(player.abbreviatedTitle(original, artists), name);
            compare(player.abbreviatedTitle(name + " (feat. Otro)", artists), name + " (feat. Otro)");
            compare(player.abbreviatedTitle(name, artists), name);
            compare(player.abbreviatedTitle("Música (feat.)", artists), "Música (feat.)");
            const track = mock.currentTrack;
            try {
                mock.currentTrack = {id: 1, title: original,
                                     artists: artists.concat(["sol"])};
                compare(player.displayTrackTitle, name);
                compare(player.fullTrackTitle, original);
                compare(player.fullTrackArtists.length, 5);
                const label = findChild(player, "nowTrackTitle");
                compare(label.maximumLineCount, 2);
                compare(label.Accessible.name, original);
                const credits = findChild(player, "nowMoreCredits");
                verify(credits && credits.visible);
                verify(credits.Accessible.name.includes("Ana & Los Robles"));
                compare(credits.text, "+4");
            } finally { mock.currentTrack = track; }
        }

        function test_continuous_lyrics_stage_and_assistant_caption() {
            const settings = mock.settings;
            const lyrics = mock.lyricsData;
            try {
                mock.lyricsData = timed;
                verify(!findChild(player, "nowListeningGlass"));
                verify(!findChild(player, "nowDivider"));
                const label = findChild(player, "lyricsAssistantLabel");
                verify(!!label);
                const lyricsView = findChild(player, "nowLyrics");
                tryCompare(label, "truncated", false);
                compare(trigger.Accessible.name, "Asistente de letras");
                mock.settings = Object.assign({}, settings, {liteMode: true});
                verify(lyricsView.hasText);
            } finally {
                mock.settings = settings;
                mock.lyricsData = lyrics;
            }
        }

        function test_recommendation_matches_song_and_engine() {
            const previous = mock.localAlignStatus;
            assistant.lastAction = null;
            try {
                mock.localAlignStatus = {supported: true, ready: true};
                mock.lyricsData = empty;
                compare(assistant.recommendedId, "generate");
                mock.lyricsData = timed;
                compare(assistant.recommendedId, "sync");
                mock.lyricsData = words;
                compare(assistant.recommendedId, "repair");
                compare(assistant.offeredActions[0].id, "repair");
                openPopup(true);
                verify(row("repair").recommended);
                verify(!row("studio").recommended);
                keyClick(Qt.Key_Escape);
                tryCompare(menu, "opened", false);

                mock.localAlignStatus = {supported: true, ready: false};
                compare(assistant.recommendedId, "studio");
                openPopup(true);
                const repair = row("repair");
                verify(repair && repair.visible, "A missing model does not hide automatic repair");
                activate(repair);
                keyClick(Qt.Key_Return);
                compare(assistant.recommendedId, "download-model");
                compare(assistant.offeredActions[0].id, "download-model");
                verify(row("download-model").recommended);
                verify(!mock.localAlignPreparing, "Selecting Repair must not start downloading");
                keyClick(Qt.Key_Escape);
                tryCompare(menu, "opened", false);

                assistant.lastAction = null;
                mock.localAlignStatus = {supported: false, ready: false};
                compare(assistant.recommendedId, "studio");
                verify(!assistant.offeredActions.some(action => action.id === "repair"));
                mock.lyricsData = empty;
                compare(assistant.recommendedId, "search");
            } finally {
                assistant.lastAction = null;
                mock.localAlignStatus = previous;
            }
        }

        function test_first_frame_data() {
            const cases = []
            const actions = [
                [words, "studio", "edit"],
                [words, "search", "compare-draft"],
                [words, "repair", "repair"],
                [words, "generate", "regenerate"],
                [timed, "sync", "align"],
                [empty, "generate", "regenerate"]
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
            if (example.target === "repair") {
                const label = findChild(target, "lyricsAssistantActionLabel")
                compare(label.text, "Corregir tiempos")
                tryCompare(label, "truncated", false)
                verify(target.Accessible.description.includes("sin cambiar la letra"))
            }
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
            verify(assistant.offeredActions.some(a=>a.id==="generate"))
            compare(row("generate").text, "Generar letra desde el audio")
            compare(row("search").text, "Actualizar letra local")
            mouseClick(row("search"))
            compare(mock.command, "local")
        }

        function test_online_lookup_and_explicit_model_download_are_independent() {
            Theme.motion = false
            mock.lyricsData = timed
            mock.localAlignStatus = {supported: true, ready: false}
            mock.command = ""
            openPopup(false)
            mouseClick(row("search"))
            compare(mock.command, "compare-draft")
            compare(mock.localAlignPreparing, false)
            openPopup(false)
            mouseClick(row("sync"))
            compare(mock.command, "compare-draft")
            tryVerify(() => row("download-model") !== null)
            compare(row("download-model").text, "Descargar motor")
            mock.internetEnabled = false
            tryVerify(() => row("internet") !== null)
            row("internet").clicked()
            compare(mock.command, "internet")
            compare(mock.localAlignPreparing, false)
            mock.internetEnabled = true
            tryVerify(() => row("download-model") !== null)
            row("download-model").clicked()
            compare(mock.command, "download")
            tryVerify(() => row("cancel-model") !== null)
            row("cancel-model").clicked()
            compare(mock.command, "cancel")
            compare(mock.localAlignPreparing, false)
        }

        function test_streaming_lrclib_is_distinct_from_provider_reload() {
            mock.currentTrack = {id: 0, path: "plugin://fixture/known", title: "Verified song"}
            mock.lyricsData = empty
            mock.pluginLyricsTrack = true
            mock.pluginLyricsSupported = true
            mock.canCompareRemoteLyrics = true
            openPopup(true)
            compare(assistant.offeredActions.map(item => item.id).join(","),
                    "generate,search,lrclib")
            compare(row("search").text, "Buscar letra en línea")
            verify(row("lrclib").text.includes("LRCLIB"))
            row("lrclib").clicked()
            compare(mock.command, "compare-draft")
            tryCompare(menu, "opened", false)
            mock.pluginLyricsSupported = false
            openPopup(true)
            compare(assistant.offeredActions.map(item => item.id).join(","),
                    "generate,search,lrclib")
        }

        function test_streaming_lyrics_are_unified_and_generatable() {
            mock.currentTrack = { id: 0, path: "plugin://fixture/entry", title: "Fuente" }
            mock.pluginLyricsTrack = true
            mock.pluginLyricsSupported = true
            mock.canCompareRemoteLyrics = true
            mock.lyricsData = { text: "Voz de la fuente", source: "plugin", isSynced: false, lines: [] }
            compare(trigger.visible, true)
            const lyrics = findChild(player, "nowLyrics")
            compare(lyrics.hasText, true)
            verify(lyrics.sourceLabel.includes("Letra del plugin") || lyrics.sourceLabel.includes("Letra local"))
            const info = findChild(player, "lyricsMetadataTrigger")
            tryCompare(info, "visible", true)
            tryVerify(() => info.width > 0 && info.height > 0)
            verify(waitForRendering(player))
            mouseClick(info)
            const source = findChild(info, "lyricsMetadataPanel")
            tryCompare(source, "opened", true)
            keyClick(Qt.Key_Escape)
            tryCompare(source, "opened", false)

            openPopup(false)
            compare(assistant.offeredActions.map(x=>x.id).join(","),
                    "sync,search,lrclib,generate")
            compare(row("sync").text, "Sincronizar esta letra")
            mouseClick(row("sync"))
            tryCompare(menu, "opened", false)
            compare(mock.command, "align")
            compare(mock.alignmentStarts, 1)
            mock.command = ""
            openPopup(false)
            compare(row("search").text, "Buscar mejor letra")
            mouseClick(row("search"))
            tryCompare(menu, "opened", false)
            compare(mock.command, "compare-draft")
            mock.command = ""
            openPopup(false)
            mouseClick(row("generate"))
            tryCompare(menu, "opened", false)
            compare(mock.command, "regenerate")

            mock.lyricsSourceHasAudio = false
            openPopup(false)
            const blocked = findChild(menu.contentItem, "lyricsAssistantSyncBlockedHint")
            verify(blocked && blocked.visible && blocked.text.includes("no tiene acceso al audio"))
            verify(!row("sync"))
            keyClick(Qt.Key_Escape)
            tryCompare(menu, "opened", false)
            mock.lyricsSourceHasAudio = true
            mock.internetEnabled = false
            openPopup(false)
            verify(blocked.visible && blocked.text.includes("Necesitas Internet"))
            verify(row("internet") && row("internet").visible)
            mouseClick(row("internet"))
            tryCompare(menu, "opened", false)
            compare(mock.command, "internet")
            mock.internetEnabled = true

            mock.lyricsError = "Respuesta temporal de la fuente"
            mouseClick(trigger)
            tryCompare(assistant, "detailsExpanded", true)
            compare(findChild(player, "lyricsAssistantDetails").text, mock.lyricsError)
            activate(trigger)
            keyClick(Qt.Key_Escape)
            tryCompare(assistant, "detailsExpanded", false)
        }

        function test_unavailable_lyrics_actions_are_not_offered() {
            mock.currentTrack = {id: 0, path: "plugin://fixture/entry", title: "Fuente"}
            mock.pluginLyricsTrack = true
            mock.pluginLyricsSupported = false
            mock.canCompareRemoteLyrics = true
            mock.localAlignStatus = {supported: false}
            mock.settings = Object.assign({}, mock.settings, {downloadLyricsOnline: false})
            const missing = findChild(player, "lyricsEmptyMessage")
            const retry = findChild(player, "retryLyrics")
            tryVerify(() => missing.visible && missing.text.includes("búsqueda de letras en línea está desactivada"))
            verify(!retry.visible)
            verify(!trigger.visible)
            compare(assistant.actions.length, 0)
            mock.pluginLyricsSupported = true
            tryVerify(() => retry.visible)
            compare(retry.text, "Actualizar letra de la fuente")
            mouseClick(retry)
            compare(mock.command, "local")
            mock.internetEnabled = false
            tryVerify(() => missing.text.includes("Internet está desactivado en Ciacco"))
            verify(!retry.visible)
            compare(assistant.actions.length, 0)
        }

        function captureGeneration(label) {
            if (captureDir.length === 0) return
            const target = player.Window.window
            verify(!!target)
            wait(70)
            verify(shell.captureWindow(target, captureDir + "/simulacion-" + label + ".png"))
        }

        function test_primary_generation_is_direct_and_requires_consent_to_download() {
            const host = player.Window.window
            host.width = 960
            host.height = 620
            scene.width = 960
            scene.height = 620
            tryCompare(player, "width", 960)
            tryCompare(player, "height", 620)
            tryCompare(host, "width", 960)
            tryCompare(host, "height", 620)
            mock.lyricsData = empty
            const turbo = {id: "ggml-large-v3-turbo-q8_0.bin", label: "Large v3 Turbo · q8_0",
                           selected: true, allowed: true, sizeBytes: 874188075}
            mock.localAlignStatus = {supported: true, ready: false, whisperModels: [turbo]}
            mock.command = ""
            const action = findChild(player, "nowGenerationAction")
            const hint = findChild(player, "nowGenerationHint")
            const model = findChild(player, "nowGenerationModel")
            const models = findChild(player, "nowGenerationModels")
            tryVerify(() => action.visible && model.visible && models.visible)
            compare(action.text, "Descargar motor")
            compare(model.text, "Modelo de voz: Whisper Large v3 Turbo · q8_0")
            verify(hint.text.replace(",", ".").includes("874.2 MB") && hint.text.includes("archivos de apoyo"))
            verify(!hint.text.includes("VRAM"))
            compare(model.ToolTip.text.replace(/\D/g, ""), "874188075")
            verify(!hint.truncated && !model.truncated)
            const bounds = action.mapToItem(player, 0, 0)
            verify(bounds.x >= 0 && bounds.x + action.width <= player.width)
            verify(bounds.y >= 0 && bounds.y + action.height <= player.height)
            compare(mock.command, "")
            mock.localAlignStatus = {supported: true, ready: false, whisperModels: [Object.assign({}, turbo, {downloaded: true})]}
            tryVerify(() => hint.text.includes("ya está descargado") && !hint.text.includes("874"))
            compare(mock.command, "")
            mock.localAlignStatus = {supported: true, ready: false, whisperModels: [turbo]}
            captureGeneration("motor-sin-instalar")
            waitForPolish(player)
            mouseClick(action)
            compare(mock.command, "download")
            tryCompare(action, "text", "Cancelar descarga")
            mock.localAlignStatus = {supported: true, ready: false, state: "downloading",
                                     totalBytes: 100, downloadedBytes: 30}
            tryVerify(() => hint.text.includes("30 %"))
            mouseClick(action)
            compare(mock.command, "cancel")
            mock.localAlignStatus = {supported: true, ready: false, state: "idle"}
            mock.localAlignActionError = "Disco lleno."
            tryCompare(action, "text", "Reintentar descarga")
            verify(hint.text.includes("Disco lleno."))
            mock.internetEnabled = false
            tryCompare(action, "text", "Revisar acceso a Internet")
            mouseClick(action)
            compare(mock.command, "internet")

            mock.localAlignStatus = {supported: true, ready: true, whisperModels: [Object.assign({}, turbo, {downloaded: true})]}
            tryCompare(action, "text", "Generar letra")
            verify(hint.text.includes("a partir del audio") && hint.text.includes("borrador"))
            compare(model.text, "Modelo de voz: Whisper Large v3 Turbo · q8_0")
            captureGeneration("motor-listo")
            activate(action)
            keyClick(Qt.Key_Space)
            compare(mock.command, "regenerate")
            compare(mock.alignmentStarts, 1)
            mock.studioProposals = {1: {discarded: false}}
            mock.lyricsAlignmentState = "running"
            mock.lyricsAligning = true
            tryCompare(action, "text", "Descartar resultado")
            verify(hint.text.includes("borrador"))
            mouseClick(action)
            compare(mock.command, "discard")
            verify(!action.visible && hint.text.includes("No se guardará"))
            mock.lyricsAligning = false
            mock.lyricsAlignmentState = "failed"
            mock.lyricsAlignmentError = "No se pudo leer el archivo."
            tryCompare(action, "text", "Reintentar generación")
            verify(hint.text.includes("leer el archivo"))
            verify(!mock.playing)
        }

        function test_generation_explains_unsupported_without_offering_installation() {
            mock.lyricsData = empty
            mock.localAlignStatus = {supported: false, ready: false}
            mock.command = ""
            const action = findChild(player, "nowGenerationAction")
            const hint = findChild(player, "nowGenerationHint")
            const model = findChild(player, "nowGenerationModel")
            tryVerify(() => hint.visible && hint.text.includes("solo en Windows"))
            verify(!action.visible && !model.visible)
            compare(mock.command, "")
        }

        function test_sync_explains_it_preserves_existing_text() {
            mock.lyricsData = timed
            mock.command = ""
            openPopup(true)
            const sync = row("sync")
            const detail = findChild(sync, "lyricsAssistantActionDescription")
            tryVerify(() => detail.visible && !detail.truncated)
            compare(detail.text, "Conserva la letra y ajusta cuándo aparece.")
            compare(mock.command, "")
            activate(sync)
            keyClick(Qt.Key_Return)
            compare(mock.command, "align")
            compare(mock.alignmentStarts, 1)
        }

        function test_generation_needs_audio_for_a_source_and_respects_permission() {
            mock.currentTrack = {id: 0, path: "plugin://fixture/entry", title: "Fuente"}
            mock.pluginLyricsTrack = true
            mock.lyricsSourceHasAudio = false
            mock.lyricsData = empty
            mock.localAlignStatus = {supported: true, ready: true}
            const action = findChild(player, "nowGenerationAction")
            const hint = findChild(player, "nowGenerationHint")
            tryVerify(() => hint.visible && hint.text.includes("no tiene acceso al audio"))
            verify(!action.visible && !assistant.canGenerate)
            mock.lyricsSourceHasAudio = true
            mock.internetEnabled = false
            tryCompare(action, "text", "Revisar acceso a Internet")
            verify(!assistant.canGenerate)
            mock.internetEnabled = true
            tryCompare(action, "text", "Generar letra")
            mouseClick(action)
            compare(mock.command, "regenerate")
            mock.lyricsAlignmentState = "failed"
            mock.lyricsAlignmentError = "La fuente de audio respondió 403 al preparar la letra"
            tryCompare(action, "text", "Reintentar generación")
            verify(hint.text.includes("403"))
        }

        function cleanup() {
            if (menu.visible) menu.close()
            Theme.light = false
            player.dismissLyricsAssistant()
            mock.remoteLyricsUnavailable = false
            mock.pluginLyricsTrack = false
            mock.pluginLyricsSupported = false
            mock.canCompareRemoteLyrics = false
            mock.lyricsAligning = false
            mock.lyricsLoading = false
            mock.localAlignStatus = ({supported: true, ready: true})
            mock.localAlignActionError = ""
            mock.localAlignPreparing = false
            mock.lyricsSourceHasAudio = true
            mock.alignmentStarts = 0
            mock.studioProposals = ({})
            mock.internetEnabled = true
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
            mock.lyricsData = ({})
            scene.width = 1280
            scene.height = 800
            player.Window.window.width = 1280
            player.Window.window.height = 800
        }
    }
}
