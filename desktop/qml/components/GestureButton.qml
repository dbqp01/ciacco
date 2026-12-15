import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Retain the native Button's interaction, shortcuts, focus and accessible role.
// The artwork may consume gesture directly instead of a text cue.
Button {
    id: control
    property bool panelOpen: false
    property bool textCue: true
    readonly property alias gesture: score

    hoverEnabled: true
    ButtonGesture {
        id: score
        anchors.fill: parent
        z: 2
        hovered: control.hovered
        held: control.down
        panelOpen: control.panelOpen
        cue: control.textCue
    }
    Connections {
        target: control
        function onClicked() { score.activate(); }
    }
}
