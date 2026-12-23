pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "FolderBrowser"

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
        FoldersView {
            z: 90
            x: win.width <= 1000 ? 64 : 216
            y: Theme.titlebarHeight
            width: win.width - x
            height: win.height - y - Theme.footerHeight
            // Menu tests must not run analysis or open any real path.
            store: QtObject {
                property var player: ({trackId:-1})
                property bool playing: false
                property var customPlaylists: []
                property bool isReady: true
                property string section: "library"
                property string libraryTab: "folders"
                property bool searchOpen: false
                property bool nowPlayingOpen: false
                property bool studioOpen: false
                property bool onboardingOpen: false
                signal musicFolderRequested()
                signal musicFolderAdded(string path)
                function requestMusicFolder() { musicFolderRequested(); return true }
                property string selectedFolderPath: ""
                property var scanJob: null
                property var analysisJob: null
                property bool scanning: isActive(scanJob)
                property bool busy: scanning || !!analysisJob
                property string folderFeedback: ""
                property string folderError: ""
                property var folders: [
                    {id:1, path:"D:\\Fonoteca\\Discos\\"},
                    {id:2, path:"D:\\Fonoteca\\Discos 2"},
                    {id:3, path:"\\\\NAS\\Archivo"}
                ]
                property var tracks: [
                    {id:1, path:"D:\\Fonoteca\\Discos\\Luz.flac", title:"Día", trackNumber:7, artists:["A"], albumTitle:"Acústico"},
                    {id:2, path:"d:/fonoteca/discos/Vivos/Uno.ogg", title:"Uno", artists:["A"]},
                    {id:3, path:"D:\\Fonoteca\\DISCOS\\vivos\\Sala\\Dos.ogg", title:"Dos", artists:["B"]},
                    {id:4, path:"D:/Fonoteca/Discos/Vivos extra/Tres.mp3", title:"Tres"},
                    {id:5, path:"D:/Fonoteca/Discos 2/Otra.mp3", title:"Otra"},
                    {id:6, path:"//nas/archivo/Río #1 100% +/Final.mp3", title:"Final"},
                    {id:7, path:"D:/Fonoteca/DiscosExtra/Fuera.mp3", title:"Fuera"}
                ].map(t => Object.assign({artists:[], albumTitle:"", albumKey:""}, t))
                readonly property int trackCount: tracks.length
                property string command: ""
                property var played: []
                property int start: -1
                function folderTrackCount(folder) { return 0 }
                function formatTime(ms) { return "0:00" }
                function playTracksList(context, at) {
                    played = context.map(t => t.id)
                    start = at
                }
                function scanLibrary(full) { command = full ? "full" : "scan" }
                function analyzeLibrary(full) { command = full ? "analyzeAll" : "analyze" }
                function jobStateLabel(job) { return "Analizando" }
                function jobPercent(job) { return job.progress * 100 }
                function isActive(job) { return !!job && job.state === "running" }
                function cancelJob(job) { command = "cancel:" + job.id }
                function removeFolder(folder) { folders = folders.filter(f => f.id !== folder.id) }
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

    function test_only_current_request_selects() {
        const page = pageAt(960)
        const store = page.store
        const add = child(page, "libraryAddFolder")
        const other = "d:/fonoteca/DISCOS 2/"
        mouseClick(add)
        store.musicFolderAdded(other)
        compare(store.selectedFolderPath, store.folders[1].path)
        mouseClick(add)
        mouseClick(child(page, "libraryFolder-1"))
        store.musicFolderAdded(other)
        compare(store.selectedFolderPath, store.folders[0].path)

        mouseClick(add)
        mouseClick(child(page, "subfolder-0"))
        const childName = page.currentSubPath
        verify(childName.length > 0)
        store.musicFolderAdded(other)
        compare(page.currentSubPath, childName)
        for (const key of ["section", "libraryTab", "searchOpen"]) {
            mouseClick(add)
            const old = store[key]
            store[key] = key === "searchOpen" ? true : "songs"
            store[key] = old
            store.musicFolderAdded(other)
            compare(page.currentSubPath, childName)
            compare(store.selectedFolderPath, store.folders[0].path)
        }
        mouseClick(add)
        store.requestMusicFolder() // a fresh chooser opened by another view
        store.musicFolderAdded(other)
        compare(page.currentSubPath, childName)
        mouseClick(add)
        store.musicFolderAdded(other)
        compare(page.currentSubPath, "")
        compare(store.selectedFolderPath, store.folders[1].path)
        const longList = Array.from({length:40}, (_, i) => ({ id:100 + i, path:"D:/Música/Disco " + i }))
        mouseClick(add)
        store.folders = longList
        store.musicFolderAdded(longList[39].path)
        compare(store.selectedFolderPath, longList[39].path)
        const list = child(page, "folderRoots")
        list.forceLayout()
        const row = list.itemAtIndex(39)
        verify(!!row && row.y >= list.contentY && row.y + row.height <= list.contentY + list.height + 1)
    }

    function test_windows_and_unc() {
        const page = pageAt(960)
        const ids = () => page.songs.map(t => t.id).sort().join(",")
        compare(page.store.selectedFolderPath, "")
        compare(page.activeRoot.id, 1)
        compare(ids(), "1,2,3,4")
        compare(page.subfolders.map(s => s.name).join(","), "Vivos,Vivos extra")
        compare(page.subfolders.map(s => s.count).join(","), "2,1")
        mouseClick(child(page, "subfolder-0"))
        compare(page.currentSubPath, "Vivos")
        compare(ids(), "2,3")
        mouseClick(child(page, "includeSubfolders"))
        compare(ids(), "2")
        compare(page.subfolders[0].count, 1)
        mouseClick(child(page, "subfolder-0"))
        compare(ids(), "3")
        compare(page.crumbs.map(c => c.name).join(","), "Discos,Vivos,Sala")
        mouseClick(child(page, "folderUp"))
        compare(page.currentSubPath, "Vivos")
        mouseClick(child(page, "folderCrumb-0"))
        compare(ids(), "1")
        const first = child(page, "folderTrack-0")
        compare(first.number, 1)
        compare(first.artistLine, "A, Acústico")
        mouseClick(child(page, "libraryFolder-2"), 41, 12)
        compare(page.activeRoot.id, 2)
        compare(ids(), "5")
        const unc = child(page, "libraryFolder-3")
        unc.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(page.activeRoot.id, 3)
        compare(ids(), "")
        compare(page.subfolders[0].name, "Río #1 100% +")
        mouseClick(child(page, "subfolder-0"))
        compare(ids(), "6")
        mouseClick(child(page, "removeFolder-3"))
        compare(page.activeRoot.id, 1)
        compare(page.currentSubPath, "")
        compare(ids(), "1")
        compare(page.store.played.length, 0)

        mouseClick(child(page, "includeSubfolders"))
        mouseClick(child(page, "folderFilterButton"))
        const field = child(page, "folderFilter")
        tryCompare(field, "activeFocus", true)
        field.text = "acustico"
        compare(ids(), "1")
        field.text = "DOS"
        compare(ids(), "3")
        compare(page.subfolders[0].count, 1)
        field.text = "ninguna"
        compare(ids(), "")
        verify(!findChild(page, "folderPlay").visible)
        keyClick(Qt.Key_Escape)
        compare(ids(), "1,2,3,4")
        tryCompare(child(page, "folderFilterButton"), "activeFocus", true)
    }

    function test_controls_and_jobs() {
        const page = pageAt(1001)
        const trigger = child(page, "folderOptions")
        const menu = findChild(page, "folderMenu")
        const commands = ["scan", "full", "analyze", "analyzeAll"]
        for (let i = 0; i < commands.length; ++i) {
            mouseClick(trigger)
            tryCompare(menu, "opened", true)
            waitForPolish(win)
            const item = menu.itemAt(i)
            verify(item.visible && item.enabled)
            compare(item.height, 34)
            mouseClick(item)
            tryCompare(page.store, "command", commands[i])
            tryCompare(menu, "visible", false)
        }
        page.store.scanJob = {id:"s1", state:"running", progress:0.35}
        tryVerify(() => !menu.itemAt(0).enabled && !menu.itemAt(1).enabled)
        verify(!menu.itemAt(2).enabled && !menu.itemAt(3).enabled)
        verify(!child(page, "libraryAddFolder").enabled)
        verify(!child(page, "removeFolder-1").enabled)
        compare(child(page, "folderScanJob").percent, 35)
        page.store.scanJob = null
        page.store.analysisJob = {id:"a1", state:"running", progress:0.25}
        const status = child(page, "folderMoodJob")
        compare(status.percent, 25)
        const cancel = visibleItem(i => i.text === "Cancelar", status)
        verify(cancel)
        waitForPolish(win)
        mouseClick(cancel)
        compare(page.store.command, "cancel:a1")
    }

    function test_read_failure_does_not_look_like_empty_music() {
        const page = pageAt(960)
        compare(child(page, "localFilesTitle").text, "Archivos locales")
        const root = child(page, "folderCrumb-0")
        verify(root.Accessible.description.startsWith("Carpeta añadida: "))
        compare(child(page, "includeSubfolders").text, "Incluir subcarpetas")
        page.store.tracks = []
        tryCompare(child(page, "folderEmptyTracks"), "text", "No hay canciones indexadas en esta carpeta.")
        page.store.scanJob = {id:"failed", state:"failed"}
        page.store.folderFeedback = "No se pudo leer la carpeta. Revisa los permisos e inténtalo otra vez."
        compare(child(page, "folderReadFeedback").text, page.store.folderFeedback)
        verify(!findChild(page, "folderEmptyTracks").visible)
        verify(child(page, "libraryAddFolder").enabled)
        mouseClick(child(page, "folderOptions"))
        const menu = findChild(page, "folderMenu")
        tryCompare(menu, "opened", true)
        mouseClick(menu.itemAt(0))
        tryCompare(page.store, "command", "scan")
    }

    function test_layout_data() {
        return [960,1001,1400].map(w => ({tag:String(w), width:w}))
    }
    function test_layout(data) {
        const page = pageAt(data.width)
        const first = child(page, "folderTrack-0")
        const second = child(page, "folderTrack-1")
        const at = first.mapToItem(win.contentItem, 0, 0)
        compare(child(page, "folderBrowser").width, 290)
        compare(at.x, data.width <= 1000 ? 368 : 520)
        compare(at.y, 93)
        compare(first.width, win.width - at.x - 14)
        compare(first.height, 50)
        compare(second.mapToItem(first, 0, 0).y, 50)
        mouseClick(second, 92, 15)
        compare(page.store.start, 1)
        compare(page.store.played.join(","), page.songs.map(t => t.id).join(","))
        const tracks = child(page, "folderTracks")
        const rows = []
        for (let i = 0; i < 500; ++i) rows.push({path:"D:/Fonoteca/Discos/" + i + ".wav", title:String(i), id:i+10, artists:[], albumTitle:"", albumKey:""})
        page.store.tracks = rows
        tryCompare(tracks, "count", 500)
        tracks.positionViewAtEnd()
        tryVerify(() => tracks.itemAtIndex(499) !== null)
        verify(tracks.contentItem.children.length < 50)
    }

    function test_reject_manual_path() {
        const store = win.store
        win.width = 960
        win.height = 620
        store.setLibraryTab("folders")
        tryVerify(() => itemNamed("folderManualToggle") !== null)
        const toggle = itemNamed("folderManualToggle")
        mouseClick(toggle)
        const field = itemNamed("folderPathInput")
        const submit = itemNamed("folderPathSubmit")
        tryCompare(field, "activeFocus", true)
        compare(field.Accessible.name, "Ruta de la carpeta")
        compare(submit.text, "Agregar")
        verify(!submit.enabled)
        verify(field.x + field.width < submit.x)
        const accented = shell.localFolderPath(musicFolder)
        compare(shell.localFolderPath(store.manualFolderUrl(accented)), accented)
        capture("folders-manual")
        keyClick(Qt.Key_Space)
        compare(field.text, " ")
        verify(!submit.enabled)
        const invalid = [".", "relativa", String(musicFolder), ":/Ciacco",
                         shell.localFolderPath(missingFolder),
                         shell.localFolderPath(musicFolder) + "/Primer acorde.wav"]
        if (Qt.platform.os === "windows")
            invalid.push("C:relativa", "\\directorio", "\\\\NAS\\no-probar")
        const before = store.selectedFolderPath
        const prior = store.folderError
        for (const path of invalid) {
            compare(store.folderError, prior)
            field.text = path
            verify(submit.enabled)
            mouseClick(submit)
            compare(store.folders.length, 0)
            compare(store.selectedFolderPath, before)
            verify(!store.scanning)
            compare(field.text, path)
            compare(store.folderError, prior)
            compare(itemNamed("folderPathError").text, "Escribe la ruta completa de una carpeta local que exista.")
            field.text += "x"
            compare(itemNamed("folderPathError"), null)
        }
        // Local validation cannot replace or clear an outstanding scan error.
        const scanError = "No se pudo iniciar el escaneo. Vuelve a intentarlo."
        store.folderError = scanError
        mouseClick(submit)
        verify(itemNamed("folderPathError") !== null)
        compare(store.folderFeedback, scanError)
        field.forceActiveFocus()
        keyClick(Qt.Key_Escape)
        tryCompare(toggle, "activeFocus", true)
        compare(itemNamed("folderPathInput"), null)
        compare(store.folderFeedback, scanError)
        mouseClick(toggle)
        compare(itemNamed("folderPathError"), null)
        compare(store.folderFeedback, scanError)
        mouseClick(toggle)
        store.folderError = prior
        compare(store.folders.length, 0)
    }

    function test_wav_tree() {
        const store = win.store
        win.width = 960
        win.height = 620
        store.setLibraryTab("folders")
        tryVerify(() => itemNamed("libraryAddFolder") !== null)
        compare(itemNamed("rail-folders").text, "Carpetas")
        compare(itemNamed("rail-folders").Accessible.name, "Carpetas")
        compare(itemNamed("libraryAddFolder").text, "Agregar carpeta de música")
        capture("folders-empty")
        const tree = fixture.createFolderTreeFixture()
        const path = shell.localFolderPath(tree)
        verify(path.includes("Estudio #2 100% +"))
        mouseClick(itemNamed("folderManualToggle"))
        const field = itemNamed("folderPathInput")
        tryCompare(field, "activeFocus", true)
        field.text = "  " + path + "  "
        keyClick(Qt.Key_Return)
        tryCompare(store, "selectedFolderPath", path)
        compare(store.folders.length, 1)
        compare(store.folderError, "")
        compare(itemNamed("folderPathInput"), null)
        tryCompare(store, "trackCount", 4, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        const page = itemNamed("foldersView")
        compare(page.rootPath, shell.localFolderPath(tree).replace(/\\/g, "/"))
        compare(page.crumbs[0].name, "Estudio #2 100% +")
        compare(page.subfolders.map(s => s.name).join(","), "A solas,A solas 2")
        compare(page.subfolders.map(s => s.count).join(","), "2,1")
        const byName = n => store.tracks.find(t => t.fileName === n).id
        const queue = () => store.queue.map(t => t.trackId)
        const light = byName("Luz.wav")
        const north = byName("Norte.wav")
        const south = byName("Sur.wav")
        const sea = byName("Mar.wav")
        tryVerify(() => itemNamed("folderTrack-3") !== null)
        mouseMove(win.contentItem, 2, 2)
        const nested = itemNamed("includeSubfolders")
        const play = itemNamed("folderPlay")
        const shuffle = itemNamed("folderShuffle")
        // A scan can publish the tracks before the Row has laid out its newly
        // visible buttons. Until polish, Play and Subfolders both start at x=0.
        const checkTargets = () => {
            waitForPolish(play.parent)
            verify(nested.x + nested.width <= play.x)
            verify(play.x + play.width <= shuffle.x)
            verify(shuffle.x + shuffle.width <= play.parent.width)
            verify(shuffle.mapToItem(win.contentItem, 0, 0).y >= Theme.titlebarHeight,
                   "The native window controls must not cover Shuffle")
        }
        store.setInfiniteQueue(false)
        checkTargets()
        capture("folders-tree")
        mouseClick(nested)
        compare(page.songs.length, 1)
        checkTargets()
        mouseClick(play)
        tryCompare(store, "currentId", light)
        compare(queue().join(","), String(light))

        mouseClick(itemNamed("subfolder-0"))
        compare(page.currentSubPath, "A solas")
        compare(page.songs.length, 1)
        compare(page.songs[0].id, south)
        checkTargets()
        mouseClick(nested)
        const pair = [north, south]
        compare(page.songs.map(t => t.id).join(","), pair.join(","))
        checkTargets()
        mouseClick(play)
        tryCompare(store, "currentId", north)
        compare(queue().join(","), pair.join(","))
        mouseClick(shuffle)
        compare(queue().sort().join(","), pair.slice().sort().join(","))
        verify(!queue().includes(light) && !queue().includes(sea))
        tryCompare(store, "shuffle", true)
        store.toggleShuffle()
        tryCompare(store, "shuffle", false)
        tryVerify(() => itemNamed("folderTrack-1") !== null)
        const second = itemNamed("folderTrack-1")
        second.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(store, "currentId", south)
        compare(queue().join(","), pair.join(","))
        mouseMove(win.contentItem, 2, 2)
        capture("folders-child")

        mouseClick(itemNamed("subfolder-0"))
        compare(page.currentSubPath, "A solas/En vivo")
        compare(itemNamed("folderUp").text, "Subir un nivel")
        compare(page.songs.length, 1)
        compare(page.songs[0].id, north)
        tryVerify(() => itemNamed("folderCrumb-2") !== null)
        mouseClick(itemNamed("folderCrumb-1"))
        compare(page.currentSubPath, "A solas")
        mouseClick(itemNamed("folderUp"))
        compare(page.currentSubPath, "")
        mouseClick(itemNamed("subfolder-1"))
        compare(page.songs.length, 1)
        compare(page.songs[0].id, sea)
        compare(store.libraryTab, "folders")
        mouseClick(itemNamed("folderCrumb-0"))
        compare(page.songs.length, 4)

        // Real shared picker, not the manual seam. A canceled or rejected
        // request must not navigate and a successful one selects the new root.
        const selected = store.selectedFolderPath
        cancelPicker(openPicker(itemNamed("libraryAddFolder")))
        compare(store.selectedFolderPath, selected)
        verify(!store.addFolder(missingFolder))
        compare(store.selectedFolderPath, selected)
        compare(store.folders.length, 1)
        choose(itemNamed("libraryAddFolder"), musicFolder)
        tryCompare(store, "selectedFolderPath", shell.localFolderPath(musicFolder))
        compare(store.folders.length, 2)
        compare(page.currentSubPath, "")
        compare(page.crumbs[0].name, "Música #1 100% +")
        compare(page.songs.length, 1)
        compare(page.songs[0].fileName, "Primer acorde.wav")
    }
}
