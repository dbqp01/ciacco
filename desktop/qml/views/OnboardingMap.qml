pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// Internal score; the visible surface is progress, not navigation.
Item {
    id: map
    required property bool motion
    required property int current
    required property color accent
    height: 2
    objectName: "onboardingProgress"
    Accessible.ignored: true
    readonly property var score: [
        { id: "start", name: qsTr("Inicio"), page: -1, topic: 0 },
        { id: "library", name: qsTr("Biblioteca"), page: 0, topic: 0 },
        { id: "route", name: qsTr("Salida"), page: 1, topic: 0 },
        { id: "equalizer", name: qsTr("Ecualizador"), page: 1, topic: 1 },
        { id: "gain", name: qsTr("Volumen"), page: 1, topic: 2 },
        { id: "join", name: qsTr("Fundido"), page: 1, topic: 3 },
        { id: "detail", name: qsTr("Audio avanzado"), page: 1, topic: 4 },
        { id: "themes", name: qsTr("Temas"), page: 2, topic: 0 },
        { id: "style", name: qsTr("Sinestesia"), page: 2, topic: 1 },
        { id: "strength", name: qsTr("Intensidad"), page: 2, topic: 2 },
        { id: "timed", name: qsTr("Letras"), page: 3, topic: 0 },
        { id: "align", name: qsTr("Alinear"), page: 3, topic: 1 },
        { id: "write", name: qsTr("Transcribir"), page: 3, topic: 2 },
        { id: "edit", name: qsTr("Corregir"), page: 3, topic: 3 },
        { id: "radio", name: qsTr("Plugins"), page: 4, topic: 0 },
        { id: "discord", name: "Discord", page: 5, topic: 0 },
        { id: "windows", name: "Windows", page: 5, topic: 1 },
        { id: "lan", name: qsTr("Red local"), page: 5, topic: 2 },
        { id: "artist", name: qsTr("Artistas"), page: 5, topic: 3 },
        { id: "updates", name: qsTr("Versiones"), page: 5, topic: 4 },
        { id: "overview", name: qsTr("Vista general"), page: 5, topic: 5 },
        { id: "review", name: qsTr("Resumen"), page: 6, topic: 0 }
    ]
    readonly property int last: score.length - 1
    // One editorial sequence. The remaining examples are available from the
    // relevant manual settings, but are not required to start listening.
    readonly property var route: [1, 5, 7, 8, 10, 11, 12, 13, 20, 14]
    readonly property int position: Math.max(0, route.indexOf(current))
    Rectangle {
        anchors.fill: parent
        radius: 1
        color: Theme.glassBorderStrong
        Rectangle {
            width: parent.width * (map.position + 1) / map.route.length
            height: parent.height
            radius: 1
            color: map.accent
            Behavior on width {
                enabled: map.motion
                NumberAnimation { duration: 280; easing.type: Easing.OutCubic }
            }
        }
    }
}
