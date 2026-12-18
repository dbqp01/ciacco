import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 560
    height: 340

    SyncedLyrics {
        id: view
        anchors.fill: parent
        trackKey: "track-1"
        motion: false
    }

    SignalSpy { id: seeks; target: view; signalName: "seekRequested" }
    SignalSpy { id: retries; target: view; signalName: "refreshRequested" }

    TestCase {
        name: "SyncedLyrics"
        when: windowShown

        function timed(lines) {
            return { source: "local", isSynced: true, text: "", lines: lines };
        }

        function series(count) {
            return timed(Array.from({ length: count }, (_, i) => ({
                timeMs: i * 1000, text: "Verso " + i, words: []
            })));
        }

        function init() {
            view.playing = false;
            view.motion = false;
            view.heuristic = true;
            view.trackKey = "track-1";
            view.positionMs = 0;
            view.lyrics = null;
            seeks.clear();
            retries.clear();
        }

        function test_real_word_ends_seek_and_reduced_motion() {
            view.heuristic = false;
            view.lyrics = timed([{ timeMs: 100, text: "Dos palabras", words: [
                { timeMs: 100, endMs: 1100, text: "Dos" },
                { timeMs: 1100, endMs: 3100, text: "palabras" }
            ] }]);
            compare(view.activeLineIndex, -1, "No 140 ms advance before the first timestamp");
            view.positionMs = 600;
            compare(view.activeLineIndex, 0);
            compare(view.activeWordIndex, 0);
            compare(view.activeWordProgress, 0.5);
            tryVerify(() => findChild(view, "lyricWord-0-1") !== null);
            const second = findChild(view, "lyricWord-0-1");
            verify(second.width > 1);
            tryVerify(() => second.x > 0, 1000);
            mouseClick(second);
            compare(seeks.count, 1);
            compare(seeks.signalArguments[0][0], 1100);
            verify(!view.manualScrollPaused);
            view.positionMs = 2100;
            compare(view.activeWordIndex, 1);
            compare(view.activeWordProgress, 0.5, "A real sustained vowel is not capped at 600 ms");
            verify(!second.dim, "Reduced motion still lights the current word");
            view.motion = true;
            verify(second.dim);
            view.positionMs = 90;
            compare(view.activeWordIndex, -1);
        }

        function test_clock_waits_for_transport_instead_of_advancing_lyrics() {
            view.lyrics = timed([
                {timeMs: 0, text: "Una", words: []},
                {timeMs: 400, text: "Dos", words: []},
                {timeMs: 1000, text: "Tres", words: []}
            ])
            view.positionMs = 100
            view.playing = true
            tryVerify(() => view.smoothMs > 150, 500)
            wait(950)
            const settled = view.smoothMs
            console.info("CLOCK_STALE " + Math.round(settled) + " " + view.activeLineIndex)
            wait(180)
            console.info("CLOCK_STILL " + Math.round(view.smoothMs) + " " + view.activeLineIndex)
            compare(view.activeLineIndex, 0)
            compare(view.smoothMs, settled)
            view.positionMs = 430
            compare(view.activeLineIndex, 1)
            compare(view.smoothMs, 430)
            view.positionMs = 1050
            tryCompare(view, "activeLineIndex", 2, 250)
            view.positionMs = 300
            ++view.seekRevision
            compare(view.activeLineIndex, 0)
            view.playing = false
            compare(view.smoothMs, 300)
        }

        function test_short_backward_seek_snaps_to_engine_position() {
            view.lyrics = timed([
                {timeMs: 0, text: "Stay", words: []},
                {timeMs: 900, text: "Aquí", words: []}
            ]);
            view.positionMs = 1000;
            view.playing = true;
            verify(view.clockActive);
            compare(view.activeLineIndex, 1);
            view.positionMs = 850;
            ++view.seekRevision;
            compare(view.smoothMs, 850);
            compare(view.activeLineIndex, 0);
        }

        function test_bilingual_sustains_follow_authored_markers() {
            view.heuristic = false;
            view.lyrics = timed([
                { timeMs: 400, text: "canción", words: [{timeMs: 400, endMs: 6400, text: "canción"}] },
                { timeMs: 7000, text: "stay with me", words: [
                    {timeMs: 7000, endMs: 14200, text: "stay"},
                    {timeMs: 13500, endMs: 14500, text: "with"},
                    {timeMs: 14500, endMs: 14800, text: "me"}
                ]}
            ]);
            view.positionMs = 4900;
            compare(view.activeLineIndex, 0);
            compare(view.activeWordProgress, 0.75);
            view.positionMs = 6399;
            verify(view.activeWordProgress < 1);
            view.positionMs = 6400;
            compare(view.activeWordProgress, 1);
            view.positionMs = 6999;
            compare(view.activeLineIndex, 0);
            view.positionMs = 7000;
            compare(view.activeLineIndex, 1);
            compare(view.activeWordProgress, 0);
            view.positionMs = 12200;
            compare(view.activeWordIndex, 0);
            compare(view.activeWordProgress, 0.8, "A sustained word does not outlast the next onset");
            view.positionMs = 13500;
            compare(view.activeWordIndex, 1);
            compare(view.activeWordProgress, 0);
        }

        function test_supplied_syllables_keep_spelling_and_word_seek() {
            const words = ["can", "ción", ",", "a", "quí"].map((text, i) => ({ text, timeMs: i * 300 }));
            view.lyrics = timed([{timeMs: 0, text: "canción, aquí", words}]);
            view.heuristic = false;
            tryVerify(() => findChild(view, "lyricWord-0-4") !== null);
            const token = i => findChild(view, "lyricWord-0-" + i);
            tryVerify(() => token(1).x > 0 && token(4).x > token(1).x);
            compare(token(0).gap, 0);
            compare(token(1).gap, 0);
            verify(token(2).gap > 0);
            compare(token(3).gap, 0);
            mouseClick(token(1));
            compare(seeks.signalArguments[0][0], 300);
            compare(view.segmentGaps("otra versión", words), null);
            compare(view.segmentGaps("清风", [{text:"清"}, {text:"风"}])[0], false);
            compare(view.segmentGaps("dos\npartes", [{text:"dos"}, {text:"partes"}])[0], true);
            compare(view.segmentGaps("dos partes", [{text:"dos "}, {text:"partes"}])[0], false);
        }

        function test_estimated_words_seek_to_line_and_can_be_disabled() {
            view.lyrics = timed([
                { timeMs: 200, text: "a bbb", words: [] },
                { timeMs: 4200, text: "清风", words: [] }
            ]);
            view.positionMs = 1800;
            compare(view.activeWords[1].timeMs, 1200);
            compare(view.activeWordProgress, 1);
            compare(view.wordsByLine[1].length, 2);
            verify(!view.needsGap("清", "风"));
            verify(!view.needsGap("hola", "!"));
            tryVerify(() => findChild(view, "lyricWord-0-1") !== null);
            const second = findChild(view, "lyricWord-0-1");
            tryVerify(() => second.x > 0, 1000);
            mouseClick(second);
            compare(seeks.count, 1);
            compare(seeks.signalArguments[0][0], 200);
            view.heuristic = false;
            compare(view.activeWords.length, 0);
            view.lyrics = timed([{ timeMs: 0, text: "Con tiempos", words: [
                { timeMs: 0, text: "Con", synthetic: true },
                { timeMs: 100, text: "tiempos", synthetic: true }
            ] }]);
            compare(view.activeWords.length, 0);
            view.heuristic = true;
            compare(view.activeWords.length, 2);
        }

        function test_plain_and_empty_are_not_seekable() {
            view.lyrics = { source: "embedded", text: "Una línea\n<otra>", isSynced: false, lines: [] };
            const plain = findChild(view, "plainLyrics");
            verify(plain.visible);
            compare(plain.text, "Una línea\n<otra>");
            mouseClick(plain);
            compare(seeks.count, 0);
            verify(!view.clockActive);
            verify(view.sourceLabel.includes("sin sincronizar"));
            view.lyrics = null;
            const retry = findChild(view, "retryLyrics");
            verify(retry.visible);
            mouseClick(retry);
            compare(retries.count, 1);
            view.loading = true;
            verify(!retry.visible);
        }

        function test_manual_scroll_resume_and_last_line() {
            view.lyrics = series(36);
            const list = findChild(view, "syncedViewport");
            tryVerify(() => list.itemAtIndex(0) !== null);
            tryVerify(() => list.atYBeginning);
            mouseWheel(list, 50, 65, 0, -120);
            tryVerify(() => view.manualScrollPaused);
            tryVerify(() => list.contentY > list.originY, 1000, "Wheel must still scroll the viewport");
            view.positionMs = 35000;
            compare(view.activeLineIndex, 35);
            verify(!list.itemAtIndex(35), "the player must not yank a manual scroll");
            tryCompare(view, "manualScrollPaused", false, 4000);
            tryVerify(() => list.itemAtIndex(35) !== null);
            const last = list.itemAtIndex(35);
            tryVerify(() => Math.abs(last.y + last.height / 2 - list.contentY - list.height / 2) < 3);
        }

        function test_wrapping_motion_and_seek_mid_word() {
            view.motion = true;
            view.playing = true;
            view.lyrics = timed([{ timeMs: 0, text: "Línea muy larga", words: [
                { timeMs: 0, endMs: 2500, text: "Línea" },
                { timeMs: 2500, endMs: 3200, text: "muy" },
                { timeMs: 3200, endMs: 4500, text: "larga".repeat(14) }
            ] }]);
            const list = findChild(view, "syncedViewport");
            tryVerify(() => list.itemAtIndex(0) && list.itemAtIndex(0).height > 60);
            tryVerify(() => findChild(view, "lyricSweep") !== null);
            verify(findChild(view, "lyricSweep").animateLetters, "Fresh word should animate");
            view.positionMs = 2880;
            compare(view.activeWordIndex, 1);
            tryVerify(() => !findChild(view, "lyricSweep").animateLetters, 500,
                      "Seeking into a word must not replay its wave");
            view.motion = false;
            tryVerify(() => findChild(view, "lyricSweep") === null);
        }

        function test_rapid_changes_release_the_active_word() {
            failOnWarning(/TypeError: Cannot read property/);
            view.motion = true;
            const list = findChild(view, "syncedViewport");
            for (let i = 0; i < 12; ++i) {
                view.trackKey = "change-" + i;
                view.lyrics = timed([{ timeMs: 0, text: "Uno", words: [
                    { timeMs: 0, text: "Uno" }
                ] }]);
                list.forceLayout();
                verify(findChild(view, "lyricSweep") !== null);
                view.lyrics = { text: "", isSynced: false, lines: [] };
                view.lyrics = timed([{ timeMs: 0, text: "Dos", words: [
                    { timeMs: 0, text: "Dos" }
                ] }]);
                wait(0); // queued release can run between lyric responses
            }
            view.lyrics = timed([
                { timeMs: 0, text: "Sol", words: [{ timeMs: 0, text: "Sol" }] },
                { timeMs: 400, text: "Mar", words: [] }
            ]);
            view.positionMs = 200;
            tryVerify(() => findChild(view, "lyricSweep") !== null);
            compare(findChild(view, "lyricSweep").nextMs, 400);
            compare(view.activeLineIndex, 0);
        }

        function test_track_change_cancels_pause_and_resets_clock() {
            view.lyrics = series(40);
            view.positionMs = 22000;
            const list = findChild(view, "syncedViewport");
            tryVerify(() => list.itemAtIndex(22) !== null);
            view.pauseFollow();
            verify(view.manualScrollPaused);
            view.trackKey = "track-2";
            view.positionMs = 10;
            view.lyrics = series(3);
            compare(view.activeLineIndex, 0);
            verify(!view.manualScrollPaused);
            tryVerify(() => list.atYBeginning && list.itemAtIndex(0) !== null);
            view.motion = true;
            view.playing = true;
            tryVerify(() => view.smoothMs > 10);
            view.positionMs = 2250;
            compare(view.activeLineIndex, 2);
            view.playing = false;
            compare(view.smoothMs, 2250);
            verify(!view.clockActive);
        }
    }
}
