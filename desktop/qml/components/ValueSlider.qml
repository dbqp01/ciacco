import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property real value: 0
    property real minimum: 0
    property real maximum: 1
    property string label: ""
    property string valueText: ""

    signal moved(real value)

    implicitHeight: 34
    height: 34
    activeFocusOnTab: true
    Accessible.role: Accessible.Slider
    Accessible.name: label
    Accessible.onIncreaseAction: root.commit(Math.min(maximum, value + step))
    Accessible.onDecreaseAction: root.commit(Math.max(minimum, value - step))

    property real stepSize: 0
    readonly property real step: stepSize > 0 ? stepSize : (maximum - minimum) / 20
    readonly property real normalized: maximum > minimum
                                        ? Math.max(0, Math.min(1, (value - minimum) / (maximum - minimum))) : 0

    function commit(next) {
        // Snap edits, never the externally supplied value. Existing sliders
        // remain continuous unless they opt in to a fixed grid.
        if (stepSize > 0 && next > minimum && next < maximum)
            next = minimum + Math.round((next - minimum) / stepSize) * stepSize;
        root.moved(Math.max(minimum, Math.min(maximum, next)));
    }

    Text {
        id: labelText
        anchors.left: parent.left
        anchors.top: parent.top
        text: root.label
        color: Theme.textSecondary
        font.family: Theme.font
        font.pixelSize: 11
    }

    Text {
        anchors.right: parent.right
        anchors.top: parent.top
        text: root.valueText
        color: Theme.muted
        font.family: Theme.mono
        font.pixelSize: 10
    }

    Item {
        id: area
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 16

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: 3
            radius: 1
            color: Theme.active
        }

        Rectangle {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width * root.normalized
            height: 3
            radius: 1
            color: Theme.accent
        }

        Rectangle {
            width: 10
            height: 10
            radius: 2
            color: Theme.accent
            border.width: 1
            border.color: Theme.borderStrong
            x: Math.max(0, Math.min(area.width - width, area.width * root.normalized - width / 2))
            anchors.verticalCenter: parent.verticalCenter
            visible: pointer.containsMouse || pointer.pressed || root.activeFocus
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: -2
            radius: 3
            color: "transparent"
            border.width: 1
            border.color: Theme.accentRing
            visible: root.activeFocus
        }

        MouseArea {
            id: pointer
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            preventStealing: true

            function valueAt(x) {
                return root.minimum + Math.max(0, Math.min(1, x / Math.max(1, area.width)))
                        * (root.maximum - root.minimum);
            }

            onPressed: function (mouse) {
                root.forceActiveFocus();
                root.commit(valueAt(mouse.x));
            }
            onPositionChanged: function (mouse) {
                if (pressed) {
                    root.commit(valueAt(mouse.x));
                }
            }
            onWheel: function (wheel) {
                root.commit(root.value + (wheel.angleDelta.y > 0 ? root.step : -root.step));
            }
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Right || event.key === Qt.Key_Up) {
            root.commit(Math.min(root.maximum, root.value + root.step));
            event.accepted = true;
        } else if (event.key === Qt.Key_Left || event.key === Qt.Key_Down) {
            root.commit(Math.max(root.minimum, root.value - root.step));
            event.accepted = true;
        }
    }
}
