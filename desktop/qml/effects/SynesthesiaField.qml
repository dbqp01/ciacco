pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop
import "Synesthesia.js" as Syn

// Persistent backing surface. One ambient frame on pause, no settling clock.
Item {
    id: field
    required property var levels
    required property bool presenting
    required property bool focused
    required property bool playing
    required property bool immersive
    required property bool subtle
    required property bool lite
    required property bool reduced
    required property bool lava
    property bool rorschach: false
    property vector2d inkReadingOrigin: Qt.vector2d(-1, -1)
    required property string entryKey
    required property string coverPath
    property var tuning: ({ kickBoost: 1, flowSpeed: 1, vibrance: 1, separation: 0.85 })

    readonly property bool light: Theme.light
    readonly property color lowColor: Theme.bloomLowColor
    readonly property color midColor: Theme.bloomMidColor
    readonly property color highColor: Theme.bloomHighColor
    readonly property string modeKey: [presenting, focused, playing, immersive, subtle, lite, reduced, lava, rorschach, light, useGpu].join("/")
    readonly property bool sceneEnabled: presenting && visible
    readonly property bool animating: clock.running
    readonly property string artworkUrl: sceneEnabled && !lite && coverPath ? localArtwork(coverPath) : ""
    readonly property bool coverReady: sampledCover !== "" && sampledCover === artworkUrl
    property string loadingCover: ""
    readonly property int bufferWidth: immersive ? 360 : 240
    readonly property int bufferHeight: immersive ? 210 : 140
    readonly property bool ink: lava || rorschach
    readonly property bool useGpu: !lite
                                   && GraphicsInfo.api !== GraphicsInfo.Software
                                   && GraphicsInfo.api !== GraphicsInfo.Unknown
    readonly property bool inkVisible: useGpu && sceneEnabled && ink
    readonly property bool bokehVisible: useGpu && sceneEnabled && !ink
    property real blurPxX: 0
    property real blurPxY: 0
    property real shaderTime: 0
    property real shaderCeiling: 0.92
    property real shaderVibrance: 1.0
    property real shaderOpacityScale: 1.0
    property var scene: null
    property bool moving: false
    property real lastSound: 0
    property string sampledCover: ""
    property var colors: null

    // The desktop index resolves artwork to native absolute paths. A plugin URL
    // or UNC path must never turn on network access in a paint operation.
    function localArtwork(path) {
        let p = path.replace(/\\/g, "/");
        if (/^\/\/\?\/[a-z]:\//i.test(p)) p = p.slice(4);
        const drive = /^[a-z]:\//i.test(p);
        if (!drive && !/^\/(?!\/)/.test(p)) return "";
        const parts = p.split("/");
        const prefix = drive ? "file:///" + parts.shift() + "/" : "file://";
        return prefix + parts.map(part => encodeURIComponent(part)).join("/");
    }

    function instrumentPalette() {
        return Syn.themePalette(lowColor, midColor, highColor);
    }

    function usePalette() {
        if (!scene || !sceneEnabled) return;
        const next = coverReady ? (colors[0].s === 0 ? Syn.neutralPalette(light) : colors) : instrumentPalette();
        scene.setPalette(next);
        if (!moving || reduced || lite) recompose.start();
    }

    function refreshCover() {
        if (loadingCover && loadingCover !== artworkUrl) {
            sampler.unloadImage(loadingCover);
            loadingCover = "";
        }
        if (!scene || !sceneEnabled) return;
        if (lite || !sampler.available) {
            usePalette();
            return;
        }
        if (artworkUrl && !coverReady && !loadingCover) {
            loadingCover = artworkUrl;
            sampler.loadImage(loadingCover, Qt.size(44, 44));
            if (sampler.isImageLoaded(loadingCover)) sampler.requestPaint();
        }
        usePalette();
    }

    function pushGpuFrame() {
        if (!useGpu || !scene || scene.frame.light === undefined) return;
        const f = scene.frame;
        if (ink) {
            const s = f.score;
            const colors = f.auroraCur;
            fluid.uInk = f.rorschach ? (field.light ? 2 : 1) : 0;
            fluid.uPhase = f.rorschach ? f.inkMotion.phase : s.phase;
            fluid.uGain = f.auroraOpacity;
            fluid.uBody = Qt.vector4d(s.pulse, s.lift, s.phrase, s.air);
            fluid.uSpace = Qt.vector4d(s.width, s.pan, s.tone, s.energy);
            fluid.uLow = pigment(colors[0]);
            fluid.uMid = pigment(colors[1]);
            fluid.uHigh = pigment(colors[2]);
            fluid.uPearl = pigment(colors[3]);
            fluid.uLens0 = vector(f.lenses[0]);
            fluid.uLens1 = vector(f.lenses[1]);
            fluid.uLens2 = vector(f.lenses[2]);
            fluid.uLens3 = vector(f.lenses[3]);
            fluid.uLens4 = vector(f.lenses[4]);
            fluid.uLens5 = vector(f.lenses[5]);
            if (f.rorschach) {
                fluid.uSlit = vector(f.inkSlit);
                fluid.uInkGrain = f.inkMotion.grain;
            }
            return;
        }
        const dynBokeh = (f.optBlur || 1.9) * (1.0 + (f.bassDuck || 0) * 0.14);
        blurPxX = (dynBokeh * 1.65) / Math.max(1, bufferWidth);
        blurPxY = (dynBokeh * 1.65) / Math.max(1, bufferHeight);
        shaderTime = f.time || 0;
        shaderCeiling = f.ceiling || 0.92;
        shaderVibrance = f.vibrance || 1.0;
        shaderOpacityScale = f.opacityScale || 1.0;
        gpuPass1.syncFrame(f, field.width / Math.max(1, field.height));
    }

    function pigment(c) { return Qt.rgba(c[0], c[1], c[2], 1); }
    function vector(lens) { return Qt.vector4d(lens[0], lens[1], lens[2], lens[3]); }

    function restart() {
        if (!scene || !sceneEnabled || (!useGpu && !surface.available) || !focused) {
            moving = false;
            return;
        }
        if (lite) {
            moving = false;
            if (rorschach) { scene.begin(clock.elapsedMs, field); scene.still(tuning); }
            surface.requestPaint();
            return;
        }
        scene.begin(clock.elapsedMs, field);
        if (reduced || !playing || !Syn.audible(levels)) {
            moving = false;
            scene.still(tuning);
            if (useGpu) pushGpuFrame();
            else surface.requestPaint();
        } else {
            moving = true;
            lastSound = clock.elapsedMs;
            paintStep(clock.elapsedMs);
        }
    }

    function paintStep(ms) {
        if (Syn.audible(levels)) lastSound = ms;
        else if (ms - lastSound > 1200) {
            // Sleep during true digital silence; a new sample wakes this surface.
            restart();
            return false;
        }
        if (scene.advance(ms, levels, tuning)) {
            if (useGpu) pushGpuFrame();
            else surface.requestPaint();
            if (scene.frame.settled) moving = false;
            return true;
        }
        return false;
    }

    onInkReadingOriginChanged: if (rorschach && !useGpu) surface.requestPaint()

    Component.onCompleted: {
        scene = Syn.createScene(instrumentPalette());
        refresh.start();
        recompose.start();
    }

    // The preview Loader may tear down its JS context during a scroll. Owned
    // one-shot timers coalesce same-frame changes and cannot outlive the item.
    Timer {
        id: refresh
        interval: 0
        onTriggered: if (field.parent && field.scene) field.refreshCover()
    }
    Timer {
        id: recompose
        interval: 0
        onTriggered: if (field.parent && field.scene) field.restart()
    }

    onModeKeyChanged: if (scene) recompose.start()
    onLevelsChanged: {
        if (!moving && sceneEnabled && focused && playing && !reduced && !lite && Syn.audible(levels))
            recompose.start();
    }
    onArtworkUrlChanged: refresh.start()
    onLightChanged: refresh.start()
    onSceneEnabledChanged: {
        if (!sceneEnabled) {
            moving = false;
            recompose.stop();
        } else {
            refresh.start();
            recompose.start();
        }
    }
    onEntryKeyChanged: {
        if (scene) scene.resetEntry();
        recompose.start();
    }
    onLowColorChanged: refresh.start()
    onMidColorChanged: refresh.start()
    onHighColorChanged: refresh.start()
    onTuningChanged: if (!moving) recompose.start()

    FrameAnimation {
        id: clock
        // Frame time is monotonic and keeps sub-ms precision at high refresh.
        property real elapsedMs: 0
        running: field.moving && field.playing && field.sceneEnabled && field.focused && !field.reduced && !field.lite
        onTriggered: {
            elapsedMs += frameTime * 1000;
            field.paintStep(elapsedMs);
        }
    }

    // Qt's Software backend can return transparent pixels for drawImage(Image)
    // even at Image.Ready. Decode one small, local URL and release it after sampling.
    Canvas {
        id: sampler
        width: 44
        height: 44
        opacity: 0
        renderTarget: Canvas.Image
        onAvailableChanged: if (available) refresh.start()
        onImageLoaded: {
            const path = field.loadingCover;
            if (!path || path !== field.artworkUrl) return;
            if (isImageLoaded(path)) requestPaint();
            else if (isImageError(path)) {
                unloadImage(path);
                field.loadingCover = "";
            }
        }
        onPaint: {
            const path = field.loadingCover;
            if (!path || path !== field.artworkUrl || !isImageLoaded(path)) return;
            const ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            ctx.drawImage(path, 0, 0, width, height);
            const pixels = ctx.getImageData(0, 0, width, height).data;
            const result = Syn.coverPalette(pixels, field.light);
            unloadImage(path);
            field.loadingCover = "";
            if (path !== field.artworkUrl) return;
            field.colors = result;
            field.sampledCover = path;
            field.usePalette();
        }
    }

    // Native Qt 6 RHI 3-pass optical bokeh pipeline (D3D11/Vulkan/Metal/GL):
    // Pass 1 (SynesthesiaPass) -> fboA -> Pass 2 (13-tap H blur) -> fboB -> Pass 3 (13-tap V + Reinhard + dither).
    SynesthesiaPass {
        id: gpuPass1
        width: field.bufferWidth
        height: field.bufferHeight
        visible: false
    }

    ShaderEffectSource {
        id: fboA
        sourceItem: field.bokehVisible ? gpuPass1 : null
        textureSize: Qt.size(field.bufferWidth, field.bufferHeight)
        hideSource: true
        live: field.bokehVisible
        smooth: true
        visible: false
    }

    ShaderEffect {
        id: gpuPass2
        width: field.bufferWidth
        height: field.bufferHeight
        visible: false
        property variant source: fboA
        property vector2d uDir: Qt.vector2d(field.blurPxX, 0)
        fragmentShader: "shaders/syn_blur.frag.qsb"
    }

    ShaderEffectSource {
        id: fboB
        sourceItem: field.bokehVisible ? gpuPass2 : null
        textureSize: Qt.size(field.bufferWidth, field.bufferHeight)
        hideSource: true
        live: field.bokehVisible
        smooth: true
        visible: false
    }

    ShaderEffect {
        id: gpuPass3
        anchors.fill: parent
        visible: field.bokehVisible
        property variant source: fboB
        property vector2d uDir: Qt.vector2d(0, field.blurPxY)
        property real uTime: field.shaderTime
        property real uCeiling: field.shaderCeiling
        property real uVibrance: field.shaderVibrance
        property real uOpacityScale: field.shaderOpacityScale
        fragmentShader: "shaders/syn_comp.frag.qsb"
    }

    // A single low-resolution pass for liquid or folded pigment. No Canvas
    // upload, no bokeh passes, and no additional clock while the score sleeps.
    ShaderEffect {
        id: fluid
        visible: false
        width: field.bufferWidth
        height: field.bufferHeight
        property real uInk: 0
        property real uPhase: 0
        property real uGain: 0
        property vector4d uBody
        property vector4d uSpace
        property color uLow
        property color uMid
        property color uHigh
        property color uPearl
        property vector4d uLens0
        property vector4d uLens1
        property vector4d uLens2
        property vector4d uLens3
        property vector4d uLens4
        property vector4d uLens5
        property vector4d uSlit
        property real uInkGrain: 0
        property vector2d uInkReading: field.inkReadingOrigin
        fragmentShader: "shaders/syn_ink.frag.qsb"
    }
    ShaderEffectSource {
        anchors.fill: parent
        visible: field.inkVisible
        sourceItem: field.inkVisible ? fluid : null
        textureSize: Qt.size(field.bufferWidth, field.bufferHeight)
        hideSource: true
        live: field.inkVisible
        smooth: true
    }

    Canvas {
        id: surface
        objectName: "synesthesiaSurface"
        visible: !field.useGpu
        renderTarget: Canvas.Image
        width: field.bufferWidth
        height: field.bufferHeight
        smooth: true
        transform: Scale {
            xScale: field.width / surface.width
            yScale: field.height / surface.height
        }
        opacity: !field.lite ? 1 : (field.light ? (field.immersive ? 0.24 : 0.16)
                                                : (field.immersive ? 0.56 : 0.34))
        onAvailableChanged: if (available) recompose.start()
        onPaint: {
            if (!field.sceneEnabled || !field.scene) return;
            const ctx = getContext("2d");
            if (field.lite && !field.rorschach) {
                Syn.paintWash(ctx, width, height, field.lowColor, field.midColor, field.highColor);
            } else if (field.scene.frame.light !== undefined) {
                Syn.paint(ctx, width, height, field.scene.frame, field.inkReadingOrigin);
            }
        }
    }
}
