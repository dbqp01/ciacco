import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Button {
    id: root

    required property string glyph
    property bool active: false
    property bool glyphVisible: true
    property bool compact: false
    property string badge: ""
    property bool showDot: false
    // Other uses can keep the stock palette. Only the rail knows the
    // composite surface beneath this destination.
    property var railInk: null

    height: compact ? 44 : 38
    hoverEnabled: true
    padding: 0
    horizontalPadding: 0
    focusPolicy: Qt.StrongFocus
    Accessible.name: badge.length ? text + " · " + badge : text
    Accessible.selected: active
    ToolTip.visible: (compact || caption.truncated) && (hovered || visualFocus)
    ToolTip.text: Accessible.name
    ToolTip.delay: 420
    ControlPress { id: press; control: root; held: root.down }
    onClicked: press.tap()

    // Space on a focused destination belongs to the button, not global playback.
    Keys.onShortcutOverride: function(event) {
        if (event.key === Qt.Key_Space) event.accepted = true;
    }
    Keys.onReturnPressed: clicked()
    Keys.onEnterPressed: clicked()

    // Titlebar.svelte: each destination has its own small gesture.
    readonly property var pose: {
        if (Theme.controlMotion && (active || hovered)) {
            switch (glyph) {
            case "album": return [0, 0, 180, 1.1];
            case "home": return [0, -2, 0, 1.1];
            case "artists": return [0, -1.5, -7, 1.12];
            case "music": return [0, -1.5, -14, 1.13];
            case "genres": return [0, 0, 14, 1.13];
            case "folder": return [1, -1.5, -8, 1.12];
            case "list": return [2.5, 0, 0, 1.11];
            case "lyrics": return [0, -1, 0, 1.15];
            case "sparkle": return [0, -1, 18, 1.11];
            case "heart": return [0, -0.5, 0, 1.16];
            case "radio": return [0, 0, -5, 1.12];
            case "download": return [0, 2, 0, 1.06];
            case "settings": return [0, 0, 22, 1.04];
            }
        }
        return [0, 0, 0, 1];
    }

    component Gesture: NumberAnimation {
        duration: Theme.controlMotion ? 340 : 0
        easing.type: Easing.OutBack
    }

    background: Rectangle {
        scale: root.visualFocus ? 1 : press.scaleFor(0.97)
        radius: 8
        color: root.hovered && !root.active ? Theme.hover : "transparent"
        border.width: root.visualFocus ? (root.railInk?.focusWidth || 2) : 0
        border.color: root.railInk ? root.railInk.focus : Theme.focusRing
        Behavior on color { ColorAnimation { duration: Theme.controlFade } }
    }

    contentItem: Item {
        scale: press.scaleFor(0.97)
        opacity: !root.railInk || root.enabled ? 1 : 0.48

        AppIcon {
            objectName: "railNavGlyph"
            visible: root.glyphVisible
            width: 18
            height: 18
            x: root.compact ? (parent.width - width) / 2 : 12
            anchors.verticalCenter: parent.verticalCenter
            name: root.glyph
            strokeWidth: root.active ? 2.2 : 1.8
            color: root.railInk
                   ? (root.active ? root.railInk.activeGlyph : root.hovered ? root.railInk.hoveredGlyph : root.railInk.glyph)
                   : (root.active ? Theme.ink : root.hovered ? Theme.text : Theme.textSecondary)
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
            Behavior on color { enabled: !root.railInk; ColorAnimation { duration: Theme.controlFade } }
        }

        Text {
            id: caption
            objectName: "railNavTitle"
            visible: !root.compact
            anchors.left: parent.left
            anchors.leftMargin: 42
            anchors.right: trailingSlot.left
            anchors.rightMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            text: root.text
            textFormat: Text.PlainText
            color: root.railInk
                   ? (root.active || root.hovered ? root.railInk.title : root.railInk.mutedTitle)
                   : (root.active || root.hovered ? Theme.text : Theme.textSecondary)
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
                objectName: "railStatusDot"
                visible: root.showDot
                width: 6
                height: 6
                radius: 3
                anchors.verticalCenter: parent.verticalCenter
                color: root.railInk ? root.railInk.dot : root.active ? Theme.accent : Theme.success
            }

            Rectangle {
                objectName: "railBadge"
                visible: root.badge.length > 0 && !root.compact
                width: badgeLabel.implicitWidth + 10
                height: 18
                radius: 9
                color: root.active ? (root.railInk ? root.railInk.badgeFill : Theme.accentSoft) : Theme.hover
                border.color: root.active ? Theme.navActiveBorder : Theme.border

                Text {
                    id: badgeLabel
                    objectName: "railBadgeLabel"
                    anchors.centerIn: parent
                    text: root.badge
                    color: root.railInk
                           ? (root.active ? root.railInk.badge : root.railInk.mutedBadge)
                           : (root.active ? Theme.accent : Theme.textSecondary)
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                }
            }
        }
    }
}
