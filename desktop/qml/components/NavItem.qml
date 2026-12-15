import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

GestureButton {
    id: root

    required property string glyph
    property bool active: false
    property bool glyphVisible: true
    property bool compact: false
    property string badge: ""
    property bool showDot: false

    height: compact ? 44 : 38
    hoverEnabled: true
    padding: 0
    horizontalPadding: 0
    focusPolicy: Qt.StrongFocus
    Accessible.name: badge.length ? text + " · " + badge : text
    ToolTip.visible: (compact || caption.truncated) && (hovered || visualFocus)
    ToolTip.text: Accessible.name
    ToolTip.delay: 420
    textCue: !glyphVisible

    // Space on a focused destination belongs to the button, not global playback.
    Keys.onShortcutOverride: function(event) {
        if (event.key === Qt.Key_Space) event.accepted = true;
    }
    Keys.onReturnPressed: clicked()
    Keys.onEnterPressed: clicked()

    // Titlebar.svelte: each destination has its own small gesture.
    readonly property var pose: {
        if (Theme.motion && (active || hovered)) {
            switch (glyph) {
            case "album": return [0, 0, 180, 1.1];
            case "home": return [0, -2, 0, 1.1];
            case "artists": return [0, -1.5, -7, 1.12];
            case "music": return [0, -1.5, -14, 1.13];
            case "genres": return [0, 0, 14, 1.13];
            case "folder": return [1, -1.5, -8, 1.12];
            case "list": return [2.5, 0, 0, 1.11];
            case "lyrics": return [0, -1, 0, 1.15];
            }
        }
        return [0, 0, 0, 1];
    }

    component Gesture: NumberAnimation {
        duration: Theme.motion ? 340 : 0
        easing.type: Easing.OutBack
    }

    background: Rectangle {
        radius: 8
        color: root.hovered && !root.active ? Theme.hover : "transparent"
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.focusRing
        Behavior on color { ColorAnimation { duration: Theme.durFast } }
    }

    contentItem: Item {
        scale: 1 - .03 * root.gesture.press
        AppIcon {
            gesture: root.gesture
            visible: root.glyphVisible
            width: 18
            height: 18
            x: root.compact ? (parent.width - width) / 2 : 12
            anchors.verticalCenter: parent.verticalCenter
            name: root.glyph
            surface: root.active ? Qt.tint(Theme.side, Theme.navActive) : Theme.side
            strokeWidth: root.active ? 2.2 : 1.8
            color: root.active ? Theme.ink : root.hovered ? Theme.text : Theme.textSecondary
            scale: root.pose[3]
            rotation: root.pose[2]
            transform: Translate {
                x: root.pose[0]
                y: root.pose[1]
                Behavior on x { Gesture {} }
                Behavior on y { Gesture {} }
            }
            Behavior on scale { Gesture {} }
            Behavior on rotation { Gesture {} }
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
        }

        Text {
            id: caption
            visible: !root.compact
            anchors.left: parent.left
            anchors.leftMargin: 42
            anchors.right: trailingSlot.left
            anchors.rightMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            text: root.text
            textFormat: Text.PlainText
            color: root.active || root.hovered ? Theme.text : Theme.textSecondary
            font.family: "Segoe UI"
            font.pixelSize: 14
            font.weight: root.active ? 700 : 600
            elide: Text.ElideRight
        }

        Row {
            id: trailingSlot
            anchors.right: parent.right
            anchors.rightMargin: root.compact ? 3 : 12
            y: root.compact ? 5 : (parent.height - height) / 2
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
                visible: root.badge.length > 0 && !root.compact
                width: badgeLabel.implicitWidth + 10
                height: 18
                radius: 9
                color: root.active ? Theme.accentSoft : Theme.hover
                border.color: root.active ? Theme.navActiveBorder : Theme.border

                Text {
                    id: badgeLabel
                    anchors.centerIn: parent
                    text: root.badge
                    color: root.active ? Theme.accent : Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                }
            }
        }
    }
}
