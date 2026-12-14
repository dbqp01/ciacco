import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property real gainDb: 0
    property string label: ""
    property real maximum: 12

    signal moved(real value)

    width: 34
    height: 168
    activeFocusOnTab: true
    Accessible.role: Accessible.Slider
    Accessible.name: label
    Accessible.description: qsTr("Ganancia") + " " + gainDb.toFixed(1) + " dB"
    Accessible.onIncreaseAction: root.commit(Math.min(root.maximum, root.gainDb + 1))
    Accessible.onDecreaseAction: root.commit(Math.max(-root.maximum, root.gainDb - 1))

    readonly property real clamped: Math.max(-maximum, Math.min(maximum, gainDb))
    readonly property real normalized: (clamped + maximum) / (maximum * 2)

    function commit(value) {
        const rounded = Math.round(Math.max(-maximum, Math.min(maximum, value)) * 2) / 2;
        root.moved(rounded);
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        text: (root.gainDb > 0 ? "+" : "") + root.gainDb.toFixed(1)
        color: root.activeFocus || sliderPointer.containsMouse ? Theme.text : Theme.textSecondary
        font.family: Theme.mono
        font.pixelSize: 10
    }

    Item {
        id: sliderArea
        anchors.top: parent.top
        anchors.topMargin: 26
        anchors.horizontalCenter: parent.horizontalCenter
        width: 18
        height: 112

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
            anchors.centerIn: parent
            width: 3
            height: parent.height
            radius: 1
            color: Theme.active
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 1
            height: parent.height
            color: Theme.border
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 19
            height: 1
            y: parent.height / 2
            color: Theme.borderStrong
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 3
            radius: 1
            color: Theme.accent
            y: Math.min(parent.height / 2, root.normalized * parent.height)
            height: Math.abs(root.normalized * parent.height - parent.height / 2)
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 14
            height: 8
            radius: 2
            color: Theme.accent
            border.width: 1
            border.color: Theme.borderStrong
            y: Math.max(0, Math.min(parent.height - height, root.normalized * parent.height - height / 2))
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
        color: Theme.muted
        font.family: Theme.mono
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
