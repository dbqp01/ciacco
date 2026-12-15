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
        tryVerify(() => view.bundled.length === 1)
        const ids = view.bundled.map(plugin => plugin.id)
        verify(ids.includes("internet-radio"), ids.join(","))
        verify(!ids.includes("audius"), ids.join(","))
        verify(withText("Internet Radio") !== null)
        verify(itemNamed("pluginInstall-audius") === null)
        // Opening Fuentes defaults to installed sources, independent of discovery.
        verify(itemNamed("sourcesDiscoverTab").enabled)
        verify(itemNamed("sourcesDiscoverPane") === null)
        compare(app.marketplacePlugins.length, 0)
        compare(app.marketplaceLoading, false)
    }

    function test_download_destination_uses_active_profile() {
        app.go("sources")
        tryVerify(() => itemNamed("pluginDownloadsPath") !== null)
        const label = itemNamed("pluginDownloadsPath")
        verify(label.visible)
        const base = shell.appDataDir.replace(/\\/g, "/").replace(/\/+$/, "")
        const displayed = label.text.replace(/\\/g, "/")
        compare(displayed, base + "/downloads")
        verify(itemNamed("pluginDownloadsNotice").visible)
    }
}
