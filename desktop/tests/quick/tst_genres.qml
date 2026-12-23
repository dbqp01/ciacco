pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "GenreBrowser"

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

    // Controlled inputs for collation, partial tags, long lists and layout.
    // The separate WAV journey uses the actual scanner, Store and queue.
    Component {
        id: browser
        GenresView {
            z: 90
            x: win.width <= 1000 ? 64 : 216
            y: Theme.titlebarHeight
            width: win.width - x
            height: win.height - y - Theme.footerHeight
            store: QtObject {
                property var player: ({trackId:-1})
                property bool playing: false
                property var customPlaylists: []
                property bool scanning: false
                property string folderFeedback: ""
                property var currentTrack: null
                property var selectedGenre: ""
                property var genres: [
                    {name:"Acústica", trackCount:3},
                    {name:"Rock", trackCount:2}
                ]
                property var albums: [
                    {albumKey:"B", title:"Río 10", albumArtists:["Carmen"], genres:["Rock", "ACÚSTICA"]},
                    {albumKey:"A", title:"Rio 2", artists:["Dársena"], genres:["Acústica"]},
                    {albumKey:"C", title:"Altamar", artists:["Loto"], genres:[]}
                ]
                property var tracks: [
                    {id:1, title:"Río 10", artists:["Loto"], albumKey:"B", albumTitle:"Río 10",
                     discNumber:1, trackNumber:2, genres:["Rock"]},
                    {id:2, title:"Luna 10", artists:["Loto"], albumKey:"A", albumTitle:"Rio 2",
                     discNumber:1, trackNumber:7, genres:["acústica"]},
                    {id:3, title:"Luna 2", artists:["Dársena"], albumKey:"A", albumTitle:"Rio 2",
                     discNumber:1, trackNumber:7, genres:["Acústica"]},
                    {id:4, title:"Eco", artists:["Mar"], albumKey:"B", albumTitle:"Río 10",
                     discNumber:2, trackNumber:1, genres:["Rock", "Acústica", "ACÚSTICA"]},
                    {id:5, title:"Arena", artists:[], albumKey:"C", albumTitle:"Altamar",
                     fileName:"puerto.wav", trackNumber:0, genres:[]}
                ]
                property var played: []
                property int start: -1
                function formatTime(ms) { return "0:00" }
                function playTracksList(context, at) {
                    played = context.map(t => t.id)
                    start = at
                }
            }
        }
    }

    function pageAt(width) {
        win.width = width
        win.height = 620
        const page = createTemporaryObject(browser, win.contentItem)
        verify(page)
        verify(waitForRendering(page))
        tryCompare(page, "genreContentReady", true)
        return page
    }
    function child(page, name) {
        tryVerify(() => !!visibleItem(i => i.objectName === name, page), 1500, name)
        return visibleItem(i => i.objectName === name, page)
    }

    function test_layout_data() {
        return [
            {tag:"compact", width:960, center:287, right:369},
            {tag:"expanded", width:1001, center:260, right:285},
            {tag:"normal", width:1400, center:413, right:531}
        ]
    }
    function test_layout(data) {
        const page = pageAt(data.width)
        compare(child(page, "genreIndex").width, 240)
        compare(child(page, "genreShelves").width, data.center)
        const pane = child(page, "genreSongs")
        compare(pane.width, data.right)
        compare(pane.mapToItem(win.contentItem, pane.width, 0).x, data.width)
        const tile = child(page, "genreTile-0")
        compare(tile.mapToItem(win.contentItem, 0, 0).y, 113)
        const first = child(page, "genreTrack-0")
        const second = child(page, "genreTrack-1")
        compare(first.mapToItem(win.contentItem, 0, 0).y, 102)
        compare(second.mapToItem(first, 0, 0).y, 44)
        compare(first.width, pane.width - 16)
        compare(first.height, 44)
        compare(first.number, 0)
        compare(second.number, 7)
        mouseClick(second, 70, 12)
        compare(page.store.start, 1)
        compare(page.store.played.join(","), "5,3,2,1,4")
    }

    function test_independent_filters() {
        const page = pageAt(960)
        const ids = () => page.songs.map(t => t.id).join(",")
        mouseClick(child(page, "genreItem-1"))
        compare(page.genre, "Acústica")
        compare(page.albums.map(a => a.albumKey).join(","), "B,A")
        compare(ids(), "3,2,4")
        const tile = child(page, "genreTile-0")
        tile.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.albumKey, "B")
        compare(ids(), "4")
        compare(page.store.played.length, 0)
        mouseClick(tile, 10, 10)
        compare(page.albumKey, "")
        compare(ids(), "3,2,4")
        mouseClick(tile, 10, 10)
        mouseClick(child(page, "genreClearAlbum"))
        compare(ids(), "3,2,4")
        const button = child(page, "genreFilterButton")
        mouseClick(button)
        const field = child(page, "genreFilter")
        tryCompare(field, "activeFocus", true)
        field.text = "acustica"
        compare(page.genres.length, 1)
        compare(page.albums.length, 2)
        compare(ids(), "3,2,4")
        field.text = " Darsena "
        compare(page.genres.length, 0)
        compare(page.albums.length, 1)
        compare(ids(), "3")
        field.text = "puerto"
        compare(page.albums.length, 0)
        compare(ids(), "5")
        // A missing album track number stays blank instead of turning into a list ordinal.
        compare(child(page, "genreTrack-0").number, 0)
        field.text = "inventado"
        compare(ids(), "")
        verify(!findChild(page, "genrePlay").visible)
        keyClick(Qt.Key_Escape)
        tryCompare(button, "activeFocus", true)
        compare(page.genre, "Acústica")
        compare(ids(), "3,2,4")
        mouseClick(child(page, "genreTile-0"), 18, 18)
        compare(page.albumKey, "B")
        page.store.albums = page.store.albums.slice(1)
        compare(page.albumKey, "")
        page.store.genres = []
        compare(page.genre, "")
        compare(ids(), "5,3,2,1,4")
    }

    function test_album_identity_and_disc_order() {
        const page = pageAt(1400)
        // On a compilation a stray album title must not outrank disc number.
        const tag = page.store.tracks[0]
        page.store.tracks = [
            Object.assign({}, tag, {id:9, albumTitle:"Otro", discNumber:2, trackNumber:1}),
            Object.assign({}, tag, {id:7, albumTitle:"Zoo", discNumber:1, trackNumber:2}),
            Object.assign({}, tag, {id:3, albumKey:"A", albumTitle:"Otro", discNumber:1, trackNumber:1})
        ]
        mouseClick(child(page, "genreTile-0"), 14, 14)
        compare(page.songs.map(t => t.id).join(","), "7,9")
        mouseClick(child(page, "genrePlay"))
        compare(page.store.played.join(","), "7,9")
        const rock = child(page, "genreItem-2")
        rock.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.genre, "Rock")
        compare(page.albumKey, "")
        compare(page.songs.map(t => t.id).join(","), "3,9,7")
    }

    function test_untagged_group_is_derived_without_changing_tracks() {
        const page = pageAt(960)
        const store = page.store
        store.tracks = store.tracks.concat([
            {id:6, title:"Bruma", artists:[], albumKey:"B", albumTitle:"Río 10", genres:["  "]},
            {id:7, title:"Tag literal", artists:[], albumKey:"B", albumTitle:"Río 10", genres:["Sin género"]}
        ])
        store.genres = store.genres.concat([{name:"Sin género", trackCount:1}])
        const untagged = child(page, "genreItem-4")
        compare(child(page, "genreTagExplanation").text, "Según las etiquetas de tus archivos, no por análisis.")
        compare(child(page, "genreItem-3").text, "Sin género (etiqueta)")
        compare(untagged.text, "Sin género")
        compare(untagged.record.trackCount, 2)
        untagged.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(store.selectedGenre, null)
        compare(page.albums.map(a => a.albumKey), ["B", "C"])
        compare(page.songs.map(t => t.id), [5, 6])

        mouseClick(child(page, "genreTile-0"), 18, 18)
        compare(page.songs.map(t => t.id), [6])
        mouseClick(child(page, "genrePlay"))
        compare(store.played, [6])
        compare(store.tracks.find(t => t.id === 6).genres, ["  "])

        mouseClick(child(page, "genreFilterButton"))
        const field = child(page, "genreFilter")
        compare(page.albumKey, "B")
        field.text = "sin genero"
        compare(page.genres.map(g => g.name), ["Sin género", null])
        compare(page.songs.map(t => t.id), [6])
        keyClick(Qt.Key_Escape)
        compare(page.genre, null)
        page.visible = false
        page.visible = true
        compare(page.albumKey, "")
        compare(page.genre, null)
        compare(page.songs.map(t => t.id), [5, 6])
        mouseClick(child(page, "genreItem-0"))
        compare(store.selectedGenre, "")
        compare(page.songs.length, 7)
    }

    function test_virtual_list() {
        const page = pageAt(1400)
        const list = child(page, "genreTracks")
        const sample = page.store.tracks[4]
        const rows = []
        for (let i = 0; i < 500; ++i)
            rows.push(Object.assign({}, sample, {id:i, trackNumber:i+1}))
        page.store.tracks = rows
        tryCompare(list, "count", 500)
        list.positionViewAtEnd()
        tryVerify(() => list.itemAtIndex(499) !== null)
        verify(list.contentItem.children.length < 50)
        const y = list.contentY
        page.store.tracks = rows.map(t => Object.assign({}, t, {playCount:1}))
        waitForPolish(list)
        compare(list.contentY, y)
        mouseClick(list.itemAtIndex(499), 90, 14)
        compare(page.store.start, 499)
        compare(page.store.played.length, 500)
    }

    function test_wav_genre_and_disc() {
        const store = win.store
        win.width = 960
        win.height = 620
        store.go("genres")
        tryVerify(() => itemNamed("genreAddFolder") !== null)
        compare(itemNamed("genreAddFolder").text, "Agregar carpeta de música")
        capture("genres-empty")
        win.width = 1400
        win.height = 926
        store.go("home")
        const folder = fixture.createGenreFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        compare(store.genres.map(g => g.name).join(","), "Ambient,Jazz,Soul")
        compare(store.genres.map(g => g.trackCount).join(","), "2,1,1")
        compare(store.genres.map(g => g.albumCount).join(","), "1,1,1")
        compare(store.albums.length, 1)
        const album = store.albums[0]
        verify(album.albumKey.length > 0)
        const first = store.tracks.find(t => t.title === "Umbral")
        const second = store.tracks.find(t => t.title === "Amanecer")
        compare(first.genres.join(","), "Ambient,Jazz")
        compare(second.genres.join(","), "Ambient,Soul")
        const sequence = [first.id, second.id].join(",")
        const queue = () => store.queue.map(t => t.trackId).join(",")
        mouseClick(itemNamed("rail-genres"))
        tryVerify(() => itemNamed("genreItem-1") !== null)
        const page = itemNamed("genresView")
        compare(page.songs.map(t => t.id).join(","), sequence)
        capture("genres-browser")
        mouseClick(itemNamed("genreItem-3"))
        compare(store.selectedGenre, "Soul")
        compare(page.songs.length, 1)
        compare(page.albums.length, 1)
        tryVerify(() => !!itemNamed("genreTile-0"), 1800)
        const tile = itemNamed("genreTile-0")
        mouseClick(tile, 20, 20)
        compare(page.albumKey, album.albumKey)
        compare(page.songs[0].id, second.id)
        store.setInfiniteQueue(false)
        mouseClick(itemNamed("genrePlay"))
        tryCompare(store, "currentId", second.id)
        compare(queue(), String(second.id))
        mouseClick(itemNamed("genreShuffle"))
        tryCompare(store, "currentId", second.id)
        compare(queue(), String(second.id))
        capture("genres-filtered")

        // Play on a sleeve means the whole album. The pane on the right
        // retains the genre intersection even when the entire album plays.
        const albumPlay = findChild(tile, "albumPlay")
        verify(albumPlay)
        albumPlay.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(store, "currentId", first.id)
        compare(queue(), sequence)
        compare(page.songs.length, 1)
        compare(page.albumKey, album.albumKey)
        const row = itemNamed("genreTrack-0")
        row.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(store, "currentId", second.id)
        compare(queue(), String(second.id))

        mouseClick(itemNamed("rail-songs"))
        tryCompare(store, "libraryTab", "songs")
        mouseClick(itemNamed("rail-genres"))
        tryVerify(() => itemNamed("genresView") !== null)
        compare(itemNamed("genresView").albumKey, "")
        compare(itemNamed("genresView").genre, "Soul")
        mouseDoubleClickSequence(itemNamed("genreItem-1"))
        tryCompare(store, "selectedGenre", "Ambient")
        tryCompare(store, "currentId", store.tracks[0].id)
        compare(queue(), store.tracks.map(t => t.id).join(","))
        mouseClick(itemNamed("genreItem-0"))
        compare(store.selectedGenre, "")

        verify(store.addFolder(musicFolder))
        tryCompare(store, "trackCount", 3, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        tryVerify(() => itemNamed("genreItem-4")?.text === "Sin género")
        const untagged = store.tracks.find(t => t.fileName === "Primer acorde.wav")
        verify(untagged)
        compare(untagged.genres, [])
        verify(!store.genres.some(g => g.name === "Sin género"))
        mouseDoubleClickSequence(itemNamed("genreItem-4"))
        tryCompare(store, "selectedGenre", null)
        tryCompare(store, "currentId", untagged.id)
        compare(queue(), String(untagged.id))
        mouseClick(itemNamed("rail-songs"))
        tryCompare(store, "libraryTab", "songs")
        mouseClick(itemNamed("rail-genres"))
        tryVerify(() => itemNamed("genresView")?.genre === null)
        compare(itemNamed("genresView").songs.map(t => t.id), [untagged.id])
    }
}
