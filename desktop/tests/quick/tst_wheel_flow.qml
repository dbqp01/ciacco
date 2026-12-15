pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

TestCase {
    id: test
    name: "WheelFlow"
    when: windowShown
    visible: true
    width: 480; height: 390

    property bool oldMotion
    function init() {
        oldMotion = Theme.motion
        Theme.motion = true
    }
    function cleanup() { Theme.motion = oldMotion }

    Component {
        id: scene
        ListView {
            id: list
            width: 450; height: 360
            model: 180
            header: Item { width: list.width; height: 72 }
            bottomMargin: 18
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            WheelFlow { id: flow; view: list }
            property alias wheel: flow
            ScrollBar.vertical: ScrollBar {}
            delegate: Item {
                required property int index
                width: list.width
                height: index % 4 ? 56 : 38
                activeFocusOnTab: true
                Text { text: "Faro " + parent.index }
            }
        }
    }

    function makeList() {
        const list = createTemporaryObject(scene, test)
        verify(list && waitForRendering(list))
        list.positionViewAtBeginning()
        waitForPolish(list)
        return list
    }
    function notch(list) {
        const lines = Application.styleHints.wheelScrollLines
        if (lines <= 0) skip("System wheel scrolling disabled")
        return Math.min(lines * 24, list.height)
    }
    function turn(list, delta) {
        mouseWheel(list, 120, 140, 0, delta, Qt.NoButton, Qt.NoModifier, 0)
    }

    function test_burst_preserves_distance() {
        const list = makeList()
        const from = list.contentY
        const step = notch(list)
        for (let j = 0; j < 6; ++j) {
            turn(list, -120)
            wait(32)
        }
        tryVerify(() => !list.wheel.flight.running)
        fuzzyCompare(list.contentY, from + 6 * step, 1)
        turn(list, 240)
        tryVerify(() => !list.wheel.flight.running)
        fuzzyCompare(list.contentY, from + 4 * step, 1)
    }

    function test_wheel_faster_than_frames() {
        const list = makeList()
        const y = list.contentY
        const step = notch(list)
        for (let j = 0; j < 12; ++j) {
            turn(list, -120)
            wait(9)
        }
        verify(list.contentY > y + step, "Don't defer the whole burst until release")
        tryVerify(() => !list.wheel.flight.running)
        fuzzyCompare(list.contentY, y + 12 * step, 1)
    }

    function test_reverse_and_external_handoff() {
        const list = makeList()
        if (!list.wheel.animate) skip("Reduced motion")
        const top = list.contentY
        const step = notch(list)
        turn(list, -480)
        tryVerify(() => list.contentY > top + step)
        const here = list.contentY
        turn(list, 120)
        tryVerify(() => !list.wheel.flight.running)
        fuzzyCompare(list.contentY, here - step, 1)
        turn(list, -120)
        verify(list.wheel.flight.running)
        list.positionViewAtIndex(67, ListView.Center)
        waitForPolish(list)
        verify(!list.wheel.flight.running)
        const landed = list.contentY
        wait(240)
        fuzzyCompare(list.contentY, landed, 1)
        verify(list.itemAtIndex(67))
    }

    function test_focus_before_the_first_scroll_frame() {
        const list = makeList()
        if (!list.wheel.animate) skip("Reduced motion")
        list.itemAtIndex(0).forceActiveFocus(Qt.TabFocusReason)
        const next = list.itemAtIndex(1)
        const y = list.contentY
        turn(list, -480)
        verify(list.wheel.flight.running)
        next.forceActiveFocus(Qt.TabFocusReason)
        verify(next.activeFocus)
        verify(!list.wheel.flight.running)
        wait(180)
        fuzzyCompare(list.contentY, y, 1)
    }

    function test_motion_off_edges() {
        Theme.motion = false
        const list = makeList()
        const top = list.contentY
        const step = notch(list)
        turn(list, -120)
        verify(!list.wheel.flight.running)
        fuzzyCompare(list.contentY, top + step, 1)
        turn(list, 360)
        fuzzyCompare(list.contentY, top, 1)
        list.positionViewAtEnd()
        waitForPolish(list)
        const end = list.contentY
        turn(list, 120)
        fuzzyCompare(list.contentY, end - step, 1)
        turn(list, -240)
        fuzzyCompare(list.contentY, end + list.bottomMargin, 1)
        verify(list.atYEnd)
    }

    function test_precision_not_captured() {
        const list = makeList()
        const y = list.contentY
        for (let i = 0; i < 4; ++i) { turn(list, -30); wait(40) }
        verify(!list.wheel.flight.running)
        compare(list.wheel.endY, 0)
        tryVerify(() => list.contentY > y, 600)
        wait(350)
        const here = list.contentY
        turn(list, -120)
        tryVerify(() => !list.wheel.flight.running)
        fuzzyCompare(list.contentY, here + notch(list), 1)
    }

    function test_thumb_takes_over_before_position_changes() {
        const list = makeList()
        if (!list.wheel.animate) skip("Reduced motion")
        const bar = list.wheel.scrollBar
        turn(list, -480)
        verify(list.wheel.flight.running)
        verify(bar.active)
        const y = Math.max(2, Math.round(bar.visualPosition * bar.height + bar.visualSize * bar.height / 2))
        mousePress(bar, bar.width / 2, y, Qt.LeftButton)
        tryCompare(bar, "pressed", true)
        verify(!list.wheel.flight.running)
        mouseMove(bar, bar.width / 2, Math.round(bar.height * 0.64), 20)
        mouseRelease(bar, bar.width / 2, Math.round(bar.height * 0.64), Qt.LeftButton)
        const thumbY = list.contentY
        verify(thumbY > 1000, "drag still scrolls the list")
        wait(220)
        fuzzyCompare(list.contentY, thumbY, 1)
    }

    function test_open_menu_gets_the_wheel_not_the_underlying_page() {
        const list = makeList()
        const popup = createTemporaryObject(popupFixture, list)
        verify(popup)
        popup.open()
        tryCompare(popup, "opened", true)
        const at = list.contentY
        mouseWheel(popup.inner, 95, 105, 0, -120, Qt.NoButton, Qt.NoModifier, 0)
        tryVerify(() => popup.inner.contentY > 0)
        wait(190)
        fuzzyCompare(list.contentY, at, 1)
        verify(!list.wheel.flight.running)
        popup.close()
    }

    Component {
        id: popupFixture
        Popup {
            x: 28; y: 22; width: 325; height: 249
            padding: 5
            popupType: Popup.Item
            focus: true
            property alias inner: menuRows
            contentItem: Flickable {
                id: menuRows
                contentHeight: 880
                contentWidth: width
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Rectangle { width: menuRows.width; height: menuRows.contentHeight; color: "#373145" }
            }
        }
    }

    function test_hidden_page_stops() {
        const list = makeList()
        if (!list.wheel.animate) skip("Reduced motion")
        turn(list, -120)
        verify(list.wheel.flight.running)
        list.visible = false
        verify(!list.wheel.flight.running)
        const y = list.contentY
        wait(190)
        fuzzyCompare(list.contentY, y, 1)
    }

    Component {
        id: nested
        Flickable {
            id: outer
            width: 450; height: 360; contentHeight: 1600
            boundsBehavior: Flickable.StopAtBounds
            WheelFlow { view: outer }
            Flickable {
                objectName: "nestedResults"
                width: 330; height: 240; contentHeight: 820
                boundsBehavior: Flickable.StopAtBounds
            }
        }
    }
    function test_nested_results_first() {
        const view = createTemporaryObject(nested, test)
        verify(view && waitForRendering(view))
        const results = findChild(view, "nestedResults")
        verify(results)
        turn(results, -120)
        tryVerify(() => results.contentY > 0)
        wait(200)
        compare(view.contentY, 0)
    }
}
