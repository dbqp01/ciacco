pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Each discrete wheel notch adds to the destination, not to a partly
// completed frame. A wheel-only area below the delegates allows menus and
// nested controls to handle their own events first. MouseArea can also return
// a precision packet to the Flickable; WheelHandler can accept it before
// onWheel inspects its deltas, even if that callback clears acceptance.
MouseArea {
    id: wheel
    required property Flickable view
    // Compact lists keep the native-sized detent. Roomier reading pages opt
    // into a larger line while still respecting the system line count.
    property int pixelsPerLine: 24
    signal stepped()
    parent: view.contentItem
    x: view.contentX
    y: view.contentY
    width: view.width
    height: view.height
    z: -1
    acceptedButtons: Qt.NoButton
    scrollGestureEnabled: false
    enabled: view.interactive && !view.dragging && view.visible

    property real startY: 0
    property real endY: 0
    property real tangent: 0
    property real phase: 1
    property real lastY: 0
    property double startedAt: 0
    readonly property bool animate: Theme.motion
    readonly property real lowerBound: view.originY - view.topMargin
    readonly property real upperBound: Math.max(lowerBound, view.originY + view.contentHeight - view.height + view.bottomMargin)

    readonly property var scrollBar: view.ScrollBar.vertical

    function bounded(y) { return Math.max(lowerBound, Math.min(upperBound, y)); }
    function move(y) {
        lastY = bounded(y);
        view.contentY = lastY;
    }

    onWheel: function(event) {
        const delta = event.angleDelta.y;
        const lines = Application.styleHints.wheelScrollLines;
        if (event.modifiers !== Qt.NoModifier || event.buttons !== Qt.NoButton || !delta || delta % 120
            || event.angleDelta.x || event.pixelDelta.x || event.pixelDelta.y
            || event.phase !== Qt.NoScrollPhase || lines <= 0 || upperBound <= lowerBound) {
            flight.stop();
            event.accepted = false;
            return;
        }
        // This only affects discrete wheel detents, never pixel or phased events.
        const step = -delta / 120 * Math.min(pixelsPerLine * lines, view.height);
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
            event.accepted = false;
            return;
        }
        event.accepted = true;
        stepped();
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
        from: 0; to: 1; duration: 118
    }

    onEnabledChanged: if (!enabled && flight) flight.stop()
    // A thumb press owns the viewport even before the first position change.
    property Connections thumbHandoff: Connections {
        target: wheel.scrollBar
        function onPressedChanged() {
            if (wheel.scrollBar.pressed) wheel.flight.stop();
        }
    }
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
        target: wheel.scrollBar
        property: "active"
        when: !!wheel.scrollBar && wheel.flight.running
        value: true
    }
}
