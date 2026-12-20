pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    id: qa
    name: "SearchTodo"
    readonly property var app: win.store
    readonly property string first: "fixture-nube"
    readonly property string second: "fixture-rio"

    FontMetrics { id: creditMetrics }

    Component {
        id: searchReplies
        SignalSpy { target: core; signalName: "pluginCatalogSearchFinished" }
    }

    function typeQuery(text) {
        const field = itemNamed("railSearchField")
        field.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(field, "activeFocus", true)
        keyClick(Qt.Key_A, Qt.ControlModifier)
        for (const letter of text) keyClick(letter)
        tryCompare(app, "trimmedQuery", text)
    }

    function choose(name) {
        const scope = itemNamed(name)
        verify(scope && scope.enabled, name)
        scope.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(scope, "selected", true)
    }

    function test_sidebar_todo_and_private_library_scope() {
        const primary = fixture.createUnifiedLibraryFixture(false)
        const peer = fixture.createUnifiedLibraryFixture(true)
        if (!primary || !peer) skip("Needs the explicit synthetic loopback providers")
        app.finishOnboarding()
        for (const key of ["autoCheckUpdates", "pluginCatalogueOnline", "downloadLyricsOnline",
                           "downloadArtistInformation", "enableDiscordRichPresence"])
            verify(app.setSetting(key, false))
        verify(app.setSetting("reducedMotion", true))
        verify(app.setSetting("internetEnabled", true))
        win.width = 1390
        win.height = 940
        win.requestActivate()

        verify(app.addFolder(musicFolder))
        tryCompare(app, "trackCount", 1, 10000)
        for (const [path, id] of [[primary, first], [peer, second]]) {
            verify(app.installPluginPath(path))
            tryCompare(app, "pluginInstalling", false, 10000)
            verify(!app.pluginById(id).enabled, "Installing is not consent to searching")
        }
        verify(app.setPluginEnabled(first, true))
        tryVerify(() => !!itemNamed("homeRecent0"))
        const masthead = itemNamed("homeMasthead")
        const chrome = itemNamed("windowMinimize")
        verify(masthead.mapToItem(win.contentItem, 0, 0).y > chrome.height,
               "Home starts below the frameless window controls")
        verify(!itemNamed("homeSearchSources") && !itemNamed("homeSearch"))
        verify(!itemNamed("pluginHomeExplore")?.visible)
        compare(app.catalogQuery, "")

        typeQuery("Primer")
        tryVerify(() => itemNamed("catalogAllSources")?.selected)
        compare(app.pluginSearchPluginId, "")
        tryVerify(() => app.catalogRecord(first)?.phase === "ready", 8000)
        compare(app.catalogRecord(second), null)
        verify(!itemNamed("pluginSelect-" + second))
        verify(!app.pluginById(second).enabled)
        compare(app.searchTrackResults.length, 1)
        verify(itemNamed("catalogResult-" + first + "-track-first"))

        verify(app.setPluginEnabled(second, true))
        tryVerify(() => app.catalogRecord(second)?.phase === "ready", 10000)
        tryVerify(() => !!itemNamed("catalogResult-" + second + "-track-first"))
        verify(itemNamed("catalogAllSources").selected)
        verify(itemNamed("catalogResult-" + first + "-track-first"))
        compare(app.searchTrackResults.length, 1)
        verify(withText("Primer acorde"))
        // Result provenance is part of the choice, not hover-only metadata.
        // The same two authorised providers return identical collection names.
        win.width = 1917
        win.height = 1023
        waitForPolish(win)
        for (const id of [first, second]) {
            for (const suffix of ["album-record", "artist-who", "playlist-list"]) {
                const tile = itemNamed("catalogResult-" + id + "-" + suffix)
                verify(tile && tile.action.enabled, id + "-" + suffix)
                const label = visibleItem(item => item.text === tile.caption, tile)
                verify(label && label.text.includes(tile.providerLabel), suffix)
                verify(!label.truncated, label.text)
                // Long source names in real catalogs must remain in the secondary line;
                // measure a representative name in this actual rendered font and text box.
                const credit = tile.caption.replace(tile.providerLabel, "YouTube Music Bridge")
                creditMetrics.font = label.font
                verify(label.width >= creditMetrics.advanceWidth(credit),
                       "Truncated source credit: " + credit)
            }
        }
        const album = id => itemNamed("catalogResult-" + id + "-album-record")
        const wideTile = album(first)
        fuzzyCompare(wideTile.mapToItem(win.contentItem, 0, 0).y,
                     album(second).mapToItem(win.contentItem, 0, 0).y, 1)
        capture("todo-dos-proveedores-y-local")
        // Just above the compact-rail breakpoint, the expanded rail leaves
        // less room: remote tiles should wrap, not clip credits or actions.
        win.width = 1001
        waitForPolish(win)
        tryVerify(() => album(second).mapToItem(win.contentItem, 0, 0).y
                     >= wideTile.mapToItem(win.contentItem, 0, 0).y + wideTile.height)
        win.width = 1917
        waitForPolish(win)

        const replies = createTemporaryObject(searchReplies, null)
        verify(!!replies && replies.valid)
        choose("searchLibraryScope")
        tryCompare(app, "searchLocalOnly", true)
        typeQuery("Acorde")
        verify(withText("Primer acorde"))
        wait(1400) // Longer than debounce plus the peer's synthetic response.
        compare(replies.count, 0)
        compare(app.catalogQuery, "")
        compare(Object.keys(app.catalogSearchRequests).length, 0)
        verify(!app.catalogDebouncePending)
        verify(!itemNamed("catalogResult-" + first + "-track-local-copy"))
        verify(!itemNamed("catalogResult-" + second + "-track-local-copy"))
        capture("solo-biblioteca")

        choose("catalogAllSources")
        tryCompare(app, "trimmedQuery", "")
        compare(app.catalogQuery, "")
        typeQuery("Primer")
        tryVerify(() => app.catalogRecord(first)?.phase === "ready"
                     && app.catalogRecord(second)?.phase === "ready", 10000)
        choose("pluginSelect-" + second)
        tryCompare(app, "searchCatalogSourceId", second)
        const results = app.unifiedSearchResults("track", second)
        verify(results.length > 0 && results.every(row => !row.local && row.source?.id === second))
        verify(!itemNamed("catalogResult-" + first + "-track-first"))
        compare(app.trackCount, 1, "Searching does not import provider results")
    }
}
