pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    name: "DesktopWorkArea"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("reducedMotion", true))
    }

    function test_restore_small_saved_window_near_bottom_right() {
        const area = shell.mainScreen.availableGeometry
        shell.saveBounds("main", area.x + area.width - 300, area.y + area.height - 250, 300, 250)
        shell.attachWindow(win)
        tryVerify(() => win.width >= win.minimumWidth && win.height >= win.minimumHeight
            && win.x >= area.x && win.y >= area.y && win.x + win.width <= area.x + area.width
            && win.y + win.height <= area.y + area.height,
            2000, "Grow a saved window to the minimum before clamping its origin")
    }

    function test_window_repositions_without_resizing_when_taskbar_takes_space() {
        win.workArea = Qt.rect(0, 0, 1920, 1020)
        win.width = 960
        win.height = 620
        win.x = 80
        win.y = 400
        tryCompare(win, "y", 400)
        waitForPolish(win)
        // Same monitor; its bottom 100 logical pixels have become unavailable.
        win.workArea = Qt.rect(0, 0, 1920, 920)
        tryCompare(win, "y", 300, 2000)
        compare(win.x, 80)
        compare(win.width, 960)
        compare(win.height, 620)
    }

    function test_shell_fits_available_work_area_data() {
        // Model QScreen's availableGeometry (logical pixels), not its full
        // physical screen: the 60 physical pixels reserved by the taskbar count.
        return [
            {tag:"100", w:1920, h:1020}, {tag:"125", w:1536, h:816},
            {tag:"150", w:1280, h:680}, {tag:"200", w:960, h:510},
            {tag:"200-narrow", w:958, h:510}
        ]
    }

    function test_shell_fits_available_work_area(data) {
        win.workArea = Qt.rect(0, 0, 2560, 1440)
        win.width = 2048
        win.height = 1152
        win.workArea = Qt.rect(0, 0, data.w, data.h)
        tryVerify(() => win.width <= data.w && win.height <= data.h, 2000,
                  "A normal window must fit automatically after the work area shrinks")
        verify(win.minimumWidth < data.w && win.minimumHeight < data.h,
               "There must be distinct expanded and compact sizes even at 200 %")
        for (const compact of [false, true]) {
            const w = compact ? win.minimumWidth : data.w
            const h = compact ? win.minimumHeight : data.h
            win.width = w
            win.height = h
            tryCompare(win, "width", w)
            tryCompare(win, "height", h)
            // The QWindow properties change before the native resize reaches
            // QQuickWindow's scene. Don't sample the previous scene's bounds.
            tryCompare(win.contentItem, "width", w)
            tryCompare(win.contentItem, "height", h)
            waitForPolish(win)
            function bounds(name) {
                const item = itemNamed(name)
                verify(!!item && item.width > 0 && item.height > 0, name + " must have a visible extent")
                const rect = item.mapToItem(win.contentItem, 0, 0, item.width, item.height)
                verify(rect.x >= -1 && rect.y >= -1 && rect.x + rect.width <= w + 1
                    && rect.y + rect.height <= h + 1, name + " outside " + w + "×" + h + ": " + rect)
                return rect
            }
            const rail = bounds("collectionRail")
            const stage = bounds("collectionStage")
            const footer = bounds("shellFooter")
            bounds("windowClose")
            bounds("dock-play")
            bounds("railFixedFooter")
            verify(stage.x >= rail.x + rail.width - 1, "The collection must not overlap its rail")
            verify(stage.y + stage.height <= footer.y + 1, "The dock must not cover the page")
            fuzzyCompare(footer.y + footer.height, h, 1)
        }
    }
}
