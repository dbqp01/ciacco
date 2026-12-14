pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: test
    name: "ToggleContract"
    visible: true
    width: 320; height: 180
    when: windowShown

    Component {
        id: sample
        ToggleSwitch {
            x: 40; y: 24
            width: implicitWidth; height: implicitHeight
            property bool actual: false
            property bool accept: true
            property int changes: 0
            checked: actual
            label: "Modo ambiente"
            onToggled: value => {
                changes++
                if (accept) actual = value
            }
        }
    }

    Component { id: standalone; ToggleSwitch { } }

    function test_unbound_switch() {
        const control = createTemporaryObject(standalone, test)
        compare(control.checked, false)
        control.activate()
        compare(control.checked, true)
        control.activate()
        compare(control.checked, false)
    }

    function test_rejection_never_claims_success() {
        const control = createTemporaryObject(sample, test, { accept: false })
        verify(waitForRendering(control))
        compare(control.Accessible.role, Accessible.CheckBox)
        mouseClick(control)
        compare(control.changes, 1)
        compare(control.actual, false)
        compare(control.checked, false)
        compare(control.Accessible.checked, false)
    }

    function test_external_change_after_activation() {
        const control = createTemporaryObject(sample, test)
        verify(waitForRendering(control))
        control.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(control.changes, 1)
        compare(control.actual, true)
        compare(control.checked, true)
        control.actual = false
        compare(control.checked, false)
        compare(control.Accessible.checked, false)
        compare(control.changes, 1)
        control.enabled = false
        control.activate()
        compare(control.changes, 1)
    }
}
