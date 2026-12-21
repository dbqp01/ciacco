import QtQuick
import QtTest
import Ciacco.Desktop

// Installed details in SourcesHub intentionally check for updates. Use a
// separate fixture profile so those requests cannot outlive their test and
// contaminate the clean-inventory contract checked here.
FolderCase {
    name: "SourcesEntry"
    readonly property var app: win.store

    function initTestCase() {
        verify(app.isReady, app.bootError)
        verify(app.finishOnboarding())
        tryCompare(app, "onboardingOpen", false)
        Theme.motion = false
        win.width = 1280
        win.height = 800
        win.requestActivate()
    }

    function test_hub_shows_included_sources_without_marketplace_fetch() {
        app.go("sources")
        tryVerify(() => itemNamed("sourcesView") !== null)
        const view = itemNamed("sourcesView")
        tryVerify(() => view.bundled.length === 1)
        const ids = view.bundled.map(plugin => plugin.id)
        verify(ids.includes("internet-radio"), ids.join(","))
        verify(!ids.includes("audius"), ids.join(","))
        verify(withText("Internet Radio") !== null)
        verify(itemNamed("pluginInstall-audius") === null)
        // Opening Plugins defaults to installed plugins, independent of discovery.
        verify(!itemNamed("sourcesDiscoverTab"))
        verify(itemNamed("sourcesDiscoverPane") === null)
        compare(itemNamed("sourcesInstalledTab").text, "Servicios")
        compare(itemNamed("sourceStatus-internet-radio").text, "No instalado")
        compare(app.marketplacePlugins.length, 0)
        compare(app.marketplaceLoading, false)
        verify(itemNamed("sourcesEmptyInstalled")?.text.includes("antes de instalarlo"))
        compare(itemNamed("sourcesCheckUpdates").text, "Ver más plugins")
        capture("fuentes-vacias")
    }

    function test_installed_pane_exposes_explicit_update_check() {
        app.go("sources")
        tryVerify(() => itemNamed("sourcesCheckUpdates") !== null)
        const check = itemNamed("sourcesCheckUpdates")
        verify(check.visible && check.enabled)
        verify(itemNamed("sourcesInstalledUpdates").visible)
        compare(app.marketplaceLoading, false)
    }
}
