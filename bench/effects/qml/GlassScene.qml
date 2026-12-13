import QtQuick
import QtQuick.Effects

Item {
    id: scene
    property int glassCount: 9

    component GlassPanel: Item {
        id: panel
        property real blurPx: 12
        property real sat: 1.0
        property real tint: 0.08
        property real radiusPx: 16
        property string label: ""

        ShaderEffectSource {
            id: captured
            anchors.fill: parent
            sourceItem: contentLayer
            sourceRect: Qt.rect(panel.x, panel.y, panel.width, panel.height)
            live: true
        }

        MultiEffect {
            anchors.fill: parent
            source: captured
            blurEnabled: true
            blurMax: 64
            blur: Math.min(1.0, panel.blurPx / 64.0)
            saturation: panel.sat
            autoPaddingEnabled: false
        }

        Rectangle {
            anchors.fill: parent
            radius: panel.radiusPx
            color: Qt.rgba(1, 1, 1, panel.tint)
            border.width: 1
            border.color: "#26ffffff"
        }

        Text {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.margins: 10
            text: panel.label
            color: "#eaf2ff"
            font.pixelSize: 12
            font.family: "Segoe UI"
            style: Text.Outline
            styleColor: "#80000000"
        }
    }

    Item {
        id: contentLayer
        anchors.fill: parent

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#0b0d14" }
                GradientStop { position: 0.5; color: "#11172a" }
                GradientStop { position: 1.0; color: "#070810" }
            }
        }

        GridView {
            id: grid
            anchors.fill: parent
            cellWidth: width / 5
            cellHeight: cellWidth * 0.72
            model: 45
            interactive: false
            boundsBehavior: Flickable.StopAtBounds

            delegate: Item {
                width: grid.cellWidth
                height: grid.cellHeight

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 8
                    radius: 12
                    clip: true
                    color: Qt.hsla((index * 0.137) % 1.0, 0.68, 0.48, 1.0)

                    Image {
                        anchors.fill: parent
                        source: "../assets/cover.jpg"
                        fillMode: Image.PreserveAspectCrop
                        opacity: 0.5
                    }

                    Rectangle {
                        anchors.fill: parent
                        color: "#33000000"
                    }

                    Text {
                        anchors.left: parent.left
                        anchors.bottom: parent.bottom
                        anchors.margins: 10
                        text: "Album " + index
                        color: "#ffffff"
                        font.pixelSize: 15
                        font.bold: true
                        font.family: "Segoe UI"
                    }
                }
            }

            NumberAnimation on contentY {
                from: 0
                to: Math.max(0, grid.contentHeight - grid.height)
                duration: 24000
                loops: Animation.Infinite
                running: true
            }
        }
    }

    // The nine real surfaces: 3 saturate panels + 6 plain blur panels.
    GlassPanel {
        visible: scene.glassCount > 0
        x: 0; y: 0; width: scene.width; height: 64
        blurPx: 28; sat: 1.45; tint: 0.06; radiusPx: 0
        label: "Titlebar · blur 28 · saturate 1.45"
    }

    GlassPanel {
        visible: scene.glassCount > 1
        x: 24; y: scene.height - 96; width: scene.width - 48; height: 72
        blurPx: 22; sat: 1.15; tint: 0.08; radiusPx: 18
        label: "Playback bar · blur 22 · saturate 1.15"
    }

    GlassPanel {
        visible: scene.glassCount > 2
        x: scene.width / 2 - 260; y: scene.height - 156; width: 520; height: 48
        blurPx: 18; sat: 1.20; tint: 0.08; radiusPx: 14
        label: "Bottom nav · blur 18 · saturate 1.20"
    }

    GlassPanel {
        visible: scene.glassCount > 3
        x: 64; y: 120; width: 220; height: 120
        blurPx: 6; sat: 1.0; tint: 0.09; radiusPx: 14
        label: "Home card · blur 6"
    }

    GlassPanel {
        visible: scene.glassCount > 4
        x: 320; y: 180; width: 180; height: 100
        blurPx: 4; sat: 1.0; tint: 0.10; radiusPx: 12
        label: "Folder · blur 4"
    }

    GlassPanel {
        visible: scene.glassCount > 5
        x: 1150; y: 140; width: 200; height: 120
        blurPx: 3; sat: 1.0; tint: 0.10; radiusPx: 12
        label: "Studio · blur 3"
    }

    GlassPanel {
        visible: scene.glassCount > 6
        x: 120; y: 420; width: 240; height: 140
        blurPx: 6; sat: 1.0; tint: 0.08; radiusPx: 14
        label: "Home card · blur 6"
    }

    GlassPanel {
        visible: scene.glassCount > 7
        x: 1120; y: 430; width: 240; height: 130
        blurPx: 16; sat: 1.0; tint: 0.08; radiusPx: 16
        label: "Onboarding · blur 16"
    }

    GlassPanel {
        visible: scene.glassCount > 8
        x: 600; y: 300; width: 300; height: 160
        blurPx: 14; sat: 1.0; tint: 0.08; radiusPx: 16
        label: "Settings · blur 14"
    }
}
