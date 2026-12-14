pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "Playlists"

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

    Component {
        id: browser
        PlaylistsView {
            z: 90
            x: win.width <= 1000 ? 64 : 216
            y: Theme.titlebarHeight
            width: win.width - x
            height: win.height - y - Theme.footerHeight
            store: QtObject {
                property var player: ({trackId:-1})
                property bool playing: false
                property var tracks: [
                    {id:1,path:"D:\\Discos\\Canción.wav", title:"Canción", artists:["Agua"], albumTitle:"Norte", trackNumber:9},
                    {id:2,path:"D:\\Discos\\Sur.wav", title:"Sur", artists:["Lluvia"]},
                    {id:3,path:"D:\\Discos\\Mar.wav", title:"Mar", albumArtists:["Dársena"]},
                    {id:4,path:"D:\\Discos\\Eco.wav", title:"Eco", albumTitle:"Isla"}
                ].map(t => Object.assign({artists:[], albumTitle:"", albumKey:""}, t))
                property var customPlaylists: [
                    {id:"a",name:"De madrugada",trackPaths:[
                        "d:/Discos/./Cancio\u0301n.wav","D:/Ausente","D:/Discos/Sub/../Sur.wav","D:/DISCOS/CANCIÓN.WAV"]},
                    {id:"b",name:"Por el valle",trackPaths:["D:/Discos/Mar.wav"]}
                ]
                property var playlists: [{path:"disco",name:"Mes de diciembre",trackCount:5,folderName:"Listas"}]
                property string selectedPlaylistPath: ""
                property var playlistTracks: []
                property string action: ""
                property var played: []
                property int start: -1
                property int plays: 0
                function formatTime(ms) { return "0:00" }
                function openPlaylist(item) {
                    selectedPlaylistPath = item.id || item.path
                    playlistTracks = item.path ? [tracks[3], tracks[1], tracks[3], tracks[2]] : []
                }
                function playTracksList(context, at) {
                    played = context.map(t => t.id)
                    start = at
                    ++plays
                    action = "play"
                }
                function shuffleTracksList(context) {
                    played = context.map(t => t.id)
                    action = "shuffle"
                }
                function playPlaylistPath(path) { action = "quick:" + path }
                function addToPlaylist(id, track) { action = "add:" + id + ":" + track.id }
                function createPlaylistWithTracks(name, list) {
                    action = "copy:" + name
                    played = list.map(t => t.id)
                }
                function createEmptyPlaylist(name) { action = "new:" + name; return true }
                function renamePlaylist(item, name) { action = "rename:" + item.id + ":" + name }
                function deletePlaylist(item) { action = "delete:" + item.id }
            }
        }
    }

    function pageAt(width) {
        win.width = width
        win.height = 620
        const page = createTemporaryObject(browser, win.contentItem)
        verify(page)
        verify(waitForRendering(page))
        return page
    }
    function child(page, name) {
        const item = visibleItem(i => i.objectName === name, page)
        verify(item !== null, name)
        return item
    }

    function ids(items) { return items.map(t => t.id).join(",") }

    function test_layout_data() {
        return [960,1001,1400].map(w => ({tag:String(w),width:w}))
    }
    function test_layout(data) {
        const page = pageAt(data.width)
        const store = page.store
        compare(child(page, "playlistBrowser").width, 260)
        compare(store.selectedPlaylistPath, "") // a fallback is not an explicit selection
        compare(page.currentKey, "a")
        compare(page.entries[0].count, 3)
        compare(page.entries[3].count, 5)
        compare(ids(page.songs), "1,2,1")
        compare(child(page, "playlistSummary").text, "3 CANCIONES")
        const first = child(page, "playlistTrack-0")
        compare(first.height, 46)
        compare(first.number, 1)
        compare(first.artistLine, "Agua")
        verify(first.folderDetail && first.playlistDetail && first.externalPlayback)
        const actions = child(page, "playlistActions")
        const label = child(page, "playlistHeading")
        verify(label.width > 0 && label.width <= actions.x)
        verify(actions.x + actions.width <= child(page, "playlistHeader").width + 0.5)
        compare(child(page, "playlistTrack-2").number, 3)
        mouseClick(child(page,"playlistPlay"))
        compare(store.played.join(","), "1,2,1")
        compare(store.start, 0)
        const third = child(page,"playlistTrack-2")
        third.forceActiveFocus()
        keyClick(Qt.Key_Space)
        compare(store.start, 2)
        mouseClick(child(page, "playlistShuffle"))
        compare(store.action, "shuffle")
        compare(store.played.join(","), "1,2,1")

        // Changing screens is never necessary to see a playlist at 960 px.
        const second = child(page, "playlistEntry-1")
        second.forceActiveFocus()
        keyClick(Qt.Key_Return)
        compare(page.currentKey, "b")
        compare(ids(page.songs), "3")
        compare(store.action, "shuffle")
        const before = store.plays
        mouseDoubleClickSequence(child(page, "playlistEntry-0"))
        compare(store.plays, before + 1)
        compare(page.currentKey, "a")
        compare(store.action, "play")
        compare(store.played.join(","), "1,2,1")
    }

    function test_external_is_read_only() {
        const page = pageAt(960)
        const store = page.store
        const external = child(page,"playlistEntry-3")
        mouseClick(child(page, "playlistQuickPlay-3"))
        compare(store.action, "quick:disco")
        compare(store.selectedPlaylistPath, "")
        external.forceActiveFocus()
        keyClick(Qt.Key_Space)
        compare(page.currentKey, "disco")
        compare(ids(page.songs), "4,2,4,3")
        compare(child(page,"playlistSummary").text, "4 CANCIONES, LISTAS")
        for (const name of ["playlistDelete-3","playlistPickerToggle","playlistRename"])
            compare(visibleItem(i => i.objectName === name, page), null)
        mouseClick(child(page,"playlistPlay"))
        compare(store.played.join(","), "4,2,4,3")
        mouseClick(child(page,"playlistImport"))
        compare(store.action, "copy:Mes de diciembre")
        compare(store.played.join(","), "4,2,4,3")
        store.playlistTracks = []
        compare(visibleItem(i => i.objectName === "playlistImport", page), null)
        verify(child(page,"playlistEmpty").text.includes("biblioteca"))
    }

    function test_index_follows_external_navigation() {
        const page = pageAt(960)
        const store = page.store
        store.customPlaylists = Array.from({ length:90 }, (_, i) => ({
            id:"id-" + i, name:"Lista " + i, trackPaths:[store.tracks[i % 4].path] }))
        const index = child(page, "playlistIndex")
        const field = child(page, "playlistCreateName")
        field.forceActiveFocus()
        store.selectedPlaylistPath = "id-89"
        compare(page.currentKey, "id-89")
        index.forceLayout()
        tryVerify(() => {
            const row = index.itemAtIndex(89)
            return !!row && row.y >= index.contentY && row.y + row.height <= index.contentY + index.height + 1
        }, 800)
        compare(field.activeFocus, true)
    }

    function test_picker_filters_and_limits() {
        const page = pageAt(1001)
        const store = page.store
        mouseClick(child(page, "playlistPickerToggle"))
        const field = child(page, "playlistSearch")
        tryCompare(field, "activeFocus", true)
        compare(ids(page.candidates), "3,4")
        field.text = "Dárs"
        tryVerify(() => ids(page.candidates) === "3")
        field.text = "Isla"
        tryVerify(() => ids(page.candidates) === "4")
        mouseClick(child(page, "playlistAdd-0"))
        compare(store.action, "add:a:4")
        field.text = "no hay"
        tryCompare(page, "query", "no hay")
        compare(page.candidates.length, 0)
        field.clear()
        tryCompare(page, "query", "")
        store.tracks = Array.from({length:500}, (_, i) => ({
            id:i+10, path:"X:/L/" + i, title:"Pista " + i, artists:[], albumKey:"", albumTitle:""}))
        compare(page.candidates.length, 60)
        field.forceActiveFocus()
        keyClick(Qt.Key_Escape)
        compare(page.picking, false)
        tryCompare(child(page,"playlistPickerToggle"), "activeFocus", true)
        store.customPlaylists = [{id:"many", name:"500 pistas", trackPaths:store.tracks.map(t => t.path)}]
        compare(page.songs.length, 500)
        const list = child(page,"playlistTracks")
        list.positionViewAtEnd()
        tryVerify(() => list.itemAtIndex(499) !== null)
        verify(list.contentItem.children.length < 100)
    }

    function test_editor_and_delete_confirmation() {
        const page = pageAt(960)
        const store = page.store
        const field = child(page,"playlistCreateName")
        field.forceActiveFocus()
        keyClick(Qt.Key_Space)
        compare(field.text, " ")
        verify(!child(page,"playlistCreate").enabled)
        field.text = "  Giro 3 "
        keyClick(Qt.Key_Return)
        compare(store.action, "new:Giro 3")
        mouseClick(child(page,"playlistRename"))
        let rename = child(page,"playlistRenameInput")
        tryCompare(rename, "activeFocus", true)
        rename.text = "Ignorar"
        keyClick(Qt.Key_Escape)
        compare(store.action, "new:Giro 3")
        mouseClick(child(page,"playlistRename"))
        rename.text = "  Otro  "
        keyClick(Qt.Key_Return)
        compare(store.action, "rename:a:Otro")
        mouseClick(child(page,"playlistRename"))
        rename.text = "Por foco"
        mouseClick(field)
        compare(store.action, "rename:a:Por foco")
        const erase = child(page, "playlistDelete-1")
        erase.forceActiveFocus()
        keyClick(Qt.Key_Return)
        const dialog = findChild(page, "playlistConfirmDelete")
        tryCompare(dialog, "opened", true)
        mouseClick(itemNamed("cancelDeletePlaylist"))
        tryCompare(dialog, "visible", false)
        compare(store.action, "rename:a:Por foco")
        mouseClick(erase)
        tryCompare(dialog, "opened", true)
        mouseClick(itemNamed("confirmDeletePlaylist"))
        tryCompare(dialog, "visible", false)
        compare(store.action, "delete:b") // stub only
    }

    function test_real_custom_lists() {
        const store = win.store
        win.width = 960
        win.height = 620
        store.setLibraryTab("playlists")
        tryVerify(() => itemNamed("playlistCreateName") !== null)
        compare(store.customPlaylists.length, 0)
        verify(!!itemNamed("playlistEmpty"))
        capture("playlists-empty")
        const tree = fixture.createFolderTreeFixture()
        verify(store.addFolder(tree))
        tryCompare(store, "trackCount", 4, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        const page = itemNamed("playlistsView")
        const input = itemNamed("playlistCreateName")
        input.forceActiveFocus()
        input.text = "Pares de estudio"
        keyClick(Qt.Key_Return)
        tryVerify(() => page.own.length === 1)
        const listId = page.currentKey
        verify(listId.length > 0)
        compare(page.songs.length, 0)
        mouseClick(itemNamed("playlistPickerToggle"))
        const filter = itemNamed("playlistSearch")
        const expected = []
        for (const title of ["Sur","Luz"]) {
            filter.text = title
            tryVerify(() => page.candidates.length === 1 && page.candidates[0].fileName === title + ".wav")
            expected.push(page.candidates[0].id)
            mouseClick(itemNamed("playlistAdd-0"))
            tryVerify(() => page.candidates.length === 0)
            compare(ids(page.songs), expected.join(","))
            compare(ids(core.playlistEntries(listId)), expected.join(","))
        }
        filter.clear()
        tryVerify(() => page.candidates.length === 2)
        mouseMove(win.contentItem, 3, 3)
        capture("playlists-picker")
        mouseClick(itemNamed("playlistPickerToggle"))
        mouseClick(itemNamed("playlistPlay"))
        tryCompare(store, "currentId", expected[0])
        compare(store.queue.map(t => t.trackId).join(","), expected.join(","))
        const last = itemNamed("playlistTrack-1")
        last.forceActiveFocus()
        keyClick(Qt.Key_Return)
        tryCompare(store, "currentId", expected[1])
        compare(store.queue.map(t => t.trackId).join(","), expected.join(","))
        mouseClick(itemNamed("playlistShuffle"))
        tryCompare(store, "shuffle", true)
        compare(store.queue.map(t => t.trackId).sort().join(","), expected.slice().sort().join(","))
        store.toggleShuffle()
        tryCompare(store, "shuffle", false)
        store.setLibraryTab("songs")
        store.setLibraryTab("playlists")
        tryVerify(() => itemNamed("playlistsView") !== null)
        compare(ids(itemNamed("playlistsView").songs), expected.join(","))
        capture("playlists-custom")
        checkRecordAndImport(expected)
    }

    function checkRecordAndImport(expected) {
        const store = win.store
        const page = itemNamed("playlistsView")
        const create = itemNamed("playlistCreateName")
        const enter = field => {
            field.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
        }
        const selected = name => {
            const saved = store.customPlaylists.find(p => p.name === name)
            verify(!!saved, name)
            compare(store.selectedPlaylistPath, saved.id)
            compare(store.selectedPlaylistName, saved.name)
            compare(page.currentKey, saved.id)
            compare(itemNamed("playlistHeading").text, saved.name)
            return saved
        }
        mouseClick(itemNamed("playlistRename"))
        let field = itemNamed("playlistRenameInput")
        field.text = "Viaje #7"
        enter(field)
        const source = selected("Viaje #7")
        compare(ids(core.playlistEntries(source.id)), expected.join(","))

        create.text = " Ruta: norte... "
        enter(create)
        const first = selected("Ruta- norte")
        create.text = "Ruta: norte"
        mouseClick(itemNamed("playlistCreate"))
        const collision = selected("Ruta- norte (2)")
        verify(first.id !== collision.id)
        mouseClick(itemNamed("playlistRename"))
        field = itemNamed("playlistRenameInput")
        field.text = "Viaje #7"
        enter(field)
        const renamed = selected("Viaje #7 (2)")
        verify(!store.customPlaylists.some(p => p.id === collision.id))
        create.text = "..."
        enter(create)
        compare(create.text, "...") // invalid name: no phantom list or lost draft
        compare(store.selectedPlaylistPath, renamed.id)
        compare(store.customPlaylists.length, 3)
        create.clear()
        core.refreshAll()
        selected("Viaje #7 (2)")

        verify(fixture.createExternalPlaylistFixture())
        const bytes = fixture.externalPlaylistHex()
        verify(bytes.startsWith("efbbbf"))
        core.refreshAll()
        tryVerify(() => page.disk.length === 1)
        const index = page.entries.findIndex(e => e.external)
        verify(index > 0)
        const picker = itemNamed("playlistIndex")
        picker.positionViewAtIndex(index, ListView.Contain)
        tryVerify(() => itemNamed("playlistEntry-" + index) !== null)
        mouseClick(itemNamed("playlistEntry-" + index))
        compare(page.currentKey, store.playlists[0].path)
        compare(page.entries[index].count, 5)
        const third = store.tracks.find(t => t.fileName === "Mar.wav").id
        const ordered = [expected[0], expected[1], expected[0], third]
        compare(ids(page.songs), ordered.join(","))
        compare(itemNamed("playlistSummary").text, "4 CANCIONES, RUTAS")
        mouseClick(itemNamed("playlistPlay"))
        compare(store.queue.map(t => t.trackId).join(","), ordered.join(","))
        mouseMove(win.contentItem, 3, 3)
        capture("playlists-external")
        mouseClick(itemNamed("playlistImport"))
        const imported = selected("Viaje #7 (3)")
        const unique = [expected[0], expected[1], third]
        compare(ids(page.songs), unique.join(","))
        compare(ids(core.playlistEntries(imported.id)), unique.join(","))
        core.refreshAll()
        selected("Viaje #7 (3)")
        compare(ids(core.playlistEntries(source.id)), expected.join(","))
        compare(ids(core.playlistEntries(store.playlists[0].path)), ordered.join(","))
        compare(fixture.externalPlaylistHex(), bytes)
        capture("playlists-imported")

        // Publishing the library can reenter QML before the write returns.
        // A later choice of list or page always wins over auto-selection.
        const chooseOther = () => store.openPlaylist(source)
        core.libraryChanged.connect(chooseOther)
        try { verify(store.createEmptyPlaylist("Cambio de selección")) }
        finally { core.libraryChanged.disconnect(chooseOther) }
        selected("Viaje #7")
        const goHome = () => store.go("home")
        core.libraryChanged.connect(goHome)
        try { verify(store.createEmptyPlaylist("Cambio de pantalla")) }
        finally { core.libraryChanged.disconnect(goHome) }
        compare(store.section, "home")
        compare(store.selectedPlaylistPath, source.id)
        verify(store.createPlaylistWithTracks("Desde otra vista", [store.tracks[0]]))
        compare(store.section, "home")
        compare(store.selectedPlaylistPath, source.id)
        compare(fixture.externalPlaylistHex(), bytes)
    }
}
