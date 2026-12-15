import QtQuick
import Ciacco.Desktop

// Representative lyric pane: contrasts real word timings (A2) with the
// heuristic that estimates them from line bounds when only line times exist.
Rectangle {
    id: root

    property bool heuristic: true
    property bool motion: Theme.motion
    property bool liteMode: false
    property real beat: 0.52

    readonly property bool narrow: width < 520
    implicitHeight: layout.implicitHeight + 24
    radius: 12
    color: Theme.glassInset
    border.width: 1
    border.color: Theme.glassInsetBorder
    clip: true

    NumberAnimation on beat {
        from: 0
        to: 1
        duration: 5200
        loops: Animation.Infinite
        running: root.motion && !root.liteMode && root.visible
                 && root.Window.window !== null && root.Window.window.visible
    }

    // Simulated real alignment: word blocks separated by small pauses.
    function realFill(t) {
        const spans = [[0.0, 0.20, 0.00, 0.20],
                       [0.20, 0.60, 0.27, 0.63],
                       [0.60, 0.75, 0.69, 0.75],
                       [0.75, 0.90, 0.79, 0.87],
                       [0.90, 1.00, 0.91, 1.00]];
        for (let i = 0; i < spans.length; i++) {
            const s = spans[i];
            if (t < s[2]) return i === 0 ? 0 : spans[i - 1][3];
            if (t <= s[3]) return s[0] + (t - s[2]) / Math.max(0.0001, s[3] - s[2]) * (s[1] - s[0]);
        }
        return 1;
    }

    Column {
        id: layout
        x: 12
        y: 12
        width: parent.width - 24
        spacing: 8

        Grid {
            id: lanes
            width: parent.width
            columns: root.narrow ? 1 : 2
            columnSpacing: 12
            rowSpacing: 8
            readonly property real cellWidth: (width - (columns - 1) * columnSpacing) / columns

            Repeater {
                model: [
                    { real: true },
                    { real: false }
                ]

                Column {
                    width: lanes.cellWidth
                    spacing: 3

                    readonly property bool realLane: modelData.real
                    readonly property real fill: realLane ? root.realFill(root.beat)
                                                 : (root.heuristic ? root.beat : 1)
                    readonly property real activeAlpha: !realLane && !root.heuristic
                                                        ? 0.62 + 0.38 * Math.abs(Math.sin(root.beat * Math.PI))
                                                        : 1
                    readonly property string badge: realLane ? qsTr("A2 · sincronía pura")
                                                    : (root.heuristic ? qsTr("Heurística · estimado")
                                                                      : qsTr("Línea a línea"))

                    Row {
                        spacing: 5

                        Rectangle {
                            width: 5
                            height: 5
                            radius: 2.5
                            anchors.verticalCenter: parent.verticalCenter
                            color: realLane || root.heuristic ? Theme.accent : Theme.muted
                            opacity: realLane || root.heuristic ? 1 : 0.6
                        }
                        Text {
                            text: badge
                            color: realLane || root.heuristic ? Theme.text : Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 10
                            font.weight: 600
                            font.letterSpacing: 0.2
                        }
                    }

                    Item {
                        width: parent.width
                        height: lineBase.implicitHeight

                        Text {
                            id: lineBase
                            text: realLane ? qsTr("Cada palabra a su marca")
                                           : qsTr("Siente el ritmo en cada palabra")
                            color: Theme.text
                            opacity: 0.30
                            font.family: Theme.font
                            font.pixelSize: 13
                            font.weight: 600
                        }
                        Item {
                            width: lineBase.implicitWidth * Math.max(0, Math.min(1, fill))
                            height: parent.height
                            clip: true

                            Text {
                                text: lineBase.text
                                color: Theme.text
                                opacity: activeAlpha
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }
                        }
                    }

                    Text {
                        text: qsTr("La siguiente frase espera su turno")
                        color: Theme.text
                        opacity: 0.32
                        font.family: Theme.font
                        font.pixelSize: 11
                        font.weight: 500
                        elide: Text.ElideRight
                        width: parent.width
                    }
                }
            }
        }

        Text {
            width: parent.width
            text: root.heuristic
                  ? qsTr("Con tiempos reales (A2) cada palabra sigue su marca exacta. La heurística solo estima el reparto palabra a palabra cuando la letra únicamente trae tiempos por línea.")
                  : qsTr("Se resalta la línea completa. Si la letra trae tiempos reales por palabra (A2), se siguen respetando; la heurística queda desactivada.")
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: 11
            wrapMode: Text.WordWrap
            lineHeight: 1.2
        }
    }
}
