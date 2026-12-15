pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// The score is internal; the index exposes only the five chapters.
Item {
    id: map
    required property bool compact
    required property bool motion
    required property bool strong
    required property int current
    required property color accent
    readonly property real laneHeight: compact ? 30 : 36
    height: compact ? 40 : 220
    objectName: "onboardingMap"
    signal selected(int marker)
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
    readonly property var stops: [1, 2, 7, 10, 15]
    readonly property var names: [qsTr("Biblioteca"), qsTr("Audio"), qsTr("Apariencia"), qsTr("Letras"), qsTr("Conexiones")]
    readonly property int activeChapter: current >= 14 ? 4 : Math.max(0, score[current]?.page || 0)
    signal chapterSelected(int chapter)
    Repeater {
        model: map.stops
        delegate: GestureButton {
            id: tab
            readonly property bool selected: map.activeChapter === index
            required property int index
            objectName: "onboardingChapter-" + index
            x: map.compact ? index * map.width / 5 : 0
            y: map.compact ? 0 : index * 44
            width: map.compact ? map.width / 5 : map.width
            height: 40
            text: map.names[index]
            textCue: false
            Accessible.role: Accessible.PageTab
            Accessible.selected: tab.selected
            onClicked: map.chapterSelected(index)
            contentItem: Text {
                color: tab.selected ? map.accent : Theme.textSecondary
                text: parent.text
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: map.compact ? Text.AlignHCenter : Text.AlignLeft
                font.family: Theme.font
                font.pixelSize: map.compact ? 12 : 14
                font.weight: tab.selected ? 700 : 500
            }
            background: Rectangle {
                radius: 6
                color: parent.hovered ? Theme.hover : "transparent"
                border.width: parent.visualFocus ? 1 : 0
                border.color: Theme.focusRing
            }
        }
    }
}
