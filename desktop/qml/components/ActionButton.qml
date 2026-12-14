import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property string text: ""
    property string icon: ""
    property bool primary: false
    property bool destructive: false
    property bool small: false

    signal clicked()

    implicitWidth: contentRow.implicitWidth + (small ? 16 : 24)
    implicitHeight: small ? 28 : 35
    width: implicitWidth
    height: implicitHeight
    activeFocusOnTab: true
    scale: !Theme.motion ? 1 : pointer.pressed ? 0.97 : 1
    Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
    opacity: enabled ? 1 : 0.4
    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.onPressAction: root.clicked()

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm
        color: {
            if (root.primary) {
                return pointer.containsMouse ? Qt.lighter(Theme.accent, 1.07) : Theme.accent;
            }
            if (root.destructive) {
                return pointer.containsMouse ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.18) : Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.08);
            }
            return pointer.containsMouse ? Theme.glassCardHover : Theme.glassCard;
        }
        border.width: 1
        border.color: root.activeFocus ? Theme.text : root.primary ? Theme.glassHighlightSoft
                                   : (root.destructive ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.45) : Theme.glassBorderStrong)

        Behavior on color { ColorAnimation { duration: Theme.durFast } }
    }

    Row {
        id: contentRow
        anchors.centerIn: parent
        spacing: 6

        AppIcon {
            visible: root.icon.length > 0
            width: root.small ? 12 : 14
            height: width
            anchors.verticalCenter: parent.verticalCenter
            name: root.icon
            color: root.primary ? Theme.accentText : (root.destructive ? Theme.danger : Theme.text)
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: root.text
            color: root.primary ? Theme.accentText : (root.destructive ? Theme.danger : Theme.text)
            font.family: Theme.font
            font.pixelSize: root.small ? 12 : 13
            font.weight: 600
        }
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.forceActiveFocus();
            root.clicked();
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.clicked();
            event.accepted = true;
        }
    }
}
