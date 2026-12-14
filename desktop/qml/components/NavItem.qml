import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property string label: ""
    property string icon: "music"
    property bool active: false
    property string badge: ""
    property bool showDot: false

    signal activated()

    height: 36
    activeFocusOnTab: true
    scale: !Theme.motion ? 1 : pointer.pressed ? 0.985 : pointer.containsMouse ? 1 : 1
    Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
    Accessible.role: Accessible.Button
    Accessible.name: label
    Accessible.onPressAction: if (root.enabled) root.activated()

    Rectangle {
        id: pill
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        radius: Theme.radiusSm
        color: root.active
               ? Theme.navActive
               : (pointer.containsMouse ? Theme.hover : "transparent")
        border.width: root.activeFocus ? 2 : (root.active ? 1 : 0)
        border.color: root.activeFocus ? Theme.focusRing : (root.active ? Theme.navActiveBorder : "transparent")

        Behavior on color {
            ColorAnimation { duration: Theme.durFast }
        }

        // Subtle left accent indicator bar
        Rectangle {
            anchors.left: parent.left
            anchors.leftMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            width: 3
            height: root.active ? 16 : 0
            radius: 1.5
            color: Theme.accent
            opacity: root.active ? 1 : 0

            Behavior on height { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
        }
    }

    AppIcon {
        id: glyph
        x: 22
        scale: Theme.motion && root.active ? 1.04 : 1
        Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
        anchors.verticalCenter: parent.verticalCenter
        width: 18
        height: 18
        strokeWidth: 1.9
        name: root.icon
        color: root.active ? Theme.ink : (pointer.containsMouse ? Theme.text : Theme.textSecondary)
        Behavior on color { ColorAnimation { duration: Theme.durFast } }
    }

    Text {
        anchors.left: glyph.right
        anchors.leftMargin: 11
        anchors.right: trailingSlot.left
        anchors.rightMargin: 6
        anchors.verticalCenter: parent.verticalCenter
        text: root.label
        color: root.active ? Theme.text : (pointer.containsMouse ? Theme.text : Theme.textSecondary)
        font.family: Theme.font
        font.pixelSize: 14
        font.weight: root.active ? 700 : 500
        elide: Text.ElideRight
    }

    Row {
        id: trailingSlot
        anchors.right: parent.right
        anchors.rightMargin: 16
        anchors.verticalCenter: parent.verticalCenter
        spacing: 6

        Rectangle {
            visible: root.showDot
            width: 6
            height: 6
            radius: 3
            anchors.verticalCenter: parent.verticalCenter
            color: root.active ? Theme.accent : Theme.success
        }

        Rectangle {
            visible: root.badge.length > 0
            width: badgeLabel.implicitWidth + 10
            height: 18
            radius: 9
            anchors.verticalCenter: parent.verticalCenter
            color: root.active ? Theme.accentSoft : Theme.hover
            border.width: 1
            border.color: root.active ? Theme.navActiveBorder : Theme.border

            Text {
                id: badgeLabel
                anchors.centerIn: parent
                text: root.badge
                color: root.active ? Theme.accent : Theme.muted
                font.family: Theme.font
                font.pixelSize: 10
                font.weight: 600
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: 2
        radius: Theme.radiusSm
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
        onClicked: {
            root.forceActiveFocus();
            root.activated();
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.activated();
            event.accepted = true;
        }
    }
}
