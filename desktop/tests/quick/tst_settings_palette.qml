pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "SettingsPalette"
    when: windowShown
    readonly property var engine: core
    readonly property string realCover: shell.localFolderPath(musicFolder) + ".palette.png"
    readonly property string otherCover: realCover + ".other"
    property var app
    property var api

    Window {
        id: cover
        flags: Qt.FramelessWindowHint | Qt.Window
        width: 96
        height: 96
        color: "#da352b"
        visible: true
    }

    // Only the PNG generated in our temporary test directory reaches Rust.
    // All invalid, remote and late responses use the isolated bridge.
    Component {
        id: offline
        Store {
            property QtObject core: QtObject {
                property var player: ({ trackId: -1 })
                property var queue: []
                property var progress: ({})
                property var settings: ({ autoCheckUpdates: false, downloadArtistInformation: false,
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
                property var requests: []
                property var replies: ({})
                function coverPalette(key) {
                    requests = requests.concat([key])
                    const result = key === qa.realCover ? qa.engine.coverPalette(key) : replies[key] || ({})
                    // The desktop bridge both emits a ready signal and returns the value.
                    coverPaletteReady(key, result)
                    return result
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

    function initTestCase() {
        verify(shell.localFolderPath(musicFolder).length > 0)
        tryCompare(cover, "visible", true)
        waitForPolish(cover)
        verify(shell.captureWindow(cover, realCover))
    }

    function init() {
        app = createTemporaryObject(offline, null)
        verify(!!app)
        api = app.core
        compare(app.appVersion, "offline")
        api.library = {tracks: [{id: 1, artworkId: realCover}, {id: 2, artworkId: otherCover},
                                {id: 3, artworkId: ""}]}
    }

    function patch(values) {
        api.settings = Object.assign({}, api.settings, values)
    }

    function accent(hex) { compare(String(Theme.accent).toLowerCase(), hex) }

    function test_no_cover_and_manual_data() {
        return ["dark", "light"].map(theme => ({tag: theme, theme}))
    }

    function test_no_cover_and_manual(data) {
        patch({theme: data.theme, followAlbumCoverColor: false})
        accent("#ededed")
        patch({followAlbumCoverColor: true})
        accent("#88c0d0")
        api.player = {trackId: 3}
        accent("#88c0d0")
        patch({fallbackAccentColor: "#f0266f"})
        accent("#f0266f")
        patch({followAlbumCoverColor: false})
        accent("#ededed")
        patch({accentColor: "#fffffa", theme: data.theme === "dark" ? "light" : "dark"})
        accent("#fffffa")
        compare(api.requests.length, 0)
    }

    function test_toggle_on_local_cover_and_reuse_cache() {
        api.player = {trackId: 1}
        compare(api.requests.length, 0)
        const expected = engine.coverPalette(realCover)
        verify(/^#[0-9a-f]{6}$/i.test(expected.accent))
        patch({followAlbumCoverColor: true})
        accent(expected.accent.toLowerCase())
        compare(api.requests.length, 1)
        compare(api.requests[0], realCover)
        patch({theme: "light", fallbackAccentColor: "#add6f0"})
        accent(expected.accent.toLowerCase())
        patch({followAlbumCoverColor: false})
        accent("#ededed")
        api.coverPaletteReady(realCover, {accent: "#12ff00"})
        accent("#ededed")
        patch({followAlbumCoverColor: true})
        accent(expected.accent.toLowerCase())
        compare(api.requests.length, 1)
    }

    function test_failed_or_stale_reply() {
        patch({followAlbumCoverColor: true})
        api.replies[otherCover] = {accent: "not a color"}
        api.player = {trackId: 2}
        tryVerify(() => api.requests.length === 1)
        accent("#88c0d0")
        patch({fallbackAccentColor: "#f78f1e"})
        accent("#f78f1e")
        api.player = {trackId: 1}
        tryVerify(() => api.requests.length === 2)
        const valid = String(Theme.accent)
        verify(valid !== "#f78f1e")
        api.coverPaletteReady(otherCover, {accent: "#112233"})
        accent(valid)
        api.player = {trackId: 2}
        accent("#f78f1e")
        app.loadCoverPalette()
        accent("#f78f1e")
        api.player = {trackId: 3}
        api.coverPaletteReady(realCover, {accent: "#112233"})
        accent("#f78f1e")
    }

    function test_atmosphere_stays_with_its_cover_and_does_not_recolor_the_accent() {
        const old = {accent: "#f2bb23", secondary: "#832e27"}
        const air = {field: "#402a51", lights: ["#dea700", "#8e383b"]}
        api.replies[otherCover] = Object.assign({}, old, {atmosphere: air})
        api.player = {trackId: 2}
        patch({theme: "dark", followAlbumCoverColor: true})
        accent(old.accent)
        tryCompare(Theme, "ambientColor", Qt.color(air.field))
        compare(Theme.coverLocalLight, Qt.color(air.lights[0]))
        compare(Theme.coverOtherLight, Qt.color(air.lights[1]))
        const dial = app.deriveBloomStops(old.accent, false, true)
        compare(Theme.bloomLowColor, dial.low)
        compare(Theme.bloomMidColor, dial.mid)
        compare(Theme.bloomHighColor, dial.high)
        compare(Theme.accentText, Theme.readableInk(Qt.color(old.accent)))

        // Another cover's asynchronous response must not leak its lights.
        api.coverPaletteReady(realCover, {accent: "#aaaacc", atmosphere: {field: "#fed800", lights: ["#ee0000"]}})
        compare(Theme.ambientColor, Qt.color(air.field))
        compare(Theme.coverOtherLight, Qt.color(air.lights[1]))
        patch({theme: "light"})
        compare(Theme.ambientColor, Qt.color(air.field))
        accent(old.accent)
        compare(api.requests.length, 1)

        patch({followAlbumCoverColor: false, accentColor: "#19acc3"})
        accent("#19acc3")
        compare(Theme.ambientColor, Qt.color(old.accent)) // historical behavior
        compare(Theme.coverLocalLight.a, 0)
        compare(Theme.coverOtherLight.a, 0)
        api.coverPaletteReady(otherCover, {accent: "#22cc00", atmosphere: {field: "#88ccdd", lights: ["#ff2211"]}})
        accent("#19acc3")

        patch({followAlbumCoverColor: true})
        compare(Theme.ambientColor, Qt.color(air.field))
        compare(api.requests.length, 1)
        api.player = {trackId: 3}
        tryCompare(Theme, "accentColor", Qt.color("#88c0d0"))
        compare(Theme.hasAmbientColor, false)
        compare(Theme.coverLocalLight.a, 0)
        compare(Theme.coverOtherLight.a, 0)
        api.coverPaletteReady(otherCover, api.replies[otherCover])
        compare(Theme.hasAmbientColor, false)
    }

    function test_absent_atmosphere_and_invalid_swatches_leave_historical_paint_available() {
        api.replies[otherCover] = {accent: "#336699", atmosphere: {field: "not hex", lights: ["#ff1244"]}}
        api.player = {trackId: 2}
        patch({followAlbumCoverColor: true})
        accent("#336699")
        compare(Theme.ambientColor, Qt.color("#336699"))
        compare(Theme.coverLocalLight.a, 0)
        compare(Theme.coverOtherLight.a, 0)
        api.coverPaletteReady(otherCover, {accent: "#336699"})
        compare(Theme.ambientColor, Qt.color("#336699"))
        compare(Theme.coverLocalLight.a, 0)
        api.coverPaletteReady(otherCover, {accent: "#336699", atmosphere: {field: "#20304b", lights: ["#ff1244", "not hex"]}})
        compare(Theme.ambientColor, Qt.color("#20304b"))
        compare(Theme.coverLocalLight, Qt.color("#ff1244"))
        compare(Theme.coverOtherLight.a, 0)
    }

    function test_do_not_open_network_sources() {
        for (const path of ["https://example.invalid/cover.png", "file://host/f.png",
                            "//host/f.png", "\\\\host\\f.png"]) {
            api.library = {tracks: [{id: 7, artworkId: path}]}
            api.player = {trackId: 7}
            patch({followAlbumCoverColor: true})
            app.loadCoverPalette()
            compare(api.requests.length, 0)
            accent("#88c0d0")
        }
    }
}
