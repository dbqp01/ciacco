import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    name: "ArtistBrowser"

    // Use the real Store against an offline bridge. Even a regression must not
    // send the synthetic artist names to a live integration.
    Component {
        id: offline
        Store {
            property QtObject core: QtObject {
                property var player: ({ trackId: -1 })
                property var queue: []
                property var progress: ({})
                property var settings: ({ autoCheckUpdates: false, downloadArtistInformation: false,
                                          reducedMotion: true, theme: "dark", onboardingVersion: 1 })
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
                property var requests: []
                function requestArtistInfo(name, days) {
                    requests = requests.concat([{name, days}])
                    return requests.length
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

    function test_artist_info_respects_download_permission() {
        const app = createTemporaryObject(offline, null)
        verify(app)
        compare(app.appVersion, "offline")
        const api = app.core
        app.openArtist("Dársena")
        app.loadArtistInfo("Dársena", false)
        compare(app.selectedArtist, "Dársena")
        compare(api.requests.length, 0)
        compare(app.artistInfoLoading, "")

        // Explicit refresh is still available. An older response belongs to
        // its own artist and cannot replace the new selection or its progress.
        app.loadArtistInfo("Dársena", true)
        compare(api.requests[0].days, 0)
        app.openArtist("Sol")
        compare(api.requests.length, 1)
        app.loadArtistInfo("Sol", true)
        compare(api.requests.length, 2)
        api.artistInfoReady("Dársena", {name: "Dársena", biography: "Uno"})
        compare(app.artistInfoFor(app.selectedArtist), null)
        compare(app.artistInfoLoading, "Sol")
        api.artistInfoReady("Sol", {name: "Sol", biography: "Dos"})
        compare(app.artistInfoLoading, "")
        compare(app.artistInfoFor(app.selectedArtist).biography, "Dos")
        app.openArtist("DÁRSENA")
        compare(app.artistInfoFor(app.selectedArtist).biography, "Uno")
        compare(api.requests.length, 2)

        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.openArtist("Sol")
        compare(api.requests.length, 2)
        app.openArtist("Niebla")
        compare(api.requests.length, 3)
        compare(api.requests[2].name, "Niebla")
        compare(api.requests[2].days, -1)
    }
}
