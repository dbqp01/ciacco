import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Control {
    id: root

    property string text: ""
    property string icon: ""
    property bool primary: false
    property bool destructive: false
    property bool small: false
    property bool panelOpen: false
    readonly property alias gesture: score

    signal clicked()

    implicitWidth: contentRow.implicitWidth + (small ? 16 : 24)
    implicitHeight: small ? 28 : 35
    width: implicitWidth
    height: implicitHeight
    activeFocusOnTab: true
    opacity: enabled ? 1 : 0.4
    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.onPressAction: root.triggerAction()

    function triggerAction() {
        if (!root.enabled) return;
        score.activate();
        root.clicked();
    }

    ButtonGesture {
        id: score
        anchors.fill: parent
        z: 1
        hovered: buttonHover.hovered
        held: pointer.pressed
        panelOpen: root.panelOpen
        cue: !root.icon
        ink: root.contentInk
    }

    readonly property color primarySurface: buttonHover.hovered ? Qt.lighter(Theme.accent, 1.07) : Theme.accent
    readonly property color contentInk: primary ? Theme.readableInk(primarySurface) : (destructive ? Theme.danger : Theme.text)

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm
        transform: Translate {
            y: Theme.motion && buttonHover.hovered && !pointer.pressed ? -1.0 : 0
            Behavior on y { NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutBack } }
        }
        color: {
            if (root.primary) {
                return root.primarySurface;
            }
            if (root.destructive) {
                return buttonHover.hovered ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.18) : Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.08);
            }
            return buttonHover.hovered ? Theme.glassCardHover : Theme.glassCard;
        }
        border.width: 1
        border.color: root.primary ? Theme.glassHighlightSoft
                                   : (root.destructive ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.45) : Theme.glassBorderStrong)

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: 6
            anchors.rightMargin: 6
            height: 1
            color: root.primary ? Qt.rgba(1, 1, 1, 0.32) : Theme.glassHighlightSoft
            opacity: buttonHover.hovered && Theme.motion ? 0.85 : 0.32
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
        }

        Behavior on color { ColorAnimation { duration: Theme.durFast } }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -2
        radius: Theme.radiusSm + 2
        color: "transparent"
        border.width: 2
        border.color: Theme.focusRing
        visible: root.visualFocus
    }

    Row {
        id: contentRow
        anchors.centerIn: parent
        spacing: 6
        scale: Theme.motion ? (1 + 0.025 * score.hoverImpulse - 0.055 * score.pressImpulse) : 1
        transform: Translate {
            y: Theme.motion && buttonHover.hovered && !pointer.pressed ? -1.0 : 0
            Behavior on y { NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutBack } }
        }

        AppIcon {
            visible: root.icon.length > 0
            width: root.small ? 12 : 14
            height: width
            anchors.verticalCenter: parent.verticalCenter
            name: root.icon
            gesture: score
            color: root.contentInk
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: root.text
            textFormat: Text.PlainText
            color: root.contentInk
            font.family: Theme.font
            font.pixelSize: root.small ? 12 : 13
            font.weight: 600
        }
    }

    // A MouseArea's containsMouse also flips for a synthesized touch.
    // Keep the invitation exclusive to a real hovering pointer.
    HoverHandler {
        id: buttonHover
        enabled: root.enabled
        cursorShape: Qt.PointingHandCursor
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: false
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.forceActiveFocus(Qt.MouseFocusReason);
            root.triggerAction();
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (!event.isAutoRepeat) root.triggerAction();
            event.accepted = true;
        }
    }
}
