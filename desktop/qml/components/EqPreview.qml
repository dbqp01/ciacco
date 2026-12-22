pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// Read-only monitor of the real ten-band profile. The curve changes with the
// profile, and when playback is active with motion enabled it gently breathes
// via Scale.y only (0 fps idle when stopped, hidden, or in lite mode).
Item {
    id: root

    required property var bands
    required property bool applied
    required property string preset
    required property bool motion
    property bool playing: false
    property bool liteMode: false
    property var meters: null
    readonly property bool audioLive: playing && visible && applied && motion && !liteMode && meters !== null
                                      && Window.window !== null && Window.window.active && Window.window.visible
                                      && Window.window.visibility !== Window.Minimized
    readonly property var frequencies: ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"]
    readonly property color ink: Theme.accentInk
    readonly property color vivid: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color low: Theme.accentWash(Theme.bloomLowColor, vivid, 0.55, 1)
    readonly property color high: Theme.accentWash(Theme.bloomHighColor, vivid, 0.65, 1)
    implicitHeight: 236
    Accessible.role: Accessible.Graphic
    Accessible.name: qsTr("Ecualizador de diez bandas: %1").arg(preset)
    Accessible.description: frequencies.map((freq, i) => freq + " Hz: " + gain(i).toFixed(1) + " dB").join(", ")

    function gain(index) {
        const value = Number(bands?.[index] ?? 0);
        return isFinite(value) ? Math.max(-12, Math.min(12, value)) : 0;
    }

    function bandEnergy(index) {
        if (!audioLive) return 0;
        const m = meters;
        const lo = Number(m?.low ?? 0);
        const mid = Number(m?.mid ?? 0);
        const hi = Number(m?.high ?? 0);
        const raw = index <= 2 ? lo : (index <= 6 ? mid : hi);
        const wave = 0.72 + 0.28 * Math.sin(index * 1.15 + 0.4);
        return isFinite(raw) ? Math.max(0, Math.min(1, raw * wave)) : 0;
    }

    Text {
        id: title
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        text: root.preset
        textFormat: Text.PlainText
        elide: Text.ElideRight
        color: Theme.text
        font.family: Theme.editorial
        font.italic: true
        font.pixelSize: 27
    }

    Item {
        id: plot
        anchors.top: title.bottom
        anchors.bottom: labels.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.topMargin: 15
        anchors.bottomMargin: 8
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width
            height: 1
            color: Theme.glassBorderStrong
        }
        Repeater {
            model: root.frequencies
            Item {
                id: channel
                required property string modelData
                required property int index
                x: index * width
                width: plot.width / 10
                height: plot.height
                readonly property real gain: root.gain(index)
                readonly property real energy: root.bandEnergy(index)
                readonly property color tone: Theme.accentWash(root.low, root.high, index / 9, 1)
                readonly property bool lit: hover.hovered || root.applied
                readonly property real halfPlot: height * 0.44
                readonly property real norm: Math.max(-1, Math.min(1, gain / 12))
                readonly property real offset: -norm * halfPlot
                property real animatedNorm: norm
                Behavior on animatedNorm {
                    enabled: root.motion
                    NumberAnimation { duration: 210; easing.type: Easing.OutCubic }
                }
                readonly property real posScale: Math.max(0.0, animatedNorm)
                readonly property real negScale: Math.max(0.0, -animatedNorm)
                readonly property real reactiveBoost: root.audioLive ? energy * 0.22 : 0

                Rectangle {
                    anchors.centerIn: parent
                    width: 3
                    height: parent.height * 0.90
                    radius: 1.5
                    color: channel.lit ? Qt.alpha(channel.tone, 0.32) : Theme.glassBorderStrong
                    Behavior on color { ColorAnimation { duration: root.motion ? 160 : 0 } }
                }
                // Positive gain bar (pure Scale.y around bottom origin — zero layout animation)
                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.verticalCenter
                    width: 5
                    height: channel.halfPlot
                    radius: 2.5
                    color: channel.lit ? channel.tone : Theme.textSecondary
                    opacity: channel.posScale > 0.005 || channel.reactiveBoost > 0.005 ? 1 : 0
                    transform: Scale {
                        origin.y: channel.halfPlot
                        yScale: Math.min(1, channel.posScale + channel.reactiveBoost * (channel.gain >= 0 ? 1 : 0.35))
                    }
                }
                // Negative gain bar (pure Scale.y around top origin — zero layout animation)
                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.verticalCenter
                    width: 5
                    height: channel.halfPlot
                    radius: 2.5
                    color: channel.lit ? channel.tone : Theme.textSecondary
                    opacity: channel.negScale > 0.005 ? 1 : 0
                    transform: Scale {
                        origin.y: 0
                        yScale: Math.min(1, Math.max(0, channel.negScale + (channel.gain < 0 ? channel.reactiveBoost : 0)))
                    }
                }
                // Pill cap (pure Translate.y + Scale.x/y — no Behavior on width)
                Rectangle {
                    id: cap
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.verticalCenter: parent.verticalCenter
                    width: 15
                    height: 7
                    radius: 3.5
                    color: channel.lit ? channel.tone : Theme.textSecondary
                    transform: [
                        Scale {
                            origin.x: cap.width / 2
                            origin.y: cap.height / 2
                            xScale: hover.hovered ? 1.46 : 1.0
                            yScale: (hover.hovered ? 1.16 : 1.0) + channel.reactiveBoost * 0.65
                            Behavior on xScale {
                                enabled: root.motion
                                NumberAnimation { duration: 190; easing.type: Easing.OutBack; easing.overshoot: 1.25 }
                            }
                            Behavior on yScale {
                                enabled: root.motion
                                NumberAnimation { duration: 145; easing.type: Easing.OutCubic }
                            }
                        },
                        Translate {
                            y: -channel.animatedNorm * channel.halfPlot
                        }
                    ]
                }
                HoverHandler { id: hover }
            }
        }
    }

    Row {
        id: labels
        width: parent.width
        anchors.bottom: footnote.top
        anchors.bottomMargin: 8
        Repeater {
            model: root.frequencies
            Text {
                required property string modelData
                width: root.width / 10
                horizontalAlignment: Text.AlignHCenter
                text: modelData
                color: Theme.muted
                font.family: Theme.mono
                font.pixelSize: 11
                font.features: { "tnum": 1 }
            }
        }
    }

    Text {
        id: footnote
        anchors.bottom: parent.bottom
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        text: root.applied ? qsTr("Perfil activo") : qsTr("Perfil guardado, ecualizador apagado")
        color: root.applied ? root.ink : Theme.textSecondary
        font.family: Theme.font
        font.pixelSize: 13
        wrapMode: Text.WordWrap
    }
}
