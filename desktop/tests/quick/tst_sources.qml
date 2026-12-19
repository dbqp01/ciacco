pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "SourcesHub"
    readonly property var app: win.store
    property string inventoryFixturePath: ""

    Component {
        id: narrowPlugins
        SourcesView {
            store: qa.app
            appDataDir: ""
            width: 510
            height: 550
        }
    }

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
        win.pluginInventoryPage = 0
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

    function test_offline_keeps_the_source_but_disables_online_actions() {
        const path = fixture.createHomePluginFixture(true)
        verify(path && app.installPluginPath(path))
        tryCompare(app, "pluginInstalling", false, 10000)
        const id = "fixture-home"
        app.go("sources")
        tryVerify(() => !!itemNamed("sourceStatus-" + id))
        compare(itemNamed("sourceStatus-" + id).text, "Desactivada")
        verify(!itemNamed("pluginExplore-" + id))
        verify(app.setPluginEnabled(id, true))
        tryVerify(() => !!app.pluginHomeFor(id).feed.shelves.length)
        tryVerify(() => itemNamed("sourceStatus-" + id)?.text === "Solo esta sesión")
        const explore = itemNamed("pluginExplore-" + id)
        verify(explore.enabled)
        verify(itemNamed("sourcePermissionsHeading-" + id) === null)
        const details = itemNamed("sourceDetails-" + id)
        verify(details && details.enabled)
        details.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => itemNamed("sourcePermissionsHeading-" + id)?.text === "Permisos de conexión")
        verify(itemNamed("sourceDetailBack").activeFocus)
        verify(!itemNamed("pluginInventory"))
        const permission = itemNamed("sourcePermissions-" + id).text
        verify(permission.startsWith("No se conecta a ningún servidor externo."))
        verify(permission.includes("no se conserva al cerrar Ciacco."))
        keyClick(Qt.Key_Escape)
        tryVerify(() => !itemNamed("sourcePermissions-" + id))
        tryVerify(() => itemNamed("sourceDetails-" + id)?.activeFocus)
        verify(app.setSetting("internetEnabled", false))
        tryVerify(() => itemNamed("sourceStatus-" + id)?.text === "Sin Internet")
        verify(!!itemNamed("sourcesOfflineHint"))
        verify(!itemNamed("pluginExplore-" + id))
        const offlineDetails = itemNamed("sourceDetails-" + id)
        offlineDetails.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => itemNamed("sourceEnable-" + id)?.checked)
        verify(itemNamed("sourceEnable-" + id).enabled)
        verify(!itemNamed("pluginExplore-" + id).enabled)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !!itemNamed("pluginInventory"))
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
            description: ("Descripción completa del catálogo de prueba. ").repeat(45) }].concat(original)
        try {
            app.go("sources")
            tryVerify(() => !!itemNamed("sourceDetails-" + id))
            verify(!itemNamed("pluginConsent-" + id))
            verify(!itemNamed("pluginInstall-" + id))
            const details = itemNamed("sourceDetails-" + id)
            compare(details.text, "Revisar")
            details.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => !!itemNamed("pluginConsent-" + id))
            const consent = itemNamed("pluginConsent-" + id)
            const install = itemNamed("pluginInstall-" + id)
            verify(!consent.checked && !install.enabled)
            verify(itemNamed("sourcePermissions-" + id).text.includes("fixture.invalid"))
            compare(itemNamed("sourceLicense-" + id).text, "Licencia: Fixture")
            verify(!itemNamed("sourceDescription-" + id), "The full manifest is not the default detail")
            const technical = itemNamed("sourceTechnical-" + id)
            technical.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            const description = itemNamed("sourceDescription-" + id)
            verify(!description.truncated)
            compare(description.text, app.bundledPlugins[0].description)
            const scroller = itemNamed("sourcesScroll")
            tryVerify(() => scroller.contentHeight > scroller.height, 2000, "Long details have their own scroll area")
            consent.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            tryCompare(install, "enabled", true)
            keyClick(Qt.Key_Escape)
            tryVerify(() => itemNamed("sourceDetails-" + id)?.activeFocus)
            keyClick(Qt.Key_Return)
            tryVerify(() => itemNamed("pluginConsent-" + id)?.checked === false)
            verify(!itemNamed("pluginInstall-" + id).enabled)
            verify(!app.pluginById(id))
        } finally {
            app.bundledPlugins = original
        }
    }

    function test_download_destination_uses_active_profile() {
        app.go("sources")
        tryVerify(() => !!itemNamed("sourcesAdvancedTab"))
        verify(!itemNamed("pluginDownloadsPath"))
        const advanced = itemNamed("sourcesAdvancedTab")
        verify(waitForRendering(advanced))
        mouseClick(advanced)
        tryCompare(itemNamed("sourcesView"), "pane", "advanced")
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

    function test_inventory_geometry_and_pagination_data() {
        return [
            {tag: "compact-light", w: 960, h: 620, light: true},
            {tag: "wide-light", w: 1280, h: 800, light: true},
            {tag: "compact-dark", w: 960, h: 620, light: false},
            {tag: "wide-dark", w: 1280, h: 800, light: false},
            {tag: "large-dark", w: 1536, h: 864, light: false},
            {tag: "desktop-dark", w: 1917, h: 1023, light: false}
        ]
    }

    function test_inventory_geometry_and_pagination(data) {
        const previousTheme = app.settings.theme || "dark"
        verify(app.setSetting("theme", data.light ? "light" : "dark"))
        tryCompare(Theme, "light", data.light)
        win.width = data.w
        win.height = data.h
        const start = app.bundledPlugins
        if (!inventoryFixturePath) inventoryFixturePath = fixture.createHomePluginFixture(false)
        verify(inventoryFixturePath && app.installPluginPath(inventoryFixturePath))
        tryVerify(() => !!app.pluginById("fixture-home") && !app.pluginInstalling, 10000)
        verify(app.setPluginEnabled("fixture-home", true))
        tryVerify(() => app.pluginHomeFor("fixture-home")?.feed?.shelves.length > 0)
        const radio = start.find(plugin => plugin.id === "internet-radio")
        verify(radio && app.installBundledPlugin(radio.id))
        tryVerify(() => !!app.pluginById(radio.id) && !app.pluginInstalling, 10000)
        verify(app.setPluginEnabled(radio.id, false))

        const extra = ["YouTube Music Bridge", "Archivo Boreal", "Banda de Prueba", "Cinta Local",
                       "Faro Sonoro", "Nube Sinfónica", "Onda de Ensayo", "Patio Musical",
                       "Sesión de Estudio", "Voces del Valle"].map((name, i) => ({
            id: i === 0 ? "ytm-bridge" : "inventory-test-" + i, name,
            description: ("Descripción de prueba. ").repeat(24),
            sessionOnly: true, capabilities: ["search"]
        }))
        app.bundledPlugins = start.concat(extra)
        try {
            app.go("sources")
            tryVerify(() => itemNamed("pluginInventory")?.visible && !!itemNamed("sourceTile-fixture-home"))
            const inventory = itemNamed("pluginInventory")
            const grid = itemNamed("pluginInventoryGrid")
            compare(inventory.columns, 2)
            if (data.w === 1917) {
                const view = itemNamed("sourcesView")
                const left = inventory.mapToItem(view, 0, 0).x
                verify(inventory.width <= 960 && left >= 100)
                fuzzyCompare(left, view.width - left - inventory.width, 1)
                compare(inventory.pageCount, 1, "All twelve services fit without scrolling")
            }
            compare(itemNamed("sourceStatus-fixture-home").text, "Solo esta sesión")
            verify(itemNamed("sourceTile-fixture-home").ready)
            verify(itemNamed("pluginExplore-fixture-home").filled,
                   "Listening should have stronger hierarchy than the review controls")
            compare(itemNamed("sourceStatus-ytm-bridge").text, "No instalado")
            verify(!!itemNamed("sourceTile-internet-radio"))
            const radioTile = itemNamed("sourceTile-internet-radio")
            const bridgeTile = itemNamed("sourceTile-ytm-bridge")
            verify(!radioTile.ready)
            verify(!bridgeTile.primaryAction.filled)
            const radioMark = findChild(radioTile, "sourceMarkImage-internet-radio")
            const bridgeMark = findChild(bridgeTile, "sourceMarkImage-ytm-bridge")
            tryCompare(radioMark, "status", Image.Ready)
            tryCompare(bridgeMark, "status", Image.Ready)
            verify(String(radioMark.source).endsWith("/internet-radio.svg"))
            verify(String(bridgeMark.source).endsWith("/community-bridge.svg"))
            const ordinary = itemNamed("sourceTile-inventory-test-1")
            compare(String(findChild(ordinary, "sourceMarkImage-inventory-test-1").source), "")
            verify(!!itemNamed("sourceMarkFallback-inventory-test-1"))
            verify(!itemNamed("pluginConsent-" + extra[0].id))
            verify(!itemNamed("sourceDescription-" + extra[0].id))
            verify(!itemNamed("sourcesScroll"))
            verify(waitForRendering(itemNamed("sourceTile-fixture-home")))
            const y = grid.y
            mouseWheel(grid, 35, 25, 0, -120, Qt.NoButton, Qt.NoModifier, 0)
            compare(grid.y, y)
            compare(itemNamed("sourcesView").page, 0)
            tryVerify(() => !itemNamed("appToast"), 5000)
            capture("plugins-lista-" + data.w + (data.light ? "-claro" : "-oscuro"))
            itemNamed("sourceDetails-ytm-bridge").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => itemNamed("sourceCommunity-ytm-bridge")?.text.includes("No es una integración oficial."))
            verify(itemNamed("pluginInstall-ytm-bridge") && !itemNamed("pluginInstall-ytm-bridge").enabled)
            keyClick(Qt.Key_Escape)
            tryVerify(() => itemNamed("sourceDetails-ytm-bridge")?.activeFocus)
            const seen = new Set()
            for (let page = 0; page < inventory.pageCount; ++page) {
                waitForPolish(grid)
                const cards = inventory.currentRows.map(row => grid.tileFor(row.manifest.id))
                verify(cards.length > 0 && cards.every(card => card && card.visible))
                const pager = itemNamed("pluginInventoryPager")
                if (pager) {
                    const bottom = pager.mapToItem(inventory, 0, pager.height).y
                    verify(bottom <= grid.y)
                }
                for (const tile of cards) {
                    verify(!seen.has(tile.objectName), tile.objectName)
                    seen.add(tile.objectName)
                    const point = tile.mapToItem(inventory, 0, 0)
                    verify(point.x >= 0 && point.y >= 0 && point.x + tile.width <= inventory.width + 1
                           && point.y + tile.height <= inventory.height + 1, tile.objectName)
                    const name = itemNamed("sourceTileTitle-" + tile.manifest.id)
                    const status = itemNamed("sourceStatus-" + tile.manifest.id)
                    verify(name && !name.truncated && status && !status.truncated, tile.objectName)
                    const label = name.mapToItem(tile, 0, 0)
                    verify(label.x >= 50 && label.y >= 0 && label.x + name.width <= tile.width)
                    const action = tile.primaryAction
                    verify(action.x >= 0 && action.y >= 0 && action.x + action.width <= tile.width
                           && action.y + action.height <= tile.height, tile.objectName)
                }
                if (page + 1 >= inventory.pageCount) break
                const next = itemNamed("pluginInventoryNext")
                verify(next && next.enabled)
                next.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Return)
                tryCompare(itemNamed("sourcesView"), "page", page + 1)
            }
            compare(seen.size, 12)
            const finalPage = inventory.pageCount - 1
            if (data.w === 960) {
                verify(inventory.pages[0].length >= 6, "At least six complete services fit at 960 × 620")
                verify(finalPage > 0, "Compact page must offer access to the remaining plugins")
            }
            if (finalPage > 0) {
                verify(!itemNamed("pluginInventoryNext").enabled)
                verify(itemNamed("pluginInventoryPrevious").activeFocus)
                const last = itemNamed("sourceDetails-" + extra[extra.length - 1].id)
                const name = last.objectName
                verify(last.visible && last.enabled)
                if (data.w === 960) capture("plugins-lista-960-pagina2" + (data.light ? "-claro" : "-oscuro"))
                mouseClick(last)
                tryVerify(() => !!itemNamed("sourceDetailBack"))
                const back = itemNamed("sourceDetailBack")
                verify(waitForRendering(back))
                mouseClick(back)
                tryVerify(() => !itemNamed("sourceDetailBack") && !!itemNamed("pluginInventory"))
                tryCompare(itemNamed("sourcesView"), "page", finalPage)
                tryVerify(() => itemNamed(name)?.activeFocus)
                app.go("home")
                tryVerify(() => !itemNamed("pluginInventory"))
                app.go("sources")
                tryVerify(() => itemNamed("sourcesView")?.page === finalPage)
                tryVerify(() => !!itemNamed("sourceTile-" + extra[extra.length - 1].id))
            }
            compare(app.plugins.length, 2, "No synthetic sample was installed/authorized")
        } finally {
            app.bundledPlugins = start
            verify(app.setSetting("theme", previousTheme))
            for (const id of ["fixture-home", radio.id]) {
                app.uninstallPlugin(id)
                tryVerify(() => !app.pluginById(id))
            }
        }
    }

    function test_narrow_inventory_uses_one_column_and_keeps_its_pager() {
        const original = app.bundledPlugins
        app.bundledPlugins = Array.from({length: 10}, (_, i) => ({
            id: "narrow-test-" + i, name: "Emisora de prueba " + i
        }))
        try {
            const narrow = createTemporaryObject(narrowPlugins, win.contentItem, {z: 150})
            verify(narrow)
            const inventory = findChild(narrow, "pluginInventory")
            const grid = findChild(narrow, "pluginInventoryGrid")
            tryVerify(() => !!grid.tileFor("narrow-test-0"))
            compare(inventory.columns, 1)
            const pager = findChild(narrow, "pluginInventoryPager")
            verify(pager.visible)
            const checked = findChild(narrow, "sourcesCheckUpdates")
            verify(pager.mapToItem(inventory, 0, 0).y >= checked.mapToItem(inventory, 0, checked.height).y)
            waitForPolish(grid)
            for (const card of inventory.currentRows.map(row => grid.tileFor(row.manifest.id))) {
                const p = card.mapToItem(inventory, 0, 0)
                verify(p.x >= 0 && p.x + card.width <= inventory.width
                       && p.y >= 0 && p.y + card.height <= inventory.height)
            }
        } finally {
            app.bundledPlugins = original
        }
    }

    function test_plugin_nudge_setting_roundtrips_through_core() {
        const original = Number(app.settings.pluginNudgeLastShownMs || 0)
        verify(app.setSetting("pluginNudgeLastShownMs", 1700000000123))
        compare(Number(app.settings.pluginNudgeLastShownMs), 1700000000123)
        verify(app.setSetting("pluginNudgeLastShownMs", original))
    }

    function test_browse_returns_to_the_same_inventory_or_detail_action() {
        if (!inventoryFixturePath) inventoryFixturePath = fixture.createHomePluginFixture(false)
        const id = "fixture-home"
        verify(app.installPluginPath(inventoryFixturePath))
        tryVerify(() => !!app.pluginById(id) && !app.pluginInstalling)
        verify(app.setPluginEnabled(id, true))
        tryVerify(() => app.pluginHomeFor(id)?.feed?.shelves.length > 0)
        try {
            app.go("sources")
            for (const detail of [false, true]) {
                tryVerify(() => !!itemNamed("sourceDetails-" + id))
                if (detail) {
                    itemNamed("sourceDetails-" + id).forceActiveFocus(Qt.TabFocusReason)
                    keyClick(Qt.Key_Return)
                    tryVerify(() => !!itemNamed("sourceDetailBack"))
                }
                const explore = itemNamed("pluginExplore-" + id)
                verify(explore && explore.enabled)
                if (detail) {
                    const lead = itemNamed("sourceDetailLead-" + id)
                    verify(!!lead, "The identity and Explore form the detail header")
                    const pos = explore.mapToItem(lead, 0, 0)
                    verify(pos.x >= 0 && pos.y >= 0
                        && pos.x + explore.width <= lead.width
                        && pos.y + explore.height <= lead.height)
                }
                explore.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Return)
                tryCompare(app, "searchOpen", true)
                keyClick(Qt.Key_Escape)
                tryCompare(app, "searchOpen", false)
                tryVerify(() => itemNamed("pluginExplore-" + id)?.activeFocus)
                compare(itemNamed("sourcesView").detailId, detail ? id : "")
                if (detail) keyClick(Qt.Key_Escape)
            }
        } finally {
            app.go("home")
            app.uninstallPlugin(id)
            tryVerify(() => !app.pluginById(id))
        }
    }

    function test_installed_detail_prioritizes_account_actions() {
        const path = fixture.createNativeAccountPluginFixture(false)
        verify(path.length > 0, "Requires the isolated account fixture")
        const id = "fixture-account-music"
        const previousTheme = app.settings.theme || "dark"
        const original = app.bundledPlugins
        verify(app.installPluginPath(path))
        tryVerify(() => !!app.pluginById(id) && !app.pluginInstalling)
        verify(app.setPluginEnabled(id, true))
        const manifest = Object.assign({}, app.pluginById(id).manifest, {
            name: "Nube de música", author: "Estudio de prueba", license: "MIT",
            description: ("Información técnica para el catálogo de prueba. ").repeat(20)
        })
        app.bundledPlugins = original.concat([manifest])
        try {
            for (const data of [
                {tag: "desktop-dark", w: 1917, h: 1023, light: false},
                {tag: "desktop-light", w: 1917, h: 1023, light: true},
                {tag: "compact-dark", w: 960, h: 620, light: false}
            ]) {
                win.width = data.w
                win.height = data.h
                verify(app.setSetting("theme", data.light ? "light" : "dark"))
                tryCompare(Theme, "light", data.light)
                // Capture the settled palette, not a dark/light crossfade.
                wait(Theme.durSlow + 50)
                app.go("sources")
                tryVerify(() => !!itemNamed("sourceDetails-" + id))
                const entry = itemNamed("sourceDetails-" + id)
                entry.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Return)
                tryVerify(() => !!itemNamed("pluginAccountPanel-" + id))
                tryVerify(() => !!itemNamed("sourceImportLikes-" + id)?.enabled)
                const account = itemNamed("pluginAccountPanel-" + id)
                const action = itemNamed("sourceImportLikes-" + id)
                const logout = itemNamed("pluginAuthLogout-" + id)
                const permissions = itemNamed("sourcePermissionsHeading-" + id)
                waitForPolish(win)
                for (const control of [action, logout]) {
                    const pos = control.mapToItem(account, 0, 0)
                    verify(pos.x >= 0 && pos.y >= 0 && pos.x + control.width <= account.width + 1
                           && pos.y + control.height <= account.height + 1, control.objectName)
                    const global = control.mapToItem(win.contentItem, 0, 0)
                    verify(global.y + control.height < win.height - Theme.footerHeight)
                }
                verify(permissions.mapToItem(win.contentItem, 0, 0).y
                    > account.mapToItem(win.contentItem, 0, account.height).y)
                verify(!itemNamed("sourceDescription-" + id))
                verify(!itemNamed("sourceUninstall-" + id))
                verify(itemNamed("sourceEnable-" + id).checked)
                tryVerify(() => !itemNamed("appToast"), 6000)
                capture("plugins-cuenta-" + data.tag)
                const technical = itemNamed("sourceTechnical-" + id)
                technical.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Return)
                tryVerify(() => !!itemNamed("sourceDescription-" + id))
                keyClick(Qt.Key_Escape)
                tryVerify(() => itemNamed("sourceDetails-" + id)?.activeFocus)
                compare(app.marketplacePlugins.length, 0, "Review does not query the catalogue")
            }
        } finally {
            app.go("home")
            app.bundledPlugins = original
            app.uninstallPlugin(id)
            tryVerify(() => !app.pluginById(id))
            verify(app.setSetting("theme", previousTheme))
        }
    }

}
