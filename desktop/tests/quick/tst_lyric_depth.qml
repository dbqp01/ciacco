pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

Item {
    id: scene
    width: 920
    height: 620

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
                height: 510
                trackKey: "synthetic.depth"
                listeningLayout: true
                retainViewport: true
                motion: true
                heuristic: false
                lyrics: ({isSynced: true, hasWordTiming: true, lines: check.verse})
            }
        }

        function layerAndInteraction() {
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
                verify(neighbor.blurAmount > 0.24);
                verify(wrapped.blurAmount > neighbor.blurAmount);
            } else {
                compare(neighbor.blurAmount, 0);
            }
            const count = () => list.contentItem.children.filter(item => item.blurAmount > 0.012).length;
            verify(count() <= 7);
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

        function test_follow_changes_focus_and_does_not_move_hitboxes() {
            const ctx = layerAndInteraction();
            const v = ctx.view;
            const list = ctx.list;
            mouseMove(scene, 800, 18);
            const staticY = ctx.neighbor.y;
            v.positionMs = 2160;
            v.playing = true; // local clock only: no bridge or hardware output
            tryCompare(v, "activeLineIndex", 2, 1000);
            tryVerify(() => v.versePhase > 0.05 && v.versePhase < 0.90, 350,
                      "adjacent automatic hand-off has finite row motion");
            if (v.depthEnabled) {
                verify(ctx.neighbor.blurAmount > 0 && ctx.neighbor.blurAmount < 1);
                verify(ctx.row.blurAmount > 0, "departing verse takes on depth");
            }
            verify(ctx.neighbor.verseDrift > 0 && ctx.neighbor.verseDrift < 23);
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
