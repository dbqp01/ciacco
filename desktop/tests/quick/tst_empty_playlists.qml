pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "EmptyPlaylistRoutes"
    readonly property var app: win.store

    function test_create_then_add_music_without_getting_stuck() {
        verify(app.isReady, app.bootError)
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        app.finishOnboarding()
        verify(app.setSetting("reducedMotion", true))
        app.setLibraryTab("playlists")
        tryVerify(() => !!itemNamed("playlistEmptyAction"))
        compare(itemNamed("playlistEmptyAction").text, "Crear lista")
        waitForRendering(itemNamed("playlistEmptyAction"), 500)
        const initial = itemNamed("playlistEmptyAction")
        const p = initial.mapToItem(win.contentItem, 0, 0)
        verify(p.x >= 0 && p.y >= 0 && p.x + initial.width <= win.width
            && p.y + initial.height < win.height - Theme.footerHeight)
        capture("listas-sin-crear")
        mouseClick(initial)
        const input = itemNamed("playlistCreateName")
        tryCompare(input, "activeFocus", true)
        input.text = "Escucha tranquila"
        keyClick(Qt.Key_Return)
        tryVerify(() => app.customPlaylists.length === 1)
        const id = app.customPlaylists[0].id
        tryCompare(app, "selectedPlaylistPath", id)
        tryVerify(() => itemNamed("playlistEmptyAction")?.text === "Añadir carpeta de música")
        verify(!itemNamed("playlistPickerToggle"))
        const picker = openPicker(itemNamed("playlistEmptyAction"))
        cancelPicker(picker)
        compare(app.selectedPlaylistPath, id)
        compare(app.trackCount, 0)
        capture("lista-sin-canciones-locales")
        choose(itemNamed("playlistEmptyAction"), musicFolder)
        tryCompare(app, "trackCount", 1, 10000)
        tryVerify(() => itemNamed("playlistEmptyAction")?.text === "Agregar canciones")
        waitForRendering(itemNamed("playlistEmptyAction"), 500)
        mouseClick(itemNamed("playlistEmptyAction"))
        tryVerify(() => !!itemNamed("playlistAdd-0"))
        mouseClick(itemNamed("playlistAdd-0"))
        tryVerify(() => app.customPlaylists[0].trackPaths.length === 1)
        const paths = app.customPlaylists[0].trackPaths.slice()
        app.go("home")
        app.setLibraryTab("playlists")
        tryVerify(() => !!itemNamed("playlistEntry-0"))
        mouseClick(itemNamed("playlistEntry-0"))
        tryCompare(app, "selectedPlaylistPath", id)
        tryVerify(() => !!itemNamed("playlistTrack-0"))
        compare(app.customPlaylists[0].trackPaths, paths)
    }
}
