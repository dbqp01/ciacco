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
    TestCase {
        name: "PlaybackPosition"
        when: windowShown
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
        }
        function test_pointer() {
            mouseClick(seek, 50, 16)
            compare(seek.value, 0.25)
            seek.enabled = false
            mouseClick(seek, 150, 16)
            compare(seek.value, 0.25)
            seek.enabled = true
        }
    }
}
