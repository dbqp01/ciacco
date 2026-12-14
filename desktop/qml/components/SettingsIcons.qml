pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

Row {
    id: group
    objectName: "settingsIcons"
    spacing: 8
    Accessible.role: Accessible.Grouping
    Accessible.name: qsTr("Iconos")
    signal chosen(string family)

    function choose(index) {
        const option = choices.itemAt(index);
        if (!option) return;
        option.forceActiveFocus(Qt.TabFocusReason);
        if (!option.selected) chosen(option.modelData.key);
    }

    Repeater {
        id: choices
        model: [
            { key: "line", label: qsTr("Línea"), description: qsTr("Contornos finos, estilo original") },
            { key: "solid", label: qsTr("Sólido"), description: qsTr("Siluetas de alto contraste") },
            { key: "duo", label: qsTr("Dúo"), description: qsTr("Contorno con relleno translúcido") }
        ]

        Rectangle {
            id: option
            required property int index
            required property var modelData
            readonly property bool selected: modelData.key === Theme.iconFamily
            objectName: "iconFamily-" + modelData.key
            width: Math.max(1, (group.width + group.spacing) / choices.model.length - group.spacing)
            height: 76
            radius: 10
            color: selected ? Theme.active : hover.hovered ? Theme.hover : Theme.glassInput
            border.color: activeFocus ? "transparent" : selected ? Theme.textSecondary : Theme.glassBorderStrong
            Behavior on color { ColorAnimation { duration: Theme.controlFade } }

            activeFocusOnTab: selected
            Accessible.role: Accessible.RadioButton
            Accessible.name: modelData.label
            Accessible.description: modelData.description
            Accessible.focusable: true
            Accessible.focused: activeFocus
            Accessible.checkable: true
            Accessible.checked: selected
            Accessible.onPressAction: group.choose(index)
            Accessible.onToggleAction: group.choose(index)

            Row {
                id: sample
                anchors.horizontalCenter: parent.horizontalCenter
                y: 13
                spacing: option.width < 120 ? 4 : 10
                Repeater {
                    model: ["home", "album", "music"]
                    AppIcon {
                        required property int index
                        required property string modelData
                        name: modelData
                        family: option.modelData.key
                        width: Math.min(24, Math.max(12, Math.floor((option.width - 2 * sample.spacing - 12) / 3)))
                        height: width
                        color: Theme.text
                        scale: !Theme.controlMotion ? 1 : tap.pressed ? 0.91
                             : hover.hovered && index === 1 ? 1.14 : 1
                        Behavior on scale { NumberAnimation { duration: Theme.controlFade; easing.type: Easing.OutCubic } }
                    }
                }
            }

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                y: 42
                text: option.modelData.label
                color: option.selected ? Theme.text : Theme.textSecondary
                font.family: Theme.font
                font.weight: option.selected ? 600 : 500
                font.pixelSize: 12
                Accessible.ignored: true
            }

            // The short rule identifies the current choice without relying on
            // an accent color. The *outer* ring independently tracks focus.
            Rectangle {
                id: rule
                anchors.horizontalCenter: parent.horizontalCenter
                y: 65
                height: 3
                width: 24
                radius: height / 2
                color: Theme.text
                transform: Scale {
                    origin.x: rule.width / 2
                    xScale: option.selected ? 1 : 0
                    Behavior on xScale { NumberAnimation { duration: Theme.controlFade; easing.type: Easing.OutQuart } }
                }
            }
            Rectangle {
                visible: option.activeFocus
                anchors.fill: parent
                anchors.margins: -3
                color: "transparent"
                radius: option.radius + 3
                border.width: 2
                border.color: Theme.focusRing
            }

            HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
            TapHandler { id: tap; onTapped: group.choose(option.index) }
            Keys.onShortcutOverride: event => {
                if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier)
                    event.accepted = true;
            }
            Keys.onPressed: event => {
                if (event.modifiers !== Qt.NoModifier) return;
                let next = index;
                switch (event.key) {
                case Qt.Key_Left: case Qt.Key_Up: next = (index + choices.count - 1) % choices.count; break;
                case Qt.Key_Right: case Qt.Key_Down: next = (index + 1) % choices.count; break;
                case Qt.Key_Home: next = 0; break;
                case Qt.Key_End: next = choices.count - 1; break;
                case Qt.Key_Enter: case Qt.Key_Return: case Qt.Key_Space: break;
                default: return;
                }
                event.accepted = true;
                group.choose(next);
            }
        }
    }
}
