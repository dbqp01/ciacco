import QtQuick
import QtQuick.Window
import QtQuick.Effects

Window {
    id: win
    width: 360
    height: 440
    visible: true
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool
    color: "transparent"
    title: "Ciacco floating"

    property real t: 0

    NumberAnimation on t {
        from: 0
        to: Math.PI * 2
        duration: 6000
        loops: Animation.Infinite
        running: true
    }

    Rectangle {
        id: card
        anchors.fill: parent
        radius: 24
        clip: true
        color: "#0e1016"

        Image {
            id: cover
            anchors.fill: parent
            source: "../assets/cover.jpg"
            fillMode: Image.PreserveAspectCrop
        }

        MultiEffect {
            anchors.fill: parent
            source: cover
            blurEnabled: true
            blurMax: 64
            blur: 52 / 64
            saturation: 1.35
            brightness: -0.10
            autoPaddingEnabled: false
        }

        Rectangle {
            anchors.fill: parent
            color: "#73000000"
        }

        Rectangle {
            width: 176
            height: 176
            radius: 88
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top
            anchors.topMargin: 58
            color: "transparent"
            border.width: 2
            border.color: "#7fc8ff"
            opacity: 0.22 + 0.18 * (0.5 + 0.5 * Math.sin(win.t * 1.6))
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top
            anchors.topMargin: 112
            text: "♪"
            color: "#eaf6ff"
            font.pixelSize: 64
            opacity: 0.85
        }

        Text {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: 270
            horizontalAlignment: Text.AlignHCenter
            text: "Nocturne"
            color: "#ffffff"
            font.pixelSize: 26
            font.bold: true
            font.family: "Segoe UI"
        }

        Text {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: 304
            horizontalAlignment: Text.AlignHCenter
            text: "Ciacco · Live session"
            color: "#a8bdd8"
            font.pixelSize: 14
            font.family: "Segoe UI"
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 22
            height: 34
            radius: 17
            color: "#26ffffff"

            Rectangle {
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: parent.width * (0.35 + 0.25 * (0.5 + 0.5 * Math.sin(win.t)))
                radius: 17
                color: "#66bfe8ff"
            }

            Text {
                anchors.centerIn: parent
                text: "▶"
                color: "#ffffff"
                font.pixelSize: 15
            }
        }
    }
}
