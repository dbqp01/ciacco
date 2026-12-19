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
        // Opening Plugins defaults to installed plugins, independent of discovery.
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

    function test_installed_pane_exposes_explicit_update_check() {
        app.go("sources")
        tryVerify(() => itemNamed("sourcesCheckUpdates") !== null)
        const check = itemNamed("sourcesCheckUpdates")
        verify(check.visible && check.enabled)
        verify(itemNamed("sourcesInstalledUpdates").visible)
        compare(app.marketplaceLoading, false)
    }

    function test_plugin_nudge_setting_roundtrips_through_core() {
        const original = Number(app.settings.pluginNudgeLastShownMs || 0)
        verify(app.setSetting("pluginNudgeLastShownMs", 1700000000123))
        compare(Number(app.settings.pluginNudgeLastShownMs), 1700000000123)
        verify(app.setSetting("pluginNudgeLastShownMs", original))
    }
}
