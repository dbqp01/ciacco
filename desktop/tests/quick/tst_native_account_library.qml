pragma ComponentBehavior: Bound
import QtQuick
import QtTest
// Real Main → Store → C++ bridge → Rust → synthetic, loopback-only provider.
FolderCase {
    id: qa
    name: "NativePluginAccountLibrary"
    readonly property var app: win.store
    readonly property string musicSource: "fixture-account-music"
    readonly property string deniedSource: "fixture-account-denied"

    Component {
        id: replies
        SignalSpy { target: core; signalName: "pluginUserLibraryReady" }
    }

    function visit(name, keyboard) {
        tryVerify(() => !!itemNamed(name)?.enabled, 6000, "Expected an enabled " + name)
        const control = itemNamed(name)
        if (keyboard) {
            control.forceActiveFocus(Qt.TabFocusReason)
            tryCompare(control, "activeFocus", true)
        }
        waitForPolish(win)
        tryVerify(() => {
            const center = control.mapToItem(win.contentItem, control.width / 2, control.height / 2)
            return control.visible && control.enabled && control.width > 0 && control.height > 0
                && center.x >= 0 && center.x < win.width && center.y >= 0 && center.y < win.height
        }, 1500, name + " should be inside the window")
        if (keyboard) keyClick(Qt.Key_Return)
        else mouseClick(control)
    }

    function install(path, id) {
        verify(app.installPluginPath(path))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(app.pluginById(id) && !app.pluginById(id).enabled)
        verify(app.setPluginEnabled(id, true))
        tryVerify(() => app.pluginById(id)?.enabled, 8000)
    }

    function test_read_only_library_timeout_and_playback() {
        const validPlugin = fixture.createNativeAccountPluginFixture(false)
        const deniedPlugin = fixture.createNativeAccountPluginFixture(true)
        if (!validPlugin || !deniedPlugin) skip("Requires the two isolated loopback account fixtures")
        verify(app.isReady, app.bootError)
        verify(typeof core.requestPluginUserLibrary === "function", "Native read-only library bridge must be linked")
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        app.finishOnboarding()
        verify(app.setSetting("autoCheckUpdates", false))
        verify(app.setSetting("pluginCatalogueOnline", false))
        verify(app.setSetting("internetEnabled", true))
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        verify(app.addFolder(musicFolder))
        tryCompare(app, "trackCount", 1, 10000)
        compare(app.tracks[0].title, "Primer acorde")
        compare(app.favoriteTracks.length, 0)
        compare(app.customPlaylists.length, 0)

        install(validPlugin, musicSource)
        install(deniedPlugin, deniedSource)
        tryVerify(() => app.pluginAccountAccess(musicSource, "playlists") === "ready", 10000)
        tryVerify(() => app.pluginAccountAccess(deniedSource, "likes") === "denied", 10000)
        const spy = createTemporaryObject(replies, null)
        verify(spy && spy.valid)

        app.setLibraryTab("playlists")
        visit("pluginPersonalPlaylists", true)
        let panel = itemNamed("accountCollectionPanel")
        verify(!!panel)
        compare(panel.rows.length, 0)
        compare(spy.count, 0, "Opening Mis listas must not read an account")
        verify(!itemNamed("catalogueFrom-playlists"))
        visit("accountSource-" + musicSource, true)
        tryVerify(() => panel.rows.length === 1 && !panel.loading, 10000)
        compare(panel.rows[0].title, "Primera lista privada")
        compare(panel.rows[0].trackCount, 2)
        compare(panel.nextPage, 1)
        verify(itemNamed("accountCollectionNoPlaylistDetail")?.text.includes("no puede abrir"))
        verify(!itemNamed("accountCollectionPlay-0"))
        compare(spy.count, 1)
        compare(typeof spy.signalArguments[0][0], "string")
        compare(spy.signalArguments[0][1], musicSource)
        compare(spy.signalArguments[0][2], "playlists")
        compare(Number(spy.signalArguments[0][3]), 0)
        capture("nativo-cuenta-listas-privadas")

        const startedAt = Date.now()
        visit("accountCollectionMore")
        tryVerify(() => panel.failedPage === 1 && !panel.loading, 40000, "Failed page must become retryable")
        console.info("Account fixture first page-1 failure after " + (Date.now() - startedAt) + " ms")
        compare(panel.rows.length, 1, "A failed next page must leave the first page visible")
        tryVerify(() => !!itemNamed("accountCollectionRetryPage"))
        visit("accountCollectionRetryPage")
        tryVerify(() => panel.rows.length === 2 && !panel.loading, 10000)
        compare(panel.rows[1].title, "Segunda lista privada")
        compare(panel.nextPage, null)
        compare(app.customPlaylists.length, 0)
        compare(app.trackCount, 1)
        compare(app.queue.length, 0)

        visit("accountCollectionBack", true)
        tryVerify(() => !itemNamed("accountCollectionPanel") && !!itemNamed("localPlaylistsTitle"))
        app.setLibraryTab("favorites")
        visit("pluginPersonalLikes", true)
        panel = itemNamed("accountCollectionPanel")
        verify(!!panel)
        const previousReplies = spy.count
        visit("accountSource-" + deniedSource)
        tryVerify(() => itemNamed("accountCollectionStatus")?.text.includes("no da acceso"))
        verify(!itemNamed("accountCollectionLoad"))
        compare(app.requestPluginAccountCollection(deniedSource, "likes", 0), "")
        compare(spy.count, previousReplies, "No bridge call for a contradictory authentication status")
        const deniedToken = core.requestPluginUserLibrary(deniedSource, "likes", 0)
        verify(typeof deniedToken === "string" && !!deniedToken)
        tryCompare(spy, "count", previousReplies + 1, 10000)
        const rejected = spy.signalArguments[previousReplies]
        compare(rejected[0], deniedToken)
        compare(rejected[1], deniedSource)
        verify(rejected[5].length > 0)
        compare(panel.rows.length, 0)

        visit("accountSource-" + musicSource)
        tryVerify(() => panel.rows.length >= 2 && !panel.loading, 10000)
        compare(panel.rows[0].title, "Primer acorde")
        compare(panel.rows[1].title, "Pista de la cuenta")
        verify(!itemNamed("accountCollectionPlay-2"), "The row without a valid remote ID must not offer play")
        compare(app.favoriteTracks.length, 0, "Reading a matching song cannot mark a local favorite")
        compare(app.trackCount, 1)
        compare(app.queue.length, 0, "Reading does not start playback")
        capture("nativo-cuenta-me-gusta")
        visit("accountCollectionPlay-0", true)
        tryVerify(() => app.currentTrack?.path === "plugin://" + musicSource + "/first", 10000)
        compare(Array.from(app.queue).map(row => row.path).join("|"),
                "plugin://" + musicSource + "/first|plugin://" + musicSource + "/last")
        compare(app.favoriteTracks.length, 0)
        compare(app.trackCount, 1)
        compare(app.customPlaylists.length, 0)
        app.pause()
    }
}
