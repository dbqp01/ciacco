pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "PluginLyrics"
    when: windowShown
    property var app
    property var api
    property var publications: []
    Connections {
        target: qa.app || null
        function onLyricsDataChanged() {
            const text = qa.app.lyricsData?.text;
            if (text && text !== qa.publications[qa.publications.length - 1])
                qa.publications = qa.publications.concat([text]);
        }
    }

    // The real Store with a counting bridge: no provider, files or lyrics jobs.
    Component {
        id: offline
        Store {
            property QtObject core: QtObject {
                property var player: ({ trackId: -1 })
                property var queue: []
                property var progress: ({})
                property var settings: ({ autoCheckUpdates: false, downloadArtistInformation: false,
                                          downloadLyricsOnline: true, localSyncPlan: "studio", liteMode: true,
                                          reducedMotion: true, theme: "dark", onboardingVersion: 1,
                                          followAlbumCoverColor: false, accentColor: "#ededed",
                                          fallbackAccentColor: "#88c0d0" })
                property var library: ({})
                property var jobs: []
                property var syncInfo: ({})
                property var plugins: []
                property var marketplacePlugins: []
                property string bootError: ""
                property bool ready: true
                property string appVersion: "offline"
                property string coreVersion: "offline"
                property bool systemDark: true
                property var lookups: []
                property var alignments: []
                property var detailCalls: []
                property var providerLyricCalls: []
                property var lyricComparisons: []
                property var appliedLyricVersions: []
                property var localAlignStatus: ({})
                property var savedRemote: []
                property var savedByPath: ({})
                function savedRemoteLyrics(path) { return savedByPath[path] || null }
                property int modelSettingsWrites: 0
                function replaceSettings(next) {
                    modelSettingsWrites++
                    settings = next
                    const models = localAlignStatus.whisperModels || []
                    localAlignStatus = Object.assign({}, localAlignStatus, {whisperModels: models.map(model =>
                        Object.assign({}, model, {selected: model.id === next.whisperModelId}))})
                    return true
                }
                function saveRemoteLyrics(path, lrc, source) {
                    savedRemote = savedRemote.concat([{path, lrc, source}])
                    const text = lrc.slice(lrc.indexOf("]") + 1)
                    return {text, isSynced: true, lines: [{timeMs: 0, text}]}
                }
                function requestPluginLyrics(pluginId, remoteId) {
                    providerLyricCalls = providerLyricCalls.concat([{ pluginId, remoteId }])
                    return providerLyricCalls.length
                }
                function requestLyrics(trackId, force) {
                    lookups = lookups.concat([trackId])
                    return lookups.length
                }
                function requestAlignment(trackId, payload) {
                    alignments = alignments.concat([trackId])
                    return {requestId: 100 + alignments.length}
                }
                function compareLyrics(trackId, path) {
                    lyricComparisons = lyricComparisons.concat([{trackId: trackId, path: path}])
                    return lyricComparisons.length
                }
                function applyLyricsVersion(trackId, path, lrc, source) {
                    appliedLyricVersions = appliedLyricVersions.concat([
                        {trackId: trackId, path: path, lrc: lrc, source: source}
                    ])
                    const timed = lrc.match(/^\[(\d{2}):(\d{2})(?:\.(\d{1,3}))?\]\s*(.*)$/m)
                    if (timed) {
                        const text = timed[4]
                        return {text: text, isSynced: true,
                                lines: [{timeMs: 0, text: text}], source: source}
                    }
                    return {text: lrc.trim(), isSynced: false, lines: [], source: source}
                }
                function openPluginDetail(pluginId, kind, remoteId) {
                    detailCalls = detailCalls.concat([{ pluginId: pluginId, kind: kind, remoteId: remoteId }])
                    return detailCalls.length
                }

                signal lyricsResponse(var requestId, var trackId, var kind, var lyrics, var error)
                signal lyricComparisonReady(var requestId, var versions, var error)
                signal lyricsSaved(var trackId, var savedPath)
                signal artistInfoReady(var artist, var info)
                signal artistInfoFailed(var artist, var error)
                signal autoEqSearchReady(var models)
                signal autoEqSearchFailed(var error)
                signal autoEqProfileReady(var profile)
                signal autoEqProfileFailed(var error)
                signal coverPaletteReady(var artworkPath, var palette)
                signal moodInstallFinished(var analysisJobId, var error)
                signal updateReady(var info)
                signal updateFailed(var error)
                signal marketplaceFailed(var error)
                signal pluginInstalled(var info)
                signal pluginInstallFailed(var error)
                signal pluginHomeReady(var pluginId, var result)
                signal pluginHomeFailed(var pluginId, var error)
                signal localAlignPrepareFinished(var result, var error)
                signal localAlignRemoveFinished(var result, var error)
                signal pluginLyricsReady(var requestId, var trackPath, var result, var error)
                signal pluginSearchReady(var pluginId, var result)
                signal pluginSearchFailed(var pluginId, var error)
                signal pluginDetailReady(var pluginId, var kind, var remoteId, var result)
                signal pluginDetailFailed(var pluginId, var kind, var remoteId, var error)
                signal pluginDownloadFinished(var result)
                signal pluginDownloadFailed(var error)
                signal pluginImportFinished(var kind, var summary)
                signal pluginImportFailed(var kind, var error)
                signal errorOccurred(var message)
            }
        }
    }

    Window {
        id: frame
        width: 1280
        height: 800
        visible: true
    }

    Component {
        id: scene
        NowPlayingView {
            anchors.fill: parent
            store: qa.app
        }
    }

    Component {
        id: studio
        LyricsStudio { anchors.fill: parent; store: qa.app }
    }

    Component {
        id: lyricsTools
        LyricsAiView { anchors.fill: parent; store: qa.app }
    }

    function test_windows_model_catalog_keeps_the_actual_name_and_full_requirement() {
        const reason = "Este modelo necesita más memoria gráfica de la que está libre. Cierra las aplicaciones que usan la GPU o elige otro modelo de transcripción. También puedes abrir otra canción mientras revisas este ajuste sin modificar la letra guardada ni cambiar tu perfil."
        api.settings = Object.assign({}, api.settings, {localSyncPlan: "basic"})
        api.localAlignStatus = {supported: true, ready: false, state: "idle", whisperModels: [
            {id: "fixture-small", label: "Whisper compacto simulado", selected: true, downloaded: false,
             allowed: true, sizeBytes: 110000000},
            {id: "fixture-large", label: "Whisper de transcripción alta (simulación)", selected: false,
             downloaded: false, allowed: false, sizeBytes: 2200000000, reason}
        ]}
        frame.width = 960
        frame.height = 620
        frame.color = Theme.bg
        const tools = createTemporaryObject(lyricsTools, frame.contentItem)
        tryVerify(() => !!findChild(tools, "lyricsModel-fixture-large"))
        const current = findChild(tools, "lyricsHubSelectedModel")
        const model = findChild(tools, "lyricsModel-fixture-large")
        const name = findChild(model, "lyricsModelName")
        const blocked = findChild(model, "lyricsModelStatus")
        compare(blocked.text, reason)
        tryVerify(() => blocked.lineCount > 1)
        verify(model.height >= blocked.height + 8)
        compare(current.text, "Seleccionado: Whisper compacto simulado")
        compare(name.text, "Whisper de transcripción alta (simulación)")
        compare(blocked.text, reason)
        verify(!name.truncated && !blocked.truncated && !model.interactive)
        const panel = findChild(tools, "lyricsHubViewport")
        panel.contentY = current.mapToItem(panel.contentItem, 0, 0).y - 30
        if (captureDir.length > 0) {
            wait(80)
            verify(shell.captureWindow(frame, captureDir + "/simulacion-catalogo-modelos.png"))
        }
        tools.destroy()
        frame.width = 1280
        frame.height = 800
    }

    function test_model_radio_selects_one_model_with_keyboard_without_downloading() {
        api.settings = Object.assign({}, api.settings, {localSyncPlan: "basic", whisperModelId: "ggml-base-q8_0.bin"})
        api.localAlignStatus = {supported: true, ready: false, state: "idle", whisperModels: [
            {id: "ggml-base-q8_0.bin", label: "Base · q8_0", selected: true, downloaded: true,
             allowed: true, sizeBytes: 81768585},
            {id: "ggml-large-v3-turbo-q8_0.bin", label: "Large v3 Turbo · q8_0", selected: false,
             downloaded: false, allowed: true, sizeBytes: 874188075},
            {id: "unknown-size", label: "Modelo de prueba", selected: false, downloaded: false,
             allowed: true, sizeBytes: 0}
        ]}
        frame.width = 960
        frame.height = 620
        frame.color = Theme.bg
        try {
            const tools = createTemporaryObject(lyricsTools, frame.contentItem)
            verify(!!tools)
            frame.requestActivate()
            tryCompare(frame, "active", true)
            const base = findChild(tools, "lyricsModel-ggml-base-q8_0.bin")
            const turbo = () => findChild(tools, "lyricsModel-ggml-large-v3-turbo-q8_0.bin")
            tryVerify(() => !!base && !!turbo())
            const label = findChild(turbo(), "lyricsModelStatus")
            const size = findChild(turbo(), "lyricsModelBytes")
            compare(label.text, "Recomendado para Turbo · Sin descargar")
            compare(size.text.replace(",", "."), "874.2 MB de descarga")
            compare(size.ToolTip.text.replace(/\D/g, ""), "874188075")
            const unknown = findChild(tools, "lyricsModel-unknown-size")
            compare(findChild(unknown, "lyricsModelBytes").text, "Tamaño sin dato")
            compare(findChild(base, "lyricsModelStatus").text, "Descargado")
            verify(base.active && base.activeFocusOnTab && !base.interactive)
            base.forceActiveFocus(Qt.TabFocusReason)
            tryCompare(base, "activeFocus", true)
            keyClick(Qt.Key_Tab)
            tryVerify(() => turbo().activeFocus)
            const view = findChild(tools, "lyricsHubViewport")
            const y = turbo().mapToItem(view, 0, 0).y
            verify(y >= 0 && y + turbo().height <= view.height)
            keyClick(Qt.Key_Space)
            tryCompare(api, "modelSettingsWrites", 1)
            tryVerify(() => turbo().active)
            compare(api.settings.whisperModelId, "ggml-large-v3-turbo-q8_0.bin")
            const current = findChild(tools, "lyricsHubSelectedModel")
            compare(current.text, "Seleccionado: Large v3 Turbo · q8_0")
            verify(findChild(turbo(), "lyricsModelStatus").text.includes("Sin descargar"))
            verify(!app.localAlignPreparing && !app.localAlignStatus.ready)
            if (captureDir.length > 0) {
                wait(80)
                verify(shell.captureWindow(frame, captureDir + "/simulacion-selector-turbo.png"))
            }
            tools.destroy()
        } finally {
            frame.width = 1280
            frame.height = 800
        }
    }

    function test_audio_capability_and_discarded_generation() {
        select(1)
        app.openNowPlaying()
        verify(!app.lyricsSourceHasAudio)
        api.plugins = [{id: "fixture", enabled: true,
                       manifest: {id: "fixture", name: "Fixture", capabilities: ["lyrics"]}}]
        verify(!app.lyricsSourceHasAudio)
        api.plugins = [{id: "fixture", enabled: true,
                       manifest: {id: "fixture", name: "Fixture", capabilities: ["stream"]}}]
        verify(app.lyricsSourceHasAudio)
        app.alignForStudio(false, true)
        tryCompare(app, "lyricsAlignmentState", "running")
        app.discardAlignmentProposal()
        api.lyricsResponse(101, 0, "align", synced("No debe guardarse"), "")
        compare(app.lyricsAlignmentState, "idle")
        verify(!app.studioOpen && !app.stagedLyricVersion && api.savedRemote.length === 0)
        api.plugins = [{id: "fixture", enabled: false,
                       manifest: {id: "fixture", name: "Fixture", capabilities: ["stream"]}}]
        verify(!app.lyricsSourceHasAudio)
    }

    function test_generated_remote_draft_without_baseline_reviews_before_save() {
        select(1)
        app.openNowPlaying()
        verify(!app.lyricsData.text)
        app.alignForStudio(false, true)
        compare(app.lyricsAlignmentState, "running")
        select(2)
        api.lyricsResponse(101, 0, "align", synced("Verso de otra pista"), "")
        verify(!app.studioOpen && !app.stagedLyricVersion && api.savedRemote.length === 0)

        select(1)
        app.alignForStudio(false, true)
        api.lyricsResponse(102, 0, "align", synced("Primer verso de prueba"), "")
        tryCompare(app, "studioOpen", true)
        const overlay = createTemporaryObject(studio, frame.contentItem)
        tryVerify(() => overlay.line?.text === "Primer verso de prueba")
        verify(overlay.estimatedDraft && overlay.dirty && overlay.editable)
        verify(!app.lyricsData.text)
        compare(api.savedRemote.length, 0)

        const save = findChild(overlay, "studioSave")
        verify(waitForRendering(save))
        mouseClick(save)
        tryCompare(app, "studioOpen", false)
        compare(api.savedRemote.length, 1)
        compare(api.savedRemote[0].path, "plugin://fixture/Ab2")
        compare(api.savedRemote[0].lrc, "[00:00.00]Primer verso de prueba")
        compare(app.lyricsData.text, "Primer verso de prueba")
        overlay.destroy()
    }

    function init() {
        app = createTemporaryObject(offline, null)
        verify(!!app)
        api = app.core
        publications = []
        compare(app.appVersion, "offline")
        api.library = {tracks: [{id: 11, path: "A.wav", title: "Local", artists: ["Luz"]}]}
        api.queue = [
            {trackId: 11, path: "A.wav", title: "Local"},
            {trackId: 0, path: "plugin://fixture/Ab2", title: "Remota", artist: "Nube"},
            {trackId: 0, path: "plugin://fixture/ab2", title: "Otra", artist: "Nube"}
        ]
    }

    function select(index) {
        api.player = {trackId: api.queue[index].trackId, queueIndex: index, paused: true}
        compare(app.currentTrack.path, api.queue[index].path)
    }

    function synced(text) {
        return {text, isSynced: true, lines: [{timeMs: 0, text}]}
    }

    function verifyRemote(trackId) {
        compare(app.lyricsTrackId, trackId === undefined ? 0 : trackId)
        verify(!app.hasSyncedLyrics && !app.lyricsLoading && !app.lyricsAligning)
        verify(!app.lyricsData.text)
        compare(app.lyricsAlignmentState, "idle")
        compare(app.lyricsAlignmentStatus, "")
    }

    function test_never_request_unindexed_plugin() {
        select(1)
        app.openNowPlaying()
        app.ensureLyrics(true)
        app.requestLyrics(true)
        app.requestAlignment(true, true)
        compare(api.lookups.length, 0)
        compare(api.alignments.join(","), "0")
        compare(api.detailCalls.length, 0)
        compare(app.lyricsAlignmentState, "running")
        compare(app.lyricsError, "")
        const view = createTemporaryObject(scene, frame.contentItem)
        verify(!!view)
        const menu = findChild(view, "lyricsAssistantTrigger")
        verify(!!menu)
        tryVerify(() => menu.visible)
        const lyricView = findChild(view, "nowLyrics")
        verify(!!lyricView && !lyricView.visible && !lyricView.hasText)
        select(2)
        verifyRemote()
        compare(api.detailCalls.length, 0)
        compare(api.lookups.length, 0)
        compare(api.alignments.join(","), "0")
        select(0)
        compare(api.lookups.join(","), "11")
        api.lyricsResponse(1, 11, "lyrics", synced("Local"), "")
        tryVerify(() => menu.visible)
        verify(app.hasSyncedLyrics)
        view.destroy()
        wait(0) // Dispose the view before its temporary Store.
    }

    function test_late_local_reply_while_player_closed() {
        select(0)
        app.openNowPlaying()
        api.lyricsResponse(1, 11, "lyrics", synced("Primera"), "")
        verify(app.hasSyncedLyrics)
        app.requestLyrics(true)
        verify(app.lyricsLoading)
        app.nowPlayingOpen = false
        select(1)
        verifyRemote(-1)
        compare(app.lyricsError, "")
        api.lyricsResponse(2, 11, "lyrics", synced("Nueva"), "")
        verifyRemote(-1)
        compare(api.detailCalls.length, 0)
        compare(api.alignments.length, 0)
        app.openNowPlaying()
        select(0)
        compare(api.lookups.join(","), "11,11")
        compare(app.lyricsData.text, "Nueva")
        verify(app.hasSyncedLyrics)
        app.requestAlignment()
        compare(api.alignments.join(","), "11")
        select(2)
        api.lyricsResponse(101, 11, "align", synced("Alineada"), "")
        verifyRemote()
        select(0)
        compare(app.lyricsAlignmentState, "succeeded")
        compare(app.lyricsData.text, "Alineada")
    }

    function test_plugin_lyrics_fetch_cache_and_reject_stale_requests() {
        api.plugins = [{ id: "fixture", enabled: true,
                         manifest: { id: "fixture", name: "Fixture",
                                     capabilities: ["search", "stream", "lyrics"], runtime: "http" } }]
        compare(app.searchSources.length, 1)
        select(1)
        app.openNowPlaying()
        tryCompare(api, "providerLyricCalls", [{ pluginId: "fixture", remoteId: "Ab2" }])
        verify(app.lyricsLoading)
        compare(app.lyricsTrackId, 0)
        app.requestLyrics(true)
        compare(api.providerLyricCalls.length, 2)
        api.pluginLyricsReady(1, "plugin://fixture/Ab2", { text: "Vieja" }, "")
        verify(app.lyricsLoading)
        verify(!app.lyricsData.text)
        api.pluginLyricsReady(2, "plugin://fixture/Ab2", { text: "Primera línea", footer: "Autor" }, "")
        verify(!app.lyricsLoading && !app.hasSyncedLyrics && !app.lyricsAligning)
        compare(app.lyricsError, "")
        compare(app.lyricsData.source, "plugin")
        compare(app.lyricsData.text, "Primera línea")
        compare(app.lyricsData.footer, "Autor")
        compare(app.lyricsAlignmentStatus, "")
        compare(api.lookups.length, 0)
        const view = createTemporaryObject(scene, frame.contentItem)
        verify(!!view)
        const lyricView = findChild(view, "nowLyrics")
        tryVerify(() => lyricView.visible && lyricView.hasText)
        compare(lyricView.plain, app.lyricsData.text)
        verify(lyricView.sourceLabel.indexOf("plugin") >= 0)
        select(2)
        compare(api.providerLyricCalls.length, 3)
        compare(api.providerLyricCalls[2].remoteId, "ab2")
        verify(app.lyricsLoading)
        api.pluginLyricsReady(2, "plugin://fixture/Ab2", { text: "No debe mostrarse" }, "")
        verify(app.lyricsLoading)
        verify(!app.lyricsData.text)
        api.pluginLyricsReady(3, "plugin://fixture/ab2", {}, "Sin conexión")
        verify(!app.lyricsLoading)
        compare(app.lyricsError, "Sin conexión")
        verify(!app.lyricsData.text)
        select(1)
        compare(api.providerLyricCalls.length, 3)
        compare(app.lyricsError, "")
        compare(app.lyricsData.text, "Primera línea")
        app.requestLyrics(true)
        compare(api.providerLyricCalls.length, 4)
        api.plugins = [{ id: "fixture", enabled: false,
                         manifest: { id: "fixture", name: "Fixture",
                                     capabilities: ["search", "stream", "lyrics"] } }]
        api.pluginLyricsReady(4, "plugin://fixture/Ab2", { text: "Desactivada" }, "")
        verify(!app.lyricsData.text)
        verify(!app.pluginLyricsSupported)
        view.destroy()
        wait(0)
    }

    function test_best_lyrics_apply_without_comparison_modal() {
        select(0)
        app.openNowPlaying()
        api.library = {tracks: [{id: 11, path: "A.wav", title: "Local",
                                  artists: ["Luz"], durationMs: 180000}]}
        api.lyricComparisons = []
        api.appliedLyricVersions = []
        verify(app.openLyricsSearch())
        compare(api.lyricComparisons.length, 1)
        compare(api.lyricComparisons[0].path, "A.wav")
        compare(app.lyricComparisonOpen, false)

        const plain = {
            lrc: "Primera estrofa",
            lyrics: {text: "Primera estrofa", isSynced: false, lines: [], source: "lrclib"}
        }
        api.lyricComparisonReady(1, [plain], "")
        tryVerify(() => app.lyricsData.text === "Primera estrofa")
        compare(app.lyricComparisonOpen, false)
        compare(app.lyricsData.isSynced, false)

        verify(app.openLyricsSearch())
        compare(app.lyricComparisonOpen, false)
        const timed = {
            lrc: "[00:00.00]Primera estrofa",
            lyrics: {text: "Primera estrofa", isSynced: true,
                     lines: [{timeMs: 0, text: "Primera estrofa"}], source: "lrclib"}
        }
        api.lyricComparisonReady(2, [plain, timed], "")
        tryVerify(() => app.lyricsData.isSynced === true)
        compare(app.lyricComparisonOpen, false)
        compare(api.appliedLyricVersions.length, 2)
        compare(api.appliedLyricVersions[1].source, "lrclib")
    }

    function test_plugin_detail_navigation_and_radio() {
        api.plugins = [{ id: "fixture", enabled: true,
                         manifest: { id: "fixture", name: "Fixture", capabilities: ["search", "stream"], runtime: "http" } }]
        app.openPluginArtist("fixture", "ar-1", "Artista")
        verify(app.pluginDetailLoading)
        compare(app.pluginDetail.kind, "artist")
        compare(api.detailCalls[0].kind, "artist")
        compare(api.detailCalls[0].remoteId, "ar-1")
        api.pluginDetailReady("fixture", "artist", "ar-1", {
            artist: { remoteId: "ar-1", name: "Artista", subscriberCount: 10 },
            description: "Descripción",
            radioId: "ar-1",
            tracks: [{ remoteId: "t-1", title: "Pista", artists: ["Artista"] }],
            albums: [{ remoteId: "al-1", title: "Disco" }],
            similarArtists: [{ remoteId: "ar-2", name: "Similar" }]
        })
        verify(!app.pluginDetailLoading && !app.pluginDetail.loading)
        compare(app.pluginDetail.title, "Artista")
        compare(app.pluginDetail.description, "Descripción")
        compare(app.pluginDetail.radioId, "ar-1")
        compare(app.pluginDetail.tracks.length, 1)
        compare(app.pluginDetail.albums.length, 1)
        compare(app.pluginDetail.similarArtists.length, 1)

        app.openPluginAlbum("fixture", "al-1", "Disco")
        compare(app.pluginDetailBack.length, 1)
        api.pluginDetailReady("fixture", "album", "al-1", {
            album: { remoteId: "al-1", title: "Disco", artists: ["Artista"], year: 2024 },
            tracks: []
        })
        compare(app.pluginDetail.kind, "album")
        compare(app.pluginDetail.title, "Disco")
        verify(app.pluginDetail.subtitle.indexOf("2024") >= 0)
        app.closePluginDetail()
        compare(app.pluginDetail.kind, "artist")
        app.closePluginDetail()
        compare(app.pluginDetail, null)

        app.openPluginRadio("fixture", "track", "t-1", "Pista · Radio")
        api.pluginDetailReady("fixture", "radio-track", "t-1", {
            tracks: [{ remoteId: "t-2", title: "Siguiente", artists: ["Artista"] }]
        })
        compare(app.pluginDetail.kind, "radio")
        compare(app.pluginDetail.requestKind, "radio-track")
        compare(app.pluginDetail.tracks.length, 1)
        verify(app.pluginDetail.subtitle.indexOf("Radio") >= 0)

        app.openPluginRelated("fixture", "t-1", "Pista")
        api.pluginDetailReady("fixture", "related", "t-1", {
            tracks: [], otherVersions: [], albums: [], artists: [], playlists: []
        })
        compare(app.pluginDetail.kind, "related")
        verify(app.pluginDetail.subtitle.indexOf("Relacionado") >= 0)

        app.closePluginDetail()
        app.openPluginPlaylist("fixture", "pl-1", "Lista")
        api.pluginDetailReady("fixture", "playlist", "pl-1", {
            playlist: { remoteId: "pl-1", title: "Lista", trackCount: 2 },
            // Core signals expose QVariantList as a Qt sequence, not a JS Array.
            tracks: { length: 1, 0: { remoteId: "t-3", title: "Una", artists: ["Artista"] } },
            incomplete: true
        })
        compare(app.pluginDetail.kind, "playlist")
        verify(app.pluginDetail.incomplete)
        compare(app.pluginDetail.subtitle, "2 pistas")
        compare(app.pluginDetail.tracks.length, 1)
        compare(app.pluginDetail.tracks[0].title, "Una")
    }

    function prepareRemote(online) {
        api.settings = Object.assign({}, api.settings, {internetEnabled: online})
        api.plugins = [{id: "fixture", enabled: true,
                        manifest: {id: "fixture", name: "Fixture",
                                   capabilities: ["stream", "lyrics"], runtime: "http"}}]
        api.queue = [
            {trackId: 11, path: "A.wav", title: "Local"},
            {trackId: 0, path: "plugin://fixture/Ab2", title: "Remota", artist: "Nube", durationMs: 180000},
            {trackId: 0, path: "plugin://fixture/ab2", title: "Otra", artist: "Nube", durationMs: 180000}
        ]
        select(1)
        app.openNowPlaying()
        compare(api.providerLyricCalls.length, 1)
    }

    function timedCandidate() {
        return {lrc: "[00:00.00]Versión con tiempos",
                lyrics: Object.assign(synced("Versión con tiempos"), {source: "lrclib"})}
    }

    function test_automatic_provider_one_publication_data() {
        return [
            {tag: "synced-provider", provider: "synced", compareResult: "none"},
            {tag: "synced-metadata", provider: "plain", compareResult: "synced"},
            {tag: "plain-final", provider: "plain", compareResult: "empty"},
            {tag: "plain-on-denial", provider: "plain", compareResult: "error"},
            {tag: "plain-on-revocation", provider: "plain", compareResult: "revoked"},
            {tag: "plain-offline", provider: "plain", compareResult: "offline"},
            {tag: "only-plain-metadata", provider: "empty", compareResult: "plain"},
            {tag: "no-candidate-retry", provider: "failure", compareResult: "empty"}
        ]
    }

    function test_automatic_provider_one_publication(row) {
        prepareRemote(row.compareResult !== "offline")
        verify(app.canCompareRemoteLyrics)
        const path = "plugin://fixture/Ab2"
        // Any speculative LRCLIB call while the plugin is still in flight is a failure.
        wait(370)
        compare(api.lyricComparisons.length, 0)
        verify(app.lyricsLoading)
        const supplied = row.provider === "synced" ? synced("Sincronizada por proveedor")
            : row.provider === "plain" ? {text: "Texto de proveedor", footer: "Créditos"}
            : {}
        api.pluginLyricsReady(1, path, supplied, row.provider === "failure" ? "Sin conexión" : "")
        if (row.compareResult === "offline" || row.compareResult === "none") {
            compare(app.lyricsData.text, supplied.text)
            compare(publications, [supplied.text])
            compare(api.lyricComparisons.length, 0)
        } else {
            tryVerify(() => api.lyricComparisons.length === 1)
            verify(app.lyricsLoading)
            compare(publications, [])
            if (row.compareResult === "revoked")
                api.settings = Object.assign({}, api.settings, {internetEnabled: false})
            const alt = row.compareResult === "synced" || row.compareResult === "revoked"
                ? [timedCandidate()] : row.compareResult === "plain"
                ? [{lrc: null, lyrics: {source: "lrclib", isSynced: false, text: "Texto de metadatos"}}] : []
            api.lyricComparisonReady(1, alt, row.compareResult === "error" ? "403" : "")
            const text = row.compareResult === "synced" ? timedCandidate().lyrics.text
                : row.compareResult === "plain" ? "Texto de metadatos" : supplied.text
            if (text) {
                compare(app.lyricsData.text, text)
                compare(publications, [text])
            } else {
                verify(!app.lyricsData.text)
                compare(publications, [])
            }
            compare(api.appliedLyricVersions.length,
                    row.compareResult === "synced" || row.compareResult === "plain" ? 1 : 0)
            if (row.compareResult === "synced")
                compare(api.savedRemote[0].lrc, "Texto de proveedor")
            if (text === "Texto de proveedor")
                compare(app.lyricsData.footer, "Créditos")
        }
        verify(!app.lyricsLoading)
        wait(370)
        compare(api.providerLyricCalls.length, 1)
        compare(api.lyricComparisons.length,
                row.compareResult === "offline" || row.compareResult === "none" ? 0 : 1)
    }

    function test_automatic_avoids_plain_then_timed_when_explicit_lookup_finishes_first() {
        prepareRemote(true)
        verify(app.openLyricsSearch())
        api.lyricComparisonReady(1, [timedCandidate()], "")
        compare(publications, [])
        verify(app.lyricsLoading)
        api.pluginLyricsReady(1, "plugin://fixture/Ab2", {text: "Texto de proveedor"}, "")
        compare(publications, [timedCandidate().lyrics.text])
        compare(api.savedRemote[0].lrc, "Texto de proveedor")
    }

    function test_automatic_disregards_comparison_on_track_change() {
        prepareRemote(true)
        api.pluginLyricsReady(1, "plugin://fixture/Ab2", {text: "Pista anterior"}, "")
        compare(api.lyricComparisons.length, 1)
        compare(publications, [])
        select(2)
        api.lyricComparisonReady(1, [timedCandidate()], "")
        compare(api.appliedLyricVersions.length, 0)
        compare(api.savedRemote.length, 0)
        compare(publications, [])
        verify(app.lyricsLoading)
        api.pluginLyricsReady(2, "plugin://fixture/ab2", synced("Pista actual"), "")
        compare(publications, ["Pista actual"])
        verify(!app.lyricsLoading)
    }

    function test_local_publishes_final_once_data() {
        return [{tag: "native-lrclib-plain", source: "lrclib", reply: "native"},
                {tag: "native-no-match", source: "none", reply: "native"},
                {tag: "saved-plain", source: "lrc", reply: "native"},
                {tag: "embedded-sync", source: "embedded", reply: "synced"},
                {tag: "embedded-timeout", source: "embedded", reply: "error"}]
    }

    function test_local_publishes_final_once(row) {
        select(0)
        app.openNowPlaying()
        const text = row.source === "none" ? "" : "Primera versión"
        api.lyricsResponse(1, 11, "lyrics", {source: row.source, text}, "")
        if (row.reply !== "native") {
            compare(publications, [])
            verify(app.lyricsLoading)
            compare(api.lyricComparisons.length, 1)
            api.lyricComparisonReady(1, row.reply === "synced" ? [timedCandidate()] : [],
                                     row.reply === "error" ? "timeout" : "")
        }
        compare(publications, text ? [row.reply === "synced" ? timedCandidate().lyrics.text : text] : [])
        verify(!app.lyricsLoading)
        wait(370)
        compare(api.lookups.length, 1)
        compare(api.lyricComparisons.length, row.reply === "native" ? 0 : 1)
    }

    function test_automatic_leaves_saved_remote_as_first_version() {
        api.savedByPath = {
            "plugin://fixture/Ab2": {source: "lrc", text: "Guardada por mí", isSynced: false}
        }
        api.plugins = [{id: "fixture", enabled: true,
                        manifest: {id: "fixture", name: "Fixture",
                                   capabilities: ["stream", "lyrics"], runtime: "http"}}]
        api.queue = [{trackId: 0, path: "plugin://fixture/Ab2",
                      title: "Remota", artist: "Nube", durationMs: 180000}]
        select(0)
        app.openNowPlaying()
        compare(app.lyricsData.text, "Guardada por mí")
        wait(370)
        compare(api.providerLyricCalls.length, 0)
        compare(api.lyricComparisons.length, 0)
        compare(api.appliedLyricVersions.length, 0)
    }


}
