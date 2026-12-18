pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop
TestCase {
    id: test
    name: "PrecisionScroll"
    when: windowShown
    visible: true
    width: 500; height: 440
    Component {
        id: scene
        Flickable {
            id: outer
            width: 470; height: 400
            contentWidth: width
            contentHeight: 1200
            clip:true
            boundsBehavior: Flickable.StopAtBounds
            property alias wheel: flow
            WheelFlow { id:flow; view:outer; pixelsPerLine: 40 }
            Flickable {
                id: rail
                objectName: "nestedRail"
                x: 30; y: 10; width: 400; height: 110
                contentHeight: height; contentWidth: 1300
                flickableDirection: Flickable.HorizontalFlick
                boundsBehavior: Flickable.StopAtBounds
                Rectangle { width: rail.contentWidth; height: 70; color: 'grey' }
            }
        }
    }
    function gesture(item, px, py) {
        verify(fixture.precisionPacket(item, px, py, Qt.ScrollBegin))
        for (let j = 0; j < 3; ++j) {
            wait(20)
            verify(fixture.precisionPacket(item, px, py, Qt.ScrollUpdate))
        }
        wait(30)
        verify(fixture.precisionPacket(item, 0, 0, Qt.ScrollEnd))
        wait(180)
    }

    // Compare one unmodified Qt viewport with the page-wheel enhancement.
    // A zero result on both would be meaningless: the gesture must move.
    function test_pixel_packets_follow_native_axes() {
        let nativeX, nativeY
        for (const pageWheel of [false, true]) {
            const view = createTemporaryObject(scene, test)
            verify(view && waitForRendering(view))
            view.wheel.enabled = pageWheel
            const rail = findChild(view, "nestedRail")
            gesture(rail, -12, 0)
            verify(rail.contentX > 0 && rail.contentX < 120)
            compare(view.contentY, 0)
            gesture(view, 0, -11)
            verify(view.contentY > 0 && view.contentY < 120)
            compare(view.wheel.endY, 0)
            verify(!view.wheel.flight.running)
            if (!pageWheel) {
                nativeX = rail.contentX
                nativeY = view.contentY
            } else {
                fuzzyCompare(rail.contentX, nativeX, 1)
                fuzzyCompare(view.contentY, nativeY, 1)
            }
            view.visible = false
        }
    }
}
