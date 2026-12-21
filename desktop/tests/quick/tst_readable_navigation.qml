pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "ReadableNavigation"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("reducedMotion", true))
        win.requestActivate()
        tryCompare(win, "active", true)
    }
    function init() {
        win.store.go("home")
        win.width = 960
        win.height = 620
        win.contentItem.forceActiveFocus()
        waitForPolish(win)
        itemNamed("railScroll").contentY = 0
    }
    function test_sources_visible_without_scrolling_data() {
        return [960, 1150].map(w => ({tag: String(w), w}))
    }
    function test_sources_visible_without_scrolling(data) {
        win.width = data.w
        const v = itemNamed("railScroll")
        const src = itemNamed("rail-sources")
        tryCompare(itemNamed("collectionRail"), "width", data.w <= 1000 ? 64 : 216)
        waitForPolish(win)
        const rail = itemNamed("collectionRail")
        const y = src.mapToItem(rail, 0, 0).y
        verify(y >= 0 && y + src.height <= rail.height, "Plugins must be on screen before a wheel or hover")
        compare(src.text, "Plugins")
        compare(src.Accessible.name, "Plugins")
        mouseClick(src)
        tryCompare(win.store, "section", "sources")
        tryVerify(() => itemNamed("sourcesTitle")?.text === "Plugins")
        compare(v.contentY, 0)
    }

    function test_compact_routes_named_and_clickable() {
        const rail = itemNamed("collectionRail")
        tryCompare(rail, "width", 64)
        const v = itemNamed("railScroll")
        // Scrollable collection keeps Carpetas reachable above the pinned footer.
        const folders = itemNamed("rail-folders")
        rail.reveal(folders)
        verify(folders.mapToItem(v, 0, 0).y + folders.height <= v.height + 1)
        const search = itemNamed("compactSearchTitle")
        verify(search && search.visible && !search.truncated)
        const routes = ["home", "albums", "artists", "songs", "playlists", "favorites", "genres",
                        "folders", "sources", "settings"]
        for (const route of routes) {
            const entry = itemNamed("rail-" + route)
            rail.reveal(entry)
            const label = findChild(entry, "railNavTitle")
            verify(label.visible && !label.truncated, route + " should be readable without hover")
            verify(label.contentWidth <= label.width + 1 && label.width > 45, route)
            const left = label.mapToItem(entry, 0, 0)
            verify(left.x >= 0 && left.y >= 20 && left.y + label.height <= entry.height, route)
        }
        v.contentY = v.originY
        mouseClick(findChild(itemNamed("rail-sources"), "railNavTitle"))
        tryCompare(win.store, "section", "sources")
        compare(v.contentY, 0)
        capture("navegacion-compacta-fuentes")
    }
}
