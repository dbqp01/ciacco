pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "UnifiedLibrary"
    readonly property var app: win.store
    readonly property string primary: "fixture-nube"
    readonly property string peer: "fixture-rio"

    function enterQuery(text) {
        win.focusSearch()
        const field = itemNamed("railSearchField")
        tryVerify(() => field && field.activeFocus)
        keyClick(Qt.Key_A, Qt.ControlModifier)
        for (const letter of text) keyClick(letter)
        compare(app.trimmedQuery, text)
        keyClick(Qt.Key_Return)
    }

    function reveal(control) {
        let scroll = control.parent
        while (scroll && !("contentY" in scroll)) scroll = scroll.parent
        if (scroll) {
            const y = control.mapToItem(scroll.contentItem, 0, 0).y
            scroll.contentY = Math.max(0,Math.min(scroll.contentHeight - scroll.height,y - 28))
            waitForPolish(scroll)
        }
        const top = control.mapToItem(win.contentItem, 0, 0)
        verify(top.x >= 0 && top.y >= 0 && top.x + control.width <= win.width
               && top.y + control.height <= win.height)
    }

    function test_local_and_two_sources_then_refusal() {
        const first = fixture.createUnifiedLibraryFixture(false)
        const other = fixture.createUnifiedLibraryFixture(true)
        const refused = fixture.isolatedRefusedPort()
        if (!first || !other || !refused) {
            skip("Needs two opt-in ephemeral loopback fixtures and a reserved, non-listening port")
            return
        }
        win.width = 1390
        win.height = 940
        verify(app.isReady)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        compare(app.trackCount, 0)
        verify(app.addFolder(musicFolder))
        tryCompare(app, "trackCount", 1, 9000)
        verify(app.installPluginPath(first))
        tryCompare(app, "pluginInstalling", false, 8000)
        verify(app.installPluginPath(other))
        tryCompare(app, "pluginInstalling", false, 8000)
        verify(app.setPluginEnabled(primary, true))
        verify(app.setPluginEnabled(peer, true))
        verify(!itemNamed("rail-stream-" + primary))
        tryVerify(() => !!app.pluginHomeFor(primary).feed.shelves.length
                         && !!app.pluginHomeFor(peer).feed.shelves.length, 9000)
        tryVerify(() => !!itemNamed("homeCollections"))
        tryVerify(() => !!itemNamed("homePluginFeed-" + primary) && !!itemNamed("homePluginFeed-" + peer))
        compare(app.pluginHomeFor(primary).feed.shelves[0].items[0].remoteId,
                app.pluginHomeFor(peer).feed.shelves[0].items[0].remoteId)
        compare(app.pluginHomeFor(primary).feed.pluginId,primary)
        compare(app.pluginHomeFor(peer).feed.pluginId,peer)

        // The peer fixture answers this second call with a real HTTP 503.
        // Confirm the visible Reintentar reuses this source, not the primary.
        verify(app.refreshPluginHome(true, false, peer))
        tryVerify(() => !!app.pluginHomeFor(peer).error, 9000)
        compare(app.pluginHomeFor(peer).feed.shelves[0].items[0].remoteId,"record")
        app.go("sources")
        tryVerify(() => !!itemNamed("sourceRetry-" + peer))
        const retry = itemNamed("sourceRetry-" + peer)
        reveal(retry)
        mouseClick(retry)
        tryVerify(() => !app.pluginHomeFor(peer).error && !app.pluginHomeFor(peer).loading, 9000)
        verify(!itemNamed("sourceProblem-" + peer))
        verify(!app.pluginHomeFor(primary).error)
        app.go("home")

        win.focusSearch()
        const field = itemNamed("railSearchField")
        tryVerify(() => field && field.activeFocus)
        for (const letter of "Primer") keyClick(letter)
        compare(app.trimmedQuery,"Primer")
        verify(!app.catalogQuery && !app.pluginSearchQuery)
        verify(itemNamed("catalogAllSources").selected)
        compare(app.searchTrackResults.length,1)
        keyClick(Qt.Key_Return)
        tryVerify(() => app.catalogRecord(primary)?.phase === "ready"
                         && app.catalogRecord(peer)?.phase === "loading",8000)
        tryVerify(() => !!itemNamed("catalogResult-" + primary + "-track-first"))
        compare(app.searchTrackResults.length,1)
        tryVerify(() => app.catalogRecord(peer)?.phase === "ready", 9000)
        const one = itemNamed("catalogResult-" + primary + "-track-first")
        const two = itemNamed("catalogResult-" + peer + "-track-first")
        verify(one && two && one !== two)
        compare(one.title,two.title)
        verify(one.providerLabel !== two.providerLabel)
        verify(withText("Primer acorde"))
        tryVerify(() => !itemNamed("appToast"), 3200)
        capture("01-busqueda-local-y-dos-fuentes")

        const allow = itemNamed("pluginKind-album")
        verify(allow && allow.enabled)
        mouseClick(allow)
        tryVerify(() => itemNamed("catalogResult-" + primary + "-album-record")
                         && itemNamed("catalogResult-" + peer + "-album-record"),9000)
        const record = itemNamed("catalogResult-" + peer + "-album-record")
        mouseClick(record)
        tryVerify(() => app.pluginDetail?.remoteId === "record" && !app.pluginDetailLoading,8000)
        compare(app.pluginSearchPluginId,peer)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.pluginDetail && !!itemNamed("catalogResult-" + primary + "-album-record"))

        app.go("home")
        verify(app.setPluginConfig(peer, true, {baseUrl: "http://127.0.0.1:" + refused}))
        tryVerify(() => app.pluginHomeFor(peer).error.startsWith("El servicio local "),9000)
        verify(!app.pluginHomeFor(peer).error.includes("127.0.0.1"))
        verify(!app.pluginHomeFor(primary).error)
        verify(app.pluginHomeFor(primary).feed.shelves.length)
        compare(app.trackCount,1)
        verify(itemNamed("homeCollections"))

        app.go("sources")
        tryVerify(() => itemNamed("sourceProblem-" + peer) && itemNamed("sourceRetry-" + peer),6000)
        verify(itemNamed("sourceProblem-" + peer).text.startsWith("El servicio local "))
        verify(!itemNamed("sourceProblem-" + primary))
        verify(itemNamed("sourceRetry-" + peer).enabled)

        enterQuery("Primer")
        tryVerify(() => app.catalogRecord(primary)?.phase === "ready"
                         && app.catalogRecord(peer)?.phase === "error", 9000)
        verify(itemNamed("catalogResult-" + primary + "-track-first"))
        verify(!itemNamed("catalogResult-" + peer + "-track-first"))
        verify(itemNamed("catalogStatus-" + peer))
        verify(withText("Primer acorde"))
        capture("02-caida-local-y-otra-fuente-intactas")
        compare(app.trackCount,1)
        compare(app.queue.length,0)
        verify(app.setPluginEnabled(peer,false))
        tryVerify(() => !itemNamed("catalogStatus-" + peer))
        verify(itemNamed("catalogResult-" + primary + "-track-first"))
        // Local audio is still the ordinary Ciacco transport, not a remote copy.
        const play = button("Reproducir locales")
        verify(play && play.enabled)
        mouseClick(play)
        tryVerify(() => app.playing && app.currentTrack?.path === app.tracks[0].path, 6000)
        // quick_main disables physical audio output; verify routing/queue, not the device clock.
        compare(app.queue.length,1)
        compare(app.trackCount,1)

        // Library sections open their matching feed view, not a vendor's
        // separate sidebar. Discovery uses shelves, never empty searches.
        for (const [page, kind] of [["albums","album"],["artists","artist"],["songs","track"],["playlists","playlist"]]) {
            if (page === "artists") app.go("artists")
            else app.setLibraryTab(page)
            const key = "catalogueFrom-" + page
            tryVerify(() => !!itemNamed(key), 5500, page)
            const explore = itemNamed(key)
            reveal(explore)
            mouseClick(explore)
            tryVerify(() => app.searchOpen && app.catalogBrowseKind === kind, 5500, page)
            tryVerify(() => !!visibleItem(it => it.catalogueId === primary && it.onlyKind === kind
                                            && it.shelves?.length > 0), 5500, kind)
            verify(!app.trimmedQuery && !app.catalogQuery && !app.pluginSearching)
            app.closeSearch()
        }
    }
}
