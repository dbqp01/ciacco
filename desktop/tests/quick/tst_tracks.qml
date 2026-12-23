pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "TrackBrowser"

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

    // Simulate only the catalog for collation, scale and virtualization. The
    // fixture in test_requested_track_and_queue uses the real Store and WAVs.
    Component {
        id: browser
        TracksView {
            x: win.width <= 1000 ? 64 : 216
            y: Theme.titlebarHeight
            z: 90
            width: win.width - x
            height: win.height - Theme.footerHeight - y
            store: QtObject {
                property var player: ({trackId: -1})
                property bool playing: false
                property string selectedFolderPath: ""
                property bool scanning: false
                property string folderFeedback: ""
                property var customPlaylists: []
                property var tracks: []
                property var streamingSources: []
                function unifiedLibraryProviders() { return streamingSources.length ? [{id:"local", name:"Local"}].concat(streamingSources) : [] }
                function unifiedLibraryTracks(provider) {
                    return provider ? tracks.filter(t => (t._providerId || "local") === provider) : tracks
                }
                property var played: []
                property int start: -1
                function formatTime(ms) { return String(ms) }
                function playTracksList(items, index) {
                    played = items.map(t => t.id)
                    start = index
                }
            }
        }
    }

    function sample() {
        return [
            {id: 8, title: "Día 10", artists: ["Luz"], genres: ["Clásica"], trackNumber: 9,
             albumTitle: "Río 2", year: 2022, durationMs: 1903000, playCount: 1, dateAdded: 6},
            {id: 5, title: "dia 2", artists: ["Dársena"], albumTitle: "Río 10", fileName: "Aurora.wav",
             year: 2020, durationMs: 1800000, playCount: 14, dateAdded: 1},
            {id: 2, title: "DÍA 02", artists: ["Darsena"], albumTitle: "rio 2", year: 2022,
             durationMs: 1250, playCount: 0, dateAdded: 10},
            {id: 7, title: "", fileName: "Último.wav", artists: [], albumArtists: ["Faro"], albumTitle: "",
             year: 0, durationMs: -15, playCount: 1, dateAdded: 5}
        ]
    }

    function pageWith(tracks, width = 1400) {
        win.width = width
        win.height = 620
        const page = createTemporaryObject(browser, win.contentItem)
        verify(page)
        page.store.tracks = tracks.map(track => Object.assign({albumKey: "Disc", albumTitle: ""}, track))
        verify(waitForRendering(page))
        return page
    }

    function part(page, name) {
        const item = visibleItem(i => i.objectName === name, page)
        verify(item !== null, name)
        return item
    }

    Component {
        id: catalogFixture
        QtObject {
            id: fixture
            property var library: ({tracks: []})
            readonly property TrackCatalog catalog: TrackCatalog { librarySource: fixture }
            readonly property TrackListingModel listing: TrackListingModel { catalog: fixture.catalog }
        }
    }

    function test_native_catalog_refresh_and_shared_projection() {
        const fixture = createTemporaryObject(catalogFixture, win.contentItem)
        verify(fixture)
        const rows = sample().map((row, i) => Object.assign({}, row, {
            dateLastPlayed: i ? 1 : 0, love: i === 2 ? 1 : 0, path: "synthetic/" + row.id
        }))
        fixture.library = {tracks: rows}
        compare(fixture.catalog.count, 4)
        compare(fixture.catalog.recent.map(t => t.id).join(","), "5,2,7")
        compare(fixture.catalog.mostPlayed.map(t => t.id).join(","), "5,8,7")
        compare(fixture.catalog.added.map(t => t.id).join(","), "2,8,7,5")
        compare(fixture.catalog.favorites.map(t => t.id).join(","), "2")
        compare(fixture.listing.snapshot().map(t => t.id).join(","), "5,2,8,7")
        compare(fixture.listing.durationMs, 3704250)
        verify(!fixture.catalog.byId(12345))
        compare(fixture.listing.indexOf("synthetic/2", 5), 1, "Exact path wins over ID fallback")
        // A metadata-only replacement can change ordering/heart without a count change.
        rows[2] = Object.assign({}, rows[2], {title: "Zeta", love: 0})
        fixture.library = {tracks: rows.slice()}
        compare(fixture.catalog.byId(2).title, "Zeta")
        compare(fixture.catalog.favorites.length, 0)
        compare(fixture.listing.at(3).id, 2)
        fixture.listing.filter = "zeta"
        compare(fixture.listing.count, 1)
        compare(fixture.listing.at(0).id, 2)
        fixture.library = {tracks: []}
        compare(fixture.listing.sourceCount, 0)
        compare(fixture.listing.count, 0)
        verify(!fixture.catalog.byId(2))
    }

    Component {
        id: fallbackListing
        TrackListingModel { suppliedRows: [{id: 99, title: "Offline"}] }
    }

    function test_native_source_and_catalog_lifetimes() {
        const main = createTemporaryObject(catalogFixture, win.contentItem)
        const external = createTemporaryObject(catalogFixture, win.contentItem)
        const list = createTemporaryObject(fallbackListing, win.contentItem)
        external.library = {tracks: sample()}
        main.catalog.librarySource = external
        list.catalog = main.catalog
        compare(list.count, 4)
        external.destroy()
        tryCompare(list, "count", 0)
        compare(main.catalog.byId(8) || null, null)
        compare(list.snapshot().length, 0)
        main.library = {tracks: sample()}
        main.catalog.librarySource = main
        compare(list.count, 4)
        main.destroy()
        tryCompare(list, "count", 1)
        compare(list.at(0).id, 99)
        compare(list.indexOf("", 99), 0)
    }

    function test_order_and_filter() {
        const page = pageWith(sample())
        const ids = () => page.shownTracks().map(t => t.id).join(",")
        compare(ids(), "5,2,8,7")
        compare(page.total, "1 h 2 min")
        const last = part(page, "libraryTrack-3")
        compare(last.artistLine, "Faro")
        verify(visibleItem(i => i.text === "Último.wav", last))
        verify(visibleItem(i => i.text === "Álbum desconocido", last))
        compare(part(last, "songYear").text, "—")
        const title = part(page, "songOrder-title")
        title.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(ids(), "7,8,5,2") // Stable numeric ties in both directions.
        const orders = part(page, "songSortExtra")
        const menu = findChild(page, "songSortMenu")
        mouseClick(orders)
        verifyInitialTargets(menu, 2)
        mouseClick(menu.itemAt(3))
        tryCompare(menu, "visible", false)
        compare(ids(), "5,2,7,8")
        mouseClick(part(page, "songOrder-album"))
        compare(ids(), "7,8,2,5")
        mouseClick(part(page, "songOrder-year"))
        compare(ids(), "7,5,8,2")
        mouseClick(part(page, "songOrder-duration"))
        compare(ids(), "7,2,5,8")
        keyClick(Qt.Key_Return)
        compare(ids(), "8,5,2,7")
        mouseClick(orders)
        verifyInitialTargets(menu, 2)
        mouseClick(menu.itemAt(1))
        tryCompare(menu, "visible", false)
        compare(ids(), "2,8,7,5")
        compare(page.sortBy, "plays")
        tryCompare(orders, "activeFocus", true)
        mouseClick(part(page, "songOrder-plays"))
        compare(ids(), "5,8,7,2")
        mouseClick(orders)
        verifyInitialTargets(menu, 2)
        mouseClick(menu.itemAt(0))
        tryCompare(menu, "visible", false)
        compare(ids(), "5,7,8,2")
        const button = part(page, "songFilterButton")
        mouseClick(button)
        const filter = part(page, "songFilter")
        tryCompare(filter, "activeFocus", true)
        filter.text = "  clasica "
        compare(ids(), "8")
        filter.text = "aurora"
        compare(ids(), "5")
        filter.text = "rio 2"
        compare(ids(), "8,2")
        filter.text = "DARSENA"
        compare(ids(), "5,2")
        filter.text = "nada"
        compare(ids(), "")
        verify(!findChild(page, "songPlay").enabled)
        verify(!findChild(page, "songShuffle").enabled)
        keyClick(Qt.Key_Escape)
        compare(ids(), "5,7,8,2")
        tryCompare(button, "activeFocus", true)
        compare(page.filterOpen, false)
        compare(page.store.played.length, 0)
    }

    function verifyInitialTargets(menu, count) {
        tryCompare(menu, "opened", true)
        let edge = 0
        for (let n = 0; n < count; ++n) {
            const item = menu.itemAt(n)
            const top = item.mapToItem(menu.contentItem, 0, 0).y
            verify(item.height > 0 && top >= edge)
            edge = top + item.height
        }
        verify(edge <= menu.contentItem.height)
    }

    function test_grid_data() {
        return [960, 1000, 1001, 1400].map(w => ({tag: String(w), width: w}))
    }

    function test_grid(data) {
        const page = pageWith(sample(), data.width)
        const row = part(page, "libraryTrack-0")
        const second = part(page, "libraryTrack-1")
        const at = item => item.mapToItem(win.contentItem, 0, 0)
        const year = findChild(row, "songYear")
        const firstX = data.width <= 1000 ? 84 : 236
        compare(row.height, 52)
        compare(row.number, 1)
        compare(row.width, data.width - firstX - 20)
        compare(at(row).x, firstX)
        verify(at(row).y < 200, "The first song must be visible just below the compact toolbar.")
        compare(at(second).y - at(row).y, 52)
        compare(year.visible, data.width > 1000)
        verify(at(part(page, "songHeading")).y < 150)
        compare(at(part(page, "songPlay")).x, firstX + 8)
        // Neither the old 54 px spacer nor a 60 px overhanging click target.
        mouseClick(row, 120, row.height - 2)
        compare(page.store.start, 0)
        mouseClick(second, 120, 1)
        compare(page.store.start, 1)
        verify(!findChild(second, "songAdd"))
        if (data.width <= 1000) {
            mouseClick(part(page, "songSortExtra"))
            const menu = findChild(page, "songSortMenu")
            verifyInitialTargets(menu, 3)
            mouseClick(menu.itemAt(2))
            tryCompare(menu, "visible", false)
            compare(page.sortBy, "year")
            compare(page.shownTracks().map(t => t.id).join(","), "7,5,8,2")
        }
    }

    function test_provider_scope_is_visible_and_restored_without_a_carousel() {
        const rows = sample().concat([{id:0, title:"Costa", artists:["Río"], path:"plugin://fixture/1",
                                       _providerId:"fixture", _providerLabel:"Fuente de prueba"}])
        const page = pageWith(rows, 960)
        page.store.streamingSources = [{id:"fixture", name:"Fuente de prueba"}]
        const source = part(page, "songSourceMenuButton")
        const list = part(page, "songList")
        compare(list.count, 5)
        compare(findChild(page, "unifiedCollections"), null)
        verify(part(page, "songFilter").visible)
        compare(source.text, "Origen: Todo")
        source.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        const menu = findChild(page, "songSourceMenu")
        tryCompare(menu, "opened", true)
        // With reduced motion the popup may have already painted its only frame.
        // Request another before waiting for it, then hit the actual source item.
        menu.contentItem.Window.window.update()
        verify(waitForRendering(menu.contentItem))
        mouseClick(menu.itemAt(2))
        tryCompare(menu, "opened", false)
        compare(page.providerFilter, "fixture")
        compare(list.count, 1)
        compare(part(page, "libraryTrack-0").artistLine, "Río")
        tryCompare(source, "activeFocus", true)
        const place = page.rememberBrowsing()
        page.providerFilter = ""
        page.resumeBrowsing(place)
        compare(page.providerFilter, "fixture")
        compare(page.songAt(0).path, "plugin://fixture/1")
        page.store.streamingSources = []
        compare(page.providerFilter, "")
    }

    function test_virtual_rows() {
        const tracks = []
        for (let i = 0; i < 500; ++i)
            tracks.push({id: i, title: "Tema " + i, artists: ["Mar"], albumKey: "Mar", albumTitle: "Mar", durationMs: 50000})
        const page = pageWith(tracks, 1001)
        const list = part(page, "songList")
        compare(list.count, 500)
        compare(list.itemAtIndex(246), null)
        list.positionViewAtIndex(246, ListView.Center)
        tryVerify(() => list.itemAtIndex(246) !== null)
        const row = part(page, "libraryTrack-246")
        row.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.store.start, 246)
        compare(page.store.played.length, 500)
        compare(page.store.played[246], 246)
        const pos = list.contentY - list.originY
        page.store.tracks = tracks.map(t => t.id === 246 ? Object.assign({}, t, {playCount: 2}) : t)
        waitForPolish(win)
        compare(list.contentY - list.originY, pos)
        compare(row.track.playCount, 2)
        keyClick(Qt.Key_Menu)
        const menu = findChild(row, "songTrackMenu")
        tryCompare(menu, "opened", true)
        page.order("title")
        tryCompare(menu, "visible", false)
        verify(row.track.id !== 246)
    }

    function test_recycled_row_retires_old_menu_and_plays_current_track() {
        const tracks = []
        for (let i = 0; i < 500; ++i)
            tracks.push({id: i + 100, title: "Tema " + i, artists: ["Mar"], durationMs: 50000})
        const page = pageWith(tracks, 1001)
        const list = part(page, "songList")
        const first = part(page, "libraryTrack-4")
        first.openRowMenu()
        const menu = first.rowMenu
        verify(menu)
        tryCompare(menu, "opened", true)
        list.positionViewAtIndex(245, ListView.Center)
        tryVerify(() => !menu || !menu.visible)
        tryVerify(() => list.itemAtIndex(245) !== null)
        const row = part(page, "libraryTrack-245")
        compare(row.track.id, 345)
        mouseClick(row, 40, row.height / 2)
        compare(page.store.start, 245)
        compare(page.store.played[245], 345)
    }

    function test_restore_browsing_by_track_identity() {
        const tracks = []
        for (let i = 0; i < 60; ++i) {
            const suite = i % 2 ? "Selected" : "Other";
            tracks.push({id: i, title: suite + " " + i, artists: [suite], albumTitle: suite, durationMs: (i+1)*1000})
        }
        const page = pageWith(tracks, 1001)
        page.sortBy = "duration"
        page.ascending = false
        page.filterOpen = true
        part(page, "songFilter").text = "selected"
        const oldList = part(page, "songList")
        oldList.positionViewAtIndex(14, ListView.Beginning)
        oldList.contentY += 7
        const location = page.rememberBrowsing()
        compare(location.trackId, 31)
        fuzzyCompare(location.relativeY, 7, 1)

        const added = {id: 77, title: "Selected new", artists: ["Selected"], durationMs: 100000}
        const returned = pageWith([added, ...tracks], 1001)
        returned.resumeBrowsing(location)
        const restored = returned.rememberBrowsing()
        compare(restored.trackId, location.trackId) // It moved one row after indexing.
        fuzzyCompare(restored.relativeY, location.relativeY, 1)
        compare(restored.sortBy, "duration")
        compare(restored.ascending, false)
        compare(restored.filterOpen, true)
        compare(restored.filter, "selected")

        // A removed track must not leave a position tied to its old row.
        returned.store.tracks = [added, ...tracks.filter(t => t.id !== location.trackId)]
        returned.resumeBrowsing(location)
        const view = part(returned, "songList")
        fuzzyCompare(view.contentY, view.originY, 1)
        compare(returned.rememberBrowsing().trackId, 77)

        returned.resumeBrowsing(Object.assign({}, location, {folder: "different"}))
        compare(returned.rememberBrowsing().trackId, 77)
    }

    function test_requested_track_and_queue() {
        const store = win.store
        win.width = 960
        win.height = 620
        store.setLibraryTab("songs")
        tryVerify(() => itemNamed("songAddFolder") !== null)
        const add = itemNamed("songAddFolder")
        compare(add.text, "Agregar carpeta de música")
        const at = add.mapToItem(win.contentItem, 0, 0)
        verify(at.x >= 64 && at.x + add.width <= win.width)
        verify(at.y >= Theme.titlebarHeight && at.y + add.height <= win.height - Theme.footerHeight)
        capture("songs-empty")
        win.width = 1400
        win.height = 926
        store.go("home")

        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)

        mouseClick(itemNamed("rail-songs"))
        tryCompare(store, "libraryTab", "songs")
        tryVerify(() => itemNamed("libraryTrack-1") !== null)
        const first = itemNamed("libraryTrack-0").track
        const second = itemNamed("libraryTrack-1").track
        compare(first.title, "Amanecer")
        compare(second.title, "Umbral")
        const queue = [first.id, second.id].join(",")
        const continuedQueue = [first.id, second.id, first.id].join(",")
        compare(store.queue.length, 0)
        const initialRow = itemNamed("libraryTrack-0")
        initialRow.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Menu)
        const initialMenu = findChild(initialRow, "songTrackMenu")
        verify(!!initialMenu)
        tryCompare(initialMenu, "opened", true)
        compare(initialMenu.itemAt(0).text, "Reproducir ahora")
        compare(initialMenu.itemAt(1).text, "Reproducir solo esta pista")
        keyClick(Qt.Key_Escape)
        tryCompare(initialMenu, "opened", false)
        compare(store.queue.length, 0)
        initialRow.rowMenu = null
        initialMenu.destroy()

        mouseClick(itemNamed("libraryTrack-1"), 160, 24)
        tryCompare(store, "currentId", second.id)
        // A last-row choice keeps the two programmed IDs and can recycle an
        // earlier local track only after the original context is exhausted.
        compare(store.queue.map(t => t.trackId).join(","), continuedQueue)
        itemNamed("libraryTrack-0").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(store, "currentId", first.id)
        compare(store.queue.map(t => t.trackId).join(","), continuedQueue)

        // Space on a focused track plays that row; it must not trigger the
        // window-wide shortcut to pause or resume a different track.
        itemNamed("libraryTrack-1").forceActiveFocus(Qt.TabFocusReason)
        compare(win.activeFocusItem, itemNamed("libraryTrack-1"))
        keyClick(Qt.Key_Space)
        tryCompare(store, "currentId", second.id, 1500)
        compare(store.queue.map(t => t.trackId).join(","), continuedQueue)
        verify(store.playing)

        const list = itemNamed("libraryTrack-1").parent
        list.forceActiveFocus()
        compare(win.activeFocusItem, list)
        keyClick(Qt.Key_Space)
        tryCompare(store, "playing", false, 1500)
        compare(store.currentId, second.id)

        // A playlist update rebuilds the picker's delegates. Closing the menu
        // must not depend on the old delegate surviving that refresh.
        store.createPlaylistWithTracks("Para luego", [first])
        tryVerify(() => store.customPlaylists.length === 1)
        const target = store.customPlaylists[0].id
        compare(core.playlistEntries(target).map(t => t.id).join(","), String(first.id))
        tryVerify(() => itemNamed("libraryTrack-1") !== null)
        const row = itemNamed("libraryTrack-1")
        verify(!findChild(row, "songTrackMenu"))
        verify(!findChild(row, "trackPlaylistPicker"))
        const more = visibleItem(i => i.tooltip === "Acciones de la pista", row)
        verify(more)
        more.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => withText("Añadir a una lista…") !== null, 1000)
        mouseClick(withText("Añadir a una lista…"))
        const picker = findChild(row, "trackPlaylistPicker")
        verify(picker)
        tryCompare(picker, "opened", true)
        const choice = visibleItem(i => i.text === "Para luego", picker.contentItem)
        verify(choice)
        waitForPolish(win)
        mouseClick(choice)
        tryCompare(picker, "visible", false, 1000)
        compare(core.playlistEntries(target).map(t => t.id).join(","), queue)
        compare(store.queue.map(t => t.trackId).join(","), continuedQueue)
        compare(store.currentId, second.id)

        const page = itemNamed("tracksView")
        const albumFolder = store.folders[0]
        const head = itemNamed("songOrder-title")
        mouseClick(head)
        compare(page.ascending, false)
        compare(page.songAt(0).id, second.id)
        store.setInfiniteQueue(false)
        mouseClick(itemNamed("songPlay"))
        const reversed = [second.id, first.id].join(",")
        compare(store.queue.map(t => t.trackId).join(","), reversed)
        tryCompare(store, "currentId", second.id)
        const selectedRow = itemNamed("libraryTrack-1")
        mouseClick(selectedRow, 160, 24, Qt.RightButton)
        const menu = findChild(selectedRow, "songTrackMenu")
        verify(menu)
        tryCompare(menu, "visible", true)
        compare(menu.itemAt(0).text, "Reproducir y reemplazar cola")
        compare(menu.itemAt(1).text, "Añadir al final")
        mouseClick(menu.itemAt(0))
        tryCompare(menu, "visible", false)
        tryCompare(store, "currentId", first.id)
        compare(store.queue.map(t => t.trackId).join(","), reversed)
        capture("songs-ordered")

        mouseClick(selectedRow, 160, 24, Qt.RightButton)
        tryCompare(menu, "visible", true)
        mouseClick(menu.itemAt(1))
        tryCompare(menu, "visible", false)
        tryVerify(() => store.queue.length === 3)
        compare(store.queue[2].trackId, first.id)
        compare(store.currentId, first.id)

        // Row actions must never bubble into playback or the global shortcut.
        const love = findChild(selectedRow, "songLove")
        verify(love)
        love.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryVerify(() => store.favoriteTracks.some(t => t.id === first.id))
        compare(store.currentId, first.id)
        verify(store.playing)
        compare(store.queue.length, 3)
        store.createEmptyPlaylist("Nocturna")
        tryVerify(() => store.customPlaylists.length === 2)
        const other = store.customPlaylists.find(item => item.name === "Nocturna")
        verify(other)
        tryVerify(() => findChild(selectedRow, "songAdd") !== null)
        const plus = findChild(selectedRow, "songAdd")
        plus.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        const secondPicker = findChild(selectedRow, "trackPlaylistPicker")
        tryCompare(secondPicker, "opened", true)
        const secondChoice = visibleItem(i => i.text === "Nocturna", secondPicker.contentItem)
        verify(secondChoice)
        waitForPolish(win)
        mouseClick(secondChoice)
        tryCompare(secondPicker, "visible", false)
        tryVerify(() => core.playlistEntries(other.id).length === 1)
        compare(core.playlistEntries(other.id)[0].id, first.id)
        compare(core.playlistEntries(target).map(t => t.id).join(","), queue)
        compare(store.queue.length, 3)
        compare(store.currentId, first.id)
        verify(store.playing)

        // Add an unrelated WAV. Opening the album folder must scope both
        // playback commands to its two songs, then to the single filtered hit.
        verify(store.addFolder(musicFolder))
        tryCompare(store, "trackCount", 3, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        store.openFolder(albumFolder)
        tryCompare(page, "folder", albumFolder.path)
        compare(page.songCount, 2)
        mouseClick(itemNamed("songPlay"))
        compare(store.queue.map(t => t.trackId).join(","), reversed)
        tryCompare(store, "currentId", second.id)
        mouseClick(itemNamed("songShuffle"))
        compare(store.queue.map(t => t.trackId).sort().join(","), [first.id, second.id].sort().join(","))

        mouseClick(itemNamed("songFilterButton"))
        const filter = itemNamed("songFilter")
        tryCompare(filter, "activeFocus", true)
        keyClick(Qt.Key_U)
        keyClick(Qt.Key_M)
        tryCompare(page, "query", "um")
        compare(page.songCount, 1)
        mouseClick(itemNamed("songPlay"))
        compare(store.queue.map(t => t.trackId).join(","), String(second.id))
        mouseClick(itemNamed("songShuffle"))
        compare(store.queue.map(t => t.trackId).join(","), String(second.id))
        compare(store.currentId, second.id)
        mouseClick(itemNamed("songAllFolders"))
        compare(store.selectedFolderPath, "")
        compare(page.query, "")
        compare(page.songCount, 3)
        compare(store.queue.length, 1)
        compare(store.currentId, second.id)
        compare(store.trackSort, "title")
        compare(store.sortAscending, true)

        // Clicking the only filtered row is not the same as playing the
        // one-song collection above. It continues from the local library.
        store.setInfiniteQueue(true)
        store.queueClear()
        mouseClick(itemNamed("songFilterButton"))
        const soloFilter = itemNamed("songFilter")
        tryCompare(soloFilter, "activeFocus", true)
        soloFilter.text = "um"
        tryCompare(page, "query", "um")
        tryVerify(() => page.songCount === 1)
        tryVerify(() => itemNamed("libraryTrack-0")?.track?.id === second.id)
        const solo = itemNamed("libraryTrack-0")
        mouseClick(solo, 160, 24)
        tryCompare(store, "currentId", second.id)
        tryVerify(() => store.queue.length > 1)
        const nextId = store.queue[store.currentQueueIndex + 1].trackId
        verify(nextId > 0 && nextId !== second.id)
        store.next()
        tryCompare(store, "currentId", nextId)
        soloFilter.forceActiveFocus()
        keyClick(Qt.Key_Escape)

        // Filtering songs must not replace or reserve the global search.
        for (const key of [Qt.Key_K, Qt.Key_F]) {
            itemNamed("songFilterButton").forceActiveFocus(Qt.TabFocusReason)
            keyClick(key, Qt.ControlModifier)
            tryCompare(store, "searchOpen", true)
            keyClick(Qt.Key_Escape)
            tryCompare(store, "searchOpen", false)
            tryVerify(() => itemNamed("tracksView") !== null)
        }
    }
}
