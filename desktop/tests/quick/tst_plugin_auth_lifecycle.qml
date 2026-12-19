pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

// The real native bridge and a loopback account provider. No user credentials.
FolderCase {
    id: qa
    name: "PluginAuthLifecycle"
    readonly property var app: win.store
    readonly property string sourceId: "fixture-account-music"
    property string sourcePath: ""

    SignalSpy { id: libraryReads; target: core; signalName: "pluginUserLibraryReady" }
    SignalSpy { id: authReplies; target: core; signalName: "pluginAuthReady" }

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(app.setSetting("autoCheckUpdates", false))
        verify(app.setSetting("pluginCatalogueOnline", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        sourcePath = fixture.createNativeAccountPluginFixture(false)
        if (!sourcePath) skip("Requires the isolated loopback account fixture")
    }

    function installSource() {
        verify(app.installPluginPath(sourcePath))
        tryVerify(() => !!app.pluginById(sourceId) && !app.pluginInstalling, 10000)
        verify(app.setPluginEnabled(sourceId, true))
        tryCompare(app, "pluginInstalling", false)
    }

    function ready() {
        tryVerify(() => app.pluginAccountAccess(sourceId, "likes") === "ready", 10000)
        verify(app.pluginLibraryImportAvailable(sourceId))
        verify(!app.pluginAuthPending[sourceId])
    }

    function retired() {
        for (const map of [app.pluginAuthStates, app.pluginAuthPending,
                           app.pluginAuthBusy, app.pluginAuthChecked])
            verify(!Object.prototype.hasOwnProperty.call(map, sourceId), "Retired account must not survive")
    }

    function cleanup() {
        app.go("home")
        if (app.pluginById(sourceId)) app.uninstallPlugin(sourceId)
        tryVerify(() => !app.pluginById(sourceId))
        compare(libraryReads.count, 0, "Lifecycle checks must not read or import a private library")
    }

    function test_same_session_reinstall_restores_import_action() {
        win.width = 1917
        win.height = 1023
        for (let attempt = 0; attempt < 2; ++attempt) {
            installSource()
            ready()
            app.go("sources")
            tryVerify(() => !!itemNamed("sourceDetails-" + sourceId))
            const details = itemNamed("sourceDetails-" + sourceId)
            waitForPolish(win)
            details.forceActiveFocus(Qt.TabFocusReason)
            tryCompare(details, "activeFocus", true)
            keyClick(Qt.Key_Return)
            tryVerify(() => !!itemNamed("sourceImportLikes-" + sourceId)?.enabled, 5000)
            app.go("home")
            app.uninstallPlugin(sourceId)
            retired()
        }
    }

    function test_disable_rejects_pending_reply_and_enable_rechecks() {
        installSource()
        ready()
        verify(app.refreshPluginAuth(sourceId))
        const oldRequest = app.pluginAuthPending[sourceId]
        verify(oldRequest > 0)
        verify(app.setPluginEnabled(sourceId, false))
        retired()
        // Deliver exactly the signal an already queued request can emit.
        core.pluginAuthReady(oldRequest, sourceId, {authenticated:true, libraryImportAvailable:true})
        core.pluginAuthFailed(oldRequest, sourceId, "Old response")
        retired()
        verify(!app.pluginLibraryImportAvailable(sourceId))
        const beforeReplies = authReplies.count
        verify(app.setPluginEnabled(sourceId, true))
        tryVerify(() => authReplies.count > beforeReplies, 10000)
        ready()
    }

    function test_configuration_rechecks_and_rejects_old_request() {
        installSource()
        ready()
        verify(app.refreshPluginAuth(sourceId))
        const oldRequest = app.pluginAuthPending[sourceId]
        verify(oldRequest > 0)
        const beforeReplies = authReplies.count
        verify(app.setPluginConfig(sourceId, true, {fixtureAccount:"changed"}))
        verify(app.pluginAuthPending[sourceId] !== oldRequest)
        core.pluginAuthReady(oldRequest, sourceId, {authenticated:false, state:"idle"})
        core.pluginAuthFailed(oldRequest, sourceId, "Old configuration")
        tryVerify(() => authReplies.count > beforeReplies, 10000)
        ready()
        compare(app.pluginAuthFor(sourceId).error, "")
    }

    function test_import_feedback_is_provider_neutral_and_matches_session() {
        installSource()
        ready()
        app.setPluginAuthRecord(sourceId, {authenticated:false, state:"idle"})
        compare(app.pluginLibraryImportMessage(sourceId),
                "Conecta tu cuenta en Plugins para importar tu biblioteca.")
        verify(!app.importPluginLikes(sourceId))

        app.setPluginAuthRecord(sourceId, {
            authenticated:true, state:"connected", method:"oauth", libraryImportAvailable:false
        })
        compare(app.pluginLibraryImportMessage(sourceId),
                "Esta sesión no permite importar tu biblioteca. Revisa la cuenta conectada en Plugins.")
        verify(!app.importPluginLikes(sourceId))

        // The protocol name does not determine which features a session offers.
        app.setPluginAuthRecord(sourceId, {
            authenticated:true, state:"connected", method:"oauth", libraryImportAvailable:true
        })
        verify(app.pluginLibraryImportAvailable(sourceId))
        // Do not import: checking availability must not read a private library.
    }

    function test_prune_also_clears_checked_and_pending_without_a_record() {
        // A status request need not have produced a record before uninstall.
        app.pluginAuthChecked = Object.assign({}, app.pluginAuthChecked, {[sourceId]:true})
        app.pluginAuthPending = Object.assign({}, app.pluginAuthPending, {[sourceId]:987654})
        app.pluginAuthBusy = Object.assign({}, app.pluginAuthBusy, {[sourceId]:true})
        app.syncPluginAuthChecks()
        retired()
        core.pluginAuthReady(987654, sourceId, {authenticated:true, libraryImportAvailable:true})
        retired()
    }
}
