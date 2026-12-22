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
        id: artistPageReply
        target: core
        signalName: "pluginArtistTracksReady"
    }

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

    function test_local_song_keeps_desktop_hero_while_typing() {
        typeQuery("amane")
        verifyTop("track", "Amanecer", true)
        const firstHeight = itemNamed("SearchTopResult").height
        catalogReady(primary, peer)
        verifyTop("track", "Amanecer", true)
        tryVerify(() => !!itemNamed("catalogResult-" + primary + "-album-prefix-album-primary"))

        // Complete the next letter without resetting the field or switching scope.
        keyClick("c")
        tryCompare(app, "trimmedQuery", "amanec")
        verifyTop("track", "Amanecer", true)
        catalogReady(primary, peer)
        verifyTop("track", "Amanecer", true)
        compare(itemNamed("SearchTopResult").height, firstHeight)
        tryVerify(() => !!itemNamed("catalogResult-" + primary + "-album-prefix-album-primary"))
        let lastPeerRec = null
        tryVerify(() => {
            const rec = app.catalogRecord(peer)
            lastPeerRec = rec
            const list = rec && rec.items ? rec.items : []
            if (!rec || rec.query !== "amanec" || rec.phase !== "ready") return false
            for (let i = 0; i < list.length; ++i) {
                if (list[i] && list[i].remoteId === "prefix-album-peer") return true
            }
            return false
        }, 12000, "peer catalog missing prefix-album-peer: " + JSON.stringify(lastPeerRec))

        // An exact remote song must not be displaced by a partial local title.
        keyClick("e")
        tryCompare(app, "trimmedQuery", "amanece")
        catalogReady(primary, peer)
        tryVerify(() => !!itemNamed("catalogResult-" + primary + "-track-prefix-exact-song"))
        verify(itemNamed("SearchTopResult")?.row?.media.title !== "Amanecer")
    }

    function test_z_unique_local_title_fragment_filters_weak_provider_hits() {
        if (!app.tracks.some(track => track.title === "Patio de papel")) {
            const folder = fixture.createCuartetoSearchFixture()
            verify(folder && app.addFolder(folder))
            tryVerify(() => app.tracks.some(track => track.title === "Patio de papel"), 15000)
        }
        typeQuery("patio de p")
        verifyTop("track", "Patio de papel", true)
        const cardHeight = itemNamed("SearchTopResult").height
        for (const query of ["patio de p", "patio de pa"]) {
            if (app.trimmedQuery !== query) keyClick("a")
            tryCompare(app, "trimmedQuery", query)
            catalogReady(primary, peer)
            verifyTop("track", "Patio de papel", true)
            compare(itemNamed("SearchTopResult").height, cardHeight)
            tryVerify(() => !!itemNamed("catalogResult-" + primary + "-track-phrase-related"))
            for (const [kind, id] of [["track", "phrase-track"], ["album", "phrase-album"],
                                      ["artist", "phrase-artist"]]) {
                verify(!itemNamed("catalogResult-" + primary + "-" + kind + "-" + id + "-primary"),
                    "Single-keyword provider hit should not distract from the identified local track")
            }
        }
        // Explicit source browsing remains an escape hatch for provider results.
        click("pluginSelect-" + primary)
        tryVerify(() => !!itemNamed("catalogResult-" + primary + "-track-phrase-track-primary"))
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
        const hero = itemNamed("SearchTopResult")
        verify(!!hero && hero.height >= 172, "Even a broad query has a full-size result")
        verify(insideResults(hero))
        verify(insideResults(itemNamed("catalogResult-" + primary + "-track-first")))
        verify(["album-record", "artist-who", "playlist-list"].some(suffix =>
            insideResults(itemNamed("catalogResult-" + primary + "-" + suffix))),
            "A different type of media is reachable without scrolling")

        typeQuery("Primer pulso")
        catalogReady(primary, peer)
        verifyTop("track", "Primer pulso", false)
        const winner = itemNamed("SearchTopResult").row.providerId
        const other = winner === primary ? peer : primary
        tryVerify(() => !!itemNamed("catalogResult-" + other + "-track-first")?.action.enabled)
        verify(itemNamed("catalogResult-" + winner + "-track-first").action === itemNamed("SearchTopAction"),
               "The winning row appears only as the hero")

        // An exact song/list tie still has a large card and keeps the other action.
        const amanecer = app.tracks.find(track => track.title === "Amanecer")
        verify(!!amanecer && app.createPlaylistWithTracks("Amanecer", [amanecer]))
        click("searchLibraryScope")
        typeQuery("Amanecer")
        tryVerify(() => app.unifiedSearchResults("playlist", "").some(row => row.local && row.media.name === "Amanecer"))
        tryVerify(() => !!itemNamed("localSearchResult-track-" + amanecer.id))
        verifyTop("track", "Amanecer", true)
        const temporary = app.customPlaylists.find(list => list.name === "Amanecer")
        tryVerify(() => !!itemNamed("localSearchResult-playlist-" + temporary.id))
        verify(!!temporary && app.deletePlaylist(temporary))
        tryVerify(() => !app.customPlaylists.some(list => list.name === "Amanecer"))
        typeQuery("zz result that does not exist")
        verify(!itemNamed("SearchTopResult"), "A zero-result search must not show a card")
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
        // The last delegate may exist before Flow positions it in its row.
        tryVerify(() => last.parent.y > 0
            && last.mapToItem(view.contentItem, 0, 0).y + last.height <= view.contentHeight)
        waitForPolish(view)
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

    function test_named_artist_shows_one_origin_and_only_credited_songs() {
        verify(app.setSetting("followAlbumCoverColor", true))
        verify(app.setSetting("liteMode", false))
        const folder = fixture.createCuartetoSearchFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 6, 10000)
        const query = "cuarteto de nos"
        const artist = "El Cuarteto de Nos"
        const noise = "Noche con Cuarteto de Nos"
        const firstArtist = "catalogResult-" + primary + "-artist-cuarteto-nube"
        const secondArtist = "catalogResult-" + peer + "-artist-cuarteto-rio"
        const secondTrack = "catalogResult-" + peer + "-track-cuarteto-rio-track"
        typeQuery(query)
        catalogReady(primary, peer)
        const songs = app.searchTrackResults
        compare(songs.map(track => track.title).sort(),
                ["Circuito abierto", "Doble reflejo", "Patio de papel", "Vuelta lenta"])
        for (const source of [primary, peer])
            verify(app.catalogRecord(source).items.some(item => item.title === noise),
                   "The fixture must really return an unrelated title match")
        verifyTop("artist", artist, true)
        const view = itemNamed("searchResultsScroll")
        const top = itemNamed("SearchTopResult")
        const tracks = itemNamed("searchArtistTracks")
        verify(!!tracks && insideResults(tracks))
        verify(top.mapToItem(view, 0, top.height).y <= tracks.mapToItem(view, 0, 0).y)
        for (const song of songs)
            verify(!!visibleItem(item => item.objectName === "localSearchResult-track-" + song.id, tracks),
                   "Expected the credited local song " + song.title)
        verify(!itemNamed(firstArtist) && !itemNamed(secondArtist), "Overview shows exactly one artist origin")
        verify(!itemNamed(secondTrack) && !withText("Nubes de tinta"),
               "A display-name match cannot link either provider artist to the local artist")
        const recording = app.catalogRecord(primary).items.find(item => item.remoteId === "cuarteto-nube-track")
        verify(!!recording)
        app.downloadPluginTrack(primary, recording)
        tryVerify(() => !!app.downloadedPluginTrack(primary, recording.remoteId), 20000,
                  "The fixture must persist a real exact provider-to-local recording association")
        verify(!itemNamed(secondTrack), "The same-name peer still has no verified association")
        verify(!withText(noise) && !itemNamed("catalogResult-" + primary + "-track-cuarteto-nube-local-copy"))
        tryVerify(() => !!itemNamed("searchMoreArtistTracks"), 8000,
                  "The artist endpoint supplies a track missing from ordinary search")
        click("searchMoreArtistTracks")
        tryVerify(() => !!withText("Solo en la ficha") && !!withText("Publicado 0"))
        verify(!itemNamed(firstArtist) && !itemNamed(secondArtist))
        const nextPage = "searchArtistNextPage-" + primary
        tryVerify(() => itemNamed(nextPage)?.enabled)
        const pager = itemNamed(nextPage)
        tryVerify(() => {
            const y = pager.mapToItem(view.contentItem, 0, 0).y;
            view.contentY = Math.max(0, Math.min(view.contentHeight - view.height, y - 100));
            return insideResults(pager);
        }, 5000, "Scroll the pagination control into the viewport after the rows settle")
        artistPageReply.clear()
        tryVerify(() => {
            if (artistPageReply.count > 0) return true
            mouseClick(pager)
            return !pager.enabled
        }, 3000, "The page button must receive the real pointer click")
        tryVerify(() => artistPageReply.signalArguments.some(reply => reply[1] === primary
            && reply[3] === 1 && !reply[5]), 8000, "The native provider must return page 1")
        tryVerify(() => !!withText("Publicado 1"))
        tryVerify(() => !itemNamed(nextPage))
        // The search result can remain mounted behind another view. Hidden
        // previews must release both detail and pagination owners.
        const search = visibleItem(item => typeof item.candidateArtistProviders === "function")
        verify(!!search && search.artistProviders.length > 0)
        try {
            search.visible = false
            compare(search.artistProviders.length, 0, "a hidden search owns no provider page")
            compare(search.artistCandidates.length, 0)
        } finally {
            search.visible = true
        }
        tryVerify(() => search.artistProviders.length > 0)
        view.contentY = 0
        const glow = itemNamed("searchResultLight")
        const rail = itemNamed("collectionRailGlass")
        tryVerify(() => glow?.artwork.startsWith("file:") && glow.pigments[0]?.s > 0.2,
                  5000, "The credited local cover supplies real color before playback")
        tryVerify(() => rail?.useBlur && rail.tint.a < 1, 3000, "Browsing uses translucent chrome")
        shot("buscar-cuarteto-todo")
        verify(app.setSetting("liteMode", true))
        tryVerify(() => !glow.artwork && !rail.useBlur && rail.tint.a >= 0.99)
        shot("buscar-cuarteto-lite")
        verify(app.setSetting("liteMode", false))
        tryVerify(() => glow.pigments[0]?.s > 0.2 && rail.useBlur, 5000)
        const originalWidth = win.width
        const originalHeight = win.height
        try {
            for (const size of [[1917, 1023], [1280, 800]]) {
                win.width = size[0]
                win.height = size[1]
                waitForPolish(win.contentItem, 3000)
                tryVerify(() => {
                    const pos = top.mapToItem(view, 0, 0)
                    return Math.abs((view.width - top.width) / 2 - pos.x) <= 1
                }, 3000, "Results should use the same centered reading measure")
                verify(top.width <= 1120)
                const action = itemNamed("SearchTopAction")
                verify(insideResults(action) && action.enabled)
                const actionPos = action.mapToItem(top, action.width, action.height)
                verify(actionPos.x <= top.width && actionPos.y <= top.height)
                const firstRow = itemNamed("localSearchResult-track-" + songs[0].id)
                verify(insideResults(firstRow), "An artist and their first song must be visible together")
                if (size[0] === 1280) shot("buscar-cuarteto-1280")
            }
        } finally {
            win.width = originalWidth
            win.height = originalHeight
        }
        click("SearchTopAction")
        tryCompare(app, "searchOpen", false)
        tryCompare(app, "selectedArtist", artist)
        tryVerify(() => !!itemNamed("artistOnlineSongs"))
        tryVerify(() => !!itemNamed("artistOnlineTrack-" + primary + "-cuarteto-nube-detail-only"))
        verify(!itemNamed("artistOnlineTrack-" + primary + "-cuarteto-nube-track"),
               "Do not duplicate the linked local recording")
        verify(!itemNamed("artistOnlineTrack-" + primary + "-cuarteto-nube-local-copy"))
        tryVerify(() => !!itemNamed("artistOnlineAlbum-" + primary + "-record"))
        tryVerify(() => !!itemNamed("artistOnlineNextPage-" + primary))
        shot("ficha-artista-fuentes")
        click("windowCornerBack")
        tryCompare(app, "searchOpen", true)
        tryCompare(app, "trimmedQuery", query)
        tryVerify(() => itemNamed("catalogAllSources")?.selected)
        tryVerify(() => !!itemNamed("searchArtistCatalog-" + primary))
        click("searchArtistCatalog-" + primary)
        tryCompare(app, "searchOpen", false)
        tryCompare(app, "selectedArtist", artist)
        tryVerify(() => !!itemNamed("artistOnlineTrack-" + primary + "-cuarteto-nube-detail-only"), 8000)
        tryVerify(() => !!itemNamed("artistOnlineAlbum-" + primary + "-record"))
        win.focusSearch()
        tryCompare(app, "searchOpen", true)
        typeQuery(query)
        catalogReady(primary, peer)
        tryVerify(() => itemNamed("catalogAllSources")?.selected)

        // The Artistas facet filters the ready combined catalogue in place.
        // The same display name must still expose both independent identities.
        const artistChoices = [
            [firstArtist, primary, "cuarteto-nube", "cuarteto-nube-detail-only"],
            [secondArtist, peer, "cuarteto-rio", "cuarteto-rio-track"]
        ]
        function verifyRemoteArtist(source, id, track) {
            tryVerify(() => app.pluginSearchPluginId === source
                && app.pluginDetail?.kind === "artist" && app.pluginDetail.remoteId === id
                && app.pluginDetail.tracks.some(row => row.remoteId === track), 8000)
            tryVerify(() => !!itemNamed("pluginDetailTitle"))
            verify(app.pluginDetail.albums.some(row => row.remoteId === "record"))
            verify(!itemNamed("artistOnlineTrack-" + primary + "-cuarteto-nube-detail-only"),
                   "The remote homonym must not inherit the local artist's verified primary source")
        }
        for (const [card, source, nativeId, detailTrack] of artistChoices) {
            click("pluginKind-artist")
            tryVerify(() => itemNamed("pluginKind-artist")?.selected)
            compare(app.catalogQuery, query)
            compare(app.catalogKind, "all")
            tryVerify(() => artistChoices.every(([name]) => {
                const action = itemNamed(name)?.action
                return !!action?.enabled && insideResults(action)
            }), 8000, "Both provider artists should be actionable in the filtered results")
            verifyTop("artist", artist, true)

            click(card)
            if (source === primary) {
                tryCompare(app, "searchOpen", false)
                tryCompare(app, "selectedArtist", artist)
                tryVerify(() => !!itemNamed("artistOnlineTrack-" + source + "-" + detailTrack), 8000)
                tryVerify(() => !!itemNamed("artistOnlineAlbum-" + source + "-record"))
            } else {
                verifyRemoteArtist(source, nativeId, detailTrack)
                click("pluginDetailBack")
            }

            win.focusSearch()
            tryCompare(app, "searchOpen", true)
            typeQuery(query)
            catalogReady(primary, peer)
        }
        click("pluginKind-")
        tryVerify(() => itemNamed("pluginKind-")?.selected)
        click("pluginSelect-" + peer)
        catalogReady(peer)
        verifyTop("artist", artist, false)
        compare(itemNamed("SearchTopResult").row.providerId, peer)
        tryVerify(() => insideResults(itemNamed(secondTrack)))
        verify(!itemNamed(firstArtist) && !withText("Nubes de tinta") && !withText(noise))
        verify(!itemNamed("localSearchResult-track-" + songs[0].id))
        shot("buscar-cuarteto-proveedor")

        click("SearchTopAction")
        verifyRemoteArtist(peer, "cuarteto-rio", "cuarteto-rio-track")
        click("pluginDetailBack")
        win.focusSearch()
        tryCompare(app, "searchOpen", true)
        typeQuery(query)
        click("pluginSelect-" + peer)
        catalogReady(peer)
        verifyProviderReturn(query, peer)
        let providerSong = null
        tryVerify(() => { providerSong = itemNamed(secondTrack); return !!providerSong?.action?.enabled; }, 5000)
        waitForPolish(itemNamed("searchResultsScroll"))
        tryVerify(() => waitForRendering(providerSong, 150) || insideResults(providerSong), 1500)
        mouseClick(providerSong)
        tryVerify(() => app.playing && app.currentTrack?.path === "plugin://fixture-rio/cuarteto-rio-track", 8000)
        app.pause()
        click("dockArtist-0")
        tryVerify(() => app.searchOpen && app.pluginSearchPluginId === peer
                        && app.pluginSearchKind === "artist" && app.pluginSearchQuery === artist, 8000)
        tryVerify(() => itemNamed("pluginEntry-0-0")?.media?.remoteId === "cuarteto-rio", 8000)
        mouseClick(itemNamed("pluginEntry-0-0"))
        verifyRemoteArtist(peer, "cuarteto-rio", "cuarteto-rio-track")
        click("pluginDetailBack")

        // The local search -> playable song -> artist credit must land on the
        // same hybrid profile seen from the library, never the unlinked peer.
        win.focusSearch()
        tryCompare(app, "searchOpen", true)
        click("searchLibraryScope")
        typeQuery("Patio de papel")
        verifyTop("track", "Patio de papel", true)
        click("SearchTopAction")
        tryVerify(() => app.playing && app.currentId === songs.find(t => t.title === "Patio de papel").id, 8000)
        app.pause()
        click("dockArtist-0")
        tryCompare(app, "selectedArtist", artist)
        tryCompare(app, "searchOpen", false)
        tryVerify(() => !!itemNamed("artistOnlineTrack-" + primary + "-cuarteto-nube-detail-only"), 8000)
        verify(!itemNamed("artistOnlineTrack-" + peer + "-cuarteto-rio-track"))
        win.focusSearch()
        tryCompare(app, "searchOpen", true)

        providerReplies.clear()
        click("searchLibraryScope")
        typeQuery("el cuarteto de nos")
        verifyTop("artist", artist, true)
        typeQuery(query)
        verifyTop("artist", artist, true)
        verify(!itemNamed("searchArtistCatalog-" + primary) && !withText("Solo en la ficha"))
        shot("buscar-cuarteto-biblioteca")
        wait(1400)
        compare(providerReplies.count, 0)
        compare(app.catalogQuery, "")
        compare(Object.keys(app.catalogSearchRequests).length, 0)
        verify(!app.catalogDebouncePending)

        // A display winner must not hide the other cross-type exact match.
        verify(app.createPlaylistWithTracks(artist, [songs[0]]))
        typeQuery("el cuarteto de nos")
        tryVerify(() => app.searchPlaylistResults.some(list => list.name === artist))
        verifyTop("artist", artist, true)
        const sameNameList = app.searchPlaylistResults.find(list => list.name === artist)
        tryVerify(() => !!itemNamed("localSearchResult-playlist-" + sameNameList.id))
        verify(!itemNamed("searchArtistCatalog-" + primary), "Ambiguity should not enable artist-only mode")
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
        verifyTop("playlist", "Primera lista", false)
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

    function verifyProviderReturn(query, provider = primary) {
        tryCompare(app, "searchOpen", true)
        tryCompare(app, "pluginDetail", null)
        tryCompare(app, "searchCatalogSourceId", provider)
        tryCompare(app, "trimmedQuery", query)
        tryVerify(() => itemNamed("pluginSelect-" + provider)?.selected)
    }
}
