pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "NativeRegistry"
    readonly property var app: win.store

    function test_approved_catalogue_fetch_cache_and_remove() {
        const address = fixture.nativeRegistryAddress();
        if (!address) {
            skip("Requires the explicit loopback native_registry_catalogue.py fixture");
            return;
        }
        verify(app.isReady, app.bootError);
        verify(app.finishOnboarding());
        const before = app.plugins.length;
        const normalize = core.normalizePluginRegistry("https://GitHub.COM/Owner/Repo.git/");
        compare(normalize.address, "https://github.com/owner/repo");
        app.go("sources");
        tryVerify(() => itemNamed("sourcesConsultCiaccoCatalogue") !== null);
        compare(app.settings.pluginRegistries.length, 0);
        compare(app.marketplacePlugins.length, 0);
        verify(!app.marketplaceLoading);

        verify(!app.addPluginRegistry("https://user@invalid.test/registry.json"));
        compare(app.settings.pluginRegistries.length, 0);
        verify(app.addPluginRegistry(address));
        tryCompare(app, "marketplaceLoading", false, 10000);
        compare(app.settings.pluginRegistries[0], address);
        compare(app.marketplacePlugins[0].id, "catalogue-fixture");
        compare(app.marketplaceRepositories[0].state, "updated");
        compare(app.plugins.length, before);

        app.go("home");
        tryVerify(() => itemNamed("sourcesView") === null);
        app.go("sources");
        tryVerify(() => !app.marketplaceLoading && app.marketplaceRepositories[0]?.state === "cached", 10000);
        compare(app.marketplacePlugins.length, 1);
        verify(app.fetchMarketplace());
        tryCompare(app, "marketplaceLoading", false, 10000);
        compare(app.marketplaceRepositories[0].state, "offline");
        compare(app.marketplacePlugins[0].id, "catalogue-fixture");
        verify(app.marketplaceNotice.includes("copia guardada"));

        const bad = fixture.nativeRegistryAddress(true);
        verify(app.addPluginRegistry(bad));
        tryCompare(app, "marketplaceLoading", false, 10000);
        compare(app.marketplaceRepositories[1].state, "unavailable");
        compare(app.marketplaceRepositories[1].issue, "notFound");
        compare(app.marketplacePlugins.length, 1);
        compare(app.plugins.length, before);

        verify(app.removePluginRegistry(address));
        tryVerify(() => app.marketplacePlugins.length === 0, 10000);
        verify(app.removePluginRegistry(bad));
        tryVerify(() => app.marketplaceRepositories.length === 0, 10000);
        compare(app.settings.pluginRegistries.length, 0);
        verify(!app.openPluginCatalog());
        compare(app.plugins.length, before);
    }
}
