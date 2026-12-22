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
    // The rail has glass, a traveling selection and a diffuse shadow.
    // Other call sites can still use AppIcon's single-surface fallback.
    property var railInk: null
    // A mouse press on the already focused button does not change Qt's
    // focusReason. Keep the key cue separate from the travelling selection.
    property bool pointerFocus: false
    readonly property bool keyboardCue: visualFocus && !pointerFocus
    PointHandler { onActiveChanged: if (active) root.pointerFocus = true }
    onActiveFocusChanged: if (!activeFocus) pointerFocus = false
    Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }

    height: compact ? 44 : 38
    hoverEnabled: true
    padding: 0
    horizontalPadding: 0
    focusPolicy: Qt.StrongFocus
    Accessible.name: badge.length ? text + " · " + badge : text
    Accessible.selected: root.active
    ToolTip.visible: (compact || caption.truncated) && ((hovered && !active) || keyboardCue)
    ToolTip.text: Accessible.name
    ToolTip.delay: 420
    textCue: !glyphVisible

    // Space belongs to the button only on keyboard focus, never after a mouse click.
    Keys.onShortcutOverride: function(event) {
        if (event.key === Qt.Key_Space && !root.pointerFocus) event.accepted = true;
    }
    Keys.onReturnPressed: clicked()
    Keys.onEnterPressed: clicked()

    // Pose tuple: horizontal and vertical offsets, rotation in degrees, and scale.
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
        border.width: root.keyboardCue && (root.glyph !== "settings" || root.railInk?.focusWidth > 2)
                      ? (root.railInk?.focusWidth ?? 2) : 0
        border.color: root.railInk?.focus ?? Theme.focusRing
        Rectangle {
            objectName: "railSettingsKeyCue"
            visible: root.glyph === "settings" && root.keyboardCue && parent.border.width === 0
            x: root.compact ? (parent.width - width) / 2 : 42
            y: parent.height - (root.compact ? 2 : 6)
            width: root.compact ? 18 : 43
            height: 2
            radius: 1
            color: root.railInk?.focus ?? Theme.focusRing
        }
        Behavior on color { ColorAnimation { duration: Theme.durFast } }
    }

    contentItem: Item {
        scale: 1 - 0.035 * root.gesture.pressImpulse + 0.015 * root.gesture.hoverImpulse
        opacity: root.railInk && !root.enabled ? .48 : 1
        AppIcon {
            objectName: "railNavGlyph"
            gesture: root.gesture
            visible: root.glyphVisible
            width: 18
            height: 18
            x: root.compact ? (parent.width - width) / 2 : 12
            y: root.compact ? 4 : (parent.height - height) / 2
            name: root.glyph
            surface: root.railInk ? "transparent" : (root.active ? Qt.tint(Theme.side, Theme.navActive) : Theme.side)
            strokeWidth: root.active ? 2.2 : 1.8
            color: root.railInk
                   ? (root.active ? root.railInk.activeGlyph : root.hovered ? root.railInk.hoveredGlyph : root.railInk.glyph)
                   : (root.active ? Theme.vividAccent(Theme.accent, Theme.dark) : root.hovered ? Theme.text : Theme.muted)
            scale: root.pose[3]
            rotation: root.pose[2]
            transform: [
                Scale {
                    origin.x: 9
                    origin.y: 9
                    xScale: 1 + 0.07 * root.gesture.hoverImpulse - 0.08 * root.gesture.pressImpulse
                    yScale: xScale
                },
                Translate {
                    x: root.pose[0]
                    y: root.pose[1]
                    Behavior on x { Gesture {} }
                    Behavior on y { Gesture {} }
                }
            ]
            Behavior on scale { Gesture {} }
            Behavior on rotation { Gesture {} }
            Behavior on color { enabled: !root.railInk; ColorAnimation { duration: Theme.durFast } }
        }

        Text {
            id: caption
            objectName: "railNavTitle"
            anchors.left: parent.left
            anchors.leftMargin: root.compact ? 1 : 42
            anchors.right: root.compact ? parent.right : trailingSlot.left
            anchors.rightMargin: root.compact ? 1 : 4
            y: root.compact ? 23 : (parent.height - height) / 2
            horizontalAlignment: root.compact ? Text.AlignHCenter : Text.AlignLeft
            fontSizeMode: root.compact ? Text.HorizontalFit : Text.FixedSize
            minimumPixelSize: 10
            text: root.text
            textFormat: Text.PlainText
            color: root.railInk ? (root.active || root.hovered ? root.railInk.title : root.railInk.mutedTitle)
                                : (root.active || root.hovered ? Theme.text : Theme.textSecondary)
            font.family: "Segoe UI"
            font.pixelSize: root.compact ? 11 : 14
            font.weight: root.compact ? (root.active ? 600 : 400) : (root.active ? 700 : 600)
            elide: Text.ElideRight
            transform: Translate {
                x: Theme.motion && root.hovered ? 2 : 0
                Behavior on x { NumberAnimation { duration: Theme.motion ? 220 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.5 } }
            }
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
                color: root.railInk?.dot ?? (root.active ? Theme.vividAccent(Theme.accent, Theme.dark) : Theme.success)
            }

            Rectangle {
                objectName: "railBadge"
                visible: root.badge.length > 0 && !root.compact
                width: badgeLabel.implicitWidth + 10
                height: 18
                radius: 9
                color: root.active ? (root.railInk?.badgeFill ?? Theme.accentSoft) : Theme.hover
                border.color: root.active ? Theme.navActiveBorder : Theme.border

                Text {
                    id: badgeLabel
                    objectName: "railBadgeLabel"
                    anchors.centerIn: parent
                    text: root.badge
                    color: root.railInk ? (root.active ? root.railInk.badge : root.railInk.mutedBadge)
                                        : (root.active ? Theme.vividAccent(Theme.accent, Theme.dark) : Theme.muted)
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                }
            }
        }
    }
}
