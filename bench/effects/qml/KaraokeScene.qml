import QtQuick

Item {
    id: scene

    property real progress: 0
    property real phase: 0

    NumberAnimation on progress {
        from: 0
        to: 1
        duration: 9000
        loops: Animation.Infinite
        running: true
    }

    Image {
        anchors.fill: parent
        source: "../assets/cover.jpg"
        fillMode: Image.PreserveAspectCrop
        opacity: 0.22
    }

    Rectangle {
        anchors.fill: parent
        color: "#cc05070c"
    }

    Column {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -Math.min(40, parent.height * 0.06)
        width: parent.width * 0.84
        spacing: 30

        Repeater {
            model: [
                { txt: "夜明けの光が街を染めて", rtl: false, size: 48, family: "Yu Gothic UI" },
                { txt: "我们都在寻找那一束光", rtl: false, size: 48, family: "Microsoft YaHei UI" },
                { txt: "نبحث عن الضوء في كل مكان", rtl: true, size: 44, family: "Segoe UI" },
                { txt: "we are looking for the light", rtl: false, size: 42, family: "Segoe UI" }
            ]

            delegate: Item {
                id: lineRow
                width: parent.width
                height: Math.max(dimText.implicitHeight, 52) + 10

                property int bakedCount: 0

                Text {
                    id: dimText
                    z: 0
                    anchors.centerIn: parent
                    text: modelData.txt
                    color: "#4dffffff"
                    font.pixelSize: modelData.size
                    font.family: modelData.family
                }

                Text {
                    id: brightText
                    z: 1
                    anchors.centerIn: parent
                    text: modelData.txt
                    color: "#ffffff"
                    font.pixelSize: modelData.size
                    font.family: modelData.family
                }

                // Both text layers are baked once and blended in one shader, so
                // the feather wipe no longer depends on QML stacking order.
                ShaderEffect {
                    id: brightLine
                    z: 2
                    anchors.centerIn: parent
                    width: Math.ceil(dimText.implicitWidth)
                    height: Math.ceil(dimText.implicitHeight)
                    fragmentShader: "../shaders/karaoke.frag.qsb"
                    visible: bakedDim.status === Image.Ready
                             && bakedBright.status === Image.Ready

                    property variant dimTex: Image {
                        id: bakedDim
                        source: ""
                        asynchronous: false
                    }
                    property variant brightTex: Image {
                        id: bakedBright
                        source: ""
                        asynchronous: false
                    }

                    property color uParams: Qt.rgba(
                        Math.min(1.0, Math.max(0.0, scene.progress * 1.35 - index * 0.09)),
                        8.0 / Math.max(1.0, width),
                        modelData.rtl ? 1.0 : 0.0,
                        1.0)
                }

                Timer {
                    interval: 300
                    running: true
                    repeat: false
                    onTriggered: {
                        var grabSize = Qt.size(dimText.implicitWidth, dimText.implicitHeight)
                        dimText.grabToImage(function(result) {
                            bakedDim.source = result.url
                            bakedDim.width = result.width
                            bakedDim.height = result.height
                            lineRow.bakedCount++
                        }, grabSize)
                        brightText.grabToImage(function(result) {
                            bakedBright.source = result.url
                            bakedBright.width = result.width
                            bakedBright.height = result.height
                            lineRow.bakedCount++
                        }, grabSize)
                    }
                }

                onBakedCountChanged: {
                    if (bakedCount >= 2) {
                        dimText.visible = false
                        brightText.visible = false
                    }
                }
            }
        }
    }

    // Wavy progress bar, GPU shader. The Canvas version repainted at 60 Hz
    // with shadowBlur and cost ~90% CPU; this is the production substitute.
    Item {
        id: waveBox
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 48
        width: parent.width * 0.72
        height: 76

        ShaderEffect {
            anchors.fill: parent
            fragmentShader: "../shaders/wave.frag.qsb"
            property color uParams: Qt.rgba(
                scene.progress,
                scene.phase,
                0.08 + 0.14 * scene.progress * (0.6 + 0.4 * Math.sin(scene.phase * 2)),
                width / height)
        }
    }

    NumberAnimation on phase {
        from: 0
        to: Math.PI * 2
        duration: 4000
        loops: Animation.Infinite
        running: true
    }
}
