pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "ArtistBrowser"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("downloadArtistInformation", false))
        verify(win.store.setSetting("downloadLyricsOnline", false))
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 1400
        win.height = 926
        win.requestActivate()
        tryCompare(win.store, "onboardingOpen", false)
    }

    // Use the real Store against an offline bridge. Even a regression must not
    // send the synthetic artist names to a live integration.
    Component {
        id: offline
        Store {
            id: testStore
            property var fakeCachedProfiles: ({})
            property QtObject core: QtObject {
                property int cacheReads: 0
                function cachedArtistProfiles() { cacheReads++; return testStore.fakeCachedProfiles }
                property var player: ({ trackId: -1 })
                property var queue: []
                property var progress: ({})
                property var settings: ({ autoCheckUpdates: false, downloadArtistInformation: false,
                                          reducedMotion: true, theme: "dark", onboardingVersion: 1 })
                property var library: ({})
                property var jobs: []
                property var syncInfo: ({})
                property var plugins: []
                property var marketplacePlugins: []
                property string bootError: ""
                property bool ready: true
                property string appVersion: "offline"
                property string coreVersion: "offline"
                property bool systemDark: true
                property var requests: []
                property var plays: []
                property var commands: []
                function playTracks(ids, index) { plays = plays.concat([{ids, index}]) }
                function command(action) { commands = commands.concat([action]) }
                function requestArtistInfo(name, days) {
                    requests = requests.concat([{name, days}])
                    return requests.length
                }

                signal lyricsResponse(var requestId, var trackId, var kind, var lyrics, var error)
                signal lyricsSaved(var trackId, var savedPath)
                signal artistInfoReady(var artist, var info)
                signal artistInfoFailed(var artist, var error)
                signal autoEqSearchReady(var models)
                signal autoEqSearchFailed(var error)
                signal autoEqProfileReady(var profile)
                signal autoEqProfileFailed(var error)
                signal coverPaletteReady(var artworkPath, var palette)
                signal moodInstallFinished(var analysisJobId, var error)
                signal localAlignPrepareFinished(var error)
                signal localAlignRemoveFinished(var error)
                signal updateReady(var info)
                signal updateFailed(var error)
                signal marketplaceFailed(var error)
                signal pluginInstalled(var info)
                signal pluginInstallFailed(var error)
                signal pluginSearchReady(var pluginId, var result)
                signal pluginSearchFailed(var pluginId, var error)
                signal pluginDownloadFinished(var result)
                signal pluginDownloadFailed(var error)
                signal pluginImportFinished(var kind, var summary)
                signal pluginImportFailed(var kind, var error)
                signal errorOccurred(var message)
            }
        }
    }

    function test_artist_info_respects_download_permission() {
        const app = createTemporaryObject(offline, null)
        verify(app)
        compare(app.appVersion, "offline")
        const api = app.core
        app.openArtist("Dársena")
        app.loadArtistInfo("Dársena", false)
        compare(app.selectedArtist, "Dársena")
        compare(api.requests.length, 0)
        compare(app.artistInfoLoading, "")

        // Explicit refresh is still available. An older response belongs to
        // its own artist and cannot replace the new selection or its progress.
        app.loadArtistInfo("Dársena", true)
        compare(api.requests[0].days, 0)
        app.openArtist("Sol")
        compare(api.requests.length, 1)
        app.loadArtistInfo("Sol", true)
        compare(api.requests.length, 2)
        api.artistInfoReady("Dársena", {name: "Dársena", biography: "Uno"})
        compare(app.artistInfoFor(app.selectedArtist), null)
        compare(app.artistInfoLoading, "Sol")
        api.artistInfoReady("Sol", {name: "Sol", biography: "Dos"})
        compare(app.artistInfoLoading, "")
        compare(app.artistInfoFor(app.selectedArtist).biography, "Dos")
        app.openArtist("DÁRSENA")
        compare(app.artistInfoFor(app.selectedArtist).biography, "Uno")
        compare(api.requests.length, 2)

        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.openArtist("Sol")
        compare(api.requests.length, 2)
        app.openArtist("Niebla")
        compare(api.requests.length, 3)
        compare(api.requests[2].name, "Niebla")
        compare(api.requests[2].days, -1)
    }

    function test_artist_photo_prefetch() {
        const app = createTemporaryObject(offline, null)
        verify(app)
        const api = app.core
        app.prefetchArtistPhotos(["Sol", "Luna"])
        compare(api.requests.length, 0)

        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.prefetchArtistPhotos(["Sol", "Luna", "sol", "Mar"])
        compare(api.requests.length, 2)
        compare(api.requests.map(r => r.name).join(","), "Sol,Luna")
        compare(api.requests[0].days, -1)

        // A new visible window replaces queued work but keeps active lookups.
        app.prefetchArtistPhotos(["Cielo", "Bruma"])
        compare(api.requests.length, 2)
        api.artistInfoReady("Sol", {name: "Sol", imagePath: "C:/sol.jpg"})
        compare(api.requests.length, 3)
        compare(api.requests[2].name, "Cielo")
        api.artistInfoReady("Luna", {name: "Luna", imagePath: "C:/luna.jpg"})
        compare(api.requests.length, 4)
        compare(api.requests[3].name, "Bruma")

        // Cached and failed artists are not looked up again in the same pass.
        app.prefetchArtistPhotos(["Sol", "Luna"])
        api.artistInfoFailed("Bruma", "sin red")
        compare(api.requests.length, 4)
        app.prefetchArtistPhotos(["Bruma"])
        compare(api.requests.length, 4)
        app.retryArtistPhotos(["Bruma"])
        compare(api.requests.length, 5)
    }

    function test_opt_out_discards_queue_and_late_replies() {
        const app = createTemporaryObject(offline, null)
        const api = app.core
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.prefetchArtistPhotos(["Uno", "Dos", "Tres"])
        compare(api.requests.length, 2)
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: false})
        api.artistInfoReady("Uno", {name: "Uno", imagePath: "C:/late.jpg"})
        api.artistInfoFailed("Dos", "Fixture")
        compare(api.requests.length, 2)
        compare(app.artistInfoFor("Uno"), null)
        compare(Object.keys(app.artistInfoInFlight).length, 0)
        app.retryArtistPhotos(["Tres"])
        compare(api.requests.length, 2)
        // Re-enable, then move away during the debounce. Closing the view
        // invalidates pending visible work even if permission stays on.
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.prefetchArtistPhotos(["Cuatro", "Cinco", "Seis"])
        compare(api.requests.length, 4)
        app.cancelArtistPrefetch()
        api.artistInfoReady("Cuatro", {name: "Cuatro"})
        api.artistInfoReady("Cinco", {name: "Cinco"})
        compare(api.requests.length, 4)
    }

    Component {
        id: browser
        ArtistsView {
            property var cachedProfiles: ({})
            store: offline.createObject(this, {fakeCachedProfiles: cachedProfiles})
            property int windowWidth: 1400
            x: windowWidth <= 1000 ? 64 : 216
            y: Theme.titlebarHeight
            z: 90
            width: windowWidth - x
            height: 620 - Theme.footerHeight - y
        }
    }

    function pageWith(names, width = 1400, cachedProfiles = ({})) {
        const page = createTemporaryObject(browser, win.contentItem, {windowWidth: width, cachedProfiles})
        const app = page.store
        verify(app)
        compare(app.appVersion, "offline")
        app.core.library = {
            artists: names.map(name => ({name, albumCount: 1, trackCount: 1, artworkId: 1})),
            albums: [{albumKey: "a", title: "Mar", artists: ["Sol", "Luna"], albumArtists: ["Sol"]}],
            tracks: [
                {id: 7, albumKey: "a", albumTitle: "Mar", title: "Noche", trackNumber: 2, durationMs: 3400,
                 artists: ["Luna"], albumArtists: ["Sol"]},
                {id: 6, albumKey: "a", albumTitle: "Mar", title: "Día", trackNumber: 1, durationMs: 3200,
                 artists: ["Sol"], albumArtists: ["Sol"]}
            ]
        }
        verify(page && waitForRendering(page))
        return page
    }

    function test_artist_view_prefetches_visible_photos() {
        const page = pageWith(["Sol", "Luna", "Mar"])
        const api = page.store.core
        compare(api.requests.length, 0)
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        tryVerify(() => api.requests.length >= 2, 1500)
        compare(api.requests.map(r => r.name).join(","), "Luna,Mar")
        compare(api.requests[0].days, -1)
        // Two lookups run at once; the third visible artist waits its turn.
        api.artistInfoReady("Luna", {name: "Luna", imagePath: "C:/luna.jpg"})
        tryVerify(() => api.requests.length >= 3, 1500)
        compare(api.requests[2].name, "Sol")
        compare(api.requests[2].days, -1)
        api.artistInfoFailed("Mar", "Fixture")
        const retry = part(page, "artistPhotosRetry")
        mouseClick(retry)
        compare(api.requests.length, 4)
        compare(api.requests[3].name, "Mar")
        page.visible = false
        api.artistInfoFailed("Sol", "Fixture")
        api.artistInfoFailed("Mar", "Fixture")
        compare(api.requests.length, 4)
    }

    function part(page, name) {
        const item = visibleItem(i => i.objectName === name, page)
        verify(item !== null, name)
        return item
    }

    function test_index_keyboard_and_credits() {
        const page = pageWith(["Sol", "Luna", "8 bits", "Árbol", "Dársena", "Cielo", "Bruma"])
        const directory = part(page, "artistIndex")
        const list = part(page, "artistList")
        compare(directory.width, 300)
        compare(directory.directory.jumps.map(j => j.letter).join(""), "#BCDLS")
        compare(directory.directory.rows[2].entry.name, "8 bits")
        compare(directory.directory.rows[3].entry.name, "Árbol")
        compare(list.itemAtIndex(0).height, 56)
        compare(list.itemAtIndex(1).height, 38)
        const all = part(page, "artistAll")
        all.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        const first = part(page, "artistRow-2")
        tryCompare(first, "activeFocus", true)
        keyClick(Qt.Key_Return)
        compare(page.artist, "8 bits")
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Space)
        compare(page.artist, "Árbol")
        compare(page.store.core.plays.length, 0)
        keyClick(Qt.Key_Up)
        keyClick(Qt.Key_Up)
        tryCompare(all, "activeFocus", true)
        keyClick(Qt.Key_Return)
        compare(page.artist, "")

        mouseClick(part(page, "artistJump-S"))
        tryVerify(() => list.atYEnd)
        const sol = part(page, "artistRow-" + (list.count - 1))
        compare(sol.text, "Sol")
        mouseDoubleClickSequence(sol)
        compare(page.artist, "Sol")
        compare(page.store.core.plays.length, 1)
        compare(page.store.core.plays[0].ids.join(","), "7,6")
        compare(page.store.core.requests.length, 0)
    }

    function test_grid_data() {
        return [
            {tag: "wide", w: 1400, columns: 6, edge: 200},
            {tag: "compact", w: 960, columns: 4, edge: 150},
            {tag: "narrow-pane", w: 1001, columns: 3, edge: 112}
        ]
    }

    function test_grid(data) {
        const page = pageWith(["Sol", "Luna"], data.w)
        const details = part(page, "artistDetails")
        compare(details.columns, data.columns)
        compare(details.count, 1)
        verify(!findChild(page, "artistJumps").visible)
        const portrait = part(page, "artistHeroPortrait")
        compare(portrait.width, data.edge)
        compare(portrait.artist, "")
        mouseClick(part(page, "artistTile-0"))
        compare(page.artist, "Sol")
        compare(portrait.initial, "S")
        compare(portrait.photo, "")
        compare(page.store.core.plays.length, 0)
        const play = part(page, "artistPlay")
        const shuffle = part(page, "artistShuffle")
        verify(shuffle.mapToItem(page, shuffle.width, 0).x <= page.width)
        compare(play.height, 44)
        waitForPolish(win)
        verify(details.atYBeginning)
        const pos = play.mapToItem(page, 0, 0)
        verify(pos.y >= 0 && pos.y + play.height < page.height)
        mouseClick(play)
        compare(page.store.core.plays.length, 1)
        shuffle.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.store.core.plays.length, 2)
        compare(page.store.core.commands[0].kind, "set_shuffle")
        mouseClick(part(page, "artistAll"))
        compare(page.artist, "")
        tryVerify(() => !!visibleItem(i => i.objectName === "artistTile-1", page))
        const moon = part(page, "artistTile-1")
        moon.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.artist, "Luna")
        compare(page.store.core.requests.length, 0)
    }

    function test_rapid_navigation() {
        const page = pageWith(["Sol", "Luna", "Mar", "Un nombre de artista que ocupa varias líneas"])
        const details = part(page, "artistDetails")
        const title = part(page, "artistHeroName")
        const previousMotion = Theme.motion
        try {
            Theme.motion = true
            for (const name of ["Sol", "Luna", "Mar", "Sol"]) {
                page.store.openArtist(name)
                waitForPolish(win)
                compare(title.text, name)
                verify(details.atYBeginning)
            }
            tryCompare(title, "opacity", 1)
            page.windowWidth = 1001
            page.store.openArtist("Un nombre de artista que ocupa varias líneas")
            Theme.motion = false
            waitForPolish(win)
            compare(title.opacity, 1)
            verify(details.atYBeginning)
            page.store.openArtist("Sol")
            waitForPolish(win)
            verify(details.atYBeginning)
            compare(page.store.core.requests.length, 0)
        } finally {
            Theme.motion = previousMotion
        }
    }

    function test_switch_while_loading() {
        const page = pageWith(["Sol", "Luna"])
        const api = page.store.core
        page.store.openArtist("SOL")
        compare(page.artist, "Sol")
        const details = part(page, "artistDetails")
        waitForPolish(win)
        details.contentY = details.originY + details.contentHeight - details.height + details.bottomMargin
        tryVerify(() => details.atYEnd)
        const reload = part(page, "artistRefresh")
        mouseClick(reload)
        compare(api.requests[0].name, "Sol")
        compare(api.requests[0].days, 0)
        verify(!reload.enabled)
        page.store.openArtist("Luna")
        waitForPolish(win)
        tryVerify(() => details.atYBeginning)
        api.artistInfoReady("Sol", {name: "Sol", biography: "Ficha anterior"})
        compare(page.info, null)
        compare(page.loading, false)
        const portrait = part(page, "artistHeroPortrait")
        compare(portrait.initial, "L")
        page.store.loadArtistInfo("Luna", true)
        api.artistInfoReady("Luna", {name: "Luna", biography: "Ficha nueva",
                                    imageUrl: "https://example.invalid/never-fetch",
                                    similarArtists: [{name: "Sol"}]})
        compare(page.info.biography, "Ficha nueva")
        compare(portrait.photo, "")
        compare(api.requests.length, 2)
        waitForPolish(win)
        details.contentY = details.originY + details.contentHeight - details.height + details.bottomMargin
        tryVerify(() => details.atYEnd)
        const related = visibleItem(i => i.text === "Sol" && typeof i.triggerAction === "function", details)
        verify(related && related.enabled)
        mouseClick(related)
        compare(page.artist, "Sol")
        compare(page.info.biography, "Ficha anterior")
        compare(api.requests.length, 2)
    }


    Component {
        id: swatch
        Rectangle {
            x: 450; y: 110; z: 100
            width: 160; height: 80; color: "#ea3044"
            Rectangle { x: 40; width: 80; height: 80; color: "#00ec18" }
        }
    }

    // Keep the mock page's synthetic portraits over its own blank backplate.
    Component {
        id: artistBackplate
        Rectangle {
            anchors.fill: parent
            color: Theme.bg
            z: 88
        }
    }

    function test_cached_portrait_data() {
        return [{tag: "dark-wide", width: 1400, theme: "dark"},
                {tag: "light-compact", width: 960, theme: "light"}]
    }

    function test_cached_portrait(data) {
        verify(win.store.setSetting("theme", data.theme))
        win.width = data.width
        verify(waitForRendering(win.contentItem))
        // Synthetic landscape image in the runner's temporary profile.
        const folder = String(musicFolder)
        verify(folder.startsWith("file:///"))
        const url = folder.slice(0, folder.lastIndexOf("/") + 1)
        const path = decodeURIComponent(url.slice(7)).replace(/^\/(?=[a-z]:\/)/i, "") + "Retrato #1 100%.png"
        const sample = createTemporaryObject(swatch, win.contentItem)
        verify(waitForRendering(sample))
        let saved = false
        verify(sample.grabToImage(image => saved = image.saveToFile(path)))
        tryVerify(() => saved)
        sample.visible = false

        const backplate = createTemporaryObject(artistBackplate, win.contentItem)
        verify(!!backplate)
        const cached = {sol: {name: "Sol", imagePath: path, biography: "Perfil local"}}
        const page = pageWith(["Sol", "Luna"], data.width, cached)
        const grid = visibleItem(item => item.objectName.startsWith("artistTilePortrait-")
                                 && item.artist === "Sol", page)
        verify(!!grid)
        compare(page.store.artistInfoFor("Sol")?.imagePath, path)
        verify(grid.photo.length > 0)
        tryCompare(grid, "hasPhoto", true)
        compare(page.store.core.cacheReads, 1)
        compare(page.store.core.requests.length, 0)
        capture("artist-cached-grid-" + data.tag)
        const portrait = part(page, "artistHeroPortrait")
        page.store.openArtist("Sol")
        tryCompare(portrait, "hasPhoto", true)
        compare(page.store.artistInfoFor("Sol").biography, "Perfil local")
        tryVerify(() => {
            const image = grabImage(win.contentItem)
            const ratio = win.screen.devicePixelRatio
            const pos = portrait.mapToItem(win.contentItem, 0, 0)
            const x = Math.floor((pos.x + portrait.width * 0.14) * ratio)
            const y = Math.floor((pos.y + portrait.height / 2) * ratio)
            // A center crop is solid green; stretching would preserve red sidebars.
            return image.green(x, y) > 220 && image.red(x, y) < 10
                    && image.green(Math.ceil(pos.x * ratio) + 2, Math.ceil(pos.y * ratio) + 2) < 210
        })
        capture("artist-cached-detail-" + data.tag)
        page.store.openArtist("Luna")
        tryCompare(portrait, "hasPhoto", false)
        compare(portrait.photo, "")
        compare(portrait.initial, "L")
        compare(page.store.core.requests.length, 0)
        page.visible = false
        const reopened = pageWith(["Sol", "Luna"], data.width, cached)
        const reopenedGrid = visibleItem(item => item.objectName.startsWith("artistTilePortrait-")
                                         && item.artist === "Sol", reopened)
        verify(!!reopenedGrid)
        tryCompare(reopenedGrid, "hasPhoto", true)
        compare(reopened.store.core.requests.length, 0)
        verify(win.store.setSetting("theme", "dark"))
        win.width = 1400
    }


    function test_roles_and_local_filter() {
        const page = pageWith(["Sol", "Luna", "Mar"], 960)
        const app = page.store
        const api = app.core
        const own = {albumKey: "a", title: "Día 10", albumArtists: ["SOL"], artists: ["Luna"], year: 2022}
        const guest = {albumKey: "b", title: "Dia 2", albumArtists: ["Luna"], artists: ["Sol", "Luna", "Mar"]}
        const fallback = {albumKey: "c", title: "Nube", albumArtists: [], artists: ["Sol"]}
        function track(id, album, artists, n) {
            return {id, albumKey: album.albumKey, albumTitle: album.title, albumArtists: album.albumArtists,
                    artists, title: "Tema " + id, trackNumber: n, durationMs: 65000}
        }
        api.library = {artists: app.artists, albums: [own, guest, fallback], tracks: [
            track(10, own, ["Luna"], 7), track(5, fallback, ["Sol"], 0),
            track(7, guest, ["Luna", "Sol", "Mar"], 5), track(3, guest, ["Luna"], 3),
            track(2, guest, ["Sol", "Mar"], 1)
        ]}
        app.selectedAlbumKey = "c"
        app.openArtist("Sol")
        waitForPolish(win)
        compare(page.albumGroups.main.map(a => a.albumKey).join(","), "a,c")
        compare(page.albumGroups.guest[0].albumKey, "b")
        compare(page.songs.main.map(t => t.id).join(","), "2,10,5")
        compare(page.songs.guest.map(t => t.id).join(","), "7")
        compare(page.summary, "2 álbumes  ·  3 canciones  ·  Colabora en 1")
        compare(part(page, "artistAlbumShelf-0").credit, "2022")
        compare(part(page, "artistGuestShelf-0").credit, "Luna")
        mouseClick(part(page, "artistPlay"))
        compare(api.plays[0].ids.join(","), "2,10,5")
        const details = part(page, "artistDetails")
        details.positionViewAtIndex(5, ListView.Contain)
        tryVerify(() => details.itemAtIndex(5) !== null)
        const collaboration = part(page, "artistTrack-5")
        compare(collaboration.number, 5)
        compare(collaboration.height, 48)
        compare(collaboration.artistLine, "Luna, Sol, Mar")
        compare(part(page, "artistTrack-3").number, 3)
        mouseClick(part(page, "artistPlayFeatures"))
        compare(api.plays[1].ids.join(","), "7")
        compare(api.plays[1].index, 0)

        const record = part(page, "artistGuestShelf-0")
        details.contentY = details.originY + 436
        waitForPolish(win)
        mouseClick(record, 20, 20)
        compare(page.albumKey, "b")
        compare(app.selectedAlbumKey, "c")
        compare(page.primary.map(t => t.id).join(","), "2")
        compare(page.songs.guest.map(t => t.id).join(","), "7")
        compare(api.plays.length, 2)
        waitForPolish(win)
        compare(Math.round(details.contentY - details.originY), 436)
        const play = findChild(record, "albumPlay")
        mouseMove(play)
        tryCompare(play, "opacity", 1)
        mouseClick(play)
        compare(api.plays[2].ids.join(","), "2,3,7")
        compare(page.albumKey, "b")
        mouseClick(part(page, "artistClearFilter"))
        compare(page.albumKey, "")
        compare(page.songs.main.length, 3)
        compare(app.selectedAlbumKey, "c")
        record.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.albumKey, "b")
        keyClick(Qt.Key_Return)
        compare(page.albumKey, "")
        keyClick(Qt.Key_Space)
        compare(page.albumKey, "b")
        api.library = Object.assign({}, api.library, {albums: [own, fallback]})
        tryCompare(page, "albumKey", "")

        app.openArtist("Mar")
        waitForPolish(win)
        compare(page.songs.main.length, 0)
        compare(page.songs.guest.length, 2)
        compare(page.primary.map(t => t.id).join(","), "2,7")
        verify(!visibleItem(i => i.objectName === "artistPlayFeatures", page))
        mouseClick(part(page, "artistPlay"))
        compare(api.plays[3].ids.join(","), "2,7")
    }

    function test_large_discography() {
        const page = pageWith(["Sol"])
        const api = page.store.core
        const albums = Array.from({length: 42}, (_, i) => ({
            albumKey: "s" + i, title: "Serie " + i, albumArtists: ["Sol"], artists: ["Sol"]
        }))
        const tracks = Array.from({length: 420}, (_, i) => {
            const album = albums[Math.floor(i / 10)]
            return {id: i + 1, albumKey: album.albumKey, albumTitle: album.title, title: "Tema " + i,
                    trackNumber: i % 10 + 1, artists: ["Sol"], albumArtists: [], durationMs: 81000}
        })
        api.library = {artists: page.store.artists, albums, tracks}
        const details = part(page, "artistDetails")
        compare(details.count, 1)
        page.store.openArtist("Sol")
        waitForPolish(win)
        compare(details.count, 421)
        compare(part(page, "artistAlbumShelf-39").album.albumKey, "s39")
        verify(!visibleItem(i => i.objectName === "artistAlbumShelf-40", page))
        const more = part(page, "artistAlbumShelf-more")
        verify(more.enabled)
        // Focus must pan the horizontal shelf without stealing vertical wheel
        // input from the shared detail list.
        const first = part(page, "artistAlbumShelf-0")
        more.forceActiveFocus(Qt.TabFocusReason)
        tryVerify(() => more.mapToItem(page, more.width, 0).x <= page.width)
        first.forceActiveFocus(Qt.TabFocusReason)
        tryVerify(() => first.mapToItem(page, 0, 0).x >= 300)
        waitForPolish(win)
        mouseMove(first, 30, 30)
        verify(waitForRendering(first))
        mouseWheel(first, 30, 30, 0, -120)
        tryVerify(() => !details.atYBeginning, 1000)
        details.cancelFlick()
        details.positionViewAtBeginning()
        verify(details.itemAtIndex(245) === null)
        details.positionViewAtIndex(245, ListView.Center)
        tryVerify(() => details.itemAtIndex(245) !== null)
        const song = part(page, "artistTrack-245")
        compare(song.track.id, 245)
        song.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(api.plays[0].ids.length, 420)
        compare(api.plays[0].index, 244)
        const position = details.contentY - details.originY
        api.library = Object.assign({}, api.library, {tracks: tracks.map(t => t.id === 245
            ? Object.assign({}, t, {playCount: 1}) : t)})
        waitForPolish(win)
        compare(Math.round(details.contentY - details.originY), Math.round(position))
        compare(part(page, "artistTrack-245").track.playCount, 1)
        mouseClick(part(page, "artistAll"))
        waitForPolish(win)
        compare(details.count, 1)
        verify(details.atYBeginning)
    }

    Component {
        id: regular
        TrackRow { x: 375; y: 120; z: 92; width: 700 }
    }

    function test_default_row_stays_regular() {
        const page = pageWith(["Sol"])
        const row = createTemporaryObject(regular, win.contentItem, {store: page.store,
            track: page.store.tracks[0], index: 6})
        verify(row)
        compare(row.height, 60)
        compare(row.number, 7)
        compare(row.artistDetail, false)
        compare(row.albumDetail, false)
        compare(row.artistLine, "Luna")
    }

    function test_indexed_artist() {
        const store = win.store
        compare(store.settings.downloadArtistInformation, false)
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        compare(store.artists.length, 1)
        compare(store.artists[0].name, "Darsena")
        const key = store.albums[0].albumKey
        const tracks = store.albumTracks(key)
        mouseClick(itemNamed("rail-artists"))
        tryVerify(() => itemNamed("artistTile-0") !== null)
        capture("artists-grid")
        mouseClick(itemNamed("artistTile-0"))
        tryCompare(store, "selectedArtist", "Darsena")
        compare(itemNamed("artistHeroPortrait").photo, "")
        compare(store.artistInfoLoading, "")
        const play = itemNamed("artistPlay")
        verify(play && play.enabled)
        waitForPolish(win)
        verify(itemNamed("artistDetails").atYBeginning)
        mouseClick(play)
        tryCompare(store, "currentId", tracks[0].id)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        capture("artist-detail")

        const match = i => i.openOnClick === true && i.album?.albumKey === key
        tryVerify(() => visibleItem(match) !== null)
        mouseClick(visibleItem(match), 25, 25)
        const page = itemNamed("artistsView")
        tryCompare(page, "albumKey", key)
        compare(store.selectedAlbumKey, "")
        compare(store.section, "artists")
        const details = itemNamed("artistDetails")
        waitForPolish(win)
        details.positionViewAtIndex(2, ListView.Contain)
        tryVerify(() => itemNamed("artistTrack-2") !== null)
        const second = itemNamed("artistTrack-2")
        second.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(store, "currentId", tracks[1].id)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        mouseClick(second, 55, 20, Qt.RightButton)
        const menu = findChild(second, "artistTrackMenu")
        verify(menu)
        tryCompare(menu, "visible", true)
        keyClick(Qt.Key_Escape)
        tryCompare(menu, "visible", false)
        compare(store.currentId, tracks[1].id)
        capture("artist-filter")
        mouseClick(itemNamed("artistOpenAlbum"))
        tryCompare(store, "section", "library")
        tryCompare(store, "libraryTab", "albums")
        compare(store.selectedAlbumKey, key)
        compare(store.currentId, tracks[1].id)
        mouseClick(itemNamed("rail-artists"))
        tryVerify(() => itemNamed("artistHeroName") !== null)
        compare(itemNamed("artistHeroName").text, "Darsena")
        compare(itemNamed("artistsView").albumKey, "")
        mouseClick(itemNamed("artistAll"))
        tryCompare(store, "selectedArtist", "")
        tryVerify(() => itemNamed("artistTile-0") !== null)
        compare(store.currentId, tracks[1].id)
    }
}
