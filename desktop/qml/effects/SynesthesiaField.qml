pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop
import "Synesthesia.js" as Syn

// Persistent backing surface. The sampler stops on pause; the scene gets to
// settle on its ambient orbs before suspending its own clock.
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
    required property string entryKey
    required property string coverPath
    property var tuning: ({ kickBoost: 1, flowSpeed: 1, vibrance: 1, separation: 0.85 })

    readonly property bool light: Theme.light
    readonly property color lowColor: Theme.bloomLowColor
    readonly property color midColor: Theme.bloomMidColor
    readonly property color highColor: Theme.bloomHighColor
    readonly property string modeKey: [presenting, focused, playing, immersive, subtle, lite, reduced, lava, light].join("/")
    readonly property bool sceneEnabled: presenting && visible
    readonly property bool animating: clock.running
    readonly property string artworkUrl: sceneEnabled && !lite && coverPath ? localArtwork(coverPath) : ""
    readonly property bool coverReady: sampledCover !== "" && sampledCover === artworkUrl
    property string loadingCover: ""
    readonly property int bufferWidth: immersive ? 360 : 240
    readonly property int bufferHeight: immersive ? 210 : 140
    readonly property bool useGpu: !lite && !lava
                                   && GraphicsInfo.api !== GraphicsInfo.Software
                                   && GraphicsInfo.api !== GraphicsInfo.Unknown
    property real blurPxX: 0
    property real blurPxY: 0
    property real shaderTime: 0
    property real shaderCeiling: 0.92
    property real shaderVibrance: 1.0
    property real shaderOpacityScale: 1.0
    property var scene: null
    property bool moving: false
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
        if (!moving || reduced || lite) Qt.callLater(restart);
    }

    function refreshCover() {
        if (loadingCover && loadingCover !== artworkUrl) {
            sampler.unloadImage(loadingCover);
            loadingCover = "";
        }
        if (!scene || !sceneEnabled || lite || !sampler.available) return;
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
        const dynBokeh = (f.optBlur || 1.9) * (1.0 + (f.bassDuck || 0) * 0.14);
        blurPxX = (dynBokeh * 1.65) / Math.max(1, bufferWidth);
        blurPxY = (dynBokeh * 1.65) / Math.max(1, bufferHeight);
        shaderTime = f.time || 0;
        shaderCeiling = f.ceiling || 0.92;
        shaderVibrance = f.vibrance || 1.0;
        shaderOpacityScale = f.opacityScale || 1.0;
        gpuPass1.syncFrame(f, field.width / Math.max(1, field.height));
    }

    function restart() {
        if (!scene || !sceneEnabled || (!useGpu && !surface.available) || !focused) {
            moving = false;
            return;
        }
        if (lite) {
            moving = false;
            surface.requestPaint();
            return;
        }
        scene.begin(clock.elapsedMs, field);
        if (reduced) {
            moving = false;
            scene.still(tuning);
            if (useGpu) pushGpuFrame();
            else surface.requestPaint();
        } else {
            moving = true;
            paintStep(clock.elapsedMs);
        }
    }

    function paintStep(ms) {
        if (scene.advance(ms, levels, tuning)) {
            if (useGpu) pushGpuFrame();
            else surface.requestPaint();
            if (scene.frame.settled) moving = false;
            return true;
        }
        return false;
    }

    Component.onCompleted: {
        scene = Syn.createScene(instrumentPalette());
        Qt.callLater(refreshCover);
        Qt.callLater(restart);
    }

    onModeKeyChanged: Qt.callLater(restart)
    onArtworkUrlChanged: Qt.callLater(refreshCover)
    onLightChanged: Qt.callLater(usePalette)
    onSceneEnabledChanged: {
        if (!sceneEnabled) moving = false;
        else {
            Qt.callLater(refreshCover);
            Qt.callLater(restart);
        }
    }
    onEntryKeyChanged: {
        if (scene) scene.resetEntry();
        Qt.callLater(restart);
    }
    onLowColorChanged: Qt.callLater(usePalette)
    onMidColorChanged: Qt.callLater(usePalette)
    onHighColorChanged: Qt.callLater(usePalette)
    onTuningChanged: if (!moving) Qt.callLater(restart)

    FrameAnimation {
        id: clock
        // Frame time is monotonic and keeps sub-ms precision at high refresh.
        property real elapsedMs: 0
        running: field.moving && field.sceneEnabled && field.focused && !field.reduced && !field.lite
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
        onAvailableChanged: if (available) Qt.callLater(field.refreshCover)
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
        sourceItem: field.useGpu && field.sceneEnabled ? gpuPass1 : null
        textureSize: Qt.size(field.bufferWidth, field.bufferHeight)
        hideSource: true
        live: field.useGpu && field.sceneEnabled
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
        sourceItem: field.useGpu && field.sceneEnabled ? gpuPass2 : null
        textureSize: Qt.size(field.bufferWidth, field.bufferHeight)
        hideSource: true
        live: field.useGpu && field.sceneEnabled
        smooth: true
        visible: false
    }

    ShaderEffect {
        id: gpuPass3
        anchors.fill: parent
        visible: field.useGpu && field.sceneEnabled
        property variant source: fboB
        property vector2d uDir: Qt.vector2d(0, field.blurPxY)
        property real uTime: field.shaderTime
        property real uCeiling: field.shaderCeiling
        property real uVibrance: field.shaderVibrance
        property real uOpacityScale: field.shaderOpacityScale
        fragmentShader: "shaders/syn_comp.frag.qsb"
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
        onAvailableChanged: if (available) Qt.callLater(field.restart)
        onPaint: {
            if (!field.sceneEnabled || !field.scene) return;
            const ctx = getContext("2d");
            if (field.lite) {
                Syn.paintWash(ctx, width, height, field.lowColor, field.midColor, field.highColor);
            } else if (field.scene.frame.light !== undefined) {
                Syn.paint(ctx, width, height, field.scene.frame);
            }
        }
    }
}
