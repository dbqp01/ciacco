pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import Ciacco.Desktop

// The playback clock belongs to the player. This local clock only interpolates
// its samples while a timed lyric is on screen (SyncedLyrics.svelte, 4.6.2).
Item {
    id: root
    property var lyrics: null
    property string trackKey: ""
    property bool playing: false
    property bool loading: false
    property bool heuristic: true
    property bool lineOnly: false
    property string emptyText: ""
    property bool refreshAvailable: true
    property string refreshLabel: qsTr("Buscar de nuevo")
    property Component emptyActions: null
    property bool motion: Theme.motion
    // The listening stage has room for a quiet lead-in; the existing compact
    // lyrics surfaces keep their original first-row and centering rules.
    property bool listeningLayout: false
    property bool retainViewport: false
    property bool showSourceBadge: true
    property bool resumeAfterReveal: false
    property var viewportOnHide: null
    readonly property real focusBand: Math.floor(list.height * 0.34)
    property real positionMs: 0
    // Preview only: original timestamps and emitted seek targets stay untouched.
    property int previewOffsetMs: 0
    signal seekRequested(real milliseconds)
    signal refreshRequested()

    readonly property var lines: lyrics && lyrics.lines ? lyrics.lines : []
    readonly property bool synced: !!lyrics && lyrics.isSynced === true && lines.length > 0
    readonly property string plain: lyrics && lyrics.text ? lyrics.text : ""
    readonly property bool hasText: synced || plain.trim().length > 0
    readonly property bool clockActive: visible && synced && playing && Window.window !== null
                                       && Window.window.visible && Window.window.visibility !== Window.Minimized
    readonly property bool manualScrollPaused: resumeTimer.running
    readonly property int activeLineIndex: synced ? atTime(lines, smoothMs) : -1
    readonly property var activeWords: activeLineIndex >= 0 ? wordsByLine[activeLineIndex] || [] : []
    readonly property int activeWordIndex: atTime(activeWords, smoothMs)
    readonly property real activeWordProgress: {
        const i = activeWordIndex;
        if (i < 0 || i >= activeWords.length) return 0;
        const word = activeWords[i];
        const next = activeWords[i + 1];
        const nextLine = lines[activeLineIndex + 1];
        // Do not finish an authored sustained word early. Only inferred timing
        // uses the short fallback; an overlapping marker stops at the next onset.
        const nextOnset = Math.min(next ? next.timeMs : Infinity,
                                   nextLine ? nextLine.timeMs : Infinity);
        const fallback = next ? next.timeMs : word.timeMs + 600;
        const boundedEnd = Math.min(word.endMs ?? fallback, nextOnset);
        const span = Math.max(1, word.synthetic
                                  ? Math.min(boundedEnd - word.timeMs, 600)
                                  : boundedEnd - word.timeMs);
        return Math.max(0, Math.min(1, (smoothMs - word.timeMs) / span));
    }
    readonly property var wordsByLine: synced ? lines.map((line, i) => displayWords(line, i)) : []
    readonly property int anchoredPercent: {
        const value = lyrics?.alignmentQuality;
        return synced && typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 1
                ? Math.round(value * 100) : -1;
    }
    readonly property string anchorCoverageLabel: anchoredPercent < 0 ? ""
        : qsTr("%1 % de palabras ancladas").arg(anchoredPercent)
    readonly property string sourceLabel: {
        if (!lyrics || !hasText) return "";
        const source = lyrics.createdLyrics ? qsTr("Letra generada")
                       : lyrics.source === "embedded" ? qsTr("Letra incrustada")
                       : lyrics.source === "lrclib" ? "LRCLIB"
                       : lyrics.source === "plugin" ? qsTr("Letra del plugin") : qsTr("Letra local");
        if (!synced) return source + qsTr(" · sin sincronizar");
        if (lineOnly) return source + qsTr(" · lectura por línea");
        if (lyrics.hasWordTiming) return source + qsTr(" · por palabra");
        const estimated = wordsByLine.some(words => words.length && words.every(word => word.synthetic));
        return source + qsTr(" · por línea") + (estimated ? qsTr(" · heurística") : "");
    }

    property real smoothMs: 0
    property real anchorMs: 0
    property real anchorAt: 0
    // CoreBridge publishes transport every ~100 ms. Two sample periods
    // keep playback smooth but prevent animation running ahead of a stall.
    property real clockSampleMs: 0
    readonly property real clockCeilingMs: clockSampleMs + 200
    property bool positioned: false

    // Presentation only. List geometry and the player clock remain independent
    // of the focusing lens and the slight lag on the painted verse.
    readonly property bool highContrast: Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
    readonly property bool stageMotion: listeningLayout && visible && motion
    readonly property bool depthEnabled: stageMotion && canMask && !highContrast
    property int followedLine: -1
    property real verseTravel: 0
    property real versePhase: 1
    property real followFrom: 0
    property real followTo: 0
    property real followSpeed: 0
    property int followDuration: 0
    property bool applyingFollow: false
    readonly property real apertureY: Math.min(list.height - 1, focusBand + 14)
    property double jumpAt: 0

    function sample(snap) {
        const now = Date.now();
        const predicted = Math.min(clockCeilingMs, anchorMs + Math.max(0, now - anchorAt));
        const adjustedPosition = positionMs + previewOffsetMs;
        const error = adjustedPosition - predicted;
        const resumed = clockActive && smoothMs >= clockCeilingMs && adjustedPosition > smoothMs;
        if (listeningLayout && !snap && clockActive && Math.abs(error) > 400) jumpAt = now;
        if (snap || resumed || !clockActive || Math.abs(error) > 400) {
            anchorMs = smoothMs = adjustedPosition;
        } else {
            anchorMs = predicted + error * 0.12;
            smoothMs = Math.max(smoothMs, anchorMs);
        }
        clockSampleMs = adjustedPosition;
        anchorAt = now;
    }

    function atTime(items, ms) {
        let low = 0;
        let high = items.length;
        while (low < high) {
            const mid = (low + high) >> 1;
            if (items[mid].timeMs <= ms) low = mid + 1;
            else high = mid;
        }
        return low - 1;
    }

    function cjk(char) {
        return /[⺀-鿿豈-﫿︰-﹏＀-￯]/.test(char);
    }

    function needsGap(left, right) {
        return !!left && !!right && !cjk(left[left.length - 1]) && !cjk(right[0])
               && !/^[,.;:!?%)\]}>»”’…、。，！？」』】]/.test(right);
    }

    // A timing marker can split a syllable, not just a word. Recover the
    // actual separators once per visible line, never on the playback clock.
    // If the provider's tokens disagree with the text, retain the old rules.
    function segmentGaps(text, words) {
        if (!text || words.length < 2) return null;
        let cursor = 0;
        const gaps = [];
        for (let i = 0; i < words.length; ++i) {
            const token = (words[i].text || "").trim();
            if (!token) return null;
            const start = cursor;
            while (cursor < text.length && /\s/.test(text[cursor])) ++cursor;
            if (!text.startsWith(token, cursor)) return null;
            if (i) gaps.push(cursor > start && !/\s$/.test(words[i-1].text) && !/^\s/.test(words[i].text));
            cursor += token.length;
        }
        return text.slice(cursor).trim().length ? null : gaps;
    }

    // Word timestamps from the aligner always win. The optional weighted
    // fallback is visual only: it must never invent word-level seek targets.
    function displayWords(line, index) {
        if (lineOnly) return [];
        const words = line.words || [];
        if (words.length) {
            return !heuristic && words.every(word => word.synthetic) ? [] : words;
        }
        if (!heuristic) return [];
        const tokens = [];
        let token = "";
        for (const char of line.text || "") {
            if (/\s/.test(char) || cjk(char)) {
                if (token) tokens.push(token);
                token = "";
                if (cjk(char)) tokens.push(char);
            } else if (/[　-〿！-･]/.test(char) && tokens.length) {
                tokens[tokens.length - 1] += char;
            } else token += char;
        }
        if (token) tokens.push(token);
        if (tokens.length < 2) return [];
        const start = line.timeMs;
        const next = lines[index + 1];
        const span = Math.min(10000, next ? next.timeMs - start : 4000);
        if (span <= 0) return [];
        const weights = tokens.map(text => Array.from(text).length);
        const total = weights.reduce((sum, value) => sum + value, 0);
        let passed = 0;
        return tokens.map((text, i) => {
            const timeMs = start + Math.floor(span * passed / total);
            passed += weights[i];
            return { text, timeMs, endMs: start + Math.floor(span * passed / total), synthetic: true };
        });
    }

    Timer {
        interval: 33
        running: root.clockActive && root.smoothMs < root.clockCeilingMs
        repeat: true
        onTriggered: {
            const predicted = root.anchorMs + Math.max(0, Date.now() - root.anchorAt);
            root.smoothMs = Math.max(root.smoothMs, Math.min(root.clockCeilingMs, predicted));
        }
    }

    function resetPresentation() {
        sample(true);
        resumeTimer.stop();
        resumeAfterReveal = false;
        viewportOnHide = null;
        stopFollow();
        followedLine = -1;
        jumpAt = 0;
        positioned = false;
        Qt.callLater(positionInstantly);
    }

    function positionInstantly() {
        if (!visible || manualScrollPaused) return;
        plainView.contentY = 0;
        if (!synced) return;
        if (listeningLayout) stopFollow();
        list.forceLayout();
        if (activeLineIndex < 0) {
            followedLine = -1;
            list.positionViewAtBeginning();
            return;
        }
        list.positionViewAtIndex(activeLineIndex, ListView.Center);
        followedLine = activeLineIndex;
        positioned = true;
        // An offscreen delegate is positioned before Flow has measured all
        // wrapped rows. Correct the estimate after its first layout.
        Qt.callLater(settlePosition);
    }

    function lineOffset(line) {
        return listeningLayout
            ? line.y - focusBand + Math.min(line.height * 0.13, focusBand * 0.28)
            : line.y + (line.height - list.height) / 2;
    }

    function settlePosition() {
        if (!visible || !synced || manualScrollPaused || scroll.running || applyingFollow) return;
        const line = list.itemAtIndex(activeLineIndex);
        if (line) list.contentY = Math.max(list.originY, lineOffset(line));
    }

    function stopFollow() {
        applyingFollow = false;
        glide.stop();
        scroll.stop();
        versePhase = 1;
    }

    function followVelocity(t) {
        const tangent = followDuration * followSpeed;
        return followDuration > 0
            ? ((followTo - followFrom) * 6 * t * (1 - t) + tangent * (1 - t) * (1 - 3 * t)) / followDuration
            : 0;
    }

    onVersePhaseChanged: {
        if (!applyingFollow) return;
        // One finite Hermite flight: inherit the incoming velocity when a
        // nearby rapid cue retargets, and always reach the destination at rest.
        const t = versePhase;
        const rest = 1 - t;
        list.contentY = followFrom + (followTo - followFrom) * t * t * (3 - 2 * t)
                       + followDuration * followSpeed * t * rest * rest;
    }

    function follow() {
        if (!visible || !synced || manualScrollPaused) return;
        const line = list.itemAtIndex(activeLineIndex);
        if (!positioned || !motion || !line ||
            (listeningLayout && Math.abs(activeLineIndex - followedLine) > 4)) {
            positionInstantly();
            return;
        }
        const targetY = Math.max(list.originY, lineOffset(line));
        if (!listeningLayout) {
            scroll.stop();
            scroll.to = targetY;
            scroll.start();
            followedLine = activeLineIndex;
            return;
        }
        const fromY = list.contentY;
        const delta = targetY - fromY;
        if (Math.abs(delta) < 0.5) {
            if (!applyingFollow) followedLine = activeLineIndex;
            return;
        }
        if (applyingFollow && Math.abs(targetY - followTo) < 0.5) return;
        const passing = playing && activeLineIndex > followedLine && delta > 0 && Date.now() - jumpAt > 450;
        const speed = applyingFollow ? followVelocity(versePhase) : 0;
        const retained = [];
        for (const row of list.contentItem.children) {
            if (row.driftCarry !== undefined) retained.push([row, row.verseDrift]);
        }
        stopFollow();
        followFrom = fromY;
        followTo = targetY;
        followDuration = passing ? 440 : 282;
        // A same-direction tangent within these bounds cannot overshoot.
        const direction = Math.sign(delta);
        followSpeed = direction * Math.max(0, Math.min(speed * direction, 2.7 * Math.abs(delta) / followDuration));
        verseTravel = passing ? Math.min(15, delta * 0.26) : 0;
        for (const pair of retained) pair[0].driftCarry = pair[1];
        followedLine = activeLineIndex;
        versePhase = 0;
        applyingFollow = true;
        glide.start();
    }

    function pauseFollow() {
        stopFollow();
        resumeTimer.restart();
    }

    function seek(ms) {
        resumeTimer.stop();
        if (listeningLayout) jumpAt = Date.now();
        seekRequested(ms);
        Qt.callLater(follow);
    }

    Timer {
        id: resumeTimer
        interval: 3000
        onTriggered: Qt.callLater(root.follow)
    }
    NumberAnimation {
        id: scroll
        target: list
        property: "contentY"
        duration: 360
        easing.type: Easing.OutCubic
    }
    NumberAnimation {
        id: glide
        target: root
        property: "versePhase"
        from: 0
        to: 1
        duration: root.followDuration
        onFinished: root.applyingFollow = false
    }
    onMotionChanged: if (!motion && listeningLayout) {
        stopFollow();
        Qt.callLater(settlePosition);
    }
    // Explicit transport seeks may be shorter than the jitter threshold.
    // Reset the interpolation instead of making lyrics catch up gradually.
    property int seekRevision: 0
    onSeekRevisionChanged: {
        jumpAt = Date.now();
        sample(true);
    }
    onPreviewOffsetMsChanged: {
        jumpAt = Date.now();
        sample(true);
    }
    onPositionMsChanged: sample(false)
    onClockActiveChanged: sample(true)
    onActiveLineIndexChanged: Qt.callLater(follow)
    onLyricsChanged: resetPresentation()
    onTrackKeyChanged: resetPresentation()
    onVisibleChanged: {
        if (!retainViewport) resetPresentation();
        else if (!visible) {
            resumeAfterReveal = resumeTimer.running;
            viewportOnHide = {line: activeLineIndex, width: list.width, height: list.height,
                              y: list.contentY, plainY: plainView.contentY, track: trackKey};
            resumeTimer.stop();
            stopFollow();
        } else {
            const saved = viewportOnHide;
            viewportOnHide = null;
            sample(true);
            if (resumeAfterReveal) {
                resumeAfterReveal = false;
                resumeTimer.restart();
            }
            if (saved && saved.track === trackKey && saved.width === list.width && saved.height === list.height
                      && (manualScrollPaused || saved.line === activeLineIndex)) {
                stopFollow();
                Qt.callLater(function() {
                    if (!visible || trackKey !== saved.track || list.width !== saved.width || list.height !== saved.height) return;
                    if (synced) {
                        list.forceLayout();
                        list.contentY = saved.y;
                    } else plainView.contentY = saved.plainY;
                });
            } else if (!manualScrollPaused) {
                Qt.callLater(follow);
            }
        }
    }
    onWidthChanged: Qt.callLater(positionInstantly)
    onHeightChanged: Qt.callLater(positionInstantly)
    Component.onCompleted: resetPresentation()

    FontMetrics {
        id: metrics
        // WebView's medium variable face resolves differently in Qt/Windows.
        // Match its measured advance and line height, not just its CSS weight.
        font.family: Theme.font
        font.pixelSize: root.listeningLayout ? Math.max(24, Math.min(38, Math.round(list.width / 19))) : 24
        font.weight: root.listeningLayout ? 650 : 700
        font.letterSpacing: root.listeningLayout ? -0.55 : -1
    }

    readonly property bool canMask: GraphicsInfo.api !== GraphicsInfo.Software
                                    && GraphicsInfo.api !== GraphicsInfo.Unknown
    readonly property bool featherTimedStage: listeningLayout && synced
    readonly property bool useStageMask: canMask && visible && hasText
                                        && (!featherTimedStage || (motion && !highContrast))
    // This band belongs to the ink, not to the scene behind it. Finish the
    // feather before the physical clip, so even the blur tail cannot hit it.
    readonly property real inkGuard: Math.min(7, list.height * 0.036)
    readonly property real edgeHitGuard: Math.min(18, list.height * 0.09)
    readonly property rect focalInk: {
        const y = list.contentY;
        const row = useStageMask && featherTimedStage ? list.itemAtIndex(activeLineIndex) : null;
        return row ? Qt.rect(0, row.y - y + 4, 0, Math.max(0, row.height - 8)) : Qt.rect(0, -1, 0, 0);
    }
    readonly property bool focalFits: focalInk.y >= 0 && focalInk.height > 0
                                     && focalInk.y + focalInk.height <= list.height
    readonly property real topInkFull: {
        const width = Math.min(56, list.height * 0.24);
        return focalFits ? Math.min(width, Math.max(inkGuard + Math.min(4, list.height * 0.04), focalInk.y)) : width;
    }
    readonly property real bottomInkFull: {
        const width = Math.min(68, list.height * 0.27);
        return focalFits ? Math.min(width, Math.max(inkGuard + Math.min(4, list.height * 0.04),
                                                   list.height - focalInk.y - focalInk.height)) : width;
    }
    function edgeRamp(value) {
        const t = Math.max(0, Math.min(1, value));
        return t * t * (3 - 2 * t);
    }

    Rectangle {
        id: stageMask
        anchors.fill: parent
        visible: false
        layer.enabled: root.useStageMask
        readonly property real h: Math.max(1, height)
        gradient: Gradient {
            GradientStop { position: 0; color: "transparent" }
            GradientStop { position: root.featherTimedStage ? root.inkGuard / stageMask.h : 0; color: "transparent" }
            GradientStop {
                position: root.featherTimedStage ? root.topInkFull / stageMask.h
                          : Math.min(0.5, (root.synced ? 24 : 20) / stageMask.h)
                color: "black"
            }
            GradientStop {
                position: root.featherTimedStage ? 1 - root.bottomInkFull / stageMask.h
                                                : (root.synced ? 0.7 : 0.84)
                color: "black"
            }
            GradientStop {
                position: root.featherTimedStage ? 1 - root.inkGuard / stageMask.h : 0.86
                color: root.featherTimedStage ? "transparent" : Qt.rgba(0, 0, 0, 0.9)
            }
            GradientStop { position: 1; color: "transparent" }
        }
    }
    Item {
        id: stage
        anchors.fill: parent
        clip: true
        visible: root.hasText
        layer.enabled: root.useStageMask
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: stageMask
            // The default zero spread is a threshold, not an alpha fade.
            // These values map the whole mask alpha range to smooth coverage.
            maskThresholdMin: root.featherTimedStage ? 0.5 : 0
            maskSpreadAtMin: root.featherTimedStage ? 1 : 0
        }

        ListView {
            id: list
            objectName: "syncedViewport"
            anchors.fill: parent
            visible: root.synced
            clip: true
            model: (visible || root.retainViewport) && root.synced ? root.lines : []
            spacing: 16
            boundsBehavior: Flickable.StopAtBounds
            header: Item { width: list.width; height: root.listeningLayout ? root.focusBand : 24 }
            footer: Item { width: list.width; height: root.listeningLayout ? Math.max(0, list.height - root.focusBand) : list.height / 2 }
            Accessible.name: qsTr("Letra alineada")
            onDraggingChanged: if (dragging) root.pauseFollow()
            onMovementEnded: if (root.manualScrollPaused) resumeTimer.restart()
            WheelHandler {
                target: null
                blocking: false
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: function(event) {
                    root.pauseFollow();
                    event.accepted = false;
                }
            }

            delegate: Item {
                id: line
                required property int index
                required property var modelData
                objectName: "lyricLine-" + index
                readonly property var words: root.wordsByLine[index] || []
                readonly property var gaps: root.segmentGaps(modelData.text, words)
                readonly property bool active: index === root.activeLineIndex
                readonly property bool near: Math.abs(index - root.activeLineIndex) === 1
                readonly property bool past: index < root.activeLineIndex
                readonly property bool rtl: /^[^A-Za-zÀ-ɏ⺀-鿿]*[\u0590-\u08ff]/.test(modelData.text)
                readonly property real layoutY: y - list.contentY
                readonly property real viewportY: layoutY + verseDrift
                readonly property bool inViewport: viewportY < list.height && viewportY + height > 0
                readonly property bool reading: !!pointer?.containsMouse || activeFocus
                                                || !!list?.moving || !!root?.manualScrollPaused
                function distanceAt(center) {
                    const delta = center - root.apertureY;
                    const span = delta < 0 ? root.apertureY : list.height - root.apertureY;
                    const depth = Math.min(1, Math.abs(delta) / Math.max(1, span));
                    return 0.18 + 0.82 * depth * (1.5 - depth * 0.5);
                }
                // Optical depth follows painted geometry and is never keyed
                // to delegate count or index. Every intersecting row far
                // enough from the aperture retains blur until it leaves.
                readonly property real lensDistance: distanceAt(viewportY + height / 2)
                property real focusWeight: active ? 1 : 0
                Behavior on focusWeight {
                    enabled: root.stageMotion
                    NumberAnimation { duration: 298; easing.type: Easing.InOutSine }
                }
                readonly property real blurAmount: {
                    if (!root?.depthEnabled || !list || !inViewport || reading || active) return 0;
                    // A sung row needs no intermediate blur texture. The
                    // departing row can still ease out, but is never sharp.
                    const depth = Math.max(0, Math.min(1, (lensDistance - 0.18) / 0.82));
                    const radius = 0.30 + 0.70 * Math.pow(depth, 0.78);
                    return radius * (1 - 0.44 * focusWeight);
                }
                property real driftCarry: 0
                readonly property real verseDrift: {
                    if (!root?.applyingFollow || !list || !root.stageMotion || reading || layoutY > list.height + 18
                        || layoutY + height < -18) return 0;
                    const phase = root.versePhase;
                    const lag = distanceAt(layoutY + height / 2) * 0.14;
                    const t = Math.max(0, (phase - lag) / (1 - lag));
                    const rest = 1 - t;
                    // Neither launch nor landing has a velocity step. Ease
                    // out the captured offset if a cue arrives mid-flight.
                    const pulse = 34 * t * t * rest * rest * (1 - 2.0 * t);
                    return driftCarry * (1 - phase * phase * (3 - 2 * phase)) + root.verseTravel * pulse;
                }
                readonly property real emphasis: {
                    if (root.listeningLayout) {
                        if (active) return 1;
                        if (reading) return activeFocus || pointer.containsMouse ? 1 : 0.82;
                        const depth = 1 - lensDistance;
                        const quiet = root.highContrast ? 0.85
                            : root.depthEnabled ? 0.37 + 0.32 * depth : 0.43 + 0.28 * depth;
                        // The entire active verse takes focus at the cue. Word
                        // timing/ink below still distinguishes what is sung.
                        return root.stageMotion ? quiet + (1 - quiet) * 0.30 * focusWeight : quiet;
                    }
                    if (active) return 1;
                    if (pointer.containsMouse || activeFocus) return 0.78;
                    if (past) return near ? 0.44 : 0.30;
                    return near ? 0.56 : 0.38;
                }
                readonly property real hitTop: root.featherTimedStage ? Math.max(0, root.edgeHitGuard - layoutY) : 0
                readonly property real hitBottom: root.featherTimedStage
                    ? Math.min(height, list.height - root.edgeHitGuard - layoutY) : height
                readonly property bool hittable: hitBottom > hitTop
                    && (!root.featherTimedStage || root.useStageMask
                        || ((active || activeFocus) && layoutY >= 0 && layoutY + height <= list.height)
                        || (layoutY + 4 > root.inkGuard + 5
                            && list.height - layoutY - height + 4 > root.inkGuard + 5))
                readonly property real edge: {
                    if (root.useStageMask) return 1;
                    if (!root.featherTimedStage) {
                        const center = layoutY + height / 2;
                        return Math.max(0, Math.min(1, center / 24, (list.height - center) / (list.height * 0.14)));
                    }
                    if ((active || activeFocus) && viewportY >= 0 && viewportY + height <= list.height)
                        return 1;
                    // No shader needed for Lite, reduced motion, or Software.
                    const top = root.edgeRamp((viewportY + 4 - root.inkGuard) / 22);
                    const bottom = root.edgeRamp((list.height - viewportY - height + 4 - root.inkGuard) / 28);
                    return top * bottom;
                }
                width: list.width
                height: Math.max(32, words.length ? flow.implicitHeight : unbroken.implicitHeight) + 8
                onHeightChanged: if (active) Qt.callLater(root.settlePosition)
                activeFocusOnTab: hittable
                Accessible.role: Accessible.Button
                Accessible.name: modelData.text || "♪"
                Accessible.onPressAction: if (line.hittable) root.seek(line.modelData.timeMs)
                Keys.onReturnPressed: if (line.hittable) root.seek(line.modelData.timeMs)
                Keys.onSpacePressed: if (line.hittable) root.seek(line.modelData.timeMs)

                Rectangle {
                    anchors.fill: parent
                    anchors.leftMargin: 18
                    anchors.rightMargin: 18
                    radius: 5
                    color: "transparent"
                    border.width: 1
                    border.color: Theme.focusRing
                    visible: line.activeFocus
                }

                Item {
                    anchors.fill: parent
                    anchors.leftMargin: 24
                    anchors.rightMargin: 24
                    anchors.topMargin: 4
                    anchors.bottomMargin: 4
                    scale: root.listeningLayout ? 1 : (line.active ? 1.015 : 1)
                    transformOrigin: line.rtl ? Item.Right : Item.Left
                    transform: Translate { y: line.verseDrift }
                    property real ink: line.emphasis
                    opacity: ink * line.edge
                    Behavior on ink {
                        enabled: !root.listeningLayout
                        NumberAnimation { duration: root.motion ? 360 : 0; easing.type: Easing.OutQuart }
                    }
                    Behavior on scale { NumberAnimation { duration: root.motion ? 380 : 0; easing.type: Easing.OutQuart } }

                    // Keep the original texture out of Qt's blur mix: at a
                    // subthreshold LOD it produces a sharp core plus soft
                    // copies. Vary the spread of the blurred levels instead.
                    // Fixed geometry and no automatic padding per frame.
                    Item {
                        id: lensTexture
                        readonly property int padding: 16
                        anchors.fill: parent
                        anchors.margins: -padding
                        layer.enabled: line.blurAmount > 0.06
                        layer.smooth: true
                        layer.effect: MultiEffect {
                            blurEnabled: true
                            blurMax: 16
                            blur: 1
                            blurMultiplier: {
                                const depth = Math.max(0, (line.blurAmount - 0.30) / 0.70);
                                // Real optical falloff (not just lower ink
                                // opacity), with a modest floor for nearby verses.
                                const raw = depth > 0 ? 0.77 * depth * (0.28 + 0.72 * depth) : 0;
                                return Math.round(raw * 25) / 25;
                            }
                            autoPaddingEnabled: false
                        }
                        Item {
                            anchors.fill: parent
                            anchors.margins: lensTexture.padding

                            Text {
                                id: unbroken
                                visible: !line.words.length
                                width: parent.width
                                font: metrics.font
                                color: Theme.text
                                text: visible ? (line.modelData.text || "♪") : ""
                                textFormat: Text.PlainText
                                lineHeightMode: Text.FixedHeight
                                lineHeight: root.listeningLayout ? Math.ceil(metrics.font.pixelSize * 1.3) : 32
                                wrapMode: Text.Wrap
                            }

                            Flow {
                                id: flow
                                width: parent.width
                                layoutDirection: line.rtl ? Qt.RightToLeft : Qt.LeftToRight
                                Repeater {
                                    model: line.words
                                    delegate: Item {
                                        id: token
                                        required property var modelData
                                        required property int index
                                        readonly property var next: line.words[index + 1]
                                        readonly property bool current: line.active && index === root.activeWordIndex
                                        readonly property bool dim: line.active && index >= root.activeWordIndex
                                                                    && !(current && !root.motion)
                                        readonly property real gap: next && (line.gaps ? line.gaps[index]
                                                                                      : root.needsGap(modelData.text, next.text))
                                                                     ? metrics.advanceWidth(" ") : 0
                                        width: Math.min(flow.width, base.implicitWidth + gap)
                                        height: Math.max(32, base.implicitHeight)
                                        objectName: "lyricWord-" + line.index + "-" + index

                                        Text {
                                            id: base
                                            x: line.rtl ? token.gap : 0
                                            width: Math.max(1, token.width - token.gap)
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: token.modelData.text
                                            textFormat: Text.PlainText
                                            font: metrics.font
                                            wrapMode: Text.WrapAnywhere
                                            color: Theme.text
                                            opacity: !token.dim ? 1
                                                        : root.listeningLayout ? (Theme.dark ? 0.66 : 0.74)
                                                        : (Theme.dark ? 0.44 : 0.61)
                                        }

                                        // Only the sung word has a moving layer, not every
                                        // glyph of every row kept in the ListView cache.
                                        Loader {
                                            active: token.current && root.motion && root.visible
                                            x: base.x
                                            width: base.width
                                            height: token.height
                                            sourceComponent: Component {
                                                WordSweep {
                                                    word: token.modelData
                                                    rtl: line.rtl
                                                    // A queued sweep can outlive its ListView row
                                                    // while a new track replaces the lyric model.
                                                    nextMs: token.next?.timeMs
                                                            ?? (line ? root.lines[line.index + 1]?.timeMs : null)
                                                            ?? word.timeMs + 600
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                MouseArea {
                    id: pointer
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.leftMargin: 24
                    anchors.rightMargin: 24
                    y: line.hitTop
                    height: Math.max(0, line.hitBottom - line.hitTop)
                    enabled: line.hittable
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onPressed: root.pauseFollow()
                    onClicked: function(mouse) {
                        const p = mapToItem(flow, mouse.x, mouse.y);
                        const token = flow.childAt(p.x, p.y);
                        const word = token && token.modelData;
                        const onText = word && (line.rtl ? p.x >= token.x + token.gap
                                                         : p.x < token.x + token.width - token.gap);
                        root.seek(onText && !word.synthetic ? word.timeMs : line.modelData.timeMs);
                    }
                }
            }
        }
        Flickable {
            id: plainView
            objectName: "plainViewport"
            anchors.fill: parent
            visible: !root.synced && root.hasText
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            contentWidth: width
            contentHeight: plainText.implicitHeight + 60
            Text {
                id: plainText
                objectName: "plainLyrics"
                x: 24
                y: 20
                width: Math.max(1, plainView.width - 48)
                text: plainView.visible ? root.plain : ""
                textFormat: Text.PlainText
                font.family: Theme.font
                font.pixelSize: 17
                color: Theme.text
                lineHeight: 1.8
                wrapMode: Text.Wrap
            }
        }
    }

    component WordSweep: Item {
        id: sweep
        objectName: "lyricSweep"
        required property var word
        required property bool rtl
        required property real nextMs
        readonly property real elapsed: root.smoothMs - word.timeMs
        readonly property real span: Math.min(600, Math.max(1, nextMs - word.timeMs))
        readonly property real progress: root.activeWordProgress
        property bool animateLetters: false
        readonly property var glyphs: animateLetters ? Array.from(word.text) : []
        // Keep joined scripts and combining sequences intact. A seek into
        // the middle of a word must not replay its opening wave.
        Component.onCompleted: {
            animateLetters = root.playing && elapsed >= -120 && elapsed <= 160 && span >= 140
                             && !rtl && !/[\u0300-\u036f\u0900-\u0dff\u200d]/.test(word.text)
                             && height <= 36;
        }
        Item {
            id: mask
            width: sweep.width
            height: sweep.height
            visible: false
            layer.enabled: root.canMask
            transform: Scale { origin.x: mask.width / 2; xScale: sweep.rtl ? -1 : 1 }
            Rectangle {
                // 16 px feather, travelling from fully outside the left edge
                // to fully outside the right edge of the token.
                readonly property real edge: sweep.progress * (sweep.width + 16) - 8
                width: 2 * sweep.width + 32
                height: mask.height
                x: edge - width / 2
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.5 - 8 / (2 * sweep.width + 32); color: "black" }
                    GradientStop { position: 0.5 + 8 / (2 * sweep.width + 32); color: "transparent" }
                }
            }
        }

        Item {
            id: reveal
            width: root.canMask ? sweep.width : sweep.width * sweep.progress
            x: sweep.rtl ? sweep.width - width : 0
            height: sweep.height
            clip: !root.canMask
            layer.enabled: root.canMask
            layer.effect: MultiEffect { maskEnabled: true; maskSource: mask }
            Text {
                visible: !sweep.animateLetters
                x: -reveal.x
                width: sweep.width
                anchors.verticalCenter: parent.verticalCenter
                font: metrics.font
                text: sweep.word.text
                textFormat: Text.PlainText
                wrapMode: Text.WrapAnywhere
                color: Theme.text
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                Repeater {
                    model: sweep.glyphs
                    delegate: Text {
                        id: glyph
                        required property string modelData
                        required property int index
                        text: modelData
                        textFormat: Text.PlainText
                        font: metrics.font
                        color: Theme.text
                        transform: Translate {
                            // Damped vertical spring (k=150, c=16, v0=-50).
                            y: {
                                if (!root.playing) return 0;
                                const t = (sweep.elapsed - glyph.index * sweep.span / sweep.glyphs.length) / 1000;
                                if (t <= 0 || t >= 0.48) return 0;
                                return -50 / Math.sqrt(86) * Math.exp(-8 * t) * Math.sin(Math.sqrt(86) * t);
                            }
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        id: label
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: root.manualScrollPaused ? 20 : 16
        anchors.bottomMargin: root.manualScrollPaused ? 12 : 8
        visible: root.showSourceBadge && root.hasText
        width: Math.min(root.width * (root.manualScrollPaused ? 0.9 : 0.72), caption.implicitWidth + 14)
        height: root.manualScrollPaused ? 26 : 21
        radius: root.manualScrollPaused ? 8 : 5
        color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, root.manualScrollPaused ? 0.88 : 0.62)
        Text {
            id: caption
            objectName: "lyricsSource"
            anchors.centerIn: parent
            width: Math.max(0, parent.width - 14)
            text: root.manualScrollPaused ? qsTr("Desplazamiento automático en pausa") : root.sourceLabel
            color: root.manualScrollPaused ? Theme.text : Theme.textSecondary
            font.pixelSize: root.manualScrollPaused ? 12 : 11
            font.weight: root.manualScrollPaused ? 600 : 500
            font.family: Theme.font
            elide: Text.ElideRight
        }
        HoverHandler { id: sourceHover }
        ToolTip.visible: sourceHover.hovered && !root.manualScrollPaused
        ToolTip.text: root.sourceLabel + (root.anchorCoverageLabel.length
                        ? " · " + root.anchorCoverageLabel : "")
    }

    Column {
        anchors.centerIn: parent
        width: Math.max(1, parent.width - 40)
        visible: !root.hasText
        spacing: 12
        BusyIndicator {
            visible: running
            running: root.loading && !root.hasText && root.visible
            anchors.horizontalCenter: parent.horizontalCenter
            width: 24
            height: 24
        }
        Text {
            width: parent.width
            objectName: "lyricsEmptyMessage"
            text: root.loading ? qsTr("Buscando la letra…")
                               : !root.trackKey ? qsTr("Reproduce una pista para ver su letra.")
                                                : (root.emptyText || qsTr("No encontramos la letra de esta canción."))
            font.family: Theme.font
            font.pixelSize: 13
            color: Theme.textSecondary
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
        }
        Loader {
            anchors.horizontalCenter: parent.horizontalCenter
            width: parent.width
            active: !!root.emptyActions && !root.loading && !!root.trackKey
            visible: active
            sourceComponent: root.emptyActions
        }
        ActionButton {
            objectName: "retryLyrics"
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.refreshLabel
            small: true
            visible: root.refreshAvailable && !root.loading && !!root.trackKey
            icon: "refresh"
            onClicked: root.refreshRequested()
        }
    }
}
