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
        const y = src.mapToItem(v, 0, 0).y
        verify(y >= 0 && y + src.height <= v.height, "Fuentes must be on screen before a wheel or hover")
        mouseClick(src)
        tryCompare(win.store, "section", "sources")
        compare(v.contentY, 0)
    }
}
