import QtQuick
import Ciacco.Desktop

// A single, local pressure channel for the *paint* of a control. It neither
// scales the hit target nor handles input. The owner still fires synchronously.
NumberAnimation {
    id: press

    required property Item control
    property bool held: false
    property real amount: 0
    readonly property bool available: Theme.controlMotion && !!control && control.visible && control.enabled

    target: press
    property: "amount"
    easing.type: Easing.OutQuart
    onAvailableChanged: if (!available) reset()
    onHeldChanged: if (available) move(held ? 1 : 0)

    // Visual-only interpolation: hover is the rest pose, press takes priority.
    function scaleFor(low = 0.975, rest = 1) {
        return available ? rest + (low - rest) * amount : 1
    }

    function move(value) {
        stop()
        if (amount === value) return
        to = value
        duration = value > 0 ? 75 : 120
        start()
    }

    // A keyboard action or quick tap can press and release in one frame.
    function tap() {
        if (!available) return
        stop()
        amount = 1
        move(0)
    }

    function reset() {
        stop()
        amount = 0
    }
}
