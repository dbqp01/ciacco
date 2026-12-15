pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Rehearsal actions and navigation deliberately use one distinct interaction:
// thread underneath a selected tab, raised ink for a selected example.
GestureButton {
    id: control

    property bool active: false
    property bool tab: false
    property bool compact: true
    property bool quiet: false
    property bool motion: Theme.motion
    property string glyph: ""
    property color accent: Theme.light ? "#633ca5" : "#d6bcff"
    readonly property color ink: !tab && active ? Theme.bg :
        active || hovered || !quiet ? Theme.text : Theme.textSecondary

    focusPolicy: Qt.StrongFocus
    padding: 0
    textCue: false
    implicitWidth: label.implicitWidth + (compact ? 20 : 28)
    implicitHeight: compact ? 36 : 42
    opacity: enabled ? 1 : .53

    Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
    Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
    HoverHandler { cursorShape: Qt.PointingHandCursor }
    background: Rectangle {
        color: !control.tab && control.active ? Theme.text
             : control.down ? Theme.active : control.hovered ? Theme.hover : "transparent"
        radius: 9
        border.width: control.visualFocus ? 2 : control.quiet || control.tab || control.active ? 0 : 1
        border.color: control.visualFocus ? Theme.focusRing : Theme.glassBorderStrong
        Behavior on color { ColorAnimation { duration: control.motion ? 145 : 0 } }
        Rectangle {
            visible: control.tab
            anchors.bottom: parent.bottom
            anchors.horizontalCenter: parent.horizontalCenter
            height: 2
            radius: 1
            width: control.active ? parent.width - 19 : 0
            color: control.accent
            Behavior on width { NumberAnimation { duration: control.motion ? 240 : 0; easing.type: Easing.OutCubic } }
        }
    }
    contentItem: Item {
        Row {
            id: label
            anchors.centerIn: parent
            spacing: 7
            AppIcon {
                visible: !!control.glyph
                width: 16; height: width
                anchors.verticalCenter: parent.verticalCenter
                name: control.glyph
                color: control.ink
                gesture: control.motion ? control.gesture : null
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: control.text
                color: control.ink
                font.family: Theme.font
                font.weight: control.active ? 600 : 470
                font.pixelSize: control.compact ? 13 : 15
                textFormat: Text.PlainText
            }
        }
    }
}
