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
                property bool internetEnabled: false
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
                function playlistTrackPlayable(track) { return track?.id > 0 }
                function playPlaylistEntries(context, at, shuffle) {
                    if (shuffle) shuffleTracksList(context)
                    else playTracksList(context, at)
                }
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
                property bool refuseRemoval: false
                property int removes: 0
                function playlistOrigin() { return selectedPlaylistPath }
                function removeFromPlaylist(id, track) {
                    ++removes
                    action = "remove:" + id + ":" + track.id + ":" + track.path
                    if (refuseRemoval) return false
                    // Exercise the row's focus logic when earlier repeats vanish too.
                    customPlaylists = customPlaylists.map(list => list.id !== id ? list
                        : Object.assign({}, list, {trackPaths: list.trackPaths.filter(p => p !== track.path)}))
                    return true
                }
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
        compare(child(page, "playlistBrowser").width, 272)
        compare(store.selectedPlaylistPath, "") // a fallback is not an explicit selection
        compare(page.currentKey, "a")
        compare(page.entries[0].count, 3)
        compare(page.entries[2].count, 5)
        compare(ids(page.songs), "1,2,1")
        compare(child(page, "playlistSummary").text, "3 CANCIONES")
        const first = child(page, "playlistTrack-0")
        compare(first.height, 50)
        compare(first.number, 1)
        compare(first.artistLine, "Agua")
        verify(first.folderDetail && first.playlistDetail && first.externalPlayback)
        const actions = child(page, "playlistActions")
        const label = child(page, "playlistHeading")
        verify(label.width > 0)
        const header = child(page, "playlistHeader")
        if (header.stackedActions) {
            verify(actions.y >= label.mapToItem(header, 0, label.height).y)
        } else {
            verify(label.width <= actions.x)
        }
        verify(actions.x >= 0 && actions.x + actions.width <= header.width + 0.5)
        verify(actions.y >= 0 && actions.y + actions.height <= header.height)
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

    function test_remove_targets_and_focus() {
        const page = pageAt(960)
        const store = page.store
        const [song, other, next] = store.tracks
        store.refuseRemoval = true
        const first = child(page,"playlistRemove-0")
        compare(first.text, "Quitar de la lista")
        compare(first.width, 24)
        compare(first.height, 24)
        mouseClick(first)
        // The first entry is decomposed and has a different case. Only the
        // original library path is valid, never the spelling in the M3U.
        compare(store.action, "remove:a:1:" + song.path)
        compare(store.removes, 1)
        compare(ids(page.songs), "1,2,1")
        compare(store.plays, 0)

        store.refuseRemoval = false
        store.customPlaylists = [{id:"a",name:"De madrugada",
            trackPaths:[song.path, other.path, song.path, "D:/Ausente", next.path, other.path]}]
        tryVerify(() => child(page,"playlistTracks").count === 5)
        const duplicate = child(page, "playlistRemove-2")
        duplicate.forceActiveFocus(Qt.TabFocusReason)
        verify(duplicate.activeFocus)
        compare(duplicate.parent.opacity, 1)
        keyClick(Qt.Key_Space)
        compare(store.removes, 2)
        compare(ids(page.songs), "2,3,2")
        compare(page.custom.trackPaths.join("|"), [other.path, "D:/Ausente", next.path, other.path].join("|"))
        tryVerify(() => child(page,"playlistTrack-1").activeFocus)
        child(page, "playlistRemove-2").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(ids(page.songs), "3")
        tryVerify(() => child(page,"playlistTrack-0").activeFocus)
        mouseClick(child(page, "playlistRemove-0"))
        compare(ids(page.songs), "")
        compare(page.custom.trackPaths.join("|"), "D:/Ausente")
        tryVerify(() => child(page,"playlistPickerToggle").activeFocus)
        compare(store.removes, 4)
        compare(store.plays, 0)
    }

    function test_remove_aborts_recycled_target() {
        const page = pageAt(960)
        const store = page.store
        let remove = child(page,"playlistRemove-0")
        mousePress(remove)
        verify(remove.pressed)
        store.openPlaylist(store.customPlaylists[1])
        mouseRelease(child(page,"playlistRemove-0"))
        compare(store.removes, 0)
        compare(ids(page.songs), "3")
        remove = child(page,"playlistRemove-0")
        mousePress(remove)
        verify(remove.pressed)
        store.customPlaylists = [{id:"b",name:"Por el valle",trackPaths:[store.tracks[3].path]}]
        mouseRelease(child(page,"playlistRemove-0"))
        compare(store.removes, 0)
        compare(ids(page.songs), "4")
        compare(store.plays, 0)
    }

    function test_external_is_read_only() {
        const page = pageAt(960)
        const store = page.store
        const external = child(page,"playlistEntry-2")
        mouseClick(child(page, "playlistQuickPlay-2"))
        compare(store.action, "quick:disco")
        compare(store.selectedPlaylistPath, "")
        external.forceActiveFocus()
        keyClick(Qt.Key_Space)
        compare(page.currentKey, "disco")
        compare(ids(page.songs), "4,2,4,3")
        compare(child(page,"playlistSummary").text, "4 CANCIONES, LISTAS")
        // Switching to an external list replaces the header actions. Let the
        // Row finish positioning them before sending pointer coordinates.
        verify(waitForPolish(win))
        for (const name of ["playlistDelete-2","playlistPickerToggle","playlistRename","playlistRemove-0"])
            compare(visibleItem(i => i.objectName === name, page), null)
        mouseClick(child(page,"playlistPlay"))
        compare(store.played.join(","), "4,2,4,3")
        mouseClick(child(page,"playlistImport"))
        compare(store.action, "copy:Mes de diciembre")
        compare(store.played.join(","), "4,2,4,3")
        store.playlistTracks = []
        compare(visibleItem(i => i.objectName === "playlistImport", page), null)
        const empty = child(page, "playlistEmpty")
        tryCompare(empty, "visible", true)
        compare(empty.title, "No se encontraron las canciones")
        compare(empty.body, "Añade la carpeta donde guardas las canciones de esta lista.")
        const recover = visibleItem(i => i.objectName === "playlistEmptyAction", page)
        verify(recover && recover.enabled)
        compare(recover.text, "Añadir carpeta de música")
        for (const name of ["playlistPickerToggle", "playlistRename", "playlistRemove-0"])
            compare(visibleItem(i => i.objectName === name, page), null)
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
        const toggle = itemNamed("playlistPickerToggle")
        verify(!!toggle && toggle.enabled)
        waitForRendering(toggle, 500)
        mouseClick(toggle)
        tryVerify(() => !!itemNamed("playlistSearch"), 1500)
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
        store.setInfiniteQueue(false)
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

    function checkNativeRemoval(expected, third) {
        const store = win.store
        const page = itemNamed("playlistsView")
        const remaining = fixture.createEditablePlaylistFixture()
        const original = fixture.editablePlaylistHex()
        verify(remaining.startsWith("efbbbf") && original.length > remaining.length)
        core.refreshAll()
        const mixed = store.customPlaylists.find(p => p.name === "Prueba de mezcla")
        verify(!!mixed)
        store.openPlaylist(mixed)
        compare(page.currentKey, mixed.id)
        compare(page.custom.trackPaths.length, 6)
        const [sur, luz] = expected
        const before = [sur, luz, sur, third, luz].join(",")
        const after = [luz, third, luz].join(",")
        compare(ids(page.songs), before)
        compare(ids(store.playlistTracks), before)
        const first = page.songs[0]
        const notices = []
        const record = message => notices.push(message)
        store.toastRequested.connect(record)
        try {
            // Simulate a recycled ID: the database still associates it with Sur.
            verify(!store.removeFromPlaylist(mixed.id, {id: sur, path: page.songs[1].path}))
            compare(notices.length, 1)
            verify(notices[0].includes("La pista cambió"))
            compare(ids(page.songs), before)
            compare(fixture.editablePlaylistHex(), original)
            const queue = store.queue.map(t => t.trackId).join(",")
            mouseClick(child(page, "playlistRemove-2"))
            compare(notices.length, 2)
            compare(notices[1], "Canción quitada de la lista.")
            compare(page.currentKey, mixed.id)
            compare(ids(page.songs), after)
            compare(ids(store.playlistTracks), after)
            compare(ids(core.playlistEntries(mixed.id)), after)
            compare(store.queue.map(t => t.trackId).join(","), queue)
            compare(page.custom.trackPaths.length, 4)
            compare(fixture.editablePlaylistHex(), remaining)
            tryVerify(() => child(page,"playlistTrack-1").activeFocus)
            mouseMove(win.contentItem, 3, 3)
            capture("playlists-removed")
            verify(!store.removeFromPlaylist(mixed.id, first))
            compare(notices.length, 3)
            compare(notices[2], "La canción ya no está en la lista.")
            compare(fixture.editablePlaylistHex(), remaining)
        } finally {
            store.toastRequested.disconnect(record)
        }
        core.refreshAll()
        compare(page.currentKey, mixed.id)
        compare(ids(page.songs), after)
        compare(ids(core.playlistEntries(mixed.id)), after)
        compare(fixture.editablePlaylistHex(), remaining)
    }

    function checkRejectedDelete(bytes) {
        const store = win.store
        const external = store.playlists[0]
        store.openPlaylist(external)
        const songs = ids(store.playlistTracks)
        const queue = store.queue.map(t => t.trackId).join(",")
        const rejected = []
        const remember = message => rejected.push(message.includes("Not a custom playlist"))
        // Directly exercise Store's rejection path. The UI never offers
        // Delete on an external playlist and the real core must refuse it.
        core.errorOccurred.connect(remember)
        let result
        try { result = store.deletePlaylist({id:external.path}) }
        finally { core.errorOccurred.disconnect(remember) }
        compare(rejected.length, 1)
        verify(rejected[0])
        compare(store.selectedPlaylistPath, external.path)
        compare(store.selectedPlaylistName, external.name)
        compare(ids(store.playlistTracks), songs)
        compare(store.queue.map(t => t.trackId).join(","), queue)
        compare(fixture.externalPlaylistHex(), bytes)
        compare(result, false)
        verify(store.createEmptyPlaylist("Solo para borrar"))
        const empty = store.customPlaylists.find(p => p.name === "Solo para borrar")
        verify(!!empty)
        compare(store.selectedPlaylistPath, empty.id)
        verify(store.deletePlaylist(empty))
        compare(store.selectedPlaylistPath, "")
        compare(store.selectedPlaylistName, "")
        compare(store.playlistTracks.length, 0)
        core.refreshAll()
        verify(!store.customPlaylists.some(p => p.id === empty.id))
        compare(fixture.externalPlaylistHex(), bytes)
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
        compare(itemNamed("playlistRemove-0"), null)
        // Moving from an empty custom list replaces Rename/Add with Import
        // and reveals Play. Row lays out their hit targets at polish.
        waitForPolish(win)
        const header = itemNamed("playlistHeader")
        let edge = 0
        for (const name of ["playlistImport", "playlistPlay", "playlistShuffle"]) {
            const action = itemNamed(name)
            verify(action && action.enabled && action.width > 0 && action.height > 0, name)
            const p = action.mapToItem(header, 0, 0)
            verify(p.x >= edge && p.y >= 0 && p.y + action.height <= header.height, name)
            edge = p.x + action.width
            verify(edge <= header.width, name)
        }
        mouseClick(itemNamed("playlistPlay"))
        compare(store.queue.map(t => t.trackId).join(","), ordered.join(","))
        mouseMove(win.contentItem, 3, 3)
        capture("playlists-external")
        mouseClick(itemNamed("playlistImport"))
        const imported = selected("Viaje #7 (3)")
        // Import is creation, not "save queue": repeated occurrences keep their order.
        compare(ids(page.songs), ordered.join(","))
        compare(ids(core.playlistEntries(imported.id)), ordered.join(","))
        core.refreshAll()
        selected("Viaje #7 (3)")
        compare(ids(page.songs), ordered.join(","))
        compare(ids(core.playlistEntries(imported.id)), ordered.join(","))
        compare(ids(core.playlistEntries(source.id)), expected.join(","))
        compare(ids(core.playlistEntries(store.playlists[0].path)), ordered.join(","))
        compare(fixture.externalPlaylistHex(), bytes)
        capture("playlists-imported")
        checkNativeRemoval(expected, third)
        compare(fixture.externalPlaylistHex(), bytes)
        checkRejectedDelete(bytes)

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
