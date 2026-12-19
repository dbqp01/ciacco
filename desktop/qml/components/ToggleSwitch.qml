import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Control {
    id: root

    property bool checked: false
    property string label: ""
    property bool pointerFocus: false
    readonly property bool showKeyFocus: visualFocus && !pointerFocus
    readonly property color trackColor: Theme.vividAccent(Theme.accent, Theme.dark)

    signal toggled(bool value)

    onActiveFocusChanged: if (!activeFocus) pointerFocus = false

    implicitWidth: 38
    implicitHeight: 22
    activeFocusOnTab: true
    Accessible.role: Accessible.CheckBox
    Accessible.name: label
    Accessible.checkable: true
    Accessible.checked: checked
    Accessible.onToggleAction: root.activate()

    function activate() {
        if (!enabled) {
            return;
        }
        score.activate();
        root.checked = !root.checked;
        root.toggled(root.checked);
    }

    ButtonGesture {
        id: score
        held: pointer.pressed
        hovered: pointer.containsMouse
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm
        color: root.checked
               ? root.trackColor
               : (pointer.containsMouse ? Theme.active : Theme.searchBg)
        border.width: 1
        border.color: root.showKeyFocus
                      ? Theme.accentRing
                      : (root.checked ? "transparent" : Theme.borderStrong)

        Behavior on color {
            ColorAnimation { duration: Theme.motion ? Theme.durFast : 0 }
        }
    }

    Rectangle {
        id: toggleThumb
        // Pure transform settle (OutBack) + ButtonGesture stretch without layout animations.
        width: 14
        height: 14
        radius: 3
        x: 4
        y: (root.height - height) / 2
        color: root.checked ? Theme.readableInk(root.trackColor) : Theme.textSecondary
        transform: [
            Scale {
                origin.x: toggleThumb.width / 2
                origin.y: toggleThumb.height / 2
                xScale: 1 + 0.14 * score.approach + 0.24 * score.press
                yScale: 1 - 0.08 * score.press
            },
            Translate {
                x: root.checked ? (root.width - toggleThumb.width - 8) : 0
                Behavior on x {
                    NumberAnimation {
                        duration: Theme.motion ? 240 : 0
                        easing.type: Easing.OutBack
                        easing.overshoot: 1.35
                    }
                }
            }
        ]
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.pointerFocus = true;
            root.forceActiveFocus(Qt.MouseFocusReason);
            root.activate();
        }
    }

    Keys.onShortcutOverride: function (event) {
        if (event.key === Qt.Key_Space && !root.pointerFocus && event.modifiers === Qt.NoModifier)
            event.accepted = true;
    }
    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.pointerFocus = false;
            if (!event.isAutoRepeat) root.activate();
            event.accepted = true;
        }
    }
}
