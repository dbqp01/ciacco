import QtQuick
import Ciacco.Desktop

// Miniature of the 10-band curve so enabling the EQ visibly changes the panel.
Rectangle {
    id: root

    property var bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    property bool eqEnabled: false
    property bool loudness: true
    property string preset: "Flat"
    property bool motion: Theme.motion
    property bool liteMode: false
    property real pulse: 0.55

    implicitHeight: 82
    radius: 12
    color: Theme.glassInset
    border.width: 1
    border.color: Theme.glassInsetBorder
    clip: true

    NumberAnimation on pulse {
        from: 0
        to: 1
        duration: 1800
        loops: Animation.Infinite
        running: root.motion && !root.liteMode && root.eqEnabled && root.visible
                 && root.Window.window !== null && root.Window.window.visible
    }

    Column {
        x: 12
        y: 9
        width: parent.width - 24
        spacing: 4

        Row {
            spacing: 8

            Text {
                text: root.preset
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 11
                font.weight: 600
            }
            Text {
                text: root.eqEnabled ? qsTr("Activo") : qsTr("Desactivado")
                color: root.eqEnabled ? Theme.success : Theme.muted
                font.family: Theme.font
                font.pixelSize: 10
                font.weight: 500
            }
            Text {
                visible: root.loudness
                text: qsTr("· Loudness ISO 226")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 10
            }
        }

        Item {
            width: parent.width
            height: 46

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                height: 1
                color: Theme.border
            }

            Row {
                anchors.fill: parent

                Repeater {
                    model: 10

                    Item {
                        required property int index
                        width: parent.width / 10
                        height: parent.height

                        readonly property real rawGain: {
                            const list = root.bands;
                            if (!list) return 0;
                            if (typeof list.length === "number" && list.length >= 10)
                                return Number(list[index] || 0);
                            return Number(list[index] ?? list[String(index)] ?? 0);
                        }
                        readonly property real gain: Math.max(-12, Math.min(12, rawGain))

                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: Math.min(12, parent.width * 0.42)
                            height: Math.max(4, Math.abs(parent.gain) * 1.35 + 4)
                            radius: width / 2
                            y: parent.gain >= 0 ? parent.height / 2 - height
                                                : parent.height / 2
                            color: root.eqEnabled ? Theme.accent : Theme.textSecondary
                            opacity: root.eqEnabled ? 0.82 + root.pulse * 0.18 : 0.34
                            Behavior on height { NumberAnimation { duration: Theme.motion ? 220 : 0; easing.type: Easing.OutCubic } }
                            Behavior on y { NumberAnimation { duration: Theme.motion ? 220 : 0; easing.type: Easing.OutCubic } }
                            Behavior on opacity { NumberAnimation { duration: Theme.motion ? 180 : 0 } }
                        }
                    }
                }
            }
        }
    }
}
