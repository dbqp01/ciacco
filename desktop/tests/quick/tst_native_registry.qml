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
        mouseClick(target);
        wait(32);
    }

    function test_discover_offline_review_install_toggle_and_uninstall() {
        const address = fixture.nativeRegistryAddress();
        if (!address) {
            skip("Requires the explicit loopback native_registry_catalogue.py fixture");
            return;
        }
        verify(app.isReady, app.bootError);
        verify(app.finishOnboarding());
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

        click("sourcesDiscoverTab");
        tryVerify(() => !app.marketplaceLoading && app.marketplacePlugins.length === 2, 10000);
        compare(app.marketplaceRepositories[0].state, "updated");
        compare(app.plugins.length, initial);
        verify(itemNamed("sourcesCatalogueService-catalogue-dependent") !== null);
        verify(itemNamed("sourcesCatalogueService-catalogue-standalone") === null);

        compare(itemNamed("sourcesCatalogueInstall-catalogue-standalone").text, "Instalar");
        compare(app.plugins.length, initial);

        const dependent = itemNamed("sourcesCatalogueInstall-catalogue-dependent");
        verify(dependent && !dependent.enabled, "Managed services require explicit consent");
        verify(itemNamed("sourcesCatalogueConsent-catalogue-dependent") !== null);
        click("sourcesCatalogueConsent-catalogue-dependent");
        tryVerify(() => itemNamed("sourcesCatalogueInstall-catalogue-dependent").enabled);
        click("sourcesCatalogueConsent-catalogue-dependent");
        tryVerify(() => !itemNamed("sourcesCatalogueInstall-catalogue-dependent").enabled);

        click("sourcesCatalogueInstall-catalogue-standalone");
        tryVerify(() => app.pluginById("catalogue-standalone") !== null && !app.pluginInstalling, 10000);
        compare(app.plugins.length, initial + 1);
        compare(app.pluginById("catalogue-standalone").enabled, false);

        // Closing and reopening Discover within TTL must not requery.
        click("sourcesInstalledTab");
        click("sourceDetails-catalogue-standalone");
        click("sourceEnable-catalogue-standalone");
        tryVerify(() => app.pluginById("catalogue-standalone").enabled);
        click("sourceEnable-catalogue-standalone");
        tryVerify(() => !app.pluginById("catalogue-standalone").enabled);
        click("sourceDetailBack");
        click("sourcesDiscoverTab");
        tryVerify(() => !app.marketplaceLoading && app.marketplaceRepositories[0]?.state === "cached", 10000);
        click("sourcesCatalogueOnline");
        tryVerify(() => !app.pluginCatalogueOnline && app.marketplaceNotice.includes("copia guardada"));
        compare(app.marketplacePlugins.length, 2);
        verify(!itemNamed("sourcesCatalogueInstall-catalogue-dependent").enabled);
        click("sourcesInstalledTab");
        click("sourcesDiscoverTab");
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
        click("sourceUninstall-catalogue-standalone");
        click("sourceUninstall-catalogue-standalone");
        tryVerify(() => app.pluginById("catalogue-standalone") === null);
        compare(app.plugins.length, initial);
    }
}
