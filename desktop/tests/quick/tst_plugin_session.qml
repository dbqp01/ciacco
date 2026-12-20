pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "PluginSession"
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
                property var settings: ({ autoCheckUpdates: false, downloadArtistInformation: true,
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
                function outputDevices() { return [] }
                property var profiles: []
                function requestArtistInfo(name, refresh) {
                    profiles = profiles.concat([name])
                    return profiles.length
                }
                property var lookups: []
                property var alignments: []
                property var pluginConnectCalls: []
                function requestLyrics(trackId, force) {
                    lookups = lookups.concat([trackId])
                    return lookups.length
                }
                function requestAlignment(trackId, payload) {
                    alignments = alignments.concat([trackId])
                    return {requestId: 100 + alignments.length}
                }
                function connectPlugin(pluginId) {
                    pluginConnectCalls = pluginConnectCalls.concat([pluginId])
                    return pluginConnectCalls.length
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
                signal pluginConnected(var pluginId, var info)
                signal pluginConnectionFailed(var pluginId, var error)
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
        id: nowPanel
        NowPlayingView { anchors.fill: parent; store: qa.app }
    }
    Component {
        id: dockPanel
        PlaybackBar { width: parent.width; store: qa.app }
    }
    Component {
        id: homePanel
        HomeView { anchors.fill: parent; store: qa.app }
    }
    Component {
        id: preferences
        SettingsView { anchors.fill: parent; store: qa.app }
    }

    function init() {
        app = createTemporaryObject(offline, null)
        verify(!!app)
        api = app.core
        compare(app.appVersion, "offline")
        app.settingsTab = 6
        api.library = {tracks: [{id: 11, path: "A.wav", title: "Local", artists: ["Luz"]}]}
        api.plugins = [{manifest: {id: "temporary", name: "Test", capabilities: ["stream"]}, enabled: true}]
        api.queue = [
            {trackId: 0, path: "plugin://temporary/a", title: "Remota", artist: "Nube", sessionOnly: true},
            {trackId: 0, path: "plugin://radio/b", title: "Emisora", artist: "Banda"},
            {trackId: 11, path: "A.wav", title: "Local"}
        ]
        select(0)
    }

    function select(index) {
        api.player = {trackId: api.queue[index].trackId, queueIndex: index, paused: true}
        compare(app.currentTrack.path, api.queue[index].path)
    }

    function item(root, predicate) {
        if (predicate(root)) return root
        for (const child of root.children) {
            const found = item(child, predicate)
            if (found) return found
        }
        return null
    }

    function button(root, label) {
        return item(root, child => child.text === label && typeof child.triggerAction === "function")
    }

    function test_no_secondary_profile_or_image_lookup_after_uninstall() {
        const now = createTemporaryObject(nowPanel, frame.contentItem)
        verify(!!now)
        now.openArtistTab()
        compare(api.profiles.length, 0)
        // The host's queue row outlives an uninstall. Consulting just the
        // current manifest would silently drop this restriction.
        api.plugins = []
        api.queue = api.queue.map(row => Object.assign({}, row))
        app.artistInfoCache = {nube: {biography: "Existing local profile", similarArtists: []}}
        now.openArtistTab()
        verify(!now.artistInfo)
        const credit = () => item(now, child => child.objectName === "nowArtist0")
        tryVerify(() => !!credit() && !credit().navigable)
        const update = button(now, "Actualizar")
        verify(update && !update.visible && !update.enabled)
        update.triggerAction()
        compare(api.profiles.length, 0)
        const bio = findChild(now, "nowArtistBiography")
        verify(bio.visible && bio.text.includes("no consulta biografías"))
        select(1)
        now.openArtistTab()
        compare(api.profiles.join(","), "Banda")
        verify(credit().navigable && update.visible && update.enabled)
        select(0)
        now.openArtistTab()
        compare(api.profiles.length, 1)
        select(2)
        now.openArtistTab()
        compare(api.profiles.join(","), "Banda,Luz")
        verify(credit().navigable && update.visible && update.enabled)
        now.destroy()
        wait(0)
    }

    function test_all_current_artist_entry_points_restore_on_local_and_radio() {
        const dock = createTemporaryObject(dockPanel, frame.contentItem)
        const home = createTemporaryObject(homePanel, frame.contentItem)
        const settings = createTemporaryObject(preferences, frame.contentItem)
        verify(!!dock && !!home && !!settings)
        const artist = () => item(dock, child => child.objectName === "dockArtist-0")
        const homeLead = () => item(home, child => child.objectName === "homeLeadArtist0")
        let refresh = null
        tryVerify(() => {
            refresh = button(settings, "Actualizar artista actual")
            // Settings incubates its group asynchronously; assert the same permissions only when its controls are visible.
            return !!artist() && refresh?.visible === true
        })
        for (const slot of [0, 1, 0, 2]) {
            select(slot)
            tryVerify(() => !!artist())
            compare(artist().enabled, slot !== 0)
            verify(!homeLead(), "Home must not create another current-artist entry point")
            compare(refresh.enabled, slot !== 0)
            if (slot === 0) {
                refresh.triggerAction()
                compare(api.profiles.length, 0)
            }
        }
        refresh.triggerAction()
        compare(api.profiles.join(","), "Luz")
        dock.destroy()
        home.destroy()
        settings.destroy()
        wait(0)
    }

    function test_enabled_managed_services_resume_serially_once() {
        api.plugins = [
            {
                manifest: { id: "svc-a", name: "Servicio A", capabilities: ["home"],
                            service: { executable: "a.exe" } },
                enabled: true,
                service: { installed: true, state: "stopped", running: false }
            },
            {
                manifest: { id: "svc-b", name: "Servicio B", capabilities: ["home"],
                            service: { executable: "b.exe" } },
                enabled: true,
                service: { installed: true, state: "stopped", running: false }
            },
            {
                manifest: { id: "svc-off", name: "Servicio apagado", capabilities: ["home"],
                            service: { executable: "c.exe" } },
                enabled: false,
                service: { installed: true, state: "stopped", running: false }
            }
        ]
        app.resumeEnabledServices()
        compare(api.pluginConnectCalls.join(","), "svc-a")
        compare(app.pluginConnectingId, "svc-a")
        api.pluginConnected("svc-a", {
            enabled: true,
            manifest: { id: "svc-a", name: "Servicio A", service: { executable: "a.exe" } },
            service: { installed: true, state: "running", running: true }
        })
        tryVerify(() => api.pluginConnectCalls.length === 2)
        compare(api.pluginConnectCalls.join(","), "svc-a,svc-b")
        api.pluginConnectionFailed("svc-b", "El servicio local no responde.")
        compare(app.pluginConnecting, false)
        app.resumeEnabledServices()
        compare(api.pluginConnectCalls.length, 2)
    }
}
