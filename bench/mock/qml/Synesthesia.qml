import QtQuick

// Audio-reactive bloom layer (the mock's "sinestesia"). Renders 28 orbs into a
// quarter-resolution texture and upscales it additively, so the cost stays off
// the full-resolution fragment budget.
Item {
    id: root

    property Store store
    property bool synOn: true
    property real intensity: 0.55

    visible: synOn && store !== null && store.effects && store.synesthesia
             && store.dark

    // A color property coerces the hex string coming from the track data.
    property color baseColor: store && store.currentTrack ? store.currentTrack.accent
                                                          : "#8a8a8a"
    property var bloomColors: palette(baseColor)

    function palette(base) {
        var r = base.r, g = base.g, b = base.b
        var max = Math.max(r, g, b)
        var min = Math.min(r, g, b)
        var l = (max + min) / 2
        var h = 0
        var s = 0
        if (max > min) {
            var d = max - min
            s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
            if (max === r)
                h = (g - b) / d + (g < b ? 6 : 0)
            else if (max === g)
                h = (b - r) / d + 2
            else
                h = (r - g) / d + 4
            h /= 6
        }
        // Grayscale covers still need a hue to glow with.
        s = Math.max(s, 0.32)
        l = Math.min(0.62, Math.max(0.46, l))
        return [
            Qt.hsla(h, s, l, 1),
            Qt.hsla((h + 38 / 360) % 1, s, Math.min(0.70, l + 0.04), 1),
            Qt.hsla((h - 36 / 360 + 1) % 1, s, Math.min(0.72, l + 0.06), 1)
        ]
    }

    // Render the orb field at quarter resolution and upscale it; the fragment
    // cost stays at 1/16 and the capture runs once per playback tick.
    Item {
        id: stage
        width: Math.max(1, Math.round(root.width / 4))
        height: Math.max(1, Math.round(root.height / 4))
        visible: false

        ShaderEffect {
            id: orbEffect
            anchors.fill: parent
            fragmentShader: "../shaders/synesthesia.frag.qsb"
            property color uClock: Qt.rgba(0, 0, 0, 1)
            property color uAudio: Qt.rgba(0, 0, 0, 0)
            property vector2d uSize: Qt.vector2d(width, height)
            property color uLow: root.bloomColors[0]
            property color uMid: root.bloomColors[1]
            property color uHigh: root.bloomColors[2]
            property color uTuning: Qt.rgba(root.intensity, 0, 0, 1)
        }
    }

    ShaderEffectSource {
        id: capture
        anchors.fill: parent
        sourceItem: stage
        live: false
        smooth: true
        hideSource: true
    }

    Connections {
        target: root.store
        function onPhaseChanged() {
            if (!root.store)
                return
            orbEffect.uClock = Qt.rgba((root.store.phase % 100) / 100, 0, 0, 1)
            orbEffect.uAudio = Qt.rgba(root.store.kick, root.store.low,
                                       root.store.mid, root.store.high)
            capture.scheduleUpdate()
        }
    }
}
