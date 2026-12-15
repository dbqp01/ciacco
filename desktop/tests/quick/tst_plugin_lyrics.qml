pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "PluginLyrics"
    when: windowShown
    property var app
    property var api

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
                function requestLyrics(trackId, force) {
                    lookups = lookups.concat([trackId])
                    return lookups.length
                }
                function requestAlignment(trackId, payload) {
                    alignments = alignments.concat([trackId])
                    return {requestId: 100 + alignments.length}
                }

                signal lyricsResponse(var requestId, var trackId, var kind, var lyrics, var error)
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
                signal pluginSearchReady(var pluginId, var result)
                signal pluginSearchFailed(var pluginId, var error)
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

    function init() {
        app = createTemporaryObject(offline, null)
        verify(!!app)
        api = app.core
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

    function verifyRemote() {
        compare(app.lyricsTrackId, -1)
        verify(!app.hasSyncedLyrics && !app.lyricsLoading && !app.lyricsAligning)
        verify(!app.lyricsData.text)
        compare(app.lyricsError, "")
        compare(app.lyricsAlignmentState, "idle")
        compare(app.lyricsAlignmentStatus, "Esta fuente no ofrece letras")
    }

    function test_never_request_unindexed_plugin() {
        select(1)
        app.openNowPlaying()
        app.ensureLyrics(true)
        app.requestLyrics(true)
        app.requestAlignment(true, true)
        compare(api.lookups.length, 0)
        compare(api.alignments.length, 0)
        verifyRemote()
        const view = createTemporaryObject(scene, frame.contentItem)
        verify(!!view)
        const label = findChild(view, "nowLyricsUnavailable")
        const menu = findChild(view, "lyricsAssistantTrigger")
        verify(!!label && !!menu)
        tryVerify(() => label.visible && !menu.visible)
        compare(label.text, "Esta fuente no ofrece letras")
        compare(label.color, Theme.textSecondary)
        select(2)
        verifyRemote()
        compare(api.lookups.length, 0)
        select(0)
        compare(api.lookups.join(","), "11")
        api.lyricsResponse(1, 11, "lyrics", synced("Local"), "")
        tryVerify(() => menu.visible && !label.visible)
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
        verifyRemote()
        api.lyricsResponse(2, 11, "lyrics", synced("Nueva"), "")
        verifyRemote()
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
}
