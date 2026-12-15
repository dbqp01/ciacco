import QtQuick
import QtQuick.Window
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "WindowChrome"

    QtObject {
        id: actions
        property string last: ""
        function minimize() { last = "minimize" }
        function toggleMaximize() {
            last = win.maximized ? "restore" : "maximize";
            if (win.maximized) win.showNormal();
            else win.showMaximized();
        }
        function quit() { last = "close" }
    }

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        tryCompare(win.store, "onboardingOpen", false)
        verify(win.store.setSetting("downloadArtistInformation", false))
        verify(win.store.setSetting("downloadLyricsOnline", false))
        verify(win.store.setSetting("reducedMotion", true))
        win.captionController = actions
    }

    function init() {
        if (win.maximized) win.showNormal()
        win.store.closeOverlays()
        win.width = 960
        win.height = 620
        win.requestActivate()
        actions.last = ""
    }

    function test_collection_reaches_top_edge() {
        for (const size of [[960, 620], [1280, 800]]) {
            win.width = size[0]
            win.height = size[1]
            win.store.go("artists")
            tryVerify(() => itemNamed("artistsView") !== null)
            const chrome = itemNamed("windowChrome")
            const viewport = itemNamed("collectionViewport")
            verify(chrome !== null && viewport !== null)
            compare(viewport.y, 0)
            compare(chrome.height, 25)
            // The chrome contains a drag target and a caption row, no painted
            // rectangle or text replacing the collection up top.
            compare(chrome.children.length, 2)
            verify(!chrome.children.some(item => item.text === "Artistas"))
            win.store.setLibraryTab("songs")
            tryCompare(win.store, "section", "library")
            tryCompare(viewport, "y", 0)
            if (captureDir.length > 0)
                capture("chrome-library-" + size[0])
            win.store.go("artists")
            tryVerify(() => itemNamed("artistsView") !== null)
            if (captureDir.length > 0)
                capture("chrome-artists-" + size[0])
        }
    }

    function test_drag_control_targets_and_maximize_restore() {
        const drag = itemNamed("windowDragStrip")
        const minimize = itemNamed("windowMinimize")
        const maximize = itemNamed("windowMaximize")
        const close = itemNamed("windowClose")
        verify(drag && minimize && maximize && close)
        const point = item => item.mapToItem(win.contentItem, 0, 0)
        compare(drag.height, 20)
        compare(point(drag).x + drag.width, point(minimize).x)
        compare(point(minimize).x + minimize.width, point(maximize).x)
        compare(point(maximize).x + maximize.width, point(close).x)
        tryVerify(() => point(close).x + close.width === win.width - 2)
        compare(point(close).y, 1)
        verify(minimize.text.length && maximize.text.length && close.text.length)

        mouseClick(drag, drag.width / 2, 8)
        compare(actions.last, "")
        mouseClick(minimize)
        compare(actions.last, "minimize")
        mouseClick(maximize)
        compare(actions.last, "maximize")
        tryCompare(win, "maximized", true)
        compare(maximize.glyph, "restore")
        win.requestActivate()
        mouseClick(maximize)
        compare(actions.last, "restore")
        tryCompare(win, "maximized", false)
        compare(maximize.glyph, "maximize")

        win.requestActivate()
        close.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(win, "activeFocusItem", close)
        keyClick(Qt.Key_Return)
        compare(actions.last, "close")
    }

    function test_clear_search_is_below_chrome() {
        win.focusSearch()
        win.store.searchQuery = "Ciacco QA"
        const clear = () => itemNamed("clearSearchQuery")
        tryVerify(() => clear() !== null)
        verify(clear().mapToItem(win.contentItem, 0, 0).y >= 25)
        mouseClick(clear())
        compare(win.store.searchQuery, "")
        win.closeSearchAndRestoreFocus()
    }
}
