pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Keep every stop discoverable at the minimum window size. One shared score
// drives the map, keyboard arrows and the main action, not a second menu.
Item {
    id: map
    required property bool compact
    required property bool motion
    required property bool strong
    required property int current
    required property color accent
    readonly property real laneHeight: compact ? 30 : 36
    height: laneHeight * 2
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
        { id: "review", name: qsTr("Resumen"), page: 6, topic: 0 }
    ]
    readonly property int split: 10
    readonly property int last: score.length - 1
    readonly property var lanes: [score.slice(0, split), score.slice(split)]
    FontMetrics {
        id: metrics
        font.family: Theme.font
        font.weight: 610
        font.pixelSize: map.compact ? 13 : 14
    }
    function extents(points) {
        const sizes = points.map(p => Math.ceil(metrics.advanceWidth(p.name)));
        const spare = (width - sizes.reduce((sum, w) => sum + w, 0)) / sizes.length;
        let x = 0;
        return sizes.map(w => {
            const r = { x, w: w + spare, text: w };
            x += r.w;
            return r;
        });
    }
    readonly property var sizes: [extents(lanes[0]), extents(lanes[1])]
    readonly property int row: current >= split ? 1 : 0
    readonly property var place: sizes[row][current - row * split] || sizes[0][0]
    Repeater {
        model: map.score
        GestureButton {
            id: stop
            required property int index
            required property var modelData
            objectName: "onboardingStop-" + modelData.id
            readonly property int lane: index >= map.split ? 1 : 0
            readonly property var bounds: map.sizes[lane][index - lane * map.split]
            readonly property bool current: map.current === index
            readonly property bool divider: index !== 0 && index !== map.split
                && modelData.page !== map.score[index - 1].page
            x: bounds.x; width: bounds.w
            y: lane * map.laneHeight; height: map.laneHeight
            text: modelData.name
            textCue: false
            focusPolicy: Qt.StrongFocus
            padding: 0
            Accessible.name: text
            Accessible.role: Accessible.PageTab
            Accessible.selected: current
            Accessible.description: qsTr("Paso %1 de %2").arg(index + 1).arg(map.score.length)
            onClicked: if (!current) map.selected(index)
            Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
            Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            background: Rectangle {
                radius: 8
                color: stop.down ? Theme.hover : "transparent"
                border.width: stop.visualFocus ? 2 : 0
                border.color: Theme.focusRing
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: stop.divider
                    width: 1; height: 11
                    color: Theme.glassBorderStrong
                }
            }
            contentItem: Text {
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                font.family: Theme.font
                font.weight: stop.current ? 610 : 460
                font.pixelSize: metrics.font.pixelSize
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: 11
                textFormat: Text.PlainText
                text: stop.text
                color: stop.current || map.strong ? Theme.text : stop.hovered ? map.accent : Theme.textSecondary
                Behavior on color { ColorAnimation { duration: map.motion ? 130 : 0 } }
                transform: Translate {
                    y: stop.hovered && map.motion && !stop.down ? -1.8 : 0
                    Behavior on y { NumberAnimation { duration: map.motion ? 170 : 0; easing.type: Easing.OutCubic } }
                }
            }
        }
    }
    Rectangle {
        x: map.place.x + (map.place.w - width) / 2
        y: (map.row + 1) * map.laneHeight - height
        width: map.place.text
        height: 2; radius: 1
        color: map.accent
        Behavior on x { NumberAnimation { duration: map.motion ? 300 : 0; easing.type: Easing.OutCubic } }
        Behavior on y { NumberAnimation { duration: map.motion ? 200 : 0; easing.type: Easing.OutCubic } }
        Behavior on width { NumberAnimation { duration: map.motion ? 260 : 0; easing.type: Easing.OutCubic } }
    }
}
