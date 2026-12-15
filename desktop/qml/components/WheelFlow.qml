pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Each discrete wheel notch adds to the destination, not to a partly
// completed frame. Precision wheels, scrolling gestures and nested controls
// keep their native input paths.
WheelHandler {
    id: wheel
    required property Flickable view
    parent: view
    target: null
    acceptedDevices: PointerDevice.Mouse
    acceptedModifiers: Qt.NoModifier
    enabled: view.interactive && !view.dragging && view.visible

    property real startY: 0
    property real endY: 0
    property real tangent: 0
    property real phase: 1
    property real lastY: 0
    property double startedAt: 0
    readonly property bool animate: Theme.controlMotion
    readonly property real top: view.originY - view.topMargin
    readonly property real bottom: Math.max(top, view.originY + view.contentHeight - view.height + view.bottomMargin)

    function bounded(y) { return Math.max(top, Math.min(bottom, y)); }
    function move(y) {
        lastY = bounded(y);
        view.contentY = lastY;
    }

    onWheel: function(event) {
        const delta = event.angleDelta.y;
        const lines = Application.styleHints.wheelScrollLines;
        if (!delta || delta % 120 || event.angleDelta.x || event.pixelDelta.x || event.pixelDelta.y
            || event.phase !== Qt.NoScrollPhase || lines <= 0 || bottom <= top) {
            flight.stop();
            // WheelHandler also blocks delivery to the Flickable unless
            // blocking is cleared; accepted=false alone loses these events.
            blocking = false;
            event.accepted = false;
            return;
        }
        // Match the normal 72 px detent at three system scroll lines.
        const step = -delta / 120 * Math.min(24 * lines, view.height);
        // Wheel packets can arrive faster than animation ticks. Advance
        // unfinished travel to this packet before restarting the segment,
        // or a fast wheel can look frozen until it is released.
        const now = Date.now();
        if (flight.running && (endY - view.contentY) * step > 0)
            phase = Math.max(phase, Math.min(1, (now - startedAt) / flight.duration));
        const here = view.contentY;
        const carry = flight.running && (endY - here) * step > 0;
        const goal = bounded((carry ? endY : here) + step);
        const t = phase;
        const slope = (1 - t) * (6 * t * (endY - startY) + tangent * (1 - 3 * t));
        flight.stop();
        if (goal === here) {
            blocking = false;
            event.accepted = false;
            return;
        }
        blocking = true;
        event.accepted = true;
        view.cancelFlick();
        if (!animate) {
            move(goal);
            return;
        }
        // Reversing discards outstanding travel. Continuing carries velocity
        // into the next finite segment without overshooting the endpoint.
        startedAt = now;
        startY = here;
        endY = goal;
        tangent = carry ? Math.sign(step) * Math.min(3 * Math.abs(goal - here), Math.abs(slope))
                        : goal - here;
        phase = 0;
        flight.start();
    }

    onPhaseChanged: {
        const t = phase;
        move(startY + (endY - startY) * t * t * (3 - 2 * t) + tangent * t * (1 - t) * (1 - t));
    }
    property NumberAnimation flight: NumberAnimation {
        target: wheel; property: "phase"
        from: 0; to: 1; duration: 165
    }

    onEnabledChanged: if (!enabled && flight) flight.stop()
    onAnimateChanged: if (!animate && flight?.running) { flight.stop(); move(endY); }
    property Connections handoff: Connections {
        target: wheel.view
        // Delegate layout may round contentY by a fraction of a pixel.
        // Stop for a real jump (keyboard, scrollbar, navigation), not that rounding.
        function onContentYChanged() {
            if (Math.abs(wheel.view.contentY - wheel.lastY) > 1) wheel.flight.stop();
        }
        function onHeightChanged() { wheel.flight.stop(); }
        function onWidthChanged() { wheel.flight.stop(); }
    }
    // The next tab stop can already be on screen: no contentY change
    // signals its arrival. Don't let an old wheel flight push it away.
    property Connections focusHandoff: Connections {
        target: wheel.flight?.running ? wheel.view.Window.window : null
        function onActiveFocusItemChanged() {
            if (wheel.view.Window.window?.activeFocusItem?.activeFocusOnTab)
                wheel.flight.stop();
        }
    }
    property Binding showBar: Binding {
        target: wheel.view.ScrollBar.vertical
        property: "active"
        when: !!wheel.view.ScrollBar.vertical && (wheel.active || wheel.flight.running)
        value: true
    }
}
