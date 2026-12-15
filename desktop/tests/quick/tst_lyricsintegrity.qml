pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "LyricsIntegrity"
    when: windowShown
    property var app
    property var api

    // The real Store with controlled out-of-order bridge responses. No files, provider or user profile.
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

    function synced(text, timeMs) {
        return {text: text, isSynced: true, hasWordTiming: true,
                lines: [{timeMs: timeMs, text: text, words: [{timeMs: timeMs, text: text}]}]}
    }

    function init() {
        app = createTemporaryObject(offline, null)
        verify(!!app)
        api = app.core
        api.library = {tracks: [{id: 11, path: "Demo.wav", title: "Demo", artists: ["Luz"]}]}
        api.player = {trackId: 11, paused: true}
        compare(app.currentId, 11)
        app.forgetLyricsFetch(11)
        app.cacheLyricsResult(11, synced("Mi letra", 100))
        compare(app.lyricLines[0].timeMs, 100)
    }

    function test_preservation_notice_keeps_active_reference_and_does_not_realign() {
        app.requestLyrics(true)
        const sent = app.lyricsFetches[11].requestId
        verify(app.lyricsLoading)
        api.lyricsResponse(sent, 11, "lyrics", {},
                           "Conservé tu letra guardada. Ábrela en Lyrics Studio.")
        compare(app.lyricsLoading, false)
        compare(app.lyricsData.text, "Mi letra")
        compare(app.lyricLines[0].timeMs, 100)
        compare(app.lyricsCache[11].text, "Mi letra")
        verify(app.lyricsError.includes("Lyrics Studio"))
        compare(api.alignments.length, 0)
    }

    function test_manual_save_rejects_a_pre_save_online_response() {
        app.requestLyrics(true)
        const sent = app.lyricsFetches[11].requestId
        // Studio has committed the local edit while HTTP is still in flight.
        app.cacheLyricsResult(11, synced("Edición guardada", 570))
        api.lyricsSaved(11, "Demo.lrc")
        compare(app.lyricsLoading, false)
        verify(app.lyricsFetches[11] === undefined)
        api.lyricsResponse(sent, 11, "lyrics",
                           {text: "No aplicar", isSynced: true, lines: [{timeMs: 300, text: "No aplicar"}]}, "")
        compare(app.lyricsData.text, "Edición guardada")
        compare(app.lyricsData.savedLrcPath, "Demo.lrc")
        compare(app.lyricLines[0].words[0].timeMs, 570)
        compare(api.alignments.length, 0)
    }
}
