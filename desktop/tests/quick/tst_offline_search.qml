pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "OfflineSearchScope"
    readonly property var app: win.store

    function initTestCase() {
        const plugin = fixture.createUnifiedLibraryFixture(false)
        if (!plugin) skip("Needs the explicit synthetic loopback provider")
        win.width = 1280
        win.height = 900
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(app.isReady)
        app.finishOnboarding()
        for (const key of ["autoCheckUpdates", "pluginCatalogueOnline", "downloadLyricsOnline",
                           "downloadArtistInformation", "enableDiscordRichPresence"])
            verify(app.setSetting(key, false))
        verify(app.setSetting("reducedMotion", true))
        verify(app.setSetting("internetEnabled", true))
        verify(app.installPluginPath(plugin))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(app.setPluginEnabled("fixture-nube", true))
        tryVerify(() => app.searchSources.length === 1, 9000)
        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
    }

    function test_offline_hides_remote_scopes() {
        const provider = "fixture-nube"
        app.openSearch()
        tryVerify(() => itemNamed("catalogAllSources")?.selected)
        verify(!!itemNamed("pluginSelect-" + provider))
        mouseClick(itemNamed("pluginSelect-" + provider))
        tryVerify(() => itemNamed("pluginSelect-" + provider)?.selected)
        tryCompare(app, "searchCatalogSourceId", provider)

        verify(app.setSetting("internetEnabled", false))
        tryVerify(() => app.internetEnabled === false)
        waitForPolish(win)
        const caption = itemNamed("searchScopeCaption")
        verify(!!caption)
        compare(caption.text, "Solo se busca en tu biblioteca.")
        verify(!itemNamed("catalogAllSources"))
        verify(!itemNamed("pluginSelect-" + provider))
        const local = itemNamed("searchLibraryScope")
        verify(!!local && local.selected)
        tryCompare(app, "searchCatalogSourceId", "")

        // Type filters remain available for a local-only query.
        app.searchQuery = "Primer"
        waitForPolish(win)
        verify(!!itemNamed("pluginKind-track"))

        // A scope chosen online must not suppress local results offline.
        app.searchQuery = "Umbral"
        tryVerify(() => itemNamed("SearchTopResult")?.row?.local === true)
        app.searchQuery = "Primer"
        waitForPolish(win)

        verify(app.setSetting("internetEnabled", true))
        tryVerify(() => app.internetEnabled === true)
        tryVerify(() => itemNamed("catalogAllSources")?.selected)
        verify(!!itemNamed("pluginSelect-" + provider))
        app.searchQuery = ""
        app.closeSearch()
    }
}
