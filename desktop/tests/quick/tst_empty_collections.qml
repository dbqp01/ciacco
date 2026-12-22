pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "EmptyCollectionRoutes"
    readonly property var app: win.store

    function openCollection(page) {
        if (page === "artists") app.go(page)
        else app.setLibraryTab(page)
    }

    function test_catalogue_can_be_used_without_a_folder() {
        verify(app.isReady, app.bootError)
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        app.finishOnboarding()
        verify(app.setSetting("reducedMotion", true))
        const discovery = "collectionDiscoverMusic"
        const pages = ["albums", "artists", "songs", "favorites"]
        compare(app.trackCount, 0)
        for (const page of pages) {
            openCollection(page)
            waitForPolish(win)
            verify(!itemNamed(discovery), page + " should not offer a missing catalogue")
            if (page === "artists") {
                const block = itemNamed("artistCollectionEmpty")
                const title = withText("Todavía no hay artistas")
                verify(!!block && !!title, "Artists empty state shows its title")
                verify(block.height >= 200)
                const center = title.mapToItem(win.contentItem, title.width / 2, 0).x
                const expected = block.mapToItem(win.contentItem, block.width / 2, 0).x
                verify(Math.abs(center - expected) <= 2, "Artists empty state is centered")
                verify(!!itemNamed("artistAddFolder"))
            }
        }

        const path = fixture.createSearchPeerFixture()
        if (!path) skip("Requires the isolated search-only fixture")
        verify(app.installPluginPath(path))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(app.setPluginEnabled("fixture-rio-search", true))
        tryCompare(app, "canFindStreamableMusic", true)

        for (const page of pages) {
            openCollection(page)
            tryVerify(() => !!itemNamed(discovery), 2500, page + " lacks a music search action")
            const action = itemNamed(discovery)
            compare(action.text, "Buscar música")
            waitForRendering(action, 500)
            const p = action.mapToItem(win.contentItem, 0, 0)
            verify(p.x >= 0 && p.y >= 0 && p.x + action.width <= win.width
                   && p.y + action.height < win.height - Theme.footerHeight, page)
            if (page === "albums") verify(!!itemNamed("albumAddFolder"))
            if (page === "songs") verify(!!itemNamed("songAddFolder"))
            if (page === "artists") capture("artistas-sin-archivos")
            mouseClick(action)
            tryCompare(app, "searchOpen", true)
            tryVerify(() => itemNamed("railSearchField")?.activeFocus)
            compare(app.searchQuery, "")
            compare(app.catalogQuery, "")
            keyClick(Qt.Key_Escape)
            tryCompare(app, "searchOpen", false)
            if (page === "artists") compare(app.section, page)
            else compare(app.libraryTab, page)
            compare(app.trackCount, 0)
        }
        openCollection("folders")
        tryVerify(() => !!itemNamed("libraryAddFolder"))
        verify(!itemNamed(discovery))
    }
}
