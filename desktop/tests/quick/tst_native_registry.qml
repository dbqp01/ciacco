pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "NativeRegistry"
    readonly property var app: win.store

    function click(id) {
        tryVerify(() => itemNamed(id) !== null);
        // Let the card finish its reflow between review/confirm/cancel.
        wait(32);
        const target = itemNamed(id);
        verify(target && target.enabled, id + " is missing or disabled");
        waitForPolish(win);
        mouseClick(target);
        wait(32);
    }

    function test_detail_checks_compatible_update_and_requires_review() {
        const address = fixture.nativeRegistryAddress();
        if (!address) { skip("Requires the isolated loopback registry"); return; }
        verify(app.isReady, app.bootError);
        app.finishOnboarding();
        win.requestActivate();
        win.width = 1536;
        win.height = 1000;
        Theme.motion = false;
        const id = "catalogue-upgrade";
        const route = segment => address.replace(/registry\.json$/, segment + "/registry.json");
        const previous = app.settings.pluginRegistries;
        const previousInternet = app.internetEnabled;
        const previousCatalogue = app.pluginCatalogueOnline;
        try {
            verify(app.setSetting("internetEnabled", true));
            verify(app.setSetting("pluginCatalogueOnline", true));
            verify(app.setSetting("pluginRegistries", [route("legacy")]));
            app.go("sources");
            click("sourcesCheckUpdates");
            tryVerify(() => app.marketplacePlugins.some(p => p.id === id && p.version === "0.5.4")
                && !app.marketplaceLoading, 10000);
            click("sourceDetails-" + id);
            click("sourcesCatalogueConsent-" + id);
            click("sourcesCatalogueInstall-" + id);
            tryVerify(() => app.pluginById(id)?.manifest.version === "0.5.4" && !app.pluginInstalling, 10000);
            click("sourceDetailBack");

            // Change only the isolated registry address; entering details must check it.
            verify(app.setSetting("pluginRegistries", [route("upgrade")]));
            click("sourceDetails-" + id);
            tryVerify(() => itemNamed("pluginUpdateNotice-" + id)?.text.includes("v0.5.5 disponible"), 10000);
            verify(itemNamed("pluginUpdateNotice-" + id).text.includes("Versión instalada: 0.5.4"));
            verify(app.marketplacePlugins.some(p => p.id === id && p.capabilities.includes("artist_tracks")));
            verify(!itemNamed("pluginConsent-" + id));
            verify(!app.pluginInstalling);
            compare(app.pluginById(id).manifest.version, "0.5.4");
            click("pluginReviewUpdate-" + id);
            verify(!itemNamed("pluginUpdate-" + id).enabled);
            click("pluginConsent-" + id);
            tryVerify(() => itemNamed("pluginUpdate-" + id)?.enabled);
            click("pluginCancelUpdate-" + id);
            verify(!itemNamed("pluginConsent-" + id));

            verify(app.setSetting("internetEnabled", false));
            tryVerify(() => itemNamed("pluginUpdateNotice-" + id)?.text.includes("Sin Internet"));
            verify(!itemNamed("pluginReviewUpdate-" + id).enabled);
            verify(app.setSetting("internetEnabled", true));
            tryVerify(() => !app.marketplaceLoading && itemNamed("pluginReviewUpdate-" + id)?.enabled, 10000);
            click("pluginReviewUpdate-" + id);
            verify(!itemNamed("pluginUpdate-" + id).enabled, "Previous consent was not retained");
            const consent = itemNamed("pluginConsent-" + id);
            verify(!consent.checked, "The switch also resets when reopening the review");
            consent.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => itemNamed("pluginConsent-" + id)?.checked
                && itemNamed("pluginUpdate-" + id)?.enabled, 3000,
                "Explicit confirmation enables the exact reviewed update");
            const update = itemNamed("pluginUpdate-" + id);
            update.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            tryVerify(() => app.pluginById(id)?.manifest.version === "0.5.5" && !app.pluginInstalling, 10000);
            tryVerify(() => itemNamed("pluginUpdateNotice-" + id)?.text.includes("Versión instalada: 0.5.5"));
            tryVerify(() => itemNamed("pluginReviewUpdate-" + id)?.text === "Actualizado");
            verify(!itemNamed("pluginReviewUpdate-" + id).enabled);
            verify(!itemNamed("pluginExplore-" + id));
        } finally {
            app.uninstallPlugin(id);
            verify(app.setSetting("pluginRegistries", previous));
            verify(app.setSetting("pluginCatalogueOnline", previousCatalogue));
            verify(app.setSetting("internetEnabled", previousInternet));
            app.fetchMarketplace("cache");
            tryVerify(() => !app.marketplaceLoading && !app.marketplacePlugins.some(p => p.id === id));
            app.go("home");
        }
    }

    function test_discover_offline_review_install_toggle_and_uninstall() {
        const address = fixture.nativeRegistryAddress();
        if (!address) {
            skip("Requires the explicit loopback native_registry_catalogue.py fixture");
            return;
        }
        verify(app.isReady, app.bootError);
        verify(app.finishOnboarding());
        win.requestActivate();
        win.width = 1360;
        win.height = 980;
        Theme.motion = false;
        const initial = app.plugins.length;
        compare(core.normalizePluginRegistry("https://GitHub.COM/Owner/Repo.git/").address,
                "https://github.com/owner/repo");

        // Configure the isolated test profile, never paste or add a URL in UI.
        verify(app.setSetting("pluginRegistries", [address]));
        app.go("sources");
        tryVerify(() => itemNamed("sourcesView") !== null);
        compare(app.marketplacePlugins.length, 0);
        verify(!app.marketplaceLoading);
        verify(!itemNamed("sourcesCatalogueCard-catalogue-standalone"));

        click("sourcesCheckUpdates");
        tryVerify(() => !app.marketplaceLoading && app.marketplacePlugins.length === 2, 10000);
        compare(app.marketplaceRepositories[0].state, "updated");
        compare(app.plugins.length, initial);
        verify(itemNamed("sourceTile-catalogue-standalone"));
        verify(itemNamed("sourceTile-catalogue-dependent"));
        verify(!itemNamed("sourcesDiscoverTab"));
        verify(!itemNamed("sourcesCatalogueInstall-catalogue-standalone"), "Rows only open a review");
        click("sourceDetails-catalogue-dependent");
        verify(itemNamed("sourcesCatalogueService-catalogue-dependent"));
        const dependent = itemNamed("sourcesCatalogueInstall-catalogue-dependent");
        verify(dependent && !dependent.enabled, "Managed services require explicit consent");
        verify(itemNamed("sourcesCatalogueConsent-catalogue-dependent") !== null);
        click("sourcesCatalogueConsent-catalogue-dependent");
        tryVerify(() => itemNamed("sourcesCatalogueInstall-catalogue-dependent").enabled);
        click("sourcesCatalogueConsent-catalogue-dependent");
        tryVerify(() => !itemNamed("sourcesCatalogueInstall-catalogue-dependent").enabled);

        keyClick(Qt.Key_Escape);
        tryVerify(() => itemNamed("sourceDetails-catalogue-dependent")?.activeFocus);
        click("sourceDetails-catalogue-standalone");
        compare(itemNamed("sourcesCatalogueInstall-catalogue-standalone").text, "Instalar");
        verify(!itemNamed("sourcesCatalogueService-catalogue-standalone"));
        click("sourcesCatalogueInstall-catalogue-standalone");
        tryVerify(() => app.pluginById("catalogue-standalone") !== null && !app.pluginInstalling, 10000);
        compare(app.plugins.length, initial + 1);
        compare(app.pluginById("catalogue-standalone").enabled, false);

        // Installed and listed are the same ID: one row, now with local management.
        click("sourceDetailBack");
        const hub = itemNamed("sourcesView");
        compare(hub.inventory.filter(row => row.manifest.id === "catalogue-standalone").length, 1);
        click("sourceDetails-catalogue-standalone");
        click("sourceEnable-catalogue-standalone");
        tryVerify(() => app.pluginById("catalogue-standalone").enabled);
        click("sourceEnable-catalogue-standalone");
        tryVerify(() => !app.pluginById("catalogue-standalone").enabled);
        click("sourceDetailBack");
        // The installed detail may reuse the checked index without a new download.
        tryVerify(() => !app.marketplaceLoading && ["updated", "cached"].includes(app.marketplaceRepositories[0]?.state));
        click("sourcesAdvancedTab");
        click("sourcesCatalogueOnline");
        tryVerify(() => !app.pluginCatalogueOnline && app.marketplaceNotice.includes("copia guardada"));
        compare(app.marketplacePlugins.length, 2);
        click("sourcesInstalledTab");
        click("sourceDetails-catalogue-dependent");
        verify(!itemNamed("sourcesCatalogueInstall-catalogue-dependent").enabled);
        click("sourceDetailBack");
        click("sourcesAdvancedTab");
        tryVerify(() => !app.marketplaceLoading && app.marketplacePlugins.length === 2);
        compare(app.pluginById("catalogue-standalone").enabled, false);

        click("sourcesCatalogueOnline");
        tryVerify(() => app.pluginCatalogueOnline && !app.marketplaceLoading, 10000);
        verify(app.fetchMarketplace());
        tryVerify(() => !app.marketplaceLoading && app.marketplaceRepositories[0]?.state === "offline", 10000);
        compare(app.marketplacePlugins.length, 2);
        verify(app.marketplaceNotice.includes("copia guardada"));

        const bad = fixture.nativeRegistryAddress(true);
        verify(!app.addPluginRegistry("https://user@invalid.test/registry.json"));
        verify(app.addPluginRegistry(bad));
        tryVerify(() => !app.marketplaceLoading && app.marketplaceRepositories[1]?.issue === "notFound", 10000);
        compare(app.marketplacePlugins.length, 2);
        verify(app.removePluginRegistry(address));
        tryVerify(() => app.marketplacePlugins.length === 0, 10000);
        verify(app.removePluginRegistry(bad));
        tryVerify(() => app.marketplaceRepositories.length === 0, 10000);

        click("sourcesInstalledTab");
        click("sourceDetails-catalogue-standalone");
        click("sourceManage-catalogue-standalone");
        click("sourceUninstall-catalogue-standalone");
        click("sourceUninstall-catalogue-standalone");
        tryVerify(() => app.pluginById("catalogue-standalone") === null);
        compare(app.plugins.length, initial);
    }
}
