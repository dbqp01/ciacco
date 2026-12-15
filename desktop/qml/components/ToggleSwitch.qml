import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Control {
    id: root

    property bool checked: false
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
               ? Theme.accent
               : (pointer.containsMouse ? Theme.active : Theme.searchBg)
        border.width: 1
        border.color: root.visualFocus
                      ? Theme.accentRing
                      : (root.checked ? "transparent" : Theme.borderStrong)

        Behavior on color {
            ColorAnimation { duration: Theme.motion ? Theme.durFast : 0 }
        }
    }

    Rectangle {
        // The thumb stretches towards the available travel, then releases
        // into the selected endpoint. The track itself never changes size.
        readonly property real stretch: 3.2 * score.approach + 5.5 * score.press
        property real position: root.checked ? 1 : 0
        width: 14 + stretch
        height: 14 - .35 * stretch
        radius: 2 + .45 * stretch
        y: (root.height - height) / 2
        x: 4 + position * (root.width - width - 8)
        color: root.checked ? Theme.accentText : Theme.textSecondary

        Behavior on position {
            NumberAnimation { duration: Theme.motion ? Theme.durMed : 0; easing.type: Easing.OutCubic }
        }
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.forceActiveFocus(Qt.MouseFocusReason);
            root.activate();
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (!event.isAutoRepeat) root.activate();
            event.accepted = true;
        }
    }
}
