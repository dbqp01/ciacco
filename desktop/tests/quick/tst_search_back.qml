pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "SearchDetailBack"
    readonly property var app: win.store

    function initTestCase() {
        verify(app.isReady, app.bootError)
        win.requestActivate()
        tryCompare(win, "active", true)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        const folder = fixture.createHighlightsFixture()
        verify(!!folder && app.addFolder(folder))
        tryVerify(() => app.albums.some(album => album.title === "Par de estudio"))
        const plugin = fixture.createHomePluginFixture(true)
        verify(!!plugin && app.installPluginPath(plugin))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(app.setPluginEnabled("fixture-home", true))
        tryCompare(app, "canFindStreamableMusic", true)
    }

    function test_return_to_private_library_search_data() {
        return [
            {tag: "album-compact", width: 960, height: 620, query: "Par de estudio", kind: "album", route: "library"},
            {tag: "artist-wide", width: 1400, height: 850, query: "Darsena", kind: "artist", route: "artists"},
        ]
    }

    function test_return_to_private_library_search(data) {
        win.width = data.width
        win.height = data.height
        app.go("highlights")
        win.focusSearch()
        tryVerify(() => !!itemNamed("searchLibraryScope"))
        mouseClick(itemNamed("searchLibraryScope"))
        tryCompare(app, "searchLocalOnly", true)
        app.searchQuery = data.query
        const name = "localSearchResult-" + data.kind + "-0"
        tryVerify(() => !!itemNamed(name))
        const hit = itemNamed(name)
        const view = itemNamed("searchResultsScroll")
        waitForPolish(view)
        waitForRendering(hit, 500)
        const offset = hit.mapToItem(view.contentItem, 0, 0).y
        const previousY = Math.max(0, Math.min(offset - 12, view.contentHeight - view.height))
        view.contentY = previousY
        tryCompare(view, "contentY", previousY)
        mouseClick(hit, hit.width / 2, Math.min(hit.height / 2, 44))
        tryCompare(app, "searchOpen", false)
        tryCompare(app, "section", data.route)
        tryVerify(() => !!itemNamed("windowCornerBack"))
        compare(itemNamed("windowCornerBack").text, "Volver a resultados")
        mouseClick(itemNamed("windowCornerBack"))
        tryCompare(app, "searchOpen", true)
        compare(app.searchQuery, data.query)
        compare(app.searchLocalOnly, true)
        tryVerify(() => !!itemNamed(name))
        tryCompare(itemNamed("searchResultsScroll"), "contentY", previousY)
        wait(350) // The restored private query must stay private past debounce.
        compare(Object.keys(app.catalogSearchRecords).length, 0)
        keyClick(Qt.Key_Escape)
        tryCompare(app, "section", "highlights")
    }
}
