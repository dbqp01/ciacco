pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// Original cover miniatures: a field, an eclipse and engraved grooves.
// Synthetic artwork and titles never refer to a library track or an online URL.
Rectangle {
    id: sleeve

    property int variation: 0
    property bool logo: false
    property bool motion: Theme.motion
    readonly property var inks: [
        ["#261341", "#f1a7c7", "#6e63db", "#ffdeb3"],
        ["#071c31", "#9de4d9", "#166c8c", "#fae289"],
        ["#371129", "#ff946f", "#b02956", "#fbe4b6"]
    ]
    readonly property var colors: inks[variation % inks.length]
    readonly property real u: width / 100
    implicitWidth: 96
    implicitHeight: width
    radius: width * .1
    gradient: Gradient {
        GradientStop { position: 0; color: sleeve.logo ? "#1e1b25" : sleeve.colors[0] }
        GradientStop { position: .72; color: sleeve.logo ? "#14131c" : sleeve.colors[2] }
        GradientStop { position: 1; color: sleeve.logo ? "#111119" : sleeve.colors[1] }
    }
    Item {
        anchors.fill: parent
        visible: !sleeve.logo
        Rectangle {
            width: parent.width * .45
            height: width
            radius: width / 2
            x: parent.width * (.35 - sleeve.variation * .07)
            y: parent.height * .19
            gradient: Gradient {
                GradientStop { position: 0; color: sleeve.colors[3] }
                GradientStop { position: 1; color: sleeve.colors[1] }
            }
            Behavior on x { NumberAnimation { duration: sleeve.motion ? 410 : 0; easing.type: Easing.OutCubic } }
        }
        Repeater {
            model: 14
            Rectangle {
                required property int index
                width: 86 * sleeve.u
                height: (19 + index * .95) * sleeve.u
                radius: height / 2
                x: 7 * sleeve.u
                y: (52 - index * 1.9) * sleeve.u
                rotation: -22 + index * 1.2 + sleeve.variation * 12
                color: "transparent"
                border.color: Qt.alpha(index < 7 ? sleeve.colors[0] : sleeve.colors[3], .87)
                border.width: Math.max(.65, sleeve.u * .74)
            }
        }
        Text {
            x: sleeve.u * 8; y: sleeve.u * 4
            color: sleeve.colors[3]
            text: ["I", "II", "III"][sleeve.variation % 3]
            font.family: Theme.editorial
            font.italic: true
            font.pixelSize: Math.max(8, Math.round(sleeve.u * 14))
        }
    }
    Item {
        anchors.centerIn: parent
        width: parent.width * .55; height: width
        visible: sleeve.logo
        Repeater {
            model: 3
            Rectangle {
                required property int index
                anchors.centerIn: parent
                width: parent.width * (1 - index * .28)
                height: width; radius: width / 2
                color: index === 2 ? "#d5b9ff" : "transparent"
                border.width: Math.max(1, sleeve.u * 2.6)
                border.color: "#edddff"
            }
        }
    }
}
