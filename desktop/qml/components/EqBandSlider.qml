import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property real gainDb: 0
    property string label: ""
    property real maximum: 12
    property bool largeTargets: false

    signal moved(real value)

    implicitWidth: largeTargets ? 44 : 52
    implicitHeight: largeTargets ? 204 : 176
    activeFocusOnTab: true
    Accessible.role: Accessible.Slider
    Accessible.name: qsTr("Ganancia de %1").arg(label)
    Accessible.description: qsTr("Ganancia") + " " + gainDb.toFixed(1) + " dB"
    Accessible.onIncreaseAction: root.commit(Math.min(root.maximum, root.gainDb + 0.5))
    Accessible.onDecreaseAction: root.commit(Math.max(-root.maximum, root.gainDb - 0.5))

    readonly property color muted: Theme.dark ? "#949494" : Theme.muted
    readonly property color boostInk: {
        const a = Theme.luminance(Theme.accent), b = Theme.luminance(Theme.bg)
        return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) >= 4.5 ? Theme.accent : Theme.text
    }
    readonly property real clamped: Math.max(-maximum, Math.min(maximum, gainDb))
    // Screen Y grows downwards: the top is +12 dB, as in valueAt().
    readonly property real normalized: (maximum - clamped) / (maximum * 2)

    function commit(value) {
        const rounded = Math.round(Math.max(-maximum, Math.min(maximum, value)) * 2) / 2;
        root.moved(rounded);
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        text: (root.gainDb > 0 ? "+" : "") + root.gainDb.toFixed(root.gainDb % 1 ? 1 : 0)
        color: root.gainDb > 0 ? root.boostInk : root.gainDb < 0 ? Theme.textSecondary : root.muted
        font.family: "Segoe UI"
        font.pixelSize: 11
        font.weight: root.gainDb > 0 ? Font.DemiBold : Font.Normal
    }

    Item {
        id: sliderArea
        objectName: "eqBandRail"
        anchors.centerIn: parent
        width: root.largeTargets ? 44 : 24
        height: root.largeTargets ? 152 : 126

        MouseArea {
            id: sliderPointer
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            preventStealing: true

            function valueAt(y) {
                return (0.5 - Math.max(0, Math.min(1, y / sliderArea.height))) * root.maximum * 2;
            }

            onPressed: function (mouse) {
                root.forceActiveFocus();
                root.commit(valueAt(mouse.y));
            }
            onPositionChanged: function (mouse) {
                if (pressed) {
                    root.commit(valueAt(mouse.y));
                }
            }
            onWheel: function (wheel) {
                root.commit(root.gainDb + (wheel.angleDelta.y > 0 ? 0.5 : -0.5));
            }
        }

        Rectangle {
            id: track
            anchors.centerIn: parent
            width: root.largeTargets ? 6 : 4
            height: parent.height
            radius: width / 2
            color: Theme.borderStrong
        }

        Rectangle {
            anchors.centerIn: parent
            width: track.width + 8
            height: 1
            color: Theme.borderStrong
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            width: track.width
            height: (1 - root.normalized) * parent.height
            radius: width / 2
            color: Theme.accent
        }

        Rectangle {
            objectName: "eqBandThumb"
            anchors.horizontalCenter: parent.horizontalCenter
            width: root.largeTargets ? 20 : 13
            height: width
            radius: width / 2
            color: Theme.text
            y: root.normalized * parent.height - height / 2
            scale: sliderPointer.containsMouse || root.activeFocus ? 1.2 : 1
            Behavior on scale {
                NumberAnimation { duration: Theme.motion ? 120 : 0; easing.type: Easing.OutQuart }
            }
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: -3
            radius: 4
            color: "transparent"
            border.width: 1
            border.color: Theme.accentRing
            visible: root.activeFocus
        }
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        text: root.label
        color: root.muted
        font.family: "Segoe UI"
        font.pixelSize: 11
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Up || event.key === Qt.Key_Right) {
            root.commit(Math.min(root.maximum, root.gainDb + 0.5));
            event.accepted = true;
        } else if (event.key === Qt.Key_Down || event.key === Qt.Key_Left) {
            root.commit(Math.max(-root.maximum, root.gainDb - 0.5));
            event.accepted = true;
        } else if (event.key === Qt.Key_Home) {
            root.commit(root.maximum);
            event.accepted = true;
        } else if (event.key === Qt.Key_End) {
            root.commit(-root.maximum);
            event.accepted = true;
        }
    }
}
