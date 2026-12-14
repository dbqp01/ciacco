import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 320
    height: 180

    ActionButton {
        id: action
        x: 10; y: 10
        text: "Guardar"
    }
    IconButton {
        id: iconButton
        x: 120; y: 10
        icon: "play"
        tooltip: "Reproducir"
    }
    ToggleSwitch {
        id: toggle
        x: 10; y: 70
        width: implicitWidth
        height: implicitHeight
        label: "Normalización"
    }
    SeekBar {
        id: seek
        x: 10; y: 120
        width: 240
        height: 28
        onSeeked: fraction => value = fraction
    }

    SignalSpy { id: actionSpy; target: action; signalName: "clicked" }
    SignalSpy { id: iconSpy; target: iconButton; signalName: "clicked" }
    SignalSpy { id: toggleSpy; target: toggle; signalName: "toggled" }
    SignalSpy { id: seekSpy; target: seek; signalName: "seeked" }

    TestCase {
        name: "ControlAccessibility"
        when: windowShown

        function init() {
            Theme.motion = false
            Theme.light = false
            action.enabled = true
            iconButton.enabled = true
            toggle.enabled = true
            // This standalone fixture has no settings model. Reset the
            // local value without breaking the public checked binding.
            toggle.localChecked = false
            seek.enabled = true
            seek.value = 0.5
            actionSpy.clear()
            iconSpy.clear()
            toggleSpy.clear()
            seekSpy.clear()
        }

        function test_press_routes() {
            compare(action.Accessible.role, Accessible.Button)
            compare(action.Accessible.name, "Guardar")
            mouseClick(action)
            compare(actionSpy.count, 1)
            verify(action.activeFocus)
            keyClick(Qt.Key_Return)
            compare(actionSpy.count, 2)
            action.Accessible.pressAction()
            compare(actionSpy.count, 3)

            compare(iconButton.Accessible.role, Accessible.Button)
            compare(iconButton.Accessible.name, "Reproducir")
            iconButton.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(iconSpy.count, 1)
            iconButton.Accessible.pressAction()
            compare(iconSpy.count, 2)
        }

        function test_toggle_and_seek() {
            compare(toggle.Accessible.role, Accessible.CheckBox)
            compare(toggle.Accessible.name, "Normalización")
            toggle.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(toggleSpy.count, 1)
            compare(toggle.Accessible.checked, true)
            toggle.Accessible.toggleAction()
            compare(toggleSpy.count, 2)
            compare(toggle.Accessible.checked, false)

            compare(seek.Accessible.role, Accessible.Slider)
            verify(seek.Accessible.name.length > 0)
            seek.Accessible.increaseAction()
            compare(seekSpy.count, 1)
            fuzzyCompare(seek.value, 0.52, 0.0001)
            seek.Accessible.decreaseAction()
            compare(seekSpy.count, 2)
            fuzzyCompare(seek.value, 0.5, 0.0001)
        }

        function test_disabled_accessibility() {
            action.enabled = false
            iconButton.enabled = false
            toggle.enabled = false
            seek.enabled = false
            action.Accessible.pressAction()
            iconButton.Accessible.pressAction()
            toggle.Accessible.toggleAction()
            seek.Accessible.increaseAction()
            seek.Accessible.decreaseAction()
            compare(actionSpy.count, 0)
            compare(iconSpy.count, 0)
            compare(toggleSpy.count, 0)
            compare(seekSpy.count, 0)
        }

        function linearChannel(x) {
            return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)
        }

        function luminance(color) {
            return 0.2126 * linearChannel(color.r) + 0.7152 * linearChannel(color.g)
                   + 0.0722 * linearChannel(color.b)
        }

        function contrast(a, b) {
            const la = luminance(a)
            const lb = luminance(b)
            return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
        }

        function test_text_contrast_data() {
            return [
                { tag: "dark", light: false },
                { tag: "light", light: true }
            ]
        }

        function test_text_contrast(data) {
            Theme.light = data.light
            // Token-level checks on opaque surfaces only; cover glass needs real renders.
            verify(contrast(Theme.focusRing, Theme.elevated) >= 3, "focus ring on elevated")
            const pairs = [
                ["primary on bg", Theme.text, Theme.bg],
                ["secondary on elevated", Theme.textSecondary, Theme.elevated],
                ["muted on elevated", Theme.muted, Theme.elevated],
                ["danger on elevated", Theme.danger, Theme.elevated],
                ["warning on elevated", Theme.warning, Theme.elevated],
                ["success on elevated", Theme.success, Theme.elevated],
                ["text on default accent", Theme.accentText, Theme.defaultAccent]
            ]
            const accents = ["#000000", "#ffffff", "#757575", "#eab308", "#7c3aed", "#22c55e"]
            try {
                for (const accent of accents) {
                    Theme.accentColor = accent
                    const ratio = contrast(Theme.accentText, Theme.accent)
                    verify(ratio >= 4.5, "text on " + accent + ": " + ratio.toFixed(3) + " < 4.5")
                }
            } finally {
                Theme.accentColor = Qt.binding(function () { return Theme.defaultAccent })
            }
            for (const pair of pairs) {
                const ratio = contrast(pair[1], pair[2])
                verify(ratio >= 4.5, pair[0] + ": " + ratio.toFixed(3) + " < 4.5")
            }
        }
    }
}
