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
    readonly property int tabHeight: compact ? 32 : 37
    height: tabHeight + 30
    property real dragAmount: 0
    readonly property real preview: motion ? dragAmount : 0
    readonly property real fractionalIndex: Math.max(0, Math.min(4, activeChapter - dragAmount / 145))
    signal dragComplete(int direction)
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
            x: index * map.width / 5
            width: map.width / 5
            height: map.tabHeight
            text: map.names[index]
            textCue: false
            Accessible.role: Accessible.PageTab
            Accessible.selected: tab.selected
            onClicked: map.chapterSelected(index)
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Left || event.key === Qt.Key_Right) {
                    map.chapterSelected(Math.max(0, Math.min(4, index + (event.key === Qt.Key_Right ? 1 : -1))));
                    event.accepted = true;
                }
            }
            contentItem: Text {
                color: tab.selected ? map.accent : Theme.textSecondary
                text: parent.text
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: Text.AlignHCenter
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
    Rectangle {
        y: map.tabHeight
        width: parent.width
        height: 1
        color: Theme.glassBorderStrong
        Rectangle {
            width: parent.width / 5
            x: width * map.fractionalIndex
            height: 2
            radius: 1
            color: map.accent
            Behavior on x {
                enabled: map.motion && !swipe.active
                NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
            }
        }
    }
    Item {
        objectName: "onboardingChapterDrag"
        y: map.tabHeight + 2
        width: parent.width
        height: 28
        Text {
            anchors.centerIn: parent
            text: qsTr("%1 de 5    ·    Arrastra para avanzar o volver").arg(map.activeChapter + 1)
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 11
        }
        HoverHandler { cursorShape: swipe.active ? Qt.ClosedHandCursor : Qt.OpenHandCursor }
        DragHandler {
            id: swipe
            target: null
            xAxis.enabled: true
            yAxis.enabled: false
            onActiveTranslationChanged: {
                if (!active) return;
                const dx = activeTranslation.x;
                const bounded = (map.activeChapter === 0 && dx > 0) || (map.activeChapter === 4 && dx < 0);
                map.dragAmount = Math.max(-145, Math.min(145, dx * (bounded ? .18 : 1)));
            }
            onActiveChanged: {
                if (active) map.dragAmount = 0;
                else {
                    const move = Math.abs(map.dragAmount) >= 52 ? (map.dragAmount < 0 ? 1 : -1) : 0;
                    map.dragAmount = 0;
                    if (move) map.dragComplete(move);
                }
            }
        }
    }
}
