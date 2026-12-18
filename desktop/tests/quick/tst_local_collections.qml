pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "LocalCollectionRoutes"
    readonly property var app: win.store

    function test_untagged_song_can_be_found_and_favorited() {
        verify(app.isReady, app.bootError)
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        app.finishOnboarding()
        verify(app.setSetting("reducedMotion", true))
        verify(app.addFolder(musicFolder))
        tryCompare(app, "trackCount", 1, 10000)
        compare(app.genres.length, 0)
        const song = app.tracks[0]
        app.go("genres")
        tryVerify(() => !!itemNamed("genreShowSongs"))
        const explanation = itemNamed("genreEmptyExplanation")
        verify(explanation.text.includes("no tienen una etiqueta de género"))
        const action = itemNamed("genreShowSongs")
        waitForRendering(action, 500)
        verify(!explanation.truncated)
        capture("generos-musica-sin-etiquetas")
        mouseClick(action)
        tryCompare(app, "libraryTab", "songs")
        tryVerify(() => !!itemNamed("songLove"))
        const love = itemNamed("songLove")
        love.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => app.favoriteTracks.some(favorite => favorite.id === song.id))
        app.setLibraryTab("favorites")
        const row = "libraryTrack-0"
        tryVerify(() => itemNamed(row)?.track?.id === song.id)
        itemNamed(row).forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(app, "currentId", song.id)
        app.go("home")
        app.setLibraryTab("favorites")
        tryVerify(() => itemNamed(row)?.track?.id === song.id)
    }
}
