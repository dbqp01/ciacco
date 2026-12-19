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

    readonly property color muted: Theme.muted
    readonly property color vividAccent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color boostInk: Theme.accentInk
    property bool pointerFocus: false
    readonly property bool showKeyFocus: activeFocus && !pointerFocus
    readonly property real clamped: Math.max(-maximum, Math.min(maximum, gainDb))
    // Screen Y grows downwards: the top is +12 dB, as in valueAt().
    readonly property real normalized: (maximum - clamped) / (maximum * 2)

    onActiveFocusChanged: if (!activeFocus) pointerFocus = false

    function commit(value) {
        const rounded = Math.round(Math.max(-maximum, Math.min(maximum, value)) * 2) / 2;
        root.moved(rounded);
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        text: (root.gainDb > 0 ? "+" : "") + root.gainDb.toFixed(root.gainDb % 1 ? 1 : 0)
        color: root.gainDb > 0 ? root.boostInk : root.gainDb < 0 ? Theme.textSecondary : root.muted
        font.family: Theme.mono
        font.pixelSize: 11
        font.weight: root.gainDb > 0 ? Font.DemiBold : Font.Normal
        font.features: { "tnum": 1 }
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
                root.pointerFocus = true;
                root.forceActiveFocus(Qt.MouseFocusReason);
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
            color: Theme.glassBorderStrong
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            width: track.width
            height: (1 - root.normalized) * parent.height
            radius: width / 2
            color: root.vividAccent
        }

        Rectangle {
            id: thumb
            objectName: "eqBandThumb"
            anchors.horizontalCenter: parent.horizontalCenter
            width: root.largeTargets ? 20 : 13
            height: width
            radius: width / 2
            color: sliderPointer.pressed ? root.vividAccent : Theme.text
            border.width: sliderPointer.pressed ? 0 : 1
            border.color: Theme.glassBorderStrong
            y: root.normalized * parent.height - height / 2
            transform: Scale {
                origin.x: thumb.width / 2
                origin.y: thumb.height / 2
                xScale: sliderPointer.pressed ? 1.3 : (sliderPointer.containsMouse || root.showKeyFocus ? 1.18 : 1.0)
                yScale: xScale
                Behavior on xScale {
                    NumberAnimation {
                        duration: Theme.motion ? 170 : 0
                        easing.type: Easing.OutBack
                        easing.overshoot: 1.3
                    }
                }
            }
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: -3
            radius: 4
            color: "transparent"
            border.width: 1
            border.color: Theme.accentRing
            visible: root.showKeyFocus
        }
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        text: root.label
        color: root.muted
        font.family: Theme.font
        font.pixelSize: 11
        font.features: { "tnum": 1 }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Up || event.key === Qt.Key_Right) {
            root.pointerFocus = false;
            root.commit(Math.min(root.maximum, root.gainDb + 0.5));
            event.accepted = true;
        } else if (event.key === Qt.Key_Down || event.key === Qt.Key_Left) {
            root.pointerFocus = false;
            root.commit(Math.max(-root.maximum, root.gainDb - 0.5));
            event.accepted = true;
        } else if (event.key === Qt.Key_Home) {
            root.pointerFocus = false;
            root.commit(root.maximum);
            event.accepted = true;
        } else if (event.key === Qt.Key_End) {
            root.pointerFocus = false;
            root.commit(-root.maximum);
            event.accepted = true;
        }
    }
}
