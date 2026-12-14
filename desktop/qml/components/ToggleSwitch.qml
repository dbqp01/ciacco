import QtQuick
import Ciacco.Desktop

Item {
    id: root

    // Never assign the public property from here: doing so detaches a
    // caller's Settings binding, even when saving is rejected.
    property bool checked: localChecked
    property bool localChecked: false
    property string label: ""

    signal toggled(bool value)

    implicitWidth: 38
    implicitHeight: 22
    activeFocusOnTab: true
    Accessible.role: Accessible.CheckBox
    Accessible.name: label
    Accessible.checkable: true
    Accessible.checked: checked
    Accessible.onToggleAction: root.activate()
    opacity: enabled ? 1 : 0.4
    ControlPress { id: press; control: root; held: pointer.pressed && pointer.containsMouse }

    function activate() {
        if (!enabled) {
            return;
        }
        press.tap();
        const requested = !checked;
        localChecked = requested;
        root.toggled(requested);
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm
        color: root.checked
               ? Theme.accent
               : (pointer.containsMouse ? Theme.active : Theme.searchBg)
        border.width: 1
        border.color: root.activeFocus
                      ? Theme.accentRing
                      : (root.checked ? "transparent" : Theme.borderStrong)

        Behavior on color {
            ColorAnimation { duration: Theme.controlFade }
        }
    }

    Rectangle {
        width: 14
        height: 14
        radius: 2
        // Lean into the new position without stretching the clickable track.
        transform: Scale {
            origin.x: root.checked ? 14 : 0
            origin.y: 7
            xScale: 1 + 0.14 * press.amount
            yScale: 1 - 0.07 * press.amount
        }
        y: 4
        x: root.checked ? root.width - width - 4 : 4
        color: root.checked ? Theme.accentText : Theme.textSecondary

        Behavior on x {
            NumberAnimation { duration: Theme.controlFade; easing.type: Easing.OutQuart }
        }
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.forceActiveFocus();
            root.activate();
        }
    }

    Keys.onShortcutOverride: function (event) {
        if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
    }
    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.activate();
            event.accepted = true;
        }
    }
}
