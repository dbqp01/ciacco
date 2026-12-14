pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "SourcesHub"
    readonly property var app: win.store

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        tryCompare(app, "onboardingOpen", false)
        Theme.motion = false
    }

    function init() {
        Theme.motion = false
        win.width = 1280
        win.height = 800
        win.requestActivate()
    }

    function cleanup() {
        app.go("home")
    }

    function test_hub_shows_included_sources_without_marketplace_fetch() {
        app.go("sources")
        tryVerify(() => itemNamed("sourcesView") !== null)
        const view = itemNamed("sourcesView")
        tryVerify(() => view.bundled.length >= 2)
        const ids = view.bundled.map(plugin => plugin.id)
        verify(ids.includes("internet-radio"), ids.join(","))
        verify(ids.includes("audius"), ids.join(","))
        verify(withText("Internet Radio") !== null)
        verify(withText("Audius") !== null)
        // The catalog is embedded; opening the hub never touches registries.
        compare(app.marketplacePlugins.length, 0)
        compare(app.marketplaceLoading, false)
        capture("sources-included")
    }

    function test_session_only_source_needs_consent() {
        app.go("sources")
        tryVerify(() => itemNamed("sourcesView") !== null)
        const view = itemNamed("sourcesView")
        tryVerify(() => view.bundled.some(plugin => plugin.id === "audius"))
        const audius = view.bundled.find(plugin => plugin.id === "audius")
        compare(audius.sessionOnly, true)
        waitForPolish(win)
        const install = itemNamed("pluginInstall-audius")
        verify(install !== null)
        // Audius refuses to install until the consent switch is turned on.
        compare(install.enabled, false)
        install.triggerAction()
        tryCompare(app, "pluginInstalling", false)
        compare(app.plugins.some(info => info.manifest && info.manifest.id === "audius" && info.enabled), false)
        const consent = itemNamed("pluginConsent-audius")
        verify(consent !== null)
        mouseClick(consent)
        tryCompare(consent, "checked", true)
        tryCompare(install, "enabled", true)
        install.triggerAction()
        tryCompare(app, "pluginInstalling", false)
        tryVerify(() => app.pluginById("audius")?.enabled === true)
        const toggle = () => itemNamed("pluginEnabled-audius")
        tryVerify(() => !!toggle() && toggle().checked)
        toggle().activate()
        tryVerify(() => !app.pluginById("audius").enabled)
        tryVerify(() => !!toggle() && !toggle().enabled)
        capture("sources-disabled")
        verify(!app.setPluginEnabled("audius", true))
        itemNamed("pluginConsent-audius").activate()
        tryVerify(() => toggle().enabled)
        toggle().activate()
        tryVerify(() => app.pluginById("audius").enabled)
        app.uninstallPlugin("audius")
        tryVerify(() => !app.pluginById("audius"))
    }
}
