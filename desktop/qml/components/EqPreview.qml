pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// Read-only monitor of the real ten-band profile. The curve changes with the
// profile, never a timer; editing stays in the advanced equalizer.
Item {
    id: root

    required property var bands
    required property bool applied
    required property string preset
    required property bool motion
    readonly property var frequencies: ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"]
    readonly property color ink: Theme.foregroundOn(Theme.accent, [Theme.bg, Theme.elevated], 4.7, Theme.text)
    readonly property color low: Theme.light ? "#633ca5" : "#d6bcff"
    readonly property color high: Theme.light ? "#066858" : "#83ebd9"
    implicitHeight: 236
    Accessible.role: Accessible.Graphic
    Accessible.name: qsTr("Ecualizador de diez bandas: %1").arg(preset)
    Accessible.description: frequencies.map((freq, i) => freq + " Hz: " + gain(i).toFixed(1) + " dB").join(", ")

    function gain(index) {
        const value = Number(bands?.[index] ?? 0);
        return isFinite(value) ? Math.max(-12, Math.min(12, value)) : 0;
    }

    Text {
        id: title
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        text: root.preset
        textFormat: Text.PlainText
        elide: Text.ElideRight
        color: Theme.text
        font.family: Theme.editorial
        font.italic: true
        font.pixelSize: 27
    }

    Item {
        id: plot
        anchors.top: title.bottom
        anchors.bottom: labels.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.topMargin: 15
        anchors.bottomMargin: 8
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width
            height: 1
            color: Theme.glassBorderStrong
        }
        Repeater {
            model: root.frequencies
            Item {
                id: channel
                required property string modelData
                required property int index
                x: index * width
                width: plot.width / 10
                height: plot.height
                readonly property real gain: root.gain(index)
                readonly property color tone: Theme.accentWash(root.low, root.high, index / 9, 1)
                readonly property bool lit: hover.hovered || root.applied
                readonly property real stepY: height * .44 / 12
                property real offset: -gain * stepY
                Behavior on offset {
                    enabled: root.motion
                    NumberAnimation { duration: 210; easing.type: Easing.OutCubic }
                }

                Rectangle {
                    anchors.centerIn: parent
                    width: 3
                    height: parent.height * .90
                    radius: 1.5
                    color: channel.lit ? Qt.alpha(channel.tone, .35) : Theme.glassBorderStrong
                    Behavior on color { ColorAnimation { duration: root.motion ? 160 : 0 } }
                }
                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 5
                    height: Math.abs(channel.offset)
                    radius: 2.5
                    y: channel.height / 2 + Math.min(0, channel.offset)
                    color: channel.lit ? channel.tone : Theme.textSecondary
                }
                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: channel.height / 2 + channel.offset - height / 2
                    width: hover.hovered ? 22 : 15
                    height: 7
                    radius: 3.5
                    color: channel.lit ? channel.tone : Theme.textSecondary
                    Behavior on width { NumberAnimation { duration: root.motion ? 145 : 0; easing.type: Easing.OutCubic } }
                }
                HoverHandler { id: hover }
            }
        }
    }

    Row {
        id: labels
        width: parent.width
        anchors.bottom: footnote.top
        anchors.bottomMargin: 8
        Repeater {
            model: root.frequencies
            Text {
                required property string modelData
                width: root.width / 10
                horizontalAlignment: Text.AlignHCenter
                text: modelData
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
            }
        }
    }

    Text {
        id: footnote
        anchors.bottom: parent.bottom
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        text: root.applied ? qsTr("Perfil activo") : qsTr("Perfil guardado, ecualizador apagado")
        color: root.applied ? root.ink : Theme.textSecondary
        font.family: Theme.font
        font.pixelSize: 13
        wrapMode: Text.WordWrap
    }
}
