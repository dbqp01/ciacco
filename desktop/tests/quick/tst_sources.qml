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
        verify(itemNamed("sourcesEmptyInstalled"))
        const discover = itemNamed("sourcesEmptyDiscover")
        verify(!!discover && discover.text === "Descubrir fuentes")
        capture("fuentes-vacias")
    }

    function test_offline_keeps_the_source_but_disables_online_actions() {
        const path = fixture.createHomePluginFixture(true)
        verify(path && app.installPluginPath(path))
        tryCompare(app, "pluginInstalling", false, 10000)
        const id = "fixture-home"
        app.go("sources")
        tryVerify(() => !!itemNamed("sourceStatus-" + id))
        compare(itemNamed("sourceStatus-" + id).text, "Desactivada")
        verify(!itemNamed("pluginExplore-" + id).enabled)
        verify(app.setPluginEnabled(id, true))
        tryVerify(() => !!app.pluginHomeFor(id).feed.shelves.length)
        tryVerify(() => itemNamed("sourceStatus-" + id)?.text === "Activa")
        const explore = itemNamed("pluginExplore-" + id)
        verify(explore.enabled)
        verify(itemNamed("sourcePermissionsHeading-" + id) === null)
        const details = itemNamed("sourceDetails-" + id)
        verify(details && details.enabled)
        details.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => itemNamed("sourcePermissionsHeading-" + id)?.text === "Permisos de conexión")
        const permissions = itemNamed("sourcePermissionsHeading-" + id)
        verify(waitForRendering(permissions))
        verify(explore.mapToItem(win.contentItem, 0, 0).y < permissions.mapToItem(win.contentItem, 0, 0).y)
        verify(details.activeFocus)
        const permission = itemNamed("sourcePermissions-" + id).text
        verify(permission.startsWith("No se conecta a ningún servidor externo."))
        verify(permission.includes("no se conserva al cerrar Ciacco."))
        keyClick(Qt.Key_Return)
        tryVerify(() => itemNamed("sourcePermissions-" + id) === null)
        verify(app.setSetting("internetEnabled", false))
        tryVerify(() => itemNamed("sourceStatus-" + id)?.text === "Sin Internet")
        verify(!!itemNamed("sourcesOfflineHint"))
        verify(!itemNamed("pluginExplore-" + id).enabled)
        verify(itemNamed("sourceEnable-" + id).checked && itemNamed("sourceEnable-" + id).enabled)
        verify(!itemNamed("sourcesEmptyInstalled"))
        try {
            for (const size of [{w: 960, h: 620}, {w: 1400, h: 850}]) {
                win.width = size.w
                win.height = size.h
                waitForPolish(win)
                waitForRendering(itemNamed("sourcesIntroduction"), 500)
                const intro = itemNamed("sourcesIntroduction")
                verify(intro.width > 0 && !intro.truncated)
                const action = itemNamed("sourcesInternetSettings")
                const p = action.mapToItem(win.contentItem, 0, 0)
                verify(p.x >= 0 && p.y >= 0 && p.x + action.width <= win.width
                       && p.y + action.height <= win.height - Theme.footerHeight)
                capture("fuentes-offline-" + size.w)
            }
            mouseClick(itemNamed("sourcesInternetSettings"))
            tryCompare(app, "settingsTab", 6)
            tryVerify(() => !!itemNamed("settingsInternetEnabled"))
        } finally {
            verify(app.setSetting("internetEnabled", true))
        }
    }

    function test_permissions_and_consent_are_available_before_install() {
        win.width = 960
        win.height = 620
        const id = "session-preview"
        const original = app.bundledPlugins
        app.bundledPlugins = [{ id, name: "Fuente temporal", sessionOnly: true,
            capabilities: ["search"], allowedDomains: ["fixture.invalid"], license: "Fixture",
            description: ("Descripción completa del catálogo de prueba. ").repeat(10) }].concat(original)
        try {
            app.go("sources")
            tryVerify(() => itemNamed("pluginConsent-" + id) !== null)
            const consent = itemNamed("pluginConsent-" + id)
            const install = itemNamed("pluginInstall-" + id)
            const details = itemNamed("sourceDetails-" + id)
            verify(!consent.checked && !install.enabled && !details.panelOpen)
            verify(itemNamed("sourcePermissions-" + id).text.includes("fixture.invalid"))
            compare(itemNamed("sourceLicense-" + id).text, "Licencia: Fixture")
            const description = itemNamed("sourceDescription-" + id)
            verify(waitForRendering(description))
            verify(description.truncated)
            details.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryCompare(description, "truncated", false)
            compare(description.text, app.bundledPlugins[0].description)
            keyClick(Qt.Key_Return)
            tryCompare(description, "truncated", true)
            verify(!details.panelOpen && !install.enabled)
            consent.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            tryCompare(install, "enabled", true)
            keyClick(Qt.Key_Space)
            tryCompare(install, "enabled", false)
            verify(!app.pluginById(id))
        } finally {
            app.bundledPlugins = original
        }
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
