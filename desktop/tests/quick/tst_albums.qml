pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "AlbumBrowser"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("downloadLyricsOnline", false))
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 1400
        win.height = 926
        win.requestActivate()
        tryCompare(win.store, "onboardingOpen", false)
    }

    Component {
        id: sample
        AlbumCard {
            x: 370; y: 120; z: 100
            cardWidth: 160
            property int opens: 0
            onActivated: opens++
            album: ({ albumKey: "aire", title: "Aire", artists: ["El cuarto azul"] })
            store: QtObject {
                property int plays: 0
                function playAlbum(album) { if (album.albumKey === "aire") plays++ }
            }
        }
    }

    Component {
        id: remoteCard
        AlbumCard {
            x: 370; y: 120; z: 100
            cardWidth: 160
            albumBrowser: true
            album: ({ local: false, title: "Remoto", artists: ["Ana"],
                      source: { name: "Qobuz" }, artworkId: "", artworkUrl: "" })
            store: QtObject {
                function coverUrlForTrack(row) { return "" }
            }
        }
    }

    function test_remote_blank_sleeve_shows_source_badge() {
        const card = createTemporaryObject(remoteCard, win.contentItem)
        verify(card && waitForRendering(card))
        verify(card.blankSleeve)
        const badge = findChild(card, "albumSourceBadge")
        verify(badge && badge.visible)
        verify(badge.width > 0 && badge.width <= card.cardWidth - 16,
               "Source badge must fit inside the sleeve: " + badge.width)
    }

    function test_card_activation_data() {
        return [true, false].map(browse => ({ tag: browse ? "browse" : "play", browse }))
    }

    function test_card_activation(data) {
        const card = createTemporaryObject(sample, win.contentItem, { openOnClick: data.browse })
        verify(card && waitForRendering(card))
        mouseClick(card, 36, 36)
        compare(card.opens, data.browse ? 1 : 0)
        compare(card.store.plays, data.browse ? 0 : 1)

        card.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        keyClick(Qt.Key_Space)
        compare(card.opens, data.browse ? 3 : 0)
        compare(card.store.plays, data.browse ? 0 : 3)

        // First click selects when browsing; the double click plays exactly once.
        const before = card.store.plays
        mouseDoubleClickSequence(card, 60, 60)
        compare(card.store.plays, before + 1)
        compare(card.opens, data.browse ? 4 : 0)

        const play = findChild(card, "albumPlay")
        verify(play && play.visible && play.enabled)
        const opens = card.opens
        mouseMove(play)
        tryCompare(play, "opacity", 1)
        mouseClick(play)
        compare(card.store.plays, before + 2)
        card.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Tab)
        tryCompare(play, "activeFocus", true)
        keyClick(Qt.Key_Return)
        keyClick(Qt.Key_Space)
        compare(card.store.plays, before + 4)
        compare(card.opens, opens)
    }

    function test_first_frame_target_is_not_scaled() {
        verify(win.store.setSetting("reducedMotion", false))
        try {
            const card = createTemporaryObject(sample, win.contentItem, { openOnClick: true })
            verify(card && waitForRendering(card))
            const play = findChild(card, "albumPlay")
            verify(play)
            mouseMove(card, 16, 16)
            // Two pixels inside the control; an animated hit area would miss.
            mouseClick(card, play.x + 2, play.y + play.height / 2)
            compare(card.store.plays, 1)
            compare(card.opens, 0)
        } finally {
            verify(win.store.setSetting("reducedMotion", true))
        }
    }

    Component {
        id: browser
        AlbumsView {
            property int windowWidth: 1400
            x: windowWidth <= 1000 ? 64 : 216
            y: Theme.titlebarHeight
            z: 90
            width: windowWidth - x
            height: 620 - Theme.footerHeight - y
            store: QtObject {
                property string selectedAlbumKey: ""
                property string albumSort: "title"
                property var albums: [
                    { albumKey: "a", title: "Aire", albumArtists: ["Sol"], artists: ["Sol", "Luna"] },
                    { albumKey: "b", title: "Aire", albumArtists: [], artists: ["Mar"] }
                ]
                readonly property var selectedAlbum: albums.find(a => a.albumKey === selectedAlbumKey) || null
                readonly property var selectedAlbumTracks: albumTracks(selectedAlbumKey)
                property var currentTrack: ({ albumKey: "a" })
                property var player: ({ trackId: 8 })
                property bool playing: false
                property bool scanning: false
                property var customPlaylists: []
                property string command: ""
                property int extraTracks: 0
                function albumTracks(key) {
                    if (!key) return []
                    return Array.from({length: key === "a" ? 2 + extraTracks : 2}, (_, i) => ({ id: (key === "a" ? 8 : 18) + i, title: "Tema " + i,
                        artists: [key === "a" ? (i ? "Luna" : "Sol") : "Mar"], trackNumber: i + 3,
                        albumKey: key, albumTitle: "Aire", rating: 0, durationMs: 58000 }))
                }
                function formatTime(ms) { return "0:58" }
                function openAlbum(key) { selectedAlbumKey = key }
                function playAlbum(a) { command = "play:" + a.albumKey }
                function playTracksList(list, i) { command = list.map(t => t.id).join(",") + ":" + i }
                function shuffleTracksList(list) { command = "shuffle:" + list.map(t => t.id).join(",") }
            }
        }
    }

    // Remote unified albums all carry albumKey "": identity must come from the
    // provider and remote ID, and an empty key must not borrow untagged songs.
    Component {
        id: remoteBrowser
        AlbumsView {
            property int windowWidth: 1400
            x: 216
            y: Theme.titlebarHeight
            z: 90
            width: windowWidth - x
            height: 620 - Theme.footerHeight - y
            store: QtObject {
                property var albums: [
                    { albumKey: "z", title: "Zafiro", albumArtists: ["Sol"], artists: ["Sol"] },
                    { albumKey: "", title: "Suelto", artists: ["Nadie"] },
                    { local: false, albumKey: "", remoteId: "r1", title: "Aurora", artists: ["Ana"],
                      source: { id: "qobuz", name: "Qobuz" }, trackCount: 7 },
                    { local: false, albumKey: "", remoteId: "r2", title: "Bruma", artists: ["Eco"],
                      source: { id: "qobuz", name: "Qobuz" } }
                ]
                property var providerList: [{ id: "local", name: "Local" }, { id: "qobuz", name: "Qobuz" }]
                readonly property var selectedAlbum: null
                readonly property var selectedAlbumTracks: []
                property var currentTrack: null
                property var player: ({ trackId: -1 })
                property bool playing: false
                property bool scanning: false
                property var customPlaylists: []
                property var streamingSources: [{ id: "qobuz" }]
                property string command: ""
                function unifiedLibraryProviders() { return providerList }
                function albumTracks(key) {
                    return key ? [] : [{ id: 501, title: "Sin álbum", albumKey: "", artists: ["Nadie"] }]
                }
                function albumDownloadState() { return null }
                function formatTime(ms) { return "0:58" }
                function openPluginHomeDetail(id, album) { command = "detail:" + id + ":" + album.remoteId }
                function openAlbum(key) { command = "album:" + key }
                function playAlbum(album) { command = "play:" + (album?.albumKey || album?.remoteId) }
                function shuffleTracksList(list) { command = "shuffle:" + list.length }
            }
        }
    }

    function test_remote_album_identity_and_actions() {
        const page = createTemporaryObject(remoteBrowser, win.contentItem)
        verify(page && waitForRendering(page))
        const named = name => visibleItem(item => item.objectName === name, page)
        tryCompare(named("albumGrid"), "count", 4)
        compare(page.selectedKey, "remote:qobuz:r1")
        const tile = i => named("albumTile-" + i)
        tryVerify(() => !!tile(0) && !!tile(1) && !!tile(2) && !!tile(3))
        // Only the inspected remote album is highlighted. The sibling remote
        // album and the untagged local album share albumKey "" but not identity.
        verify(tile(0).Accessible.selected)
        verify(!tile(1).Accessible.selected)
        verify(!tile(2).Accessible.selected)
        verify(!tile(3).Accessible.selected)
        compare(page.tracks.length, 0)
        compare(named("albumTrackList").count, 0)
        compare(named("albumMeta").text, "7 CANCIONES")
        const play = named("albumPlayAll")
        verify(play && play.enabled)
        verify(!named("albumShuffle").enabled)
        mouseClick(play)
        compare(page.store.command, "detail:qobuz:r1")
    }

    function test_provider_filter_resets_when_provider_disappears() {
        const page = createTemporaryObject(remoteBrowser, win.contentItem)
        verify(page && waitForRendering(page))
        page.providerFilter = "qobuz"
        page.store.providerList = [{ id: "local", name: "Local" }]
        tryCompare(page, "providerFilter", "")
    }

    function test_monochrome_primary_action_has_readable_ink_data() {
        return [{ tag: "light", mode: "light" }, { tag: "dark", mode: "dark" }]
    }

    function test_monochrome_primary_action_has_readable_ink(data) {
        const app = win.store
        const oldTheme = app.settings.theme
        const oldAccent = app.settings.accentColor
        try {
            verify(app.setSetting("theme", data.mode))
            verify(app.setSetting("accentColor", "#808080"))
            tryCompare(Theme, "light", data.mode === "light")
            const page = createTemporaryObject(browser, win.contentItem)
            verify(page && waitForRendering(page))
            const play = findChild(page, "albumPlayAll")
            verify(play && play.enabled)
            const label = visibleItem(item => item.text === play.text && item.color !== undefined, play.contentItem)
            verify(!!label)
            const surface = play.background.color
            const ratio = Theme.foregroundRatio(label.color, [surface, surface])
            verify(ratio >= 4.5, data.mode + ": album action contrast " + ratio)
        } finally {
            app.setSetting("accentColor", oldAccent)
            app.setSetting("theme", oldTheme)
        }
    }

    Component {
        id: modelFixture
        QtObject {
            id: fixture
            property var library: ({albums: [], tracks: []})
            readonly property TrackCatalog catalog: TrackCatalog { librarySource: fixture }
            readonly property AlbumListingModel model: AlbumListingModel { catalog: fixture.catalog }
            readonly property var boundAlbum: catalog.albumCount ? catalog.albumFor("A") : null
            readonly property var boundTracks: catalog.count ? catalog.albumTracks("A") : []
        }
    }

    function test_native_album_identity_and_independent_refresh() {
        const f = createTemporaryObject(modelFixture, win.contentItem)
        verify(f)
        const albums = [{albumKey:"A", title:"Shared", year:2022},
                        {albumKey:"a", title:"Shared", year:2023}]
        const tracks = [{id:1, albumKey:"A", discNumber:2, trackNumber:1},
                        {id:2, albumKey:"a", discNumber:1, trackNumber:1},
                        {id:3, albumKey:"A", discNumber:1, trackNumber:2},
                        {id:4, albumKey:"A", discNumber:1, trackNumber:2}]
        const artists = ["z","a","q","p","n","m"].map((name, i) => ({name,trackCount:i < 2 ? 9 : 2}))
        f.library = {albums, tracks, artists}
        compare(f.catalog.homeArtists.map(a => a.name), ["z","a","q","p","n"])
        const remote = ["Cut","cut"].map(remoteId => ({title:"Shared", remoteId, local:false,
                                                       source:{id:"one"}, year:2024}))
        f.model.suppliedRows = remote.concat([Object.assign({}, remote[0], {source:{id:"two"}})])
        compare(f.model.count, 5)
        compare([0,1,2,3,4].map(i => f.model.at(i).albumKey || (f.model.at(i).source.id + "/" + f.model.at(i).remoteId)),
                ["A","a","one/Cut","one/cut","two/Cut"])
        compare(f.catalog.albumTracks("A").map(t => t.id), [3,4,1])
        compare(f.catalog.albumTracks("a").map(t => t.id), [2])
        f.model.includeLocal = false
        compare(f.model.count, 3)
        f.model.suppliedRows = []
        f.model.includeLocal = true
        compare(f.model.count, 2)
        // An album-only change of equal cardinality must not be swallowed
        // when tracks are unchanged; the reverse also invalidates membership.
        f.library = {albums:[{albumKey:"A",title:"Zeta"}, albums[1]], tracks}
        compare(f.catalog.homeArtists.length, 0)
        compare(f.model.first.albumKey, "a")
        compare(f.catalog.albumFor("A").title, "Zeta")
        compare(f.boundAlbum.title, "Zeta")
        compare(f.catalog.topAlbums("year",1)[0].albumKey, "a")
        f.library = {albums:f.library.albums, tracks:tracks.map(t => Object.assign({}, t, {albumKey:"a"}))}
        compare(f.boundTracks.length, 0)
        compare(f.catalog.albumTracks("A").length, 0)
        compare(f.catalog.albumTracks("a").map(t => t.id), [2,3,4,1])
    }


    function test_collection_order_is_local_and_stable() {
        const page = createTemporaryObject(browser, win.contentItem, {windowWidth: 1001})
        verify(page && waitForRendering(page))
        const sort = findChild(page, "albumSort")
        const grid = findChild(page, "albumGrid")
        compare(sort.count, 4)
        // A pre-existing preference outside this view must not seed or follow it.
        page.store.albumSort = "added"
        page.store.albums = [
            { albumKey: "a", title: "Vol. 10", albumArtists: ["Ñandú"], artists: ["Anónimo"], year: 2022, dateAdded: 20 },
            { albumKey: "b", title: "Vol. 2",  artists: ["Nube"], year: 2022, dateAdded: 30 },
            { albumKey: "c", title: "Álamo", albumArtists: ["Centro 10"], year: 2023, dateAdded: 10 },
            { albumKey: "d", title: "alamo", albumArtists: ["Centro 2"], year: 2023, dateAdded: 10 },
            { albumKey: "e", title: "Nube", albumArtists: ["Órbita"], year: 2022 },
            { albumKey: "f", title: "Ñandú", albumArtists: ["Álamo"], year: 0, dateAdded: 0 },
            { albumKey: "g", title: "Órbita", albumArtists: ["alamo"] },
            { albumKey: "h", title: "Vol. 02", albumArtists: [], artists: [], year: 2022, dateAdded: 40 },
            { albumKey: "i", title: "N\u0303andú", albumArtists: ["Nube", "Acústica"], year: 2021, dateAdded: 20 }
        ]
        // v4 Intl.Collator({ numeric: true, sensitivity: "base" }); in Spanish
        // ñ is a letter after n, not another form of n. All ties retain input order.
        const spanish = Qt.locale().name.startsWith("es")
        const expected = [
            ["title", spanish ? "cdefigbha" : "cdfiegbha"],
            ["artist", spanish ? "fghdcbiae" : "fghdcabie"],
            ["year", "cdebhaifg"],
            ["dateAdded", "hbaicdefg"]
        ]
        const keys = list => list.map(a => a.albumKey).join("")
        tryCompare(grid, "count", 9)
        sort.forceActiveFocus(Qt.TabFocusReason)
        for (let i = 0; i < expected.length; ++i) {
            if (i > 0) {
                grid.positionViewAtEnd()
                tryVerify(() => grid.contentY > 0)
                keyClick(Qt.Key_Down)
                tryVerify(() => grid.atYBeginning)
            }
            const [criterion, order] = expected[i]
            tryCompare(sort, "currentValue", criterion)
            compare(keys(Array.from({length: page.albumModel.count}, (_, index) => page.albumModel.at(index))), order)
            compare(keys(page.store.albums), "abcdefghi")
            compare(page.store.albumSort, "added")
            compare(page.store.selectedAlbumKey, "")
            compare(page.selectedKey, order[0])
            compare(page.store.command, "")
        }
        page.store.selectedAlbumKey = "i"
        keyClick(Qt.Key_Up)
        tryCompare(sort, "currentValue", "year")
        compare(page.selectedKey, "i")
        compare(page.by, "Nube, Acústica")
        compare(page.store.command, "")
    }

    function test_sort_picker_click_keyboard_and_focus() {
        const page = createTemporaryObject(browser, win.contentItem, {windowWidth: 1001})
        verify(page && waitForRendering(page))
        const sort = findChild(page, "albumSort")
        const menu = sort.popup
        const choice = i => menu.contentItem.itemAtIndex(i)
        mouseClick(sort)
        tryVerify(() => menu.visible && !!choice(3))
        waitForPolish(win)
        compare(menu.background.color, Theme.elevated)
        fuzzyCompare(menu.x + menu.width, sort.width, 0.5)
        verify(menu.x + sort.x >= 0)
        verify(choice(0).current)
        for (let i = 0; i < sort.count; ++i)
            verify(!choice(i).contentItem.truncated)
        mouseClick(choice(3))
        tryCompare(menu, "visible", false)
        tryCompare(sort, "activeFocus", true)
        compare(sort.currentValue, "dateAdded")
        verify(!sort.contentItem.truncated)

        keyClick(Qt.Key_Space)
        tryVerify(() => menu.visible && !!choice(3) && choice(3).current)
        keyClick(Qt.Key_Up)
        keyClick(Qt.Key_Return)
        tryCompare(menu, "visible", false)
        compare(sort.currentValue, "year")
        keyClick(Qt.Key_Space)
        tryCompare(menu, "visible", true)
        keyClick(Qt.Key_Up)
        keyClick(Qt.Key_Escape)
        tryCompare(menu, "visible", false)
        tryCompare(sort, "activeFocus", true)
        compare(sort.currentValue, "year")
        compare(page.store.albumSort, "title")
        compare(page.store.command, "")
    }

    function test_panes_data() {
        return [{ tag: "wide", w: 1400, count: 3 },
                { tag: "compact", w: 960, count: 2 },
                { tag: "narrow", w: 1001, count: 2 }]
    }

    function test_panes(data) {
        const page = createTemporaryObject(browser, win.contentItem, {windowWidth: data.w})
        verify(page && waitForRendering(page))
        const named = name => visibleItem(item => item.objectName === name, page)
        tryVerify(() => !!named("albumTrack-1") && !!named("albumTile-1"))
        compare(page.store.selectedAlbumKey, "")
        compare(page.selectedKey, "a")
        compare(named("albumGrid").columns, data.count)
        fuzzyCompare(named("albumInspector").width, Math.max(336, Math.min(460, page.width * 0.38)), 0.5)
        const first = named("albumTile-0")
        verify(first.width >= 156, "Album tile keeps comfortable gallery width: " + first.width)
        verify(first.mapToItem(win.contentItem, 0, 0).y >= 100 && first.mapToItem(win.contentItem, 0, 0).y <= 140)
        compare(first.credit, "Sol")
        verify(first.blankSleeve && !!named("albumPlaying"))
        const row = named("albumTrack-0")
        const guest = named("albumTrack-1")
        compare(row.height, 44)
        compare(row.number, 3)
        compare(row.artistLine, "")
        compare(guest.height, 56)
        compare(guest.artistLine, "Luna")
        mouseClick(guest, 60, 22)
        compare(page.store.command, "8,9:1")

        // An in-place refresh must not strand the focus on a destroyed row.
        guest.forceActiveFocus(Qt.TabFocusReason)
        page.store.albums = page.store.albums.map(a => Object.assign({}, a, {playCount: 1}))
        waitForPolish(win)
        compare(named("albumTrack-1"), guest)
        verify(guest.activeFocus)
        // Only a new album should reset the independent detail scroll.
        page.store.extraTracks = 20
        const list = named("albumTrackList")
        tryCompare(list, "count", 22)
        list.positionViewAtEnd()
        tryVerify(() => list.contentY > 0)
        mouseClick(named("albumTile-1"), 30, 20)
        tryCompare(page, "selectedKey", "b")
        compare(page.store.command, "8,9:1")
        compare(page.by, "Mar")
        tryVerify(() => list.atYBeginning)
        page.store.currentTrack = { albumKey: "b" }
        verify(!findChild(first, "albumPlaying").visible)
        const shuffle = named("albumShuffle")
        verify(shuffle.mapToItem(page, shuffle.width, 0).x <= page.width)
        mouseClick(shuffle)
        compare(page.store.command, "shuffle:18,19")
        mouseClick(named("albumPlayAll"))
        compare(page.store.command, "play:b")
        const sort = named("albumSort")
        sort.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        tryCompare(sort, "currentValue", "artist")
        compare(page.store.albumSort, "title")
        compare(first.album.albumKey, "b")
        compare(page.selectedKey, "b")
        page.windowWidth = data.w === 960 ? 1400 : 960
        waitForPolish(win)
        compare(page.selectedKey, "b")
        tryVerify(() => !!named("albumTrack-0"))
        compare(named("albumTrack-0").track.id, 18)
        page.store.albums = page.store.albums.slice(0, 1)
        tryCompare(page, "selectedKey", "a")
        compare(page.store.selectedAlbumKey, "b")
    }

    Component {
        id: ordinaryRow
        TrackRow {
            store: win.store
            index: 2
            track: ({ id: 42, title: "Tema", albumTitle: "Aire", albumKey: "a", trackNumber: 8, artists: ["Sol"], rating: 0 })
        }
    }

    function test_default_track_presentation_is_unchanged() {
        const row = createTemporaryObject(ordinaryRow, win.contentItem)
        verify(row && !row.albumDetail && row.showAlbum)
        compare(row.number, 3)
        compare(row.height, 60)
        compare(row.artistLine, "Sol")
    }

    function test_empty_uses_the_native_folder_picker() {
        win.store.setLibraryTab("albums")
        tryVerify(() => !!itemNamed("albumAddFolder"))
        const picker = openPicker(itemNamed("albumAddFolder"))
        cancelPicker(picker)
        compare(win.store.trackCount, 0)
        compare(win.store.selectedAlbumKey, "")
        win.store.go("home")
    }

    function test_play_button_does_not_open_the_album() {
        const store = win.store
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        compare(store.albums.length, 1)
        const album = store.albums[0]
        const tracks = store.albumTracks(album.albumKey)
        compare(tracks.length, 2)
        compare(tracks[0].title, "Umbral")
        compare(tracks[1].title, "Amanecer")

        mouseClick(itemNamed("rail-albums"))
        tryCompare(store, "libraryTab", "albums")
        const match = item => item.openOnClick === true && item.album?.albumKey === album.albumKey
        tryVerify(() => visibleItem(match) !== null)
        const card = visibleItem(match)
        verify(waitForRendering(card))
        compare(store.selectedAlbumKey, "")

        // Hit the visible control through the window, not an invoked signal.
        const play = findChild(card, "albumPlay")
        verify(play && play.enabled)
        mouseMove(play)
        store.setInfiniteQueue(false)
        tryCompare(play, "opacity", 1)
        mouseClick(play)
        compare(store.selectedAlbumKey, "")
        tryCompare(store, "currentId", tracks[0].id)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        store.next()
        tryCompare(store, "currentId", tracks[1].id)

        mouseClick(card, 25, 25)
        tryCompare(store, "selectedAlbumKey", album.albumKey)
        compare(store.currentId, tracks[1].id)
        const selected = visibleItem(match)
        verify(selected)
        selected.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(store.currentId, tracks[1].id)
        mouseDoubleClickSequence(selected, 25, 25)
        tryCompare(store, "currentId", tracks[0].id)
        compare(store.queue.length, 2)
        const second = itemNamed("albumTrack-1")
        verify(second)
        second.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(store, "currentId", tracks[1].id)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        compare(itemNamed("albumTrack-1"), second)
        verify(second.activeFocus)
        mouseClick(second, 55, 20, Qt.RightButton)
        const menu = findChild(second, "albumTrackMenu")
        verify(menu)
        tryCompare(menu, "opened", true)
        // With no open animation, opened can precede the menu's first frame.
        verify(waitForRendering(menu.contentItem))
        const dislike = findChild(menu, "localTrackDislike")
        verify(dislike && dislike.visible && dislike.enabled)
        compare(dislike.text, "No me gusta")
        mouseClick(dislike)
        tryVerify(() => store.isLocalTrackDisliked(tracks[1]))
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        tryCompare(menu, "opened", false)
        mouseClick(second, 55, 20, Qt.RightButton)
        tryCompare(menu, "opened", true)
        verify(waitForRendering(menu.contentItem))
        compare(dislike.text, "Quitar «No me gusta»")
        mouseClick(dislike)
        tryVerify(() => !store.isLocalTrackDisliked(tracks[1]))
        tryCompare(menu, "visible", false)
        compare(store.currentId, tracks[1].id)
        capture("album-detail")

        // Space belongs to the focused selector, not the global transport.
        const selector = itemNamed("albumSort")
        const playback = store.playing
        const outsideOrder = store.albumSort
        selector.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(selector.popup, "visible", true)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryCompare(selector.popup, "visible", false)
        compare(selector.currentValue, "artist")
        compare(store.albumSort, outsideOrder)
        compare(store.selectedAlbumKey, album.albumKey)
        compare(store.currentId, tracks[1].id)
        compare(store.playing, playback)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
    }
}
