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
                property var changes: []
                function installPluginPath(path) { return 100 }
                property var lastInstall: ({})
                function installPlugin(url, sha) {
                    lastInstall = {url: url, sha: sha}
                    return 101
                }
                function installBundledPlugin(id) { return 102 }
                function setPluginConfig(id, enabled, patch) {
                    changes = changes.concat([{id: id, enabled: enabled, patch: patch}])
                    plugins = plugins.map(p => p.manifest.id !== id ? p
                                            : Object.assign({}, p, {enabled: enabled}))
                    return true
                }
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
                signal localAlignPrepareFinished(var error)
                signal localAlignRemoveFinished(var error)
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

    Component {
        id: sourcePanel
        SourcesView { anchors.fill: parent; store: qa.app }
    }

    function test_replaced_package_uses_installed_permissions() {
        app.bundledPlugins = [{id: "audius", name: "Audius", version: "1",
                               allowedDomains: ["api.audius.co"], sessionOnly: true}]
        const manifest = {id: "audius", name: "Alternativa", version: "2", sessionOnly: true,
                          capabilities: ["stream", "import_likes"], allowedDomains: ["example.invalid"]}
        const info = {manifest: manifest, enabled: false, matchesBundled: false, config: {token: "***"}}
        verify(app.installPluginPath("fixture.zip"))
        api.plugins = [info]
        api.pluginInstalled(info)
        const panel = createTemporaryObject(sourcePanel, frame.contentItem)
        verify(!!panel)
        compare(panel.included.length, 0)
        const named = name => item(panel, el => el.visible && el.objectName === name)
        const card = named("pluginCard-audius")
        verify(!!card && card.replacement)
        compare(card.manifest.name, "Alternativa")
        compare(card.manifest.version, "2")
        compare(card.domains.join(","), "example.invalid")
        compare(card.capabilities.join(","), "stream")
        verify(!button(card, "Privacidad").visible)
        compare(named("pluginPackageUrl").placeholder, "URL de un paquete .zip")
        const enable = named("pluginEnabled-audius")
        verify(!enable.enabled)
        enable.activate()
        verify(!app.setPluginEnabled("audius", true))
        verify(!app.setPluginConfig("audius", true, {value: 1}))
        compare(api.changes.length, 0)
        named("pluginConsent-audius").activate()
        verify(enable.enabled)
        enable.activate()
        compare(api.changes.length, 1)
        compare(Object.keys(api.changes[0].patch).length, 0)
        compare(app.likesImportSources.length, 0)
        verify(app.pluginById("audius").enabled)
        named("pluginEnabled-audius").activate()
        verify(!app.pluginById("audius").enabled)
        verify(!named("pluginEnabled-audius").enabled)
        verify(!named("pluginConsent-audius").checked)
        // Dispose the view before its temporary Store.
        panel.destroy()
        wait(0)
    }

    function test_zip_url_and_marketplace_never_auto_activate() {
        const url = "https://example.invalid/fixture.zip"
        const hash = "a".repeat(64)
        const entry = {id: "fixture", name: "Fixture", version: "1", downloadUrl: url, sha256: hash}
        const packageInfo = {manifest: {id: "fixture", version: "2", name: "Session", sessionOnly: true},
                             enabled: false, matchesBundled: false}
        api.plugins = []
        api.marketplacePlugins = [entry]
        const panel = createTemporaryObject(sourcePanel, frame.contentItem)
        const named = name => item(panel, el => el.visible && el.objectName === name)
        panel.urlDraft = url
        named("pluginInstallUrl").triggerAction()
        compare(api.lastInstall.url, url)
        compare(api.lastInstall.sha, "")
        api.plugins = [packageInfo]
        api.pluginInstalled(packageInfo)
        compare(api.changes.length, 0)
        verify(!named("pluginEnabled-fixture").enabled)
        verify(!named("pluginInstallCatalog-fixture").enabled)
        api.plugins = []
        named("pluginInstallCatalog-fixture").triggerAction()
        compare(api.lastInstall.sha, hash)
        api.plugins = [packageInfo]
        api.pluginInstalled(packageInfo)
        compare(api.changes.length, 0)
        compare(named("pluginCard-fixture").manifest.version, "2")
        verify(!named("pluginEnabled-fixture").enabled)
        panel.destroy()
        wait(0)
    }

    function test_install_consent_is_bound_to_one_bundled_request() {
        const source = {id: "audius", name: "Audius", sessionOnly: true}
        const pending = {manifest: source, enabled: false, matchesBundled: true}
        api.plugins = []
        app.bundledPlugins = [source]
        verify(!app.installBundledPlugin(source.id))
        verify(app.installBundledPlugin(source.id, true))
        verify(!app.installPlugin("https://example.invalid/fixture.zip", ""))
        api.pluginInstallFailed("Fixture")
        compare(app.pendingBundledConsent, "")
        for (const hash of ["", "f".repeat(64)]) {
            verify(app.installPlugin("https://example.invalid/fixture.zip", hash))
            api.plugins = [pending]
            api.pluginInstalled(pending)
            compare(api.changes.length, 0)
            api.plugins = []
        }
        verify(app.installBundledPlugin(source.id, true))
        const replacement = Object.assign({}, pending, {matchesBundled: false})
        api.plugins = [replacement]
        api.pluginInstalled(replacement)
        compare(api.changes.length, 0)
        api.plugins = []
        verify(app.installBundledPlugin(source.id, true))
        api.plugins = [pending]
        api.pluginInstalled(pending)
        compare(api.changes.length, 1)
        compare(api.changes[0].enabled, true)
        compare(app.pendingBundledConsent, "")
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
        const update = findChild(now, "nowArtistRefresh")
        verify(update && !update.visible && !update.enabled)
        update.triggerAction()
        compare(api.profiles.length, 0)
        const bio = findChild(now, "nowArtistBiography")
        verify(bio.visible && bio.text.includes("no consulta biografías"))
        select(1)
        now.openArtistTab()
        compare(api.profiles.join(","), "Banda")
        verify(credit().navigable && update.visible && update.enabled)
        update.triggerAction()
        compare(api.profiles.join(","), "Banda")
        select(0)
        now.openArtistTab()
        compare(api.profiles.length, 1)
        select(2)
        now.openArtistTab()
        compare(api.profiles.join(","), "Banda,Luz")
        verify(credit().navigable && update.visible && update.enabled)
        update.triggerAction()
        compare(api.profiles.join(","), "Banda,Luz")
        now.destroy()
        wait(0)
    }

    function test_all_current_artist_entry_points_restore_on_local_and_radio() {
        const dock = createTemporaryObject(dockPanel, frame.contentItem)
        const home = createTemporaryObject(homePanel, frame.contentItem)
        const settings = createTemporaryObject(preferences, frame.contentItem)
        verify(!!dock && !!home && !!settings)
        const artist = () => item(dock, child => child.objectName === "dockArtist-0")
        const lead = () => item(home, child => child.objectName === "homeLeadArtist0")
        const refresh = button(settings, "Actualizar artista actual")
        tryVerify(() => !!artist() && !!lead() && !!refresh)
        for (const slot of [0, 1, 0, 2]) {
            select(slot)
            tryVerify(() => !!artist() && !!lead())
            compare(artist().enabled, slot !== 0)
            compare(lead().enabled, slot !== 0)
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
}
