pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "OnboardingAccess"
    readonly property var app: win.store

    function init() {
        verify(app.isReady, app.bootError)
        if (app.onboardingOpen) app.finishOnboarding()
        app.go("home")
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        tryVerify(() => !!itemNamed("homeSearch"))
        itemNamed("homeSearch").forceActiveFocus(Qt.TabFocusReason)
        tryCompare(win, "activeFocusItem", itemNamed("homeSearch"))
        app.replayOnboarding()
        Theme.motion = false
        tryVerify(() => !!itemNamed("onboardingNext"))
        tryCompare(win, "activeFocusItem", itemNamed("onboardingNext"))
    }

    function cleanup() {
        if (app.onboardingOpen) app.finishOnboarding()
        wait(30)
    }

    function inside(item, container) {
        for (let p = item; p; p = p.parent)
            if (p === container) return true
        return false
    }

    function test_tab_order_and_return() {
        const next = itemNamed("onboardingNext")
        const tour = itemNamed("onboardingView")
        const scroll = itemNamed("onboardingScroll")
        for (let step = 0; step <= tour.lastStep; ++step) {
            if (step > 0) mouseClick(next)
            tryCompare(tour, "step", step)
            waitForPolish(tour)
            const order = []
            for (let n = 0; n < 50; ++n) {
                keyClick(Qt.Key_Tab)
                const focus = win.activeFocusItem
                verify(inside(focus, tour), "Tab escaped on step " + step)
                verify(focus.enabled && focus.visible)
                if (focus === next) break
                verify(!order.includes(focus), "Tab got stuck on step " + step)
                order.push(focus)
                if (inside(focus, scroll)) {
                    const y = focus.mapToItem(scroll, 0, 0).y
                    verify(y >= -1 && y + focus.height <= scroll.height + 1, "Control outside viewport")
                }
            }
            compare(win.activeFocusItem, next)
            verify(order.length > 0)
            if (step < tour.lastStep) compare(order[0], itemNamed("onboardingSkip"))
            if (step === 1) verify(order.includes(itemNamed("onboardingAccent-#6260e3")))
            for (let i = order.length - 1; i >= 0; --i) {
                keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
                compare(win.activeFocusItem, order[i])
            }
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            compare(win.activeFocusItem, next)
        }
        app.finishOnboarding()
        tryCompare(win, "activeFocusItem", itemNamed("homeSearch"))
    }

    function test_optional_icon_choice() {
        const tour = itemNamed("onboardingView")
        keyClick(Qt.Key_Return)
        tryCompare(tour, "step", 1)
        const picker = itemNamed("onboardingIcons")
        verify(!!picker)
        waitForPolish(picker)
        const line = findChild(picker, "iconFamily-line")
        const duo = findChild(picker, "iconFamily-duo")
        line.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Right)
        compare(tour.step, 1)
        compare(shell.iconFamily, "solid")
        compare(Theme.iconFamily, "solid")
        mouseClick(duo)
        compare(shell.iconFamily, "duo")
        verify(tour.summaryRows[0].value.includes("Dúo"))
        keyClick(Qt.Key_Home)
        compare(shell.iconFamily, "line")
        compare(tour.step, 1)
    }

    function test_keyboard_skip_and_picker_priority() {
        const tour = itemNamed("onboardingView")
        keyClick(Qt.Key_Return)
        tryCompare(tour, "step", 1)
        keyClick(Qt.Key_Right)
        tryCompare(tour, "step", 2)
        waitForPolish(tour)
        keyClick(Qt.Key_Tab)
        keyClick(Qt.Key_Tab)
        compare(win.activeFocusItem, itemNamed("onboardingAddFolder"))
        const picker = findChild(win, "musicFolderDialog")
        picker.popupType = Popup.Item
        picker.currentFolder = musicFolder
        keyClick(Qt.Key_Return)
        tryCompare(picker, "visible", true)
        keyClick(Qt.Key_Tab)
        verify(picker.visible)
        verify(!inside(win.activeFocusItem, tour))
        keyClick(Qt.Key_Escape)
        tryCompare(picker, "visible", false)
        compare(tour.step, 2)
        itemNamed("onboardingNext").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Tab)
        compare(win.activeFocusItem, itemNamed("onboardingSkip"))
        keyClick(Qt.Key_Space)
        tryCompare(app, "onboardingOpen", false)
    }

    function test_mouse_opens_picker() {
        const tour = itemNamed("onboardingView")
        const next = itemNamed("onboardingNext")
        mouseClick(next)
        tryCompare(tour, "step", 1)
        mouseClick(next)
        tryCompare(tour, "step", 2)
        const add = itemNamed("onboardingAddFolder")
        const scroll = itemNamed("onboardingScroll")
        tryVerify(() => {
            const y = add.mapToItem(scroll, 0, 0).y
            return add.visible && add.enabled && y > 0 && y + add.height <= scroll.height
        })
        waitForPolish(add.parent.parent)
        waitForRendering(add, 250)
        const picker = openPicker(add)
        cancelPicker(picker)
        compare(tour.step, 2)
    }

    function test_readable_engines() {
        const tour = itemNamed("onboardingView")
        for (let i = 0; i < 4; ++i) mouseClick(itemNamed("onboardingNext"))
        tryCompare(tour, "step", 4)
        waitForPolish(tour)
        const scroll = itemNamed("onboardingScroll")
        const first = itemNamed("onboardingEngine-lite")
        for (const id of ["lite", "basic", "medium", "auto"]) {
            const tile = itemNamed("onboardingEngine-" + id)
            compare(tile.height, first.height)
            for (const suffix of ["-copy", "-specs"]) {
                const text = itemNamed(tile.objectName + suffix)
                verify(!text.truncated, id + suffix)
                verify(text.paintedWidth <= text.width + 1, id + suffix)
                verify(text.mapToItem(tile, 0, text.height).y <= tile.height, id + suffix)
            }
            verify(tile.mapToItem(scroll, 0, tile.height).y <= scroll.height + 1, id)
            if (id === "medium") verify(tile.Accessible.description.includes("NVIDIA 5 GB"))
        }
    }
}
