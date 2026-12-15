import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

MenuItem {
    id: control
    readonly property alias gesture: score

    hoverEnabled: true
    ButtonGesture {
        id: score
        anchors.fill: parent
        z: 2
        hovered: control.hovered || control.highlighted
        held: control.down
        panelOpen: control.subMenu?.opened ?? false
        cue: true
        ink: control.highlighted ? control.palette.highlightedText : Theme.ink
    }
    Connections {
        target: control
        function onTriggered() { score.activate(); }
    }
}
