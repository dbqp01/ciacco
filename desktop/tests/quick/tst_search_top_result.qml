pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    id: qa
    name: "SearchTopResult"
    readonly property var app: win.store
    readonly property string primary: "fixture-nube"
    readonly property string peer: "fixture-rio"
    property var umbral: null
    property string playlistId: ""

    SignalSpy {
        id: providerReplies
        target: core
        signalName: "pluginCatalogSearchFinished"
    }

    function initTestCase() {
        const first = fixture.createUnifiedLibraryFixture(false)
        const second = fixture.createUnifiedLibraryFixture(true)
        if (!first || !second) skip("Requires the synthetic loopback providers")
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        for (const key of ["autoCheckUpdates", "pluginCatalogueOnline", "downloadLyricsOnline",
                           "downloadArtistInformation", "enableDiscordRichPresence"])
            verify(app.setSetting(key, false))
        verify(app.setSetting("internetEnabled", true))
        verify(app.setSetting("reducedMotion", true))
        verify(app.setSetting("theme", "dark"))
        win.width = 1917
        win.height = 1023
        win.requestActivate()
        tryCompare(win, "active", true)

        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        umbral = app.tracks.find(track => track.title === "Umbral")
        verify(!!umbral)
        verify(app.createPlaylistWithTracks("Sesión Ámbar", [umbral]))
        tryVerify(() => app.customPlaylists.some(list => list.name === "Sesión Ámbar"))
        playlistId = app.customPlaylists.find(list => list.name === "Sesión Ámbar").id
        for (const [path, id] of [[first, primary], [second, peer]]) {
            verify(app.installPluginPath(path))
            tryCompare(app, "pluginInstalling", false, 10000)
            verify(!app.pluginById(id).enabled)
            verify(app.setPluginEnabled(id, true))
        }
        tryVerify(() => app.searchSources.some(source => source.id === primary)
                     && app.searchSources.some(source => source.id === peer), 8000)
        tryVerify(() => !itemNamed("appToast"), 8000)
    }

    function init() {
        win.width = 1917
        win.height = 1023
        app.closeSearch()
        app.go("home")
        win.focusSearch()
        tryVerify(() => itemNamed("railSearchField")?.activeFocus)
    }

    function cleanup() {
        for (const list of app.customPlaylists.filter(item => item.name.startsWith("Marcador ")))
            verify(app.deletePlaylist(list))
    }

    function typeQuery(value) {
        const field = itemNamed("railSearchField")
        verify(!!field)
        field.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(field, "activeFocus", true)
        keyClick(Qt.Key_A, Qt.ControlModifier)
        for (const char of value) keyClick(char)
        tryCompare(app, "trimmedQuery", value)
    }

    function click(name) {
        tryVerify(() => !!itemNamed(name)?.enabled, 5000, name)
        const item = itemNamed(name)
        waitForPolish(win)
        mouseClick(item)
    }

    function insideResults(item) {
        const viewport = itemNamed("searchResultsScroll")
        if (!viewport || !item) return false
        const p = item.mapToItem(viewport, 0, 0)
        return p.x >= -1 && p.y >= -1 && p.x + item.width <= viewport.width + 1
               && p.y + item.height <= viewport.height + 1
    }

    function verifyTop(kind, title, local) {
        tryVerify(() => {
            const row = itemNamed("SearchTopResult")?.row
            return row?.kind === kind && row.local === local && (row.media.title || row.media.name) === title
        }, 9000, kind + " " + title + " should be an unambiguous top result")
        const card = itemNamed("SearchTopResult")
        const action = itemNamed("SearchTopAction")
        tryVerify(() => action?.enabled && insideResults(card) && insideResults(action),
                  5000, "Primary result and its action should fit in the first viewport")
        verify(card.width > 2 * card.height, "Primary result stays horizontal at desktop width")
    }

    function catalogReady(...ids) {
        tryVerify(() => ids.every(id => app.catalogRecord(id)?.query === app.trimmedQuery
                                   && app.catalogRecord(id)?.phase === "ready"), 10000)
    }

    function shot(name) {
        if (!captureDir) return
        tryVerify(() => !itemNamed("appToast"), 8000)
        capture(name)
    }

    function test_ambiguous_queries_keep_varied_results() {
        typeQuery("Primer")
        catalogReady(primary, peer)
        shot("buscar-ambiguo")
        for (const [kind, ref] of [["track", "first"], ["album", "record"],
                                  ["artist", "who"], ["playlist", "list"]]) {
            const name = "catalogResult-" + primary + "-" + kind + "-" + ref
            tryVerify(() => !!itemNamed(name)?.action.enabled, 5000, name)
        }
        verify(!itemNamed("SearchTopResult"), "A broad query should not pick a source and media type for the user")
        verify(insideResults(itemNamed("catalogResult-" + primary + "-track-first")))
        verify(["album-record", "artist-who", "playlist-list"].some(suffix =>
            insideResults(itemNamed("catalogResult-" + primary + "-" + suffix))),
            "A different type of media is reachable without scrolling")

        typeQuery("Primer pulso")
        catalogReady(primary, peer)
        verify(!itemNamed("SearchTopResult"), "Two equally named provider tracks must remain separate choices")

        // A unique exact match stops being unique if it could mean a song or a list.
        const amanecer = app.tracks.find(track => track.title === "Amanecer")
        verify(!!amanecer && app.createPlaylistWithTracks("Amanecer", [amanecer]))
        click("searchLibraryScope")
        typeQuery("Amanecer")
        tryVerify(() => app.unifiedSearchResults("playlist", "").some(row => row.local && row.media.name === "Amanecer"))
        tryVerify(() => !!itemNamed("localSearchResult-track-" + amanecer.id))
        verify(!itemNamed("SearchTopResult"), "An exact cross-type tie is ambiguous")
    }

    function test_more_lists_keeps_type_and_scroll_on_return() {
        // The maximized view is covered above. A shorter desktop window makes
        // restoring a nonzero offset observable rather than a vacuous check.
        win.width = 960
        win.height = 620
        for (let index = 1; index <= 12; ++index)
            verify(app.createPlaylistWithTracks("Marcador " + index, [umbral]))
        click("searchLibraryScope")
        typeQuery("Marcador")
        click("searchMore-playlist")
        tryVerify(() => itemNamed("pluginKind-playlist")?.selected)
        const lists = app.unifiedSearchResults("playlist", "")
        compare(lists.length, 12)
        const view = itemNamed("searchResultsScroll")
        verify(!!view)
        tryVerify(() => view.contentHeight - view.height > 60)
        const lastId = lists[lists.length - 1].media.id
        const name = "localSearchResult-playlist-" + lastId
        tryVerify(() => !!itemNamed(name))
        const last = itemNamed(name)
        const offset = Math.max(0, Math.min(
            last.mapToItem(view.contentItem, 0, 0).y - 20, view.contentHeight - view.height))
        verify(offset > 0)
        view.contentY = offset
        tryVerify(() => insideResults(last))
        click(name)
        tryCompare(app, "searchOpen", false)
        tryCompare(app, "selectedPlaylistPath", lastId)
        click("windowCornerBack")
        verifyPrivateReturn("Marcador")
        tryVerify(() => itemNamed("pluginKind-playlist")?.selected)
        tryCompare(itemNamed("searchResultsScroll"), "contentY", offset)
    }

    function test_named_artist_precedes_credited_songs_without_merging_origins() {
        const folder = fixture.createCuartetoSearchFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 6, 10000)
        const query = "cuarteto de nos"
        const artist = "El Cuarteto de Nos"
        typeQuery(query)
        catalogReady(primary, peer)
        compare(app.searchTrackResults.map(track => track.title).sort(),
                ["Circuito abierto", "Doble reflejo", "Patio de papel", "Vuelta lenta"])
        const localChoice = () => visibleItem(item => item.row?.local && item.row.kind === "artist"
            && item.title === artist, itemNamed("searchPriorityMatches"))
        const firstName = "catalogResult-" + primary + "-artist-cuarteto-nube"
        const secondName = "catalogResult-" + peer + "-artist-cuarteto-rio"
        const trackName = "localSearchResult-track-" + app.searchTrackResults[0].id
        shot("buscar-cuarteto-todo")
        verify(!itemNamed("SearchTopResult"), "Identical names from distinct origins are not a unique artist")
        tryVerify(() => !!itemNamed("searchPriorityMatches") && !!itemNamed(trackName),
                  5000, "Exact artist choices take priority over tracks which only share their credit")
        const view = itemNamed("searchResultsScroll")
        const track = itemNamed(trackName)
        for (const [name, target] of [["Biblioteca", localChoice], [firstName, () => itemNamed(firstName)],
                                     [secondName, () => itemNamed(secondName)]]) {
            const row = target()
            tryVerify(() => !!row && insideResults(row), 5000, name + " must fit above the fold")
            const bottom = row.mapToItem(view, 0, row.height).y
            const trackTop = track.mapToItem(view, 0, 0).y
            verify(bottom <= trackTop, name + " should be above songs matched by artist credit")
        }
        compare(view.contentY, 0)
        verify(!!visibleItem(item => item.objectName === "searchLocalCollectionCredit"
                                 && item.text.includes("biblioteca"), localChoice()))
        const albumNames = app.searchAlbumResults.map(album => album.title)
        compare(albumNames, ["Cuaderno norte", "Cuaderno sur"])
        for (const name of albumNames) {
            const album = visibleItem(item => item.row?.local && item.row.kind === "album" && item.title === name)
            verify(!!album, "Missing indexed album " + name)
            const title = visibleItem(item => item.objectName === "searchLocalCollectionTitle", album)
            verify(!!title, "Missing readable label for " + name)
            compare(title.text, name)
            const origin = title.mapToItem(album, 0, 0)
            verify(origin.x >= 0 && origin.y >= 0 && origin.y + title.height <= album.height + 1
                   && !title.truncated && title.width >= title.contentWidth,
                "The compact album tile must display " + title.text)
        }

        clickArtistRow(localChoice, "Biblioteca")
        tryCompare(app, "searchOpen", false)
        tryCompare(app, "selectedArtist", artist)
        click("windowCornerBack")
        verifyCombinedArtistReturn(query)

        for (const [name, provider, ref, song] of [
            [firstName, primary, "cuarteto-nube", "Nubes de tinta"],
            [secondName, peer, "cuarteto-rio", "Marea de vidrio"]
        ]) {
            clickArtistRow(() => itemNamed(name), name)
            tryVerify(() => app.pluginDetail?.kind === "artist"
                            && app.pluginDetail?.remoteId === ref, 5000, provider)
            tryCompare(app, "pluginDetailLoading", false, 8000)
            compare(app.pluginSearchPluginId, provider)
            compare(app.pluginDetailError, "")
            tryVerify(() => app.pluginDetail?.tracks?.some(item => item.title === song))
            click("pluginDetailBack")
            verifyCombinedArtistReturn(query)
        }

        catalogReady(primary, peer)
        providerReplies.clear()
        click("searchLibraryScope")
        typeQuery("el cuarteto de nos")
        verifyTop("artist", artist, true)
        typeQuery(query)
        verifyTop("artist", artist, true)
        shot("buscar-cuarteto-biblioteca")
        wait(1400)
        compare(providerReplies.count, 0)
        compare(app.catalogQuery, "")
        compare(Object.keys(app.catalogSearchRequests).length, 0)
        verify(!app.catalogDebouncePending)
    }

    function clickArtistRow(target, label) {
        tryVerify(() => insideResults(target()), 8000, label)
        const row = target()
        waitForPolish(itemNamed("searchResultsScroll"))
        tryVerify(() => waitForRendering(row, 150) || insideResults(row), 1500)
        mouseClick(row)
    }

    function verifyCombinedArtistReturn(query) {
        tryCompare(app, "searchOpen", true)
        tryCompare(app, "pluginDetail", null)
        tryCompare(app, "trimmedQuery", query)
        tryVerify(() => itemNamed("catalogAllSources")?.selected)
    }

    function test_private_track_artist_and_playlist_open_from_top() {
        verify(providerReplies.valid)
        providerReplies.clear()
        click("searchLibraryScope")
        tryCompare(app, "searchLocalOnly", true)
        typeQuery("Umbral")
        shot("buscar-cancion-biblioteca")
        verifyTop("track", "Umbral", true)
        click("SearchTopAction")
        tryVerify(() => app.currentId === umbral.id && app.playing, 8000)
        app.pause()

        typeQuery("Darsena")
        verifyTop("artist", "Darsena", true)
        click("SearchTopAction")
        tryCompare(app, "searchOpen", false)
        tryCompare(app, "selectedArtist", "Darsena")
        click("windowCornerBack")
        verifyPrivateReturn("Darsena")

        typeQuery("Sesion Ambar")
        shot("buscar-lista-biblioteca")
        verifyTop("playlist", "Sesión Ámbar", true)
        click("SearchTopAction")
        tryCompare(app, "searchOpen", false)
        tryCompare(app, "selectedPlaylistPath", playlistId)
        tryCompare(app, "selectedPlaylistName", "Sesión Ámbar")
        tryVerify(() => app.playlistTracks.some(track => track.id === umbral.id))
        click("windowCornerBack")
        verifyPrivateReturn("Sesion Ambar")

        click("pluginKind-playlist")
        typeQuery("Darsena")
        tryVerify(() => !!itemNamed("searchEmptyResults"), 5000,
                  "An empty type filter still needs a next action")
        click("searchShowAllTypes")
        verifyPrivateReturn("Darsena")
        verifyTop("artist", "Darsena", true)

        // The active peer is deliberately slower than the automatic search debounce.
        wait(1400)
        compare(providerReplies.count, 0)
        compare(app.catalogQuery, "")
        compare(Object.keys(app.catalogSearchRequests).length, 0)
        verify(!app.catalogDebouncePending)
        click("catalogAllSources")
        tryCompare(app, "trimmedQuery", "")
        compare(Object.keys(app.catalogSearchRecords).length, 0)
    }

    function verifyPrivateReturn(query) {
        tryCompare(app, "searchOpen", true)
        tryCompare(app, "trimmedQuery", query)
        tryCompare(app, "searchLocalOnly", true)
        tryVerify(() => itemNamed("searchLibraryScope")?.selected)
    }

    function test_provider_track_artist_and_playlist_open_from_top() {
        click("pluginSelect-" + primary)
        tryCompare(app, "searchCatalogSourceId", primary)
        typeQuery("Primer pulso")
        catalogReady(primary)
        compare(app.catalogRecord(peer), null)
        shot("buscar-cancion-proveedor")
        verifyTop("track", "Primer pulso", false)
        click("SearchTopAction")
        tryVerify(() => app.playing && app.currentTrack?.path === "plugin://fixture-nube/first", 8000)
        app.pause()

        typeQuery("Primer artista")
        catalogReady(primary)
        verifyTop("artist", "Primer artista", false)
        click("SearchTopAction")
        tryVerify(() => app.pluginDetail?.kind === "artist" && app.pluginDetail?.remoteId === "who"
                        && app.pluginDetail?.tracks?.length > 0 && !app.pluginDetailLoading, 8000)
        click("pluginDetailBack")
        verifyProviderReturn("Primer artista")

        typeQuery("Primera lista")
        catalogReady(primary)
        verifyTop("playlist", "Primera lista", false)
        click("SearchTopAction")
        verifyProviderPlaylist("top result")
        click("pluginDetailBack")
        verifyProviderReturn("Primera lista")

        click("pluginKind-playlist")
        tryVerify(() => itemNamed("pluginKind-playlist")?.selected)
        verify(!itemNamed("SearchTopResult"))
        const resultName = "catalogResult-" + primary + "-playlist-list"
        tryVerify(() => {
            const action = itemNamed(resultName)?.action
            return action?.enabled && insideResults(action)
        }, 5000, "The playlist in the filtered result group must be actionable in the viewport")
        const row = itemNamed(resultName)
        waitForPolish(itemNamed("searchResultsScroll"))
        // Click the painted row after the previous hero and its hidden rows
        // have swapped in the Qt scene, not before the first frame can land.
        tryVerify(() => waitForRendering(row, 150) || insideResults(row), 1500)
        mouseClick(row.action)
        verifyProviderPlaylist("filtered entry")
        click("pluginDetailBack")
        verifyProviderReturn("Primera lista")
        tryVerify(() => itemNamed("pluginKind-playlist")?.selected)
    }

    function verifyProviderPlaylist(entry) {
        tryVerify(() => !!app.pluginDetail, 5000, entry + ": playlist click must open a detail")
        compare(app.pluginDetail.kind, "playlist", entry)
        compare(app.pluginDetail.remoteId, "list", entry)
        tryCompare(app, "pluginDetailLoading", false, 8000)
        compare(app.pluginDetailError, "", entry + ": provider must return a successful detail")
        compare(app.pluginDetail.tracks.length, 3, entry + ": detail must show provider tracks")
        compare(app.pluginSearchPluginId, primary)
    }

    function verifyProviderReturn(query) {
        tryCompare(app, "searchOpen", true)
        tryCompare(app, "pluginDetail", null)
        tryCompare(app, "searchCatalogSourceId", primary)
        tryCompare(app, "trimmedQuery", query)
        tryVerify(() => itemNamed("pluginSelect-" + primary)?.selected)
    }
}
