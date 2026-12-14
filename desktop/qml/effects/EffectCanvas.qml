import QtQuick
import QtQuick.Effects
import Ciacco.Desktop

// Real audio-reactive synesthesia (Bokeh, Lava, Rorschach) inspired by v4.6.1 BloomCanvas.
// Strictly driven by live audio energy & transients: dissolves to 0 in silence (no permanent blobs).
Item {
    id: root

    required property var store
    property real intensity: 1.0
    property bool synOn: true
    property string style: store ? (store.settings.bloomStyle || "bokeh") : "bokeh"

    readonly property bool isLava: style === "lava" || style === "aurora"
    readonly property bool isRorschach: style === "rorschach"
    readonly property bool isBokeh: !isLava && !isRorschach

    readonly property bool animated: synOn && store !== null && store.effectsVisible
                                     && store.playing && Window.window !== null
                                     && Window.window.visible

    // Raw core meters (strictly 0 when silent -> zero permanent blobs)
    readonly property real rawLow: store ? Math.sqrt(Math.min(1, (store.meters.low || 0) * 2.8)) : 0
    readonly property real rawMid: store ? Math.sqrt(Math.min(1, (store.meters.mid || 0) * 3.4)) : 0
    readonly property real rawHigh: store ? Math.sqrt(Math.min(1, (store.meters.high || 0) * 4.6)) : 0
    readonly property real rawKick: store ? Math.min(1, (store.meters.kick || 0) * 2.4) : 0
    readonly property real pan: store ? Math.max(-1, Math.min(1, store.meters.pan || 0)) : 0

    // Smoothed audio envelopes (attack fast, decay organically like BloomCanvas)
    property real low: 0
    property real mid: 0
    property real high: 0
    property real kick: 0
    property real bassDuck: 0
    readonly property real energy: low * 0.50 + mid * 0.32 + high * 0.18
    readonly property real levelScale: intensity * (store && store.settings.bloomIntensity === "subtle" ? 0.45 : 0.88)

    visible: (animated && energy > 0.008) || opacity > 0.008
    opacity: (animated && energy > 0.008) ? Math.min(1, energy * 1.45) * levelScale : 0
    Behavior on opacity {
        NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutCubic }
    }
    clip: true

    property real phase: 0
    Timer {
        interval: 28
        repeat: true
        running: root.animated || root.energy > 0.005
        onTriggered: {
            const targetLow = root.animated ? root.rawLow : 0;
            const targetMid = root.animated ? root.rawMid : 0;
            const targetHigh = root.animated ? root.rawHigh : 0;
            const targetKick = root.animated ? root.rawKick : 0;

            root.low += (targetLow - root.low) * (targetLow > root.low ? 0.36 : 0.09);
            root.mid += (targetMid - root.mid) * (targetMid > root.mid ? 0.32 : 0.11);
            root.high += (targetHigh - root.high) * (targetHigh > root.high ? 0.42 : 0.14);
            root.kick += (targetKick - root.kick) * (targetKick > root.kick ? 0.55 : 0.16);
            root.bassDuck += (Math.min(1, root.kick * 1.2) - root.bassDuck) * 0.25;

            if (root.energy > 0.005) {
                root.phase += 0.018 + root.energy * 0.026;
            }
        }
    }

    readonly property color baseColor: {
        if (Theme.hasAmbientColor) return Theme.ambientColor;
        if (store && store.currentTrack && store.currentTrack.artworkId
            && store.coverPaletteCache[store.currentTrack.artworkId]
            && store.coverPaletteCache[store.currentTrack.artworkId].accent) {
            return store.coverPaletteCache[store.currentTrack.artworkId].accent;
        }
        return Theme.accentColor;
    }
    readonly property color colorLow: variant(baseColor, 0.0, 1.12, 0.52)
    readonly property color colorMid: variant(baseColor, 0.11, 1.0, 0.60)
    readonly property color colorHigh: variant(baseColor, -0.09, 0.92, 0.72)

    function variant(base, hueShift, saturationScale, lightness) {
        let hue = base.hsvHue;
        if (hue < 0) {
            return Qt.hsla(0.0, 0.0, Theme.dark ? lightness * 0.44 : 0.72, 1);
        }
        hue = (hue + hueShift + 1) % 1;
        const saturation = Math.min(0.90, Math.max(0.28, base.hsvSaturation * saturationScale + 0.12));
        return Qt.hsla(hue, saturation, Theme.dark ? lightness * 0.64 : lightness * 0.84, 1);
    }

    // ----- Bokeh: bass swells & ducks mid/high sparks -----
    Item {
        anchors.fill: parent
        visible: root.isBokeh

        Repeater {
            model: 8

            Rectangle {
                id: orb
                required property int index
                readonly property int band: index % 3
                readonly property real bandLevel: band === 0 ? root.low : (band === 1 ? root.mid : root.high)
                readonly property real duck: band === 0 ? (1.0 + root.bassDuck * 0.35) : (1.0 - root.bassDuck * 0.42)
                readonly property real seed: index * 1.71
                width: baseSize * (0.55 + bandLevel * 0.75) + root.kick * kickLift
                height: width
                radius: width / 2
                x: root.width * baseX + Math.sin(root.phase * speed + seed) * drift
                   + (band === 0 ? 0 : root.pan * root.width * 0.07 * (band === 2 ? -1 : 1)) - width / 2
                y: root.height * baseY + Math.cos(root.phase * speed * 0.82 + seed) * drift * 0.7 - height / 2
                color: band === 0 ? root.colorLow : (band === 1 ? root.colorMid : root.colorHigh)
                opacity: Math.max(0, Math.min(0.72, bandLevel * 0.62 * duck))

                readonly property real baseSize: [root.height * 0.40, root.height * 0.28, root.height * 0.18,
                                                  root.height * 0.34, root.height * 0.24, root.height * 0.16,
                                                  root.height * 0.26, root.height * 0.20][index]
                readonly property real baseX: [0.16, 0.50, 0.82, 0.34, 0.68, 0.88, 0.10, 0.56][index]
                readonly property real baseY: [0.78, 0.56, 0.32, 0.24, 0.82, 0.72, 0.38, 0.20][index]
                readonly property real kickLift: band === 0 ? root.height * 0.08 : root.height * 0.015
                readonly property real speed: 0.22 + index * 0.04
                readonly property real drift: root.height * (0.025 + index * 0.006)

                layer.enabled: Theme.glassBlur
                layer.effect: MultiEffect {
                    blurEnabled: true
                    blur: 0.90
                    blurMax: 76
                    saturation: 0.26
                }
            }
        }

        // High-frequency optical sparks (only appear on crisp highs)
        Repeater {
            model: 4
            Rectangle {
                required property int index
                width: root.height * (0.032 + index * 0.01) * (0.6 + root.high * 0.8)
                height: width
                radius: width / 2
                x: root.width * (0.22 + index * 0.19) + Math.sin(root.phase * (0.28 + index * 0.06) + index) * root.width * 0.06
                y: root.height * (0.28 + index * 0.15) + Math.cos(root.phase * 0.21 + index) * root.height * 0.05
                color: root.colorHigh
                opacity: Math.max(0, (root.high - 0.12) * 0.65)
                layer.enabled: Theme.glassBlur
                layer.effect: MultiEffect {
                    blurEnabled: true
                    blur: 0.44
                    blurMax: 24
                }
            }
        }
    }

    // ----- Lava: slow liquid cover-tinted ribbons -----
    Item {
        anchors.fill: parent
        visible: root.isLava

        Repeater {
            model: 5
            Rectangle {
                required property int index
                readonly property real level: index % 3 === 0 ? root.low : (index % 3 === 1 ? root.mid : root.high)
                width: root.height * (0.85 + (index % 3) * 0.18) * (0.65 + level * 0.55)
                height: width * (0.50 + (index % 2) * 0.12)
                radius: height * 0.5
                x: root.width * [0.16, 0.72, 0.38, 0.84, 0.52][index]
                   + Math.sin(root.phase * (0.08 + index * 0.015) + index * 2.1) * root.width * 0.16 - width / 2
                y: root.height * [0.74, 0.36, 0.88, 0.68, 0.24][index]
                   + Math.cos(root.phase * (0.06 + index * 0.012) + index) * root.height * 0.14 - height / 2
                rotation: Math.sin(root.phase * 0.07 + index) * 18
                color: index % 3 === 0 ? root.colorLow : (index % 3 === 1 ? root.colorMid : root.colorHigh)
                opacity: Math.min(0.62, level * 0.52 + (index === 3 ? root.kick * 0.18 : 0))

                layer.enabled: Theme.glassBlur
                layer.effect: MultiEffect {
                    blurEnabled: true
                    blur: 0.96
                    blurMax: 96
                    saturation: 0.14
                }
            }
        }
    }

    // ----- Rorschach: bilateral mirrored inkblots driven by spectrum -----
    Item {
        anchors.fill: parent
        visible: root.isRorschach

        Repeater {
            model: 12
            Rectangle {
                required property int index
                readonly property int pair: Math.floor(index / 2)
                readonly property bool mirrored: index % 2 === 1
                readonly property real bandLevel: pair % 3 === 0 ? root.low : (pair % 3 === 1 ? root.mid : root.high)
                readonly property real baseW: root.width * (0.08 + (pair % 4) * 0.03)
                readonly property real baseH: root.height * (0.16 + (pair % 3) * 0.11)
                width: baseW * (0.5 + bandLevel * 0.85)
                height: baseH * (0.5 + bandLevel * 0.9)
                radius: height * (pair % 2 === 0 ? 0.44 : 0.26)
                x: root.width * 0.5 + (mirrored ? 1 : -1) * (width * 0.36 + root.width * 0.015) - width / 2
                y: root.height * (0.18 + pair * 0.105)
                   + Math.sin(root.phase * (0.13 + pair * 0.022) + pair) * root.height * 0.04 - height / 2
                rotation: (mirrored ? 1 : -1) * (10 + Math.sin(root.phase * 0.11 + pair) * 9)
                color: pair % 3 === 0 ? root.colorLow : (pair % 3 === 1 ? root.colorMid : root.colorHigh)
                opacity: Math.min(0.58, bandLevel * 0.55)

                layer.enabled: Theme.glassBlur
                layer.effect: MultiEffect {
                    blurEnabled: true
                    blur: 0.72
                    blurMax: 60
                    saturation: 0.20
                }
            }
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: 1
            color: root.colorHigh
            opacity: root.kick * 0.28
        }
    }
}
