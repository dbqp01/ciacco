import QtQuick
import Ciacco.Desktop

Item {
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
        root.checked = !root.checked;
        root.toggled(root.checked);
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
            ColorAnimation { duration: Theme.durFast }
        }
    }

    Rectangle {
        width: 14
        height: 14
        radius: 2
        y: 4
        x: root.checked ? root.width - width - 4 : 4
        color: root.checked ? Theme.accentText : Theme.textSecondary

        Behavior on x {
            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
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

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.activate();
            event.accepted = true;
        }
    }
}
