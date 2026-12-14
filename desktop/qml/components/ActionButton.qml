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
    readonly property real visualScale: press.scaleFor()
    ControlPress { id: press; control: root; held: pointer.pressed && pointer.containsMouse }
    opacity: enabled ? 1 : 0.4
    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.onPressAction: root.triggerAction()

    function triggerAction() {
        if (!root.enabled) return;
        press.tap();
        root.clicked();
    }

    readonly property color primarySurface: pointer.containsMouse ? Qt.lighter(Theme.accent, 1.07) : Theme.accent
    readonly property color contentInk: primary ? Theme.readableInk(primarySurface) : (destructive ? Theme.danger : Theme.text)

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm
        scale: root.visualScale
        color: {
            if (root.primary) {
                return root.primarySurface;
            }
            if (root.destructive) {
                return pointer.containsMouse ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.18) : Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.08);
            }
            return pointer.containsMouse ? Theme.glassCardHover : Theme.glassCard;
        }
        border.width: 1
        border.color: root.primary ? Theme.glassHighlightSoft
                                   : (root.destructive ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.45) : Theme.glassBorderStrong)

        Behavior on color { ColorAnimation { duration: Theme.controlFade; easing.type: Easing.OutQuart } }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -2
        radius: Theme.radiusSm + 2
        color: "transparent"
        border.width: 2
        border.color: Theme.focusRing
        visible: root.activeFocus
    }

    Row {
        id: contentRow
        scale: root.visualScale
        anchors.centerIn: parent
        spacing: 6

        AppIcon {
            visible: root.icon.length > 0
            width: root.small ? 12 : 14
            height: width
            anchors.verticalCenter: parent.verticalCenter
            name: root.icon
            color: root.contentInk
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: root.text
            color: root.contentInk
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
            root.triggerAction();
        }
    }

    Keys.onShortcutOverride: function (event) {
        if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
    }
    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.triggerAction();
            event.accepted = true;
        }
    }
}
