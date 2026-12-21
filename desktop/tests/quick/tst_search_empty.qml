pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "SearchEmptyLibrary"
    readonly property var app: win.store
    readonly property string primary: "fixture-nube"
    readonly property string peer: "fixture-rio-search"

    function initTestCase() {
        const first = fixture.createUnifiedLibraryFixture(false)
        const other = fixture.createSearchPeerFixture()
        if (!first || !other) {
            skip("Needs two opt-in ephemeral loopback fixtures")
            return
        }
        win.width = 1280
        win.height = 900
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(app.isReady)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        compare(app.trackCount, 0)
        verify(app.installPluginPath(first))
        tryCompare(app, "pluginInstalling", false, 8000)
        verify(app.installPluginPath(other))
        tryCompare(app, "pluginInstalling", false, 8000)
        verify(app.setPluginEnabled(primary, true))
        verify(app.setPluginEnabled(peer, true))
        tryVerify(() => app.searchSources.length === 2, 9000)
    }

    function typeQuery(text) {
        win.focusSearch()
        tryVerify(() => itemNamed("railSearchField")?.activeFocus === true)
        keyClick(Qt.Key_A, Qt.ControlModifier)
        for (const letter of text) keyClick(letter)
        compare(app.trimmedQuery, text)
    }

    function test_empty_library_auto_search_filter_and_cache() {
        compare(app.trackCount, 0)
        typeQuery("Primer")
        verify(itemNamed("catalogAllSources").selected)
        // No Enter: the debounced search starts on its own with an empty library.
        tryVerify(() => app.catalogQuery === "Primer", 3000)
        tryVerify(() => app.catalogRecord(primary)?.phase === "ready"
                         && app.catalogRecord(peer)?.phase === "ready", 9000)
        tryVerify(() => !!itemNamed("catalogResult-" + primary + "-track-first")
                         && !!itemNamed("catalogResult-" + peer + "-track-first"))
        verify(!app.pluginSearching && !app.pluginSearchQuery)
        verify(!itemNamed("catalogSubmit"))

        mouseClick(itemNamed("pluginSelect-" + primary))
        verify(itemNamed("pluginSelect-" + primary).selected)
        verify(!itemNamed("pluginBrowser"))
        verify(!app.pluginSearching && !app.pluginSearchQuery)
        tryVerify(() => !!itemNamed("catalogResult-" + primary + "-track-first"))
        verify(!itemNamed("catalogResult-" + peer + "-track-first"))
        verify(app.catalogQuery === "Primer")

        // A cached query is shown immediately after debounce without a new fetch.
        typeQuery("Segundo")
        tryVerify(() => app.catalogQuery === "Segundo"
                         && app.catalogRecord(primary)?.phase === "ready", 4000)
        typeQuery("Primer")
        tryVerify(() => app.catalogQuery === "Primer", 3000)
        verify(app.catalogRecord(primary)?.phase === "ready")
        verify(app.catalogRecord(primary)?.fromCache === true)
        const copy = itemNamed("catalogResult-" + primary + "-track-local-copy")
        verify(copy && copy.badge === "")
        verify(copy.localMatch === null)

        // A late reply for an obsolete query must not replace newer results.
        mouseClick(itemNamed("catalogAllSources"))
        typeQuery("Cuarto")
        tryVerify(() => app.catalogQuery === "Cuarto"
                         && app.catalogRecord(peer)?.phase === "loading", 3000)
        typeQuery("Tercer")
        tryVerify(() => app.catalogQuery === "Tercer"
                         && app.catalogRecord(primary)?.phase === "ready"
                         && app.catalogRecord(peer)?.phase === "ready", 9000)
        verify(app.catalogRecord(primary).query === "Tercer")
        verify(app.catalogRecord(peer).query === "Tercer")
        const allItems = app.catalogRecord(primary).items.concat(app.catalogRecord(peer).items)
        verify(allItems.every(row => row.remoteId !== "stale-only"))
        tryVerify(() => !!itemNamed("catalogResult-" + primary + "-track-last"))
        compare(app.normalizeSearchText("  Canción (feat. Otra) [Remastered 2011] "), "cancion")
        compare(app.searchFieldRank("primer pulso", "primer"), 10)

        // Library-only text never sends, including when a scope chip is pressed.
        const local = itemNamed("searchLibraryScope")
        verify(local && local.text === "Local")
        mouseClick(local)
        tryCompare(app, "searchLocalOnly", true)
        typeQuery("Privado")
        wait(350) // Beyond the catalogue debounce.
        compare(app.catalogQuery, "")
        compare(Object.keys(app.catalogSearchRecords).length, 0)
        mouseClick(itemNamed("pluginSelect-" + peer))
        tryCompare(app, "searchLocalOnly", false)
        compare(app.trimmedQuery, "")
        compare(app.searchCatalogSourceId, peer)
        wait(350)
        compare(app.catalogQuery, "")
        compare(Object.keys(app.catalogSearchRecords).length, 0)

        typeQuery("Primer")
        tryVerify(() => app.catalogRecord(peer)?.phase === "ready", 6000)
        compare(app.catalogRecord(primary), null)
        verify(itemNamed("pluginSelect-" + peer).selected)

        // Navigating to another section and back also must not reuse private text.
        mouseClick(itemNamed("searchLibraryScope"))
        tryCompare(app, "searchLocalOnly", true)
        typeQuery("Reservado")
        app.go("home")
        tryCompare(app, "searchOpen", false)
        win.focusSearch()
        tryCompare(app, "searchOpen", true)
        compare(app.trimmedQuery, "")
        wait(350)
        compare(Object.keys(app.catalogSearchRecords).length, 0)

        // A source's Buscar opens the editor, not a remote search for blank text.
        app.go("sources")
        const open = "pluginExplore-" + peer
        tryVerify(() => !!itemNamed(open))
        const button = itemNamed(open)
        compare(button.text, "Buscar")
        button.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(app, "pluginSearchPluginId", peer)
        tryVerify(() => itemNamed("railSearchField")?.activeFocus)
        compare(app.pluginSearchQuery, "")
        verify(!app.pluginSearching)
        typeQuery("Primer")
        wait(350) // In a source's own search, typing is not submission.
        compare(Object.keys(app.catalogSearchRecords).length, 0)
        compare(app.pluginSearchQuery, "")
        keyClick(Qt.Key_Return)
        tryCompare(app, "pluginSearchQuery", "Primer")
        tryCompare(app, "pluginSearching", false, 9000)
        verify(app.pluginSearchResults.length > 0)
        keyClick(Qt.Key_Escape)
        tryCompare(app, "section", "sources")
        tryVerify(() => itemNamed(open)?.activeFocus)

        // With one Home source and no local tracks there is only one choice.
        verify(app.setPluginEnabled(peer, false))
        tryVerify(() => app.searchSources.length === 1, 6000)
        app.go("home")
        verify(!itemNamed("homeLibraryProviders"))
        verify(!itemNamed("homeLibraryProvider-all"))
        verify(!itemNamed("homeLibraryProvider-" + primary))
        verify(!itemNamed("homeLibraryProvider-local"))
        let feed = null
        tryVerify(() => {
            feed = itemNamed("homePluginFeed")
            return !!feed && feed.visible && !feed.combined && feed.sourceId === primary
        }, 3000)
        tryVerify(() => feed.shelves.length > 0 && feed.state?.feed?.pluginId === primary, 9000)
    }
}
