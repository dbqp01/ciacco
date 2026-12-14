import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 240
    height: 60
    SeekBar {
        id: seek
        width: 200
        height: 32
        onSeeked: fraction => value = fraction
    }
    SignalSpy { id: seekSpy; target: seek; signalName: "seeked" }

    TestCase {
        name: "PlaybackPosition"
        when: windowShown

        function init() {
            seek.enabled = true
            seek.continuous = false
            seek.stepFraction = 0.02
            seek.interactionKey = "first track"
            seek.value = 0
            seekSpy.clear()
        }

        function test_keyboard() {
            seek.forceActiveFocus()
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_Right)
            compare(seek.value, 1)
            keyClick(Qt.Key_Home)
            keyClick(Qt.Key_Left)
            compare(seek.value, 0)
            keyClick(Qt.Key_Right)
            compare(seek.value, 0.02)
            seek.stepFraction = 0.1
            keyClick(Qt.Key_Up)
            fuzzyCompare(seek.value, 0.12, 0.00001)
        }

        function test_pointer() {
            mouseClick(seek, 100, 16)
            compare(seek.value, 0.5)
            compare(seekSpy.count, 1)
            seek.enabled = false
            mouseClick(seek, 150, 16)
            compare(seek.value, 0.5)
            compare(seekSpy.count, 1)
        }

        function test_preview_commits_once_on_release() {
            mousePress(seek, 50, 16)
            verify(seek.dragging)
            verify(seek.displayFraction > 0)
            compare(seek.value, 0)
            compare(seekSpy.count, 0)
            mouseMove(seek, 100, 16, -1, Qt.LeftButton)
            compare(seek.displayFraction, 0.5)
            compare(seek.value, 0)
            compare(seekSpy.count, 0)
            mouseRelease(seek, 100, 16)
            verify(!seek.dragging)
            compare(seek.value, 0.5)
            compare(seekSpy.count, 1)
        }

        function test_track_change_cancels_stale_seek() {
            mousePress(seek, 50, 16)
            verify(seek.dragging)
            seek.interactionKey = "different track"
            seek.value = 0.1
            verify(!seek.dragging)
            mouseMove(seek, 150, 16, -1, Qt.LeftButton)
            mouseRelease(seek, 150, 16)
            compare(seek.value, 0.1)
            compare(seekSpy.count, 0)
        }

        function test_continuous_volume_without_duplicate_release() {
            seek.continuous = true
            mousePress(seek, 50, 16)
            verify(seek.value > 0)
            compare(seekSpy.count, 1)
            mouseMove(seek, 100, 16, -1, Qt.LeftButton)
            compare(seek.value, 0.5)
            compare(seekSpy.count, 2)
            mouseRelease(seek, 100, 16)
            compare(seek.value, 0.5)
            compare(seekSpy.count, 2)
        }
    }
}
