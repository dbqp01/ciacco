import QtQuick
import QtQuick.Window

Window {
    id: root
    width: benchWidth
    height: benchHeight
    visible: true
    color: "#08090d"
    title: "Ciacco effects bench — " + scene

    property string scene: benchScene
    property string statsText: "starting…"
    property bool pythonAudio: benchPythonAudio
    property int glassCount: benchGlassCount
    property real kick: 0.35
    property real low: 0.45
    property real mid: 0.30
    property real high: 0.20
    property real t: 0

    Timer {
        interval: 16
        running: !root.pythonAudio && root.scene !== "blank"
        repeat: true
        onTriggered: {
            root.t += 0.016
            root.kick = 0.5 + 0.5 * Math.sin(root.t * 7.1)
            root.low  = 0.5 + 0.5 * Math.sin(root.t * 1.7 + 1.0)
            root.mid  = 0.5 + 0.5 * Math.sin(root.t * 3.3 + 2.0)
            root.high = 0.5 + 0.5 * Math.sin(root.t * 11.0 + 3.0)
        }
    }

    Loader {
        anchors.fill: parent
        sourceComponent: {
            switch (root.scene) {
            case "bloom":   return bloomComp
            case "glass":   return glassComp
            case "karaoke": return karaokeComp
            case "blank":   return blankComp
            default:        return floatComp
            }
        }
    }

    Component {
        id: bloomComp
        BloomScene {
            anchors.fill: parent
            t: root.t
            kick: root.kick
            low: root.low
            mid: root.mid
            high: root.high
        }
    }

    Component {
        id: glassComp
        GlassScene {
            anchors.fill: parent
            glassCount: root.glassCount
        }
    }

    Component {
        id: karaokeComp
        KaraokeScene {
            anchors.fill: parent
        }
    }

    // Baseline: one tiny animated rect keeps the render loop running, so the
    // RAM/CPU floor is comparable to the other scenes without scene work.
    Component {
        id: blankComp
        Item {
            anchors.fill: parent
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#0d1018" }
                    GradientStop { position: 1.0; color: "#05060a" }
                }
            }
            Rectangle {
                width: 4
                height: 4
                color: "#1a2233"
                NumberAnimation on opacity {
                    from: 0.0
                    to: 1.0
                    duration: 1000
                    loops: Animation.Infinite
                }
            }
        }
    }

    Component {
        id: floatComp
        Item {
            anchors.fill: parent
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#0d1018" }
                    GradientStop { position: 1.0; color: "#05060a" }
                }
            }
            Text {
                anchors.centerIn: parent
                text: "Floating window open — 360 × 440"
                color: "#8899bb"
                font.pixelSize: 22
                font.family: "Segoe UI"
            }
        }
    }

    Rectangle {
        z: 1000
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.margins: 14
        width: stats.implicitWidth + 22
        height: 32
        radius: 8
        color: "#b0000000"
        border.width: 1
        border.color: "#22ffffff"

        Text {
            id: stats
            anchors.centerIn: parent
            text: root.statsText
            color: "#d6e6ff"
            font.family: "Consolas"
            font.pixelSize: 12
        }
    }
}
