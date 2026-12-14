pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import Ciacco.Desktop

// The WebView's light field is native. Keep the v5-only mirror mode on
// its original mesh and envelope; it does not need a second audio sampler.
Item {
    id: root

    required property var store
    property real intensity: 1.0
    property bool synOn: true
    property string style: store ? (store.settings.bloomStyle || "bokeh") : "bokeh"

    readonly property bool isLava: style === "lava" || style === "aurora"
    readonly property bool isRorschach: style === "rorschach"
    readonly property bool fullSurface: intensity >= 0.5
    readonly property bool foreground: !!store && !store.studioOpen && !store.onboardingOpen
                                       && fullSurface === store.nowPlayingOpen
    readonly property bool surfaceAvailable: synOn && !!store && !!parent && parent.visible
                                             && !!Window.window && Window.window.visible
                                             && Window.window.visibility !== Window.Minimized
    readonly property bool canRun: surfaceAvailable && Theme.motion && store.effectsVisible
                                  && (isRorschach || (foreground && Window.window.active))

    // Both surfaces stay instantiated during the player transition. Only the
    // foreground one reads the audio envelope. Rorschach uses the legacy feed.
    property var meterSource: core
    readonly property string entryKey: !isRorschach && store && store.currentId >= 0
                                       ? store.currentQueueIndex + "/" + store.playbackInteractionKey : ""
    readonly property string meterKey: canRun && !isRorschach && store.playing ? entryKey : ""
    readonly property var visualMeters: isRorschach ? store.meters : sampleClock.sample

    Timer {
        id: sampleClock
        property var sample: ({})
        property string key: root.meterKey
        interval: root.fullSurface ? 16 : 33
        repeat: true
        running: key !== ""
        onKeyChanged: sample = ({})
        onTriggered: {
            const expected = key;
            if (!expected) return;
            const packet = root.meterSource.sampleVisualMeters(root.store.currentId);
            if (key === expected) sample = packet;
        }
    }

    readonly property bool audible: isRorschach && canRun && store.playing
                                    && Math.max(rawLow, rawMid, rawHigh, rawKick) > 0.012
    readonly property bool settling: Math.max(low, mid, high, kick) > 0.008

    function meter(value, gain) {
        return Math.sqrt(Math.max(0, Math.min(1, (Number(value) || 0) * gain)));
    }

    readonly property real rawLow: isRorschach && canRun ? meter(visualMeters.low, 2.8) : 0
    readonly property real rawMid: isRorschach && canRun ? meter(visualMeters.mid, 3.4) : 0
    readonly property real rawHigh: isRorschach && canRun ? meter(visualMeters.high, 4.6) : 0
    readonly property real rawKick: isRorschach && canRun ? Math.max(0, Math.min(1, (visualMeters.kick || 0) * 2.4)) : 0
    readonly property real energy: low * 0.50 + mid * 0.32 + high * 0.18
    readonly property real levelScale: intensity * (store && store.settings.bloomIntensity === "subtle" ? 0.43 : 0.86)

    property real low: 0
    property real mid: 0
    property real high: 0
    property real kick: 0
    property real phase: 0

    visible: isRorschach ? canRun && (audible || settling)
                         : surfaceAvailable && store.settings.bloomIntensity !== "off"
    opacity: !isRorschach ? 1 : Math.min(1, Math.max(0, energy - 0.008) * 1.65 + kick * 0.2) * levelScale
    clip: true

    SynesthesiaField {
        objectName: root.fullSurface ? "synesthesiaFull" : "synesthesiaShell"
        anchors.fill: parent
        visible: !root.isRorschach
        presenting: root.foreground && root.visible && !root.isRorschach
        focused: !!root.Window.window && root.Window.window.active
        levels: root.visualMeters
        immersive: root.fullSurface
        playing: !!root.store && root.store.playing
        lava: root.isLava
        lite: !!root.store && root.store.settings.liteMode === true
        reduced: !Theme.motion || (!!root.store && root.store.settings.reducedMotion === true)
        subtle: !!root.store && root.store.settings.bloomIntensity === "subtle"
        entryKey: root.entryKey
        coverPath: root.store && root.store.settings.followAlbumCoverColor
                   ? root.store.currentTrack?.artworkId || "" : ""
    }

    // Rorschach

    function clearEnvelope() {
        low = 0;
        mid = 0;
        high = 0;
        kick = 0;
        phase = 0;
    }

    onCanRunChanged: if (!canRun) clearEnvelope()
    onEntryKeyChanged: if (!isRorschach) clearEnvelope()

    Timer {
        interval: 32
        repeat: true
        running: root.isRorschach && root.canRun && (root.audible || root.settling)
        onTriggered: {
            const l = root.audible ? root.rawLow : 0;
            const m = root.audible ? root.rawMid : 0;
            const h = root.audible ? root.rawHigh : 0;
            const k = root.audible ? root.rawKick : 0;
            root.low += (l - root.low) * (l > root.low ? 0.43 : 0.17);
            root.mid += (m - root.mid) * (m > root.mid ? 0.39 : 0.19);
            root.high += (h - root.high) * (h > root.high ? 0.48 : 0.22);
            root.kick += (k - root.kick) * (k > root.kick ? 0.63 : 0.23);
            if (root.settling) root.phase = (root.phase + 0.02 + root.energy * 0.035) % 6283.185;
        }
    }

    readonly property color baseColor: {
        if (Theme.hasAmbientColor) return Theme.ambientColor;
        if (store && store.currentTrack && store.currentTrack.artworkId) {
            const palette = store.coverPaletteCache[store.currentTrack.artworkId];
            if (palette && palette.accent) return palette.accent;
        }
        return Theme.accentColor;
    }
    readonly property color colorLow: variant(baseColor, 0.0, 1.12, 0.52)
    readonly property color colorMid: variant(baseColor, 0.11, 1.0, 0.60)
    readonly property color colorHigh: variant(baseColor, -0.09, 0.92, 0.72)

    function variant(base, shift, strength, lightness) {
        if (base.hsvHue < 0) return Qt.hsla(0, 0, Theme.dark ? lightness * 0.55 : 0.72, 1);
        const hue = (base.hsvHue + shift + 1) % 1;
        const saturation = Math.min(0.9, Math.max(0.28, base.hsvSaturation * strength + 0.12));
        return Qt.hsla(hue, saturation, Theme.dark ? lightness * 0.79 : lightness * 0.84, 1);
    }

    Loader {
        anchors.fill: parent
        active: root.isRorschach && root.visible
        sourceComponent: Item {
            Repeater {
                model: 8

                Item {
                    id: glow
                    required property int index
                    readonly property int pair: Math.floor(index / 2)
                    readonly property real side: index % 2 === 0 ? -1 : 1
                    readonly property int band: pair % 3
                    readonly property real bandLevel: band === 0 ? root.low : (band === 1 ? root.mid : root.high)
                    readonly property color tint: band === 0 ? root.colorLow : (band === 1 ? root.colorMid : root.colorHigh)
                    readonly property real drift: Math.sin(root.phase * (0.19 + pair * 0.04)
                                                         + pair * 1.73)

                    width: Math.min(root.width, root.height) * (0.34 + (2 - band) * 0.105 + bandLevel * 0.32)
                    height: width * 0.62
                    x: root.width * 0.5 + side * (root.width * (0.045 + pair * 0.021) + drift * root.width * 0.018) - width / 2
                    y: root.height * (0.23 + pair * 0.16 + drift * 0.02) - height / 2
                    rotation: side * (12 + drift * 20)
                    opacity: Math.min(0.81, bandLevel * 0.73 + (band === 0 ? root.kick * 0.18 : 0))

                    // Leave path and gradient coordinates fixed so a frame transforms
                    // the existing mesh rather than recomputing a new shape.
                    Shape {
                        width: 100
                        height: 100
                        transform: Scale {
                            xScale: glow.width / 100
                            yScale: glow.height / 100
                        }

                        ShapePath {
                            strokeWidth: -1
                            startX: 0
                            startY: 0
                            fillGradient: RadialGradient {
                                centerX: 50
                                centerY: 50
                                focalX: centerX
                                focalY: centerY
                                centerRadius: 50
                                GradientStop { position: 0.0; color: glow.tint }
                                GradientStop { position: 0.36; color: Qt.rgba(glow.tint.r, glow.tint.g, glow.tint.b, 0.65) }
                                GradientStop { position: 0.72; color: Qt.rgba(glow.tint.r, glow.tint.g, glow.tint.b, 0.19) }
                                GradientStop { position: 1.0; color: Qt.rgba(glow.tint.r, glow.tint.g, glow.tint.b, 0) }
                            }
                            PathLine { x: 100; y: 0 }
                            PathLine { x: 100; y: 100 }
                            PathLine { x: 0; y: 100 }
                            PathLine { x: 0; y: 0 }
                        }
                    }
                }
            }
        }
    }
}
