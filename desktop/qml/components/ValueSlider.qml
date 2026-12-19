import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property real value: 0
    property real minimum: 0
    property real maximum: 1
    property string label: ""
    property string valueText: ""
    property bool compact: false

    signal moved(real value)
    signal dragStarted()
    signal dragFinished(bool released)

    implicitHeight: compact ? 24 : 34
    height: implicitHeight
    activeFocusOnTab: true
    Accessible.role: Accessible.Slider
    Accessible.name: label
    Accessible.description: compact ? valueText : ""
    Accessible.onIncreaseAction: root.commit(Math.min(maximum, value + step))
    Accessible.onDecreaseAction: root.commit(Math.max(minimum, value - step))

    property real stepSize: 0
    property bool pointerFocus: false
    readonly property bool showKeyFocus: activeFocus && !pointerFocus
    readonly property real step: stepSize > 0 ? stepSize : (maximum - minimum) / 20
    readonly property real normalized: maximum > minimum
                                        ? Math.max(0, Math.min(1, (value - minimum) / (maximum - minimum))) : 0

    onActiveFocusChanged: if (!activeFocus) pointerFocus = false

    function commit(next) {
        // Snap edits, never the externally supplied value. Existing sliders
        // remain continuous unless they opt in to a fixed grid.
        if (stepSize > 0 && next > minimum && next < maximum)
            next = minimum + Math.round((next - minimum) / stepSize) * stepSize;
        root.moved(Math.max(minimum, Math.min(maximum, next)));
    }

    Text {
        id: labelText
        visible: !root.compact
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
        visible: !root.compact
        text: root.valueText
        color: Theme.muted
        font.family: Theme.mono
        font.pixelSize: 10
        font.features: { "tnum": 1 }
    }

    Item {
        id: area
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: root.compact ? root.height : 16

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: root.compact ? 4 : 3
            radius: root.compact ? 2 : 1
            color: root.compact ? Theme.borderStrong : Theme.active
        }

        Rectangle {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width * root.normalized
            height: root.compact ? 4 : 3
            radius: root.compact ? 2 : 1
            color: Theme.vividAccent(Theme.accent, Theme.dark)
        }

        Rectangle {
            id: sliderThumb
            width: root.compact ? (area.height >= 44 ? 18 : 13) : 10
            height: width
            radius: root.compact ? width / 2 : 2
            color: root.compact ? Theme.text : Theme.vividAccent(Theme.accent, Theme.dark)
            border.width: root.compact ? 0 : 1
            border.color: Theme.borderStrong
            x: root.compact ? area.width * root.normalized - width / 2
                            : Math.max(0, Math.min(area.width - width, area.width * root.normalized - width / 2))
            anchors.verticalCenter: parent.verticalCenter
            visible: root.compact || pointer.containsMouse || pointer.pressed || root.showKeyFocus
            transform: Scale {
                origin.x: sliderThumb.width / 2
                origin.y: sliderThumb.height / 2
                xScale: pointer.pressed ? 1.28 : (root.compact && (pointer.containsMouse || root.showKeyFocus) ? 1.18 : 1.0)
                yScale: xScale
                Behavior on xScale {
                    NumberAnimation { duration: Theme.motion ? 170 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.3 }
                }
            }
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: -2
            radius: 3
            color: "transparent"
            border.width: 1
            border.color: Theme.accentRing
            visible: root.showKeyFocus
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
                root.pointerFocus = true;
                root.forceActiveFocus(Qt.MouseFocusReason);
                root.dragStarted();
                root.commit(valueAt(mouse.x));
            }
            onReleased: root.dragFinished(true)
            onCanceled: root.dragFinished(false)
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
            root.pointerFocus = false;
            root.commit(Math.min(root.maximum, root.value + root.step));
            event.accepted = true;
        } else if (event.key === Qt.Key_Left || event.key === Qt.Key_Down) {
            root.pointerFocus = false;
            root.commit(Math.max(root.minimum, root.value - root.step));
            event.accepted = true;
        }
    }
}
