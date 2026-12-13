import QtQuick

Item {
    id: root

    property real value: 0
    property color trackColor: "#33ffffff"
    property color fillColor: "#ededed"
    property bool hovered: false

    signal seeked(real fraction)

    implicitHeight: 18

    Rectangle {
        id: track
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: root.hovered ? 5 : 3
        radius: height / 2
        color: root.trackColor
        Behavior on height {
            NumberAnimation { duration: 110; easing.type: Easing.OutCubic }
        }
    }

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, Math.min(1, root.value)) * track.width
        height: track.height
        radius: track.radius
        color: root.fillColor
    }

    Rectangle {
        width: 8
        height: 8
        radius: 4
        color: root.fillColor
        anchors.verticalCenter: parent.verticalCenter
        x: Math.max(0, Math.min(track.width - width, root.value * track.width - width / 2))
        opacity: root.hovered ? 1 : 0
        scale: root.hovered ? 1 : 0.4
        visible: opacity > 0
        Behavior on opacity {
            NumberAnimation { duration: 110 }
        }
        Behavior on scale {
            NumberAnimation { duration: 110; easing.type: Easing.OutCubic }
        }
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        onEntered: root.hovered = true
        onExited: root.hovered = false
        onPressed: function (mouse) { root.seeked(Math.max(0, Math.min(1, mouse.x / root.width))) }
        onPositionChanged: function (mouse) {
            if (pressed)
                root.seeked(Math.max(0, Math.min(1, mouse.x / root.width)))
        }
        onClicked: function (mouse) { root.seeked(Math.max(0, Math.min(1, mouse.x / root.width))) }
    }
}
