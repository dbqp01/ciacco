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
        tryVerify(() => itemNamed("railSearchField")?.activeFocus === true)
        keyClick(Qt.Key_A, Qt.ControlModifier)
        for (const letter of text) keyClick(letter)
        compare(app.trimmedQuery, text)
        keyClick(Qt.Key_Return)
    }

    function reveal(control) {
        let scroll = control.parent
        while (scroll && (!("contentY" in scroll) || scroll.contentHeight <= scroll.height))
            scroll = scroll.parent
        if (scroll) {
            const y = control.mapToItem(scroll.contentItem, 0, 0).y
            scroll.contentY = Math.max(0,Math.min(scroll.contentHeight - scroll.height,y - 28))
            waitForPolish(scroll)
        }
        const top = control.mapToItem(win.contentItem, 0, 0)
        verify(top.x >= 0 && top.y >= 0 && top.x + control.width <= win.width
               && top.y + control.height <= win.height,
               control.objectName + " is outside the window: " + JSON.stringify(top))
    }

    function test_plugin_home_library_marker_filters_discovery_only_shelves() {
        const feed = app.normalizePluginHome({ shelves: [
            { id: "saved", title: "Guardados", library: true, items: [
                { kind: "album", remoteId: "saved-album", title: "Guardado" }
            ] },
            { id: "discover", title: "Nuevos", library: false, items: [
                { kind: "album", remoteId: "new-album", title: "Nuevo" }
            ] },
            { id: "legacy", title: "Proveedor antiguo", items: [
                { kind: "album", remoteId: "legacy-album", title: "Antiguo" }
            ] }
        ] }, "fixture-marker")
        compare(feed.shelves[0].library, true)
        compare(feed.shelves[1].library, false)
        compare(feed.shelves[2].library, null)
        const visible = app.pluginLibraryShelves(feed).map(shelf => shelf.id)
        compare(visible.join(","), "saved,legacy")
    }

    function test_local_and_two_sources_then_refusal() {
        verify(app.unifiedTrackIsLossless({ mimeType: "audio/flac" }))
        verify(app.unifiedTrackIsFlac({ fileName: "tema.flac" }))
        verify(!app.unifiedTrackIsLossless({ mimeType: "audio/mp4", bitrate: 131, lossless: false }))
        verify(app.unifiedSourceIsLossless({ id: "tidal", name: "Tidal" }))
        verify(app.unifiedSourceIsLossless({ id: "deezer", name: "Deezer" }))
        const localFlac = app.unifiedLocalCandidate("track",
            { title: "Tema", mimeType: "audio/flac", lossless: true }, 0, [])
        const localMp3 = app.unifiedLocalCandidate("track",
            { title: "Tema", mimeType: "audio/mpeg", bitrate: 320, lossless: false }, 0, [])
        const remoteLossless = app.unifiedRemoteCandidate("track",
            { id: "tidal", name: "Tidal", lossless: true },
            { remoteId: "tema", title: "Tema", mimeType: "audio/flac", lossless: true }, 0)
        verify(app.unifiedCandidateCompare(localFlac, remoteLossless) < 0)
        verify(app.unifiedCandidateCompare(remoteLossless, localMp3) < 0)

        const first = fixture.createUnifiedLibraryFixture(false)
        const other = fixture.createUnifiedLibraryFixture(true)
        const refused = fixture.isolatedRefusedPort()
        if (!first || !other || !refused) {
            skip("Needs two opt-in ephemeral loopback fixtures and a reserved, non-listening port")
            return
        }
        win.width = 1390
        win.height = 940
        win.requestActivate()
        tryCompare(win, "active", true)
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
        tryVerify(() => !!itemNamed("homePluginFeed")
                         && !!itemNamed("homeLibraryProviders")
                         && !!itemNamed("homeLibraryProvider-" + primary)
                         && !!itemNamed("homeLibraryProvider-" + peer))
        verify(itemNamed("homeLibraryProviders").visible)
        const feed = itemNamed("homePluginFeed")
        // One library bar: the shared Home chips replace the plugin's own tabs.
        verify(!itemNamed("homeSelect-" + peer))
        tryVerify(() => feed.shelves.some(shelf => shelf._sourceId === primary)
                         && feed.shelves.some(shelf => shelf._sourceId === peer))
        const mergedLocal = app.unifiedLibraryTracks("").find(row => row.id === app.tracks[0].id)
        verify(!!mergedLocal)
        verify(!mergedLocal.artworkId)
        verify(mergedLocal.artworkUrl.endsWith("/art.svg"))
        verify(app.coverUrlForTrack(mergedLocal).endsWith("/art.svg"))
        const peerChip = itemNamed("homeLibraryProvider-" + peer)
        verify(peerChip.visible && peerChip.enabled)
        reveal(peerChip)
        mouseClick(peerChip)
        tryCompare(feed, "combinedSourceFilter", peer)
        tryVerify(() => feed.shelves.length > 0
                         && feed.shelves.every(shelf => shelf._sourceId === peer))
        const localChip = itemNamed("homeLibraryProvider-local")
        verify(localChip.visible && localChip.enabled)
        reveal(localChip)
        mouseClick(localChip)
        tryVerify(() => !feed.visible)
        const allChip = itemNamed("homeLibraryProvider-all")
        reveal(allChip)
        mouseClick(allChip)
        tryVerify(() => feed.shelves.some(shelf => shelf._sourceId === primary)
                         && feed.shelves.some(shelf => shelf._sourceId === peer))
        capture("00-home-biblioteca-unificada")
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
        compare(itemNamed("sourceStatus-" + peer).text, "Sin respuesta")
        compare(itemNamed("sourceStatus-" + primary).text, "Activa")
        const retry = itemNamed("sourceRetry-" + peer)
        // The tile has no Flickable to polish; click it once it has rendered.
        verify(waitForRendering(retry))
        reveal(retry)
        capture("fuentes-fallo-reintentable")
        mouseClick(retry)
        tryVerify(() => !app.pluginHomeFor(peer).error && !app.pluginHomeFor(peer).loading, 9000)
        verify(!itemNamed("sourceProblem-" + peer))
        verify(!app.pluginHomeFor(primary).error)
        app.go("home")

        win.focusSearch()
        tryVerify(() => itemNamed("railSearchField")?.activeFocus === true)
        for (const letter of "Primer") keyClick(letter)
        compare(app.trimmedQuery,"Primer")
        verify(itemNamed("catalogAllSources").selected)
        compare(app.searchTrackResults.length,1)
        tryVerify(() => app.catalogRecord(primary)?.phase === "ready"
                         && app.catalogRecord(peer)?.phase === "loading", 8000)
        verify(!app.pluginSearching && !app.pluginSearchQuery)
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
        const matched = itemNamed("catalogResult-" + primary + "-track-local-copy")
        verify(matched && matched.badge === "En tu biblioteca")
        verify(matched.localMatch && matched.localMatch.id === app.tracks[0].id)
        // A newly created Repeater slot starts at y=0 until the Column's
        // next polish. Wait on geometry, not on a fixed delay or only one
        // ancestor's pending polish, before scrolling or sending input.
        tryVerify(() => {
            const bounds = [matched, one, two].map(row =>
                row.mapToItem(win.contentItem, 0, 0, row.width, row.height));
            return bounds.every((a, i) => bounds.slice(i + 1).every(b =>
                a.y + a.height <= b.y || b.y + b.height <= a.y));
        }, 3000, "Search results must not overlap")
        reveal(matched)
        verify(matched.action.enabled && matched.action.visible)
        mouseClick(matched.action)
        tryVerify(() => app.playing && app.currentTrack?.path === app.tracks[0].path, 6000)
        compare(app.queue.length, 1)
        app.pause()
        tryCompare(app, "playing", false)
        matched.action.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(matched.action, "activeFocus", true)
        keyClick(Qt.Key_Return)
        tryVerify(() => app.playing && app.currentTrack?.path === app.tracks[0].path, 6000)
        capture("01-busqueda-local-y-dos-fuentes")

        const allow = itemNamed("pluginKind-album")
        verify(allow && allow.enabled)
        mouseClick(allow)
        tryVerify(() => itemNamed("catalogResult-" + primary + "-album-record")
                         && itemNamed("catalogResult-" + peer + "-album-record"),9000)
        mouseClick(itemNamed("pluginSelect-" + peer))
        tryCompare(app, "searchCatalogSourceId", peer)
        verify(app.unifiedSearchResults("track", peer).every(row => !row.local))
        const record = itemNamed("catalogResult-" + peer + "-album-record")
        verify(!!record)
        waitForPolish(win)
        const scroll = itemNamed("searchResultsScroll")
        const scopeQuery = app.trimmedQuery
        reveal(record)
        const previousY = scroll.contentY
        mouseClick(record.action)
        tryVerify(() => app.pluginDetail?.remoteId === "record" && !app.pluginDetailLoading,8000)
        compare(app.pluginSearchPluginId,peer)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.pluginDetail && !!itemNamed("catalogResult-" + peer + "-album-record"))
        compare(app.trimmedQuery, scopeQuery)
        compare(app.searchCatalogSourceId, peer)
        verify(itemNamed("pluginSelect-" + peer).selected && itemNamed("pluginKind-album").selected)
        tryCompare(scroll, "contentY", previousY)

        app.go("home")
        verify(app.setPluginConfig(peer, true, {baseUrl: "http://127.0.0.1:" + refused}))
        tryVerify(() => app.pluginHomeFor(peer).error.startsWith("El servicio local "),9000)
        verify(!app.pluginHomeFor(peer).error.includes("127.0.0.1"))
        verify(!app.pluginHomeFor(primary).error)
        verify(app.pluginHomeFor(primary).feed.shelves.length)
        compare(app.trackCount,1)
        verify(itemNamed("homeCollections"))

        app.go("sources")
        tryVerify(() => !!itemNamed("sourceRetry-" + peer), 6000)
        verify(itemNamed("sourceRetry-" + peer).enabled)
        verify(!itemNamed("sourceProblem-" + peer), "Long errors are shown in details")
        const details = itemNamed("sourceDetails-" + peer)
        details.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => itemNamed("sourceProblem-" + peer)?.text.startsWith("El servicio local "))
        verify(!itemNamed("sourceProblem-" + primary))
        keyClick(Qt.Key_Escape)
        tryVerify(() => !!itemNamed("pluginInventory"))
        verify(app.setSetting("internetEnabled", false))
        tryVerify(() => !!itemNamed("sourcesOfflineHint"))
        verify(!itemNamed("sourceRetry-" + peer).enabled
            && !itemNamed("pluginExplore-" + primary))
        verify(app.setSetting("internetEnabled", true))

        enterQuery("Primer")
        tryVerify(() => app.catalogRecord(primary)?.phase === "ready"
                         && app.catalogRecord(peer)?.phase === "error", 9000)
        verify(itemNamed("catalogResult-" + primary + "-track-first"))
        verify(!itemNamed("catalogResult-" + peer + "-track-first"))
        verify(itemNamed("catalogStatus-" + peer))
        verify(withText("Primer acorde"))
        capture("02-caida-local-y-otra-fuente-intactas")
        compare(app.trackCount,1)
        compare(app.queue.length,1)
        verify(app.playing && app.currentTrack?.path === app.tracks[0].path)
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

        const localPath = app.currentTrack.path
        const localQueue = app.queue.map(entry => entry.entryId)
        verify(app.setSetting("internetEnabled", false))
        tryCompare(app, "internetEnabled", false)
        verify(!app.refreshPluginHome(true, false, primary))
        tryVerify(() => app.pluginHomeFor(primary).error.includes("Internet"))
        compare(app.fileUrl("https://example.invalid/art.png"), "")
        compare(app.currentTrack.path, localPath)
        compare(app.queue.map(entry => entry.entryId), localQueue)
        verify(app.setSetting("internetEnabled", true))
        tryCompare(app, "internetEnabled", true)
        tryVerify(() => !app.pluginHomeFor(primary).error && !app.pluginHomeFor(primary).loading, 9000)
    }

    function test_save_remote_album_downloads_tracks_and_reuses_them() {
        const source = fixture.createUnifiedLibraryFixture(false)
        if (!source) {
            skip("Needs an opt-in ephemeral loopback fixture")
            return
        }
        win.width = 1390
        win.height = 940
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(app.isReady)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        verify(app.installPluginPath(source))
        tryCompare(app, "pluginInstalling", false, 8000)
        verify(app.setPluginEnabled(primary, true))
        tryVerify(() => {
            const albums = app.unifiedLibraryCollections("album", primary)
            return albums.some(item => item.remoteId === "saved")
        }, 9000)
        const album = app.unifiedLibraryCollections("album", primary)
            .find(item => item.remoteId === "saved")
        verify(album && album.local === false && !!album.source?.id)
        app.go("albums")
        app.openAlbum(album.albumKey)
        waitForPolish(win)
        tryVerify(() => {
            const button = itemNamed("albumSave")
            return button && button.visible && button.enabled && button.text === "Guardar"
        }, 6000)
        const before = app.trackCount
        const save = itemNamed("albumSave")
        reveal(save)
        mouseClick(save)
        tryVerify(() => app.albumDownloadState(primary, "saved")?.state === "done", 15000)
        compare(app.trackCount, before + 2)
        tryVerify(() => {
            const saved = app.unifiedLibraryCollections("album", primary)
                .find(item => item.remoteId === "saved")
            return !!saved && saved.local === true && saved.albumKey.length > 0
                && saved.source?.id === primary && saved.linkedRemoteId === "saved"
        }, 5000)
        const merged = app.unifiedLibraryCollections("album")
            .filter(item => item.title === album.title)
        compare(merged.length, 1)
        compare(merged[0].remoteId, "saved")
        compare(merged[0].local, true)
        tryVerify(() => {
            const button = itemNamed("albumSave")
            return button && button.visible && button.text === "Guardado"
        }, 5000)

        mouseClick(itemNamed("albumSave"))
        tryVerify(() => app.albumDownloadState(primary, "saved")?.state === "done", 10000)
        wait(150)
        compare(app.trackCount, before + 2)
    }
}
