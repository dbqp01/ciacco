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
    property Item displayedInkCover: null
    property vector2d inkReadingOrigin: Qt.vector2d(-1, -1)
    property vector4d lavaSleeve: Qt.vector4d(0, 0, 0, 0)
    required property string entryKey
    required property string coverPath
    property var tuning: ({ kickBoost: 1, flowSpeed: 1, vibrance: 1, separation: 0.85 })

    readonly property bool light: Theme.light
    readonly property color lowColor: Theme.bloomLowColor
    readonly property color midColor: Theme.bloomMidColor
    readonly property color highColor: Theme.bloomHighColor
    readonly property string modeKey: [presenting, focused, playing, immersive, subtle, lite, reduced, lava, rorschach, light, useGpu].join("/")
    readonly property bool windowVisible: !Window.window
                                          || (Window.window.visible && Window.window.visibility !== Window.Minimized)
    readonly property bool sceneEnabled: presenting && visible && windowVisible
    readonly property bool animating: clock.running
    readonly property bool wantClock: field.moving && field.playing && field.sceneEnabled
                                    && field.focused && !field.reduced && !field.lite
    property real clockMs: 0
    readonly property string artworkUrl: sceneEnabled && !lite && coverPath ? localArtwork(coverPath) : ""
    readonly property string renderedInkKey: sceneEnabled && !lite && rorschach && !artworkUrl
        && displayedInkCover?.visible && displayedInkCover.status === Image.Ready
        ? String(displayedInkCover.source) : ""
    readonly property string coverKey: artworkUrl || (renderedInkKey ? "shown:" + entryKey + "/" + renderedInkKey : "")
    readonly property bool coverReady: sampledCover !== "" && sampledCover === coverKey
    property string loadingCover: ""
    property string loadingCoverKey: ""
    property var retainedGrab: null
    property int coverGeneration: 0
    property string attemptedInkKey: ""
    readonly property int bufferWidth: immersive ? 256 : 160
    readonly property int bufferHeight: immersive ? 144 : 90
    readonly property real aspect: width / Math.max(1, height)
    readonly property bool useGpu: !lite
                                   && GraphicsInfo.api !== GraphicsInfo.Software
                                   && GraphicsInfo.api !== GraphicsInfo.Unknown
    readonly property bool inkVisible: useGpu && sceneEnabled && rorschach
    readonly property bool lavaVisible: useGpu && sceneEnabled && lava && !rorschach
    readonly property bool bokehVisible: useGpu && sceneEnabled && !lava && !rorschach
    property bool inkFrameReady: false
    onBokehVisibleChanged: if (bokehVisible && scene) recompose.start()
    onLavaVisibleChanged: if (lavaVisible && scene) recompose.start()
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

    function releaseCoverLoad() {
        const path = loadingCover;
        loadingCover = loadingCoverKey = "";
        if (path) sampler.unloadImage(path);
        retainedGrab = null;
    }

    function loadCover(path, key, grab) {
        retainedGrab = grab;
        loadingCoverKey = key;
        loadingCover = path;
        if (grab) sampler.loadImage(path);  // The Qt in-memory image is already 44 × 44.
        else sampler.loadImage(path, Qt.size(44, 44));
        if (sampler.isImageLoaded(path)) sampler.requestPaint();
    }

    function captureInkCover(key) {
        const image = displayedInkCover;
        if (!image || attemptedInkKey === key || image.width <= 0 || image.height <= 0) return;
        attemptedInkKey = key;
        const generation = coverGeneration;
        // The remote URL is only an identity. Capture the ready texture once;
        // never hand a provider's URL to Canvas or write its pixels to disk.
        image.grabToImage(result => {
            if (!field || !field.parent || coverGeneration !== generation || coverKey !== key
                || image !== displayedInkCover || !result?.url) return;
            loadCover(String(result.url), key, result);
        }, Qt.size(44, 44));
    }

    function refreshCover() {
        if (!scene || !sceneEnabled) return;
        if (!lite && sampler.available && coverKey && !coverReady && !loadingCover) {
            if (artworkUrl) loadCover(artworkUrl, coverKey, null);
            else if (renderedInkKey) captureInkCover(coverKey);
        }
        usePalette();
    }

    function pushGpuFrame() {
        if (!useGpu || !scene || scene.frame.light === undefined) return;
        const f = scene.frame;
        if (f.rorschach) {
            const p1 = pass1Loader.item;
            if (!p1) return;
            p1.pass.syncFrame(f, aspect, inkReadingOrigin);
            p1.fbo.scheduleUpdate();
            inkFrameReady = true;
            return;
        }
        if (f.lava) {
            const lv = lavaLoader.item;
            if (!lv) return;
            const s = f.lavaMotion;
            const colors = f.auroraCur;
            const fluid = lv.fluid;
            fluid.uPhase = s.phase;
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
            lv.source.scheduleUpdate();
            return;
        }
        const p1 = pass1Loader.item;
        const bk = bokehLoader.item;
        if (!p1 || !bk) return;
        const dynBokeh = (f.optBlur || 1.9) * (1.0 + (f.bassDuck || 0) * 0.14);
        blurPxX = (dynBokeh * 1.65) / Math.max(1, bufferWidth);
        blurPxY = (dynBokeh * 1.65) / Math.max(1, bufferHeight);
        shaderTime = f.time || 0;
        shaderCeiling = f.ceiling || 0.92;
        shaderVibrance = f.vibrance || 1.0;
        shaderOpacityScale = f.opacityScale || 1.0;
        p1.pass.syncFrame(f, aspect, inkReadingOrigin);
        p1.fbo.scheduleUpdate();
        bk.fbo.scheduleUpdate();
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
            if (rorschach || lava) { scene.begin(field.clockMs, field); scene.still(tuning); }
            surface.requestPaint();
            return;
        }
        scene.begin(field.clockMs, field);
        if (reduced || !playing || !Syn.audible(levels)) {
            moving = false;
            scene.still(tuning);
            if (useGpu) pushGpuFrame();
            else surface.requestPaint();
        } else {
            moving = true;
            lastSound = field.clockMs;
            paintStep(field.clockMs);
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

    onInkReadingOriginChanged: {
        if (lavaVisible && !animating && lavaLoader.item) lavaLoader.item.source.scheduleUpdate();
        if (!rorschach) return;
        if (!useGpu) surface.requestPaint();
        else if (inkVisible && !animating) pushGpuFrame();
    }
    onLavaSleeveChanged: {
        if (!lava || animating || !sceneEnabled) return;
        if (lavaVisible && lavaLoader.item) lavaLoader.item.source.scheduleUpdate();
        else if (!useGpu) surface.requestPaint();
    }
    onAspectChanged: if (inkVisible && !animating) pushGpuFrame()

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
    onCoverKeyChanged: {
        ++coverGeneration;
        attemptedInkKey = "";
        releaseCoverLoad();
        refresh.start();
    }
    onLightChanged: refresh.start()
    onSceneEnabledChanged: {
        if (!sceneEnabled) {
            moving = false;
            inkFrameReady = false;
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

    Timer {
        id: clock
        objectName: "synesthesiaClock"
        // ~45 fps in Now Playing and ~30 fps in shell eliminates 144 Hz GUI/DWM churn.
        interval: field.immersive ? 22 : 33
        repeat: true
        running: field.wantClock
        property double lastTick: 0
        onRunningChanged: if (running) lastTick = Date.now()
        onTriggered: {
            const now = Date.now();
            const dt = lastTick > 0 ? Math.max(1, Math.min(80, now - lastTick)) : interval;
            lastTick = now;
            field.clockMs += dt;
            field.paintStep(field.clockMs);
        }
    }

    // Only local files and Qt's temporary ItemGrabResult URLs reach this Canvas.
    Canvas {
        id: sampler
        width: 44
        height: 44
        opacity: 0
        renderTarget: Canvas.Image
        onAvailableChanged: if (available) refresh.start()
        onImageLoaded: {
            const path = field.loadingCover;
            if (!path || field.loadingCoverKey !== field.coverKey) return;
            if (isImageLoaded(path)) requestPaint();
            else if (isImageError(path)) field.releaseCoverLoad();
        }
        onPaint: {
            const path = field.loadingCover;
            const key = field.loadingCoverKey;
            if (!path || key !== field.coverKey || !isImageLoaded(path)) return;
            const ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            ctx.drawImage(path, 0, 0, width, height);
            const pixels = ctx.getImageData(0, 0, width, height).data;
            const result = Syn.coverPalette(pixels, field.light);
            field.releaseCoverLoad();
            if (key !== field.coverKey) return;
            field.colors = result;
            field.sampledCover = key;
            field.usePalette();
        }
    }

    // Ink uses the same events but displays the first pass without bokeh blur.
    // Mount GPU FBO pipelines only while active so ShaderEffectSource textures
    // are truly released when hidden, minimized, or disabled.
    Loader {
        id: pass1Loader
        objectName: "synesthesiaPass1Loader"
        anchors.fill: parent
        active: field.bokehVisible || field.inkVisible
        onLoaded: if (field.scene && field.scene.frame.light !== undefined) recompose.start()
        sourceComponent: Item {
            anchors.fill: parent
            property alias pass: gpuPass1
            property alias fbo: fboA

            SynesthesiaPass {
                id: gpuPass1
                width: field.bufferWidth
                height: field.bufferHeight
                visible: false
            }

            ShaderEffectSource {
                id: fboA
                objectName: "synesthesiaFboA"
                anchors.fill: parent
                sourceItem: gpuPass1
                textureSize: field.inkVisible
                    ? (field.immersive
                        ? Qt.size(Math.min(1280, Math.max(768, Math.round(field.width * 0.75))),
                                  Math.min(720, Math.max(432, Math.round(field.height * 0.75))))
                        : Qt.size(Math.min(960, Math.max(512, Math.round(field.width * 0.5))),
                                  Math.min(540, Math.max(288, Math.round(field.height * 0.5)))))
                    : Qt.size(field.bufferWidth, field.bufferHeight)
                hideSource: true
                live: false
                smooth: true
                visible: field.inkVisible
                opacity: field.inkVisible ? (field.inkFrameReady ? 1 : 0) : 1
                Behavior on opacity {
                    enabled: Theme.motion
                    NumberAnimation { duration: 280; easing.type: Easing.OutCubic }
                }
            }
        }
    }

    Loader {
        id: bokehLoader
        objectName: "synesthesiaBokehLoader"
        anchors.fill: parent
        active: field.bokehVisible
        onLoaded: if (field.scene && field.scene.frame.light !== undefined) recompose.start()
        sourceComponent: Item {
            anchors.fill: parent
            property alias fbo: fboB

            ShaderEffect {
                id: gpuPass2
                width: field.bufferWidth
                height: field.bufferHeight
                visible: false
                property variant source: pass1Loader.item ? pass1Loader.item.fbo : null
                property vector2d uDir: Qt.vector2d(field.blurPxX, 0)
                fragmentShader: "shaders/syn_blur.frag.qsb"
            }

            ShaderEffectSource {
                id: fboB
                objectName: "synesthesiaFboB"
                sourceItem: gpuPass2
                textureSize: Qt.size(field.bufferWidth, field.bufferHeight)
                hideSource: true
                live: false
                smooth: true
                visible: false
            }

            ShaderEffect {
                id: gpuPass3
                anchors.fill: parent
                property variant source: fboB
                property vector2d uDir: Qt.vector2d(0, field.blurPxY)
                property real uTime: field.shaderTime
                property real uCeiling: field.shaderCeiling
                property real uVibrance: field.shaderVibrance
                property real uOpacityScale: field.shaderOpacityScale
                fragmentShader: "shaders/syn_comp.frag.qsb"
            }
        }
    }

    // Lava keeps its low-resolution lens field.
    Loader {
        id: lavaLoader
        objectName: "synesthesiaLavaLoader"
        anchors.fill: parent
        active: field.lavaVisible
        onLoaded: if (field.scene && field.scene.frame.light !== undefined) recompose.start()
        sourceComponent: Item {
            anchors.fill: parent
            property alias fluid: fluid
            property alias source: fluidSource

            ShaderEffect {
                id: fluid
                visible: false
                width: field.bufferWidth
                height: field.bufferHeight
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
                property vector2d uReading: field.inkReadingOrigin
                property vector4d uSleeve: field.lavaSleeve
                fragmentShader: "shaders/syn_ink.frag.qsb"
            }
            ShaderEffectSource {
                id: fluidSource
                objectName: "synesthesiaFluidSource"
                anchors.fill: parent
                sourceItem: fluid
                textureSize: Qt.size(field.bufferWidth, field.bufferHeight)
                hideSource: true
                live: false
                smooth: true
            }
        }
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
            if (field.useGpu || !field.sceneEnabled || !field.scene) return;
            const ctx = getContext("2d");
            if (field.lite && !field.rorschach && !field.lava) {
                Syn.paintWash(ctx, width, height, field.lowColor, field.midColor, field.highColor);
            } else if (field.scene.frame.light !== undefined) {
                Syn.paint(ctx, width, height, field.scene.frame, field.inkReadingOrigin, field.lavaSleeve);
            }
        }
    }
}
