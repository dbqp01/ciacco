pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

Item {
    id: scene
    width: 920
    height: 740

    TestCase {
        id: check
        name: "LyricDepth"
        when: windowShown

        readonly property var verse: Array.from({length: 42}, (_, i) => {
            const t = i * 1200;
            if (i === 3) return {
                timeMs: t, text: "La mañana dejó una canción en la ventana que mira hacia el río",
                words: ["La", "mañana", "dejó", "una", "canción", "en", "la", "ventana",
                        "que", "mira", "hacia", "el", "río"].map((word, n) => ({text: word, timeMs: t + n * 70}))
            };
            return {timeMs: t, text: ["Enciende la luz del andén", "Brilla detrás del sol",
                                      "Nos quedó la canción", "Volverá la voz"][i % 4]};
        })
        Component {
            id: lens
            SyncedLyrics {
                width: 444
                height: 670
                trackKey: "synthetic.depth"
                listeningLayout: true
                retainViewport: true
                motion: true
                heuristic: false
                lyrics: ({isSynced: true, hasWordTiming: true, lines: check.verse})
            }
        }

        Component {
            id: fixtureTransport
            Timer {
                required property var view
                required property real initialPosition
                required property double initialTime
                interval: 100
                repeat: true
                running: !!view && view.playing
                onTriggered: view.positionMs = initialPosition + Date.now() - initialTime
            }
        }

        function startFixtureTransport(view) {
            verify(createTemporaryObject(fixtureTransport, scene, {
                view, initialPosition: view.positionMs, initialTime: Date.now()
            }));
            view.playing = true;
        }

        function layerAndInteraction() {
            mouseMove(scene, 830, 16);
            const view = createTemporaryObject(lens, scene, {positionMs: 2100});
            verify(view);
            const list = findChild(view, "syncedViewport");
            tryCompare(view, "activeLineIndex", 1);
            wait(475);
            const row = list.itemAtIndex(1);
            const neighbor = list.itemAtIndex(2);
            const wrapped = list.itemAtIndex(3);
            verify(row && neighbor && wrapped);
            verify(wrapped.height > row.height, "long timed verse wraps");
            compare(row.blurAmount, 0);
            compare(view.depthEnabled, view.canMask && !view.highContrast);
            if (view.depthEnabled) {
                verify(neighbor.blurAmount > 0.18);
                verify(wrapped.blurAmount > neighbor.blurAmount);
            } else {
                compare(neighbor.blurAmount, 0);
            }
            const count = () => list.contentItem.children.filter(item => item.blurAmount > 0.012).length;
            verify(count() <= list.contentItem.children.filter(item => item.inViewport).length);
            return {view, list, row, neighbor, wrapped, count};
        }

        function test_lens_layer_and_reading() {
            const ctx = layerAndInteraction();
            const v = ctx.view;
            const list = ctx.list;
            mouseMove(ctx.neighbor, 80, ctx.neighbor.height / 2);
            tryCompare(ctx.neighbor, "reading", true);
            compare(ctx.neighbor.blurAmount, 0, "pointed line becomes instantly sharp");
            mouseMove(scene, 800, 10);
            ctx.wrapped.forceActiveFocus(Qt.TabFocusReason);
            compare(ctx.wrapped.blurAmount, 0, "keyboard focus is always sharp");
            const before = list.contentY;
            for (let i = 0; i < 3; ++i)
                mouseWheel(list, list.width / 2, list.height / 2, 0, -120, Qt.NoButton, Qt.NoModifier);
            tryCompare(v, "manualScrollPaused", true);
            tryVerify(() => list.contentY > before + 10);
            compare(ctx.count(), 0, "no cached blur while reading");
            const at = list.contentY;
            v.visible = false;
            tryCompare(v, "clockActive", false);
            v.visible = true;
            tryVerify(() => Math.abs(list.contentY - at) < 1 && v.manualScrollPaused);
            v.motion = false;
            compare(v.depthEnabled, false);
            v.positionMs = 24800;
            tryVerify(() => v.activeLineIndex > 18);
            compare(ctx.count(), 0);
        }

        function test_optical_depth_never_returns_to_sharp_at_the_edge() {
            const ctx = layerAndInteraction();
            const v = ctx.view;
            const list = ctx.list;
            v.positionMs = 7500;
            tryCompare(v, "activeLineIndex", 6);
            tryVerify(() => !v.applyingFollow);
            mouseMove(scene, 830, 10);
            wait(340);
            const rows = list.contentItem.children.filter(row => row.inViewport && row.blurAmount !== undefined);
            verify(rows.length >= 9, "tall viewport must exercise more than six neighbors");
            compare(list.itemAtIndex(6).blurAmount, 0);
            if (!v.depthEnabled) {
                compare(ctx.count(), 0);
                return;
            }
            for (const side of [-1, 1]) {
                const center = row => row.viewportY + row.height / 2 - v.apertureY;
                const neighbors = rows.filter(row => !row.active && center(row) * side > 0)
                    .sort((a, b) => Math.abs(center(a)) - Math.abs(center(b)));
                verify(neighbors.length >= 3);
                for (let i = 0; i < neighbors.length; ++i) {
                    verify(neighbors[i].blurAmount > 0.18);
                    if (i) verify(neighbors[i].blurAmount >= neighbors[i - 1].blurAmount,
                                  "blur cannot decrease toward a visible edge");
                }
            }
            const tail = rows.reduce((lowest, row) => row.viewportY > lowest.viewportY ? row : lowest);
            verify(tail.index > 9 && tail.blurAmount > 0.65, "fourth or later neighbor must stay defocused");
            compare(list.contentItem.children.filter(row => row.inViewport === false && row.blurAmount > 0).length, 0);
            tail.forceActiveFocus(Qt.TabFocusReason);
            tryCompare(tail, "blurAmount", 0);
        }

        function test_rapid_cues_keep_velocity_and_large_seek_settles() {
            const times = check.verse.map((row, i) => ({
                timeMs: i < 3 ? row.timeMs : 2550 + (i - 3) * 174,
                text: row.text
            }));
            const v = createTemporaryObject(lens, scene, {positionMs: 2420,
                lyrics: {isSynced: true, lines: times}});
            verify(v);
            mouseMove(scene, 830, 16);
            wait(390);
            startFixtureTransport(v);
            tryVerify(() => v.followedLine >= 4 && v.followSpeed > 0, 1000,
                      "adjacent rapid retarget must inherit non-zero velocity");
            compare(v.followVelocity(1), 0);
            v.playing = false;
            v.positionMs = times[26].timeMs + 3;
            tryCompare(v, "activeLineIndex", 26);
            tryCompare(v, "applyingFollow", false);
            const list = findChild(v, "syncedViewport");
            tryVerify(() => list.itemAtIndex(26) && list.itemAtIndex(26).inViewport);
            const row = list.itemAtIndex(26);
            tryCompare(row, "blurAmount", 0);
            compare(row.verseDrift, 0);
            tryVerify(() => Math.abs(row.viewportY - v.focusBand) < 14, 500,
                      "seek anchor: " + row.viewportY + " vs " + v.focusBand + " @" + list.contentY);
        }

        Component {
            id: opticalMatte
            Rectangle { width: 444; height: 670; color: "#442719" }
        }

        function test_no_ink_or_hit_reaches_the_physical_edge() {
            const matte = createTemporaryObject(opticalMatte, scene);
            const lines = Array.from({length: 42}, (_, i) => ({timeMs: i * 1000,
                text: "IIII  LUZ Y AGUA  IIII"}));
            const v = createTemporaryObject(lens, matte, {positionMs: 7100, showSourceBadge: false,
                lyrics: {isSynced: true, lines}});
            verify(v);
            tryCompare(v, "activeLineIndex", 7);
            const list = findChild(v, "syncedViewport");
            mouseMove(scene, 830, 16);
            wait(540);

            function partiallyExpose(index, top) {
                list.positionViewAtIndex(index, ListView.Center);
                list.forceLayout();
                const row = list.itemAtIndex(index);
                verify(row);
                list.contentY = row.y + row.height / 2 - (top ? 0 : list.height);
                wait(90);
                verify(row.inViewport && (top ? row.viewportY < 0 : row.viewportY + row.height > list.height));
                return row;
            }
            function rowSignal(image, y0, y1) {
                const ox = Math.floor(image.width * 0.05);
                let strongest = 0;
                for (let y = y0; y < y1; ++y) {
                    const r = image.red(image.width - 3, y);
                    const g = image.green(image.width - 3, y);
                    for (let x = ox; x < image.width * 0.73; ++x)
                        strongest = Math.max(strongest, Math.abs(r - image.red(x, y))
                            + Math.abs(g - image.green(x, y)));
                }
                return strongest;
            }
            partiallyExpose(9, true);
            const atTop = grabImage(matte);
            verify(rowSignal(atTop, 0, 3) <= 4, "ink cannot hit the top clip");
            verify(rowSignal(atTop, 42, 105) > 8, "the visible body is not hidden to fix a clip");
            partiallyExpose(16, false);
            const atBottom = grabImage(matte);
            verify(rowSignal(atBottom, atBottom.height - 3, atBottom.height) <= 4, "ink cannot hit the bottom clip");

            const seeks = signalSpy.createObject(check, {target: v});
            mouseClick(list, 42, list.height - 2);
            compare(seeks.count, 0, "the invisible edge does not receive clicks");
            const before = list.contentY;
            mouseDrag(list, 390, Math.floor(list.height * 0.72), 0, -94);
            tryVerify(() => list.contentY > before + 12, 1200, "flickable still steals the drag from text");
            compare(seeks.count, 0);

            // A complete active verse close to the clip still keeps its ink.
            list.positionViewAtIndex(7, ListView.Center);
            list.forceLayout();
            const active = list.itemAtIndex(7);
            verify(active);
            list.contentY = active.y - 10;
            wait(400);
            tryCompare(active, "blurAmount", 0);
            if (v.useStageMask) {
                verify(v.focalFits);
                verify(v.topInkFull <= v.focalInk.y + 0.5);
            }
            active.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            tryCompare(seeks, "count", 1);
            compare(seeks.signalArguments[0][0], 7000);
            seeks.destroy();
        }

        function test_rendered_blur_has_no_needle_at_its_center() {
            const strokes = Array.from({length: 24}, (_, i) => ({timeMs: 1000 * i, text: "|"}));
            const matte = createTemporaryObject(opticalMatte, scene);
            verify(matte);
            const v = createTemporaryObject(lens, matte, {positionMs: 4270,
                lyrics: {isSynced: true, lines: strokes}});
            verify(v);
            tryCompare(v, "activeLineIndex", 4);
            if (!v.depthEnabled) skip("Only a hardware shader can defocus ink");
            mouseMove(scene, 830, 16);
            wait(575);

            const list = findChild(v, "syncedViewport");
            const image = grabImage(matte);
            const scale = image.width / v.width;
            function coreFraction(index) {
                const row = list.itemAtIndex(index);
                verify(row && row.inViewport && row.viewportY > 12
                       && row.viewportY + row.height < v.height - 30);
                const sy = Math.round((row.viewportY + row.height / 2) * scale);
                const profile = [];
                const luma = (x, y) => (image.red(x, y) * 54 + image.green(x, y) * 183
                                       + image.blue(x, y) * 19) / 256;
                const margin = Math.round(92 * scale);
                let sum = 0, weighted = 0;
                for (let x = Math.round(2 * scale); x < Math.round(90 * scale); ++x) {
                    let ink = 0;
                    for (let y = sy - 5; y <= sy + 5; ++y)
                        ink += Math.abs(luma(x, y) - luma(margin, y));
                    profile.push([x, ink]);
                    sum += ink;
                    weighted += x * ink;
                }
                verify(sum > 30, "a blurred stroke still renders at row " + index + ": " + sum);
                const mean = weighted / sum;
                const core = profile.filter(sample => Math.abs(sample[0] - mean) <= 2.5 * scale)
                    .reduce((ink, sample) => ink + sample[1], 0) / sum;
                const variance = profile.reduce((spread, sample) =>
                    spread + sample[1] * Math.pow((sample[0] - mean) / scale, 2), 0) / sum;
                return {core, spread: Math.sqrt(variance)};
            }
            const focal = coreFraction(4);
            const near = coreFraction(5);
            const far = coreFraction(8);
            verify(focal.core > 0.74, "active pixels should not be blurred: " + focal.core);
            verify(near.core < 0.60 && far.core < 0.60, "inactive strokes may not keep a sharp source core: " + near.core + " / " + far.core);
            verify(far.spread > near.spread + 0.2, "the falloff should keep broadening at a distance: " + far.spread + " / " + near.spread);
        }

        function test_full_wrapped_focus_does_not_change_word_ink() {
            const ctx = layerAndInteraction();
            const v = ctx.view;
            const previous = ctx.neighbor;
            const wrapped = ctx.wrapped;
            const height = wrapped.height;
            v.positionMs = 2500;
            tryCompare(v, "activeLineIndex", 2);
            wait(320);
            v.positionMs = 3610;
            compare(v.activeLineIndex, 3);
            compare(wrapped.blurAmount, 0);
            compare(wrapped.emphasis, 1);
            verify(previous.emphasis < 0.93, "only the active verse has full emphasis");
            compare(wrapped.height, height);
            const started = findChild(wrapped, "lyricWord-3-0");
            const next = findChild(wrapped, "lyricWord-3-1");
            verify(started && next && started.current);
            verify(next.dim && !next.current, "future karaoke words still have their original dim state");
            if (v.depthEnabled)
                verify(previous.blurAmount > 0.14);
        }

        function test_follow_changes_focus_and_does_not_move_hitboxes() {
            const ctx = layerAndInteraction();
            const v = ctx.view;
            const list = ctx.list;
            mouseMove(scene, 800, 18);
            const staticY = ctx.neighbor.y;
            v.positionMs = 2160;
            startFixtureTransport(v); // synthetic 100 ms transport, no hardware output
            tryCompare(v, "activeLineIndex", 2, 1000);
            tryVerify(() => v.versePhase > 0.05 && v.versePhase < 0.90, 350,
                      "adjacent automatic hand-off has finite row motion");
            if (v.depthEnabled) {
                compare(ctx.neighbor.blurAmount, 0, "a new active verse is fully sharp from the cue");
                verify(ctx.row.blurAmount > 0, "departing verse takes on depth immediately");
            }
            verify(Math.abs(ctx.neighbor.verseDrift) > 0.03 && Math.abs(ctx.neighbor.verseDrift) < 18);
            compare(ctx.neighbor.y, staticY, "transform never moves the row hitbox");
            v.playing = false;
            v.positionMs = 2620;
            tryCompare(v, "versePhase", 1, 600);
            compare(ctx.neighbor.verseDrift, 0);
            tryCompare(ctx.neighbor, "blurAmount", 0, 650);
            const seeks = signalSpy.createObject(check, {target: v});
            verify(seeks);
            ctx.neighbor.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            tryCompare(seeks, "count", 1);
            compare(seeks.signalArguments[0][0], 2400);
            v.positionMs = 3930;
            tryCompare(v, "activeLineIndex", 3);
            const token = findChild(list.itemAtIndex(3), "lyricWord-3-1");
            verify(token);
            mouseClick(token);
            tryCompare(seeks, "count", 2);
            compare(seeks.signalArguments[1][0], 3670, "a timed word still seeks to its own timestamp");
            v.positionMs = 30;
            tryCompare(v, "activeLineIndex", 0);
            tryCompare(v, "versePhase", 1, 600);
            verify(!v.clockActive);
            seeks.destroy();
        }

        Component { id: signalSpy; SignalSpy { signalName: "seekRequested" } }
    }
}
