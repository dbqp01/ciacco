import QtQuick

Item {
    id: scene
    property real t: 0
    property real kick: 0
    property real low: 0
    property real mid: 0
    property real high: 0

    Image {
        id: coverImg
        source: "../assets/cover.jpg"
        visible: false
        asynchronous: false
        fillMode: Image.PreserveAspectCrop
    }

    // Full-resolution source: aurora + 28 orbs + cover tint.
    ShaderEffect {
        id: orbs
        anchors.fill: parent
        fragmentShader: "../shaders/orbs.frag.qsb"
        property color uClock: Qt.rgba((scene.t % 100.0) / 100.0, 0, 0, 1)
        property color uAudio: Qt.rgba(scene.kick, scene.low, scene.mid, scene.high)
        property vector2d uSize: Qt.vector2d(width, height)
        property variant cover: coverImg
    }

    // Quarter-resolution capture for the bloom.
    ShaderEffectSource {
        id: lowSrc
        anchors.fill: parent
        sourceItem: orbs
        live: true
        smooth: true
        textureSize: Qt.size(Math.max(1, Math.round(width / 4)), Math.max(1, Math.round(height / 4)))
    }

    // Separable blur: horizontal, then vertical.
    ShaderEffect {
        id: blurH
        anchors.fill: parent
        fragmentShader: "../shaders/blur.frag.qsb"
        property variant source: lowSrc
        property vector2d uDir: Qt.vector2d(4.0 / width, 0.0)
    }

    ShaderEffect {
        id: blurV
        anchors.fill: parent
        fragmentShader: "../shaders/blur.frag.qsb"
        property variant source: blurH
        property vector2d uDir: Qt.vector2d(0.0, 1.0 / height)
    }

    // Opaque composite: source + bloom. Covers the intermediate passes.
    ShaderEffect {
        anchors.fill: parent
        fragmentShader: "../shaders/composite.frag.qsb"
        property variant source: orbs
        property variant bloom: blurV
    }
}
