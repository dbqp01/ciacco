pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    id: scene
    width: 960
    height: 720

    QtObject {
        id: model
        property int fixtureTrack: 1
        property bool loved: false
        property int loveRequests: 0
        property int playRequests: 0
        readonly property var currentTrack: ({ id: fixtureTrack, title: "Umbral", artists: [], love: loved ? 1 : 0 })
        readonly property int currentId: currentTrack.id
        readonly property var settings: ({ karaokeHeuristic: true, liteMode: true, ambientMode: false,
                                            downloadLyricsOnline: false, localSyncPlan: "lite" })
        readonly property var queue: [currentTrack]
        readonly property int currentQueueIndex: 0
        readonly property int trackCount: 1
        readonly property var nextUpTrack: null
        readonly property bool shuffle: false
        property bool queueOpen: false
        property bool eqOpen: false
        readonly property bool nowPlayingOpen: scene.full
        readonly property bool effectsVisible: false
        readonly property string loopMode: "off"
        property bool playing: false
        readonly property var meters: ({ low: 0, mid: 0, high: 0, level: 0 })
        readonly property var player: ({ volume: .65, muted: false })
        readonly property int positionMs: 0
        readonly property int durationMs: 47000
        readonly property real progressFraction: 0
        readonly property string playbackInteractionKey: String(currentId)
        readonly property string artistInfoLoading: ""
        readonly property string lyricsError: ""
        readonly property string lyricsAlignmentState: "idle"
        readonly property string lyricsAlignmentStatus: ""
        readonly property bool lyricsAligning: false
        readonly property bool lyricsLoading: false
        readonly property bool hasSyncedLyrics: false
        readonly property var lyricsData: ({})
        readonly property bool studioOpen: false
        property var sleepMode: ({ kind: "off" })
        property int sleepRemainingSec: 0
        property int updates: 0
        property bool reject: false

        function hasControl(which) { return which === "sleep" || which === "queue" }
        // The view receives an acknowledgment separately from the click.
        function toggleLove(track) { if (track) ++loveRequests; }
        function togglePlay() { ++playRequests; }
        function formatTime(ms) { return Math.floor(ms / 60000) + ":" + String(Math.floor(ms / 1000) % 60).padStart(2, "0") }
        function setSleep(next) {
            ++updates;
            if (!reject) sleepMode = next;
        }
        function sleepOff() { setSleep({ kind: "off" }); }
        function sleepEndOfTrack() { setSleep({ kind: "end_of_track" }); }
        function sleepMinutes(minutes) { setSleep({ kind: "minutes", minutes }); }
    }

    function restoreKeyboardFocus(test, button) {
        // The dock skips Tab traversal but can receive restored keyboard focus.
        scene.forceActiveFocus(Qt.OtherFocusReason);
        test.tryCompare(scene, "activeFocus", true);
        button.forceActiveFocus(Qt.TabFocusReason);
        test.tryCompare(button, "activeFocus", true);
    }

    property bool full: false
    PlaybackBar { id: dock; anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom; store: model; visible: !scene.full }
    NowPlayingView { id: playing; anchors.fill: parent; store: model; visible: scene.full }

    TestCase {
        id: qa
        name: "SleepClock"
        when: windowShown
        property bool initialMotion: false
        Component { id: watch; SignalSpy { signalName: "started" } }

        function init() {
            initialMotion = Theme.motion;
            model.sleepMode = { kind: "off" };
            model.sleepRemainingSec = 0;
            model.updates = 0;
            model.reject = false;
        }

        function cleanup() {
            for (const [c, name] of [[dock, "dockSleepMenu"], [playing, "nowSleepMenu"]]) {
                const menu = findChild(c, name);
                if (menu && menu.visible) menu.close();
            }
            Theme.motion = initialMotion;
        }

        function componentSet(full) {
            scene.full = full;
            const parent = full ? playing : dock;
            const prefix = full ? "now" : "dock";
            const button = findChild(parent, prefix + "Sleep");
            const menu = findChild(parent, prefix + "SleepMenu");
            const glyph = findChild(button, "sleepTimerGlyph");
            verify(!!button && !!menu && !!glyph);
            tryVerify(() => button.visible && button.width > 0 && button.height > 0);
            const openSpy = createTemporaryObject(watch, qa, { target: findChild(button, "sleepMenuMotion") });
            const choiceSpy = createTemporaryObject(watch, qa, { target: findChild(button, "sleepChoiceMotion") });
            verify(openSpy.valid && choiceSpy.valid);
            return {button, menu, glyph, openSpy, choiceSpy};
        }

        function open(target, keyboard) {
            if (keyboard) {
                target.button.forceActiveFocus(Qt.TabFocusReason);
                tryCompare(target.button, "activeFocus", true);
                keyClick(Qt.Key_Space);
            } else {
                mouseClick(target.button);
            }
            tryCompare(target.menu, "opened", true);
        }

        function select(target, index, keyboard) {
            const choice = target.menu.itemAt(index);
            verify(!!choice && choice.enabled);
            if (keyboard) {
                for (let i = 0; i < target.menu.count + 1 && target.menu.currentIndex !== index; ++i)
                    keyClick(Qt.Key_Down);
                compare(target.menu.currentIndex, index);
                keyClick(Qt.Key_Return);
            } else {
                mouseClick(choice);
            }
            tryCompare(target.menu, "opened", false);
        }

        function test_clock_dismissal_data() {
            return [
                {tag: "dock-Escape", full: false, outside: false},
                {tag: "dock-outside", full: false, outside: true},
                {tag: "stage-Escape", full: true, outside: false},
                {tag: "stage-outside", full: true, outside: true}
            ];
        }

        function test_clock_dismissal(row) {
            Theme.motion = true;
            const target = componentSet(row.full);
            const score = target.button.gesture;
            open(target, !row.outside);
            compare(score.action, "press");
            if (row.outside) mouseClick(scene, 6, 6);
            else keyClick(Qt.Key_Escape);
            tryCompare(target.menu, "opened", false);
            compare(score.action, "close");
            compare(target.choiceSpy.count, 0);
            compare(model.updates, 0);
            tryVerify(() => score.release > .25);
            // Reopening halfway through a dismissal replaces the rewind.
            open(target, !row.outside);
            compare(score.action, "press");
            select(target, 4, !row.outside);
            compare(score.action, "choice");
            compare(target.choiceSpy.count, 1);
            compare(model.updates, 1);
            tryCompare(score, "running", false);
            compare(score.wave, 0);
        }

        function test_choice_data() {
            const choices = [];
            for (const full of [false, true]) {
                for (const keyboard of [false, true]) {
                    for (const motion of [false, true]) {
                        choices.push({ tag: [full ? "stage" : "dock", keyboard ? "keys" : "click", motion ? "motion" : "reduced"].join("-"),
                                       full, keyboard, motion });
                    }
                }
            }
            return choices;
        }

        function test_choice(row) {
            Theme.motion = row.motion;
            const target = componentSet(row.full);
            open(target, row.keyboard);
            compare(model.updates, 0);
            compare(target.button.active, false);
            compare(target.button.Accessible.expanded, true);
            verify(target.menu.itemAt(0).checked);
            compare(target.openSpy.count, row.motion ? 1 : 0);
            compare(target.choiceSpy.count, 0);
            if (!row.motion) {
                compare(target.glyph.rot, 0);
                compare(target.glyph.offsetY, 0);
            }
            keyClick(Qt.Key_Escape);
            tryCompare(target.menu, "opened", false);
            compare(target.button.Accessible.expanded, false);
            if (row.keyboard) tryCompare(target.button, "activeFocus", true);
            compare(model.updates, 0);
            compare(target.glyph.rot, 0);
            compare(target.glyph.offsetY, 0);

            open(target, row.keyboard);
            select(target, 4, row.keyboard);
            compare(model.updates, 1);
            compare(model.sleepMode.kind, "minutes");
            compare(model.sleepMode.minutes, 30);
            compare(target.choiceSpy.count, row.motion ? 1 : 0);
            compare(target.button.active, true);
            verify(!target.button.tooltip.includes("pista"));
            verify(target.button.tooltip.endsWith("0:00"));

            open(target, row.keyboard);
            compare(target.menu.itemAt(4).checked, true);
            compare(target.menu.itemAt(0).checked, false);
            select(target, 4, row.keyboard);
            compare(model.updates, 2);
            open(target, row.keyboard);
            compare(target.menu.itemAt(4).checked, true);
            select(target, 1, row.keyboard);
            compare(model.updates, 3);
            compare(model.sleepMode.kind, "end_of_track");
            verify(target.button.tooltip.includes("pista"));
            open(target, row.keyboard);
            compare(target.menu.itemAt(1).checked, true);
            select(target, 0, row.keyboard);
            compare(model.updates, 4);
            compare(model.sleepMode.kind, "off");
            compare(target.button.active, false);
        }

        function test_hover_and_choice_are_distinct() {
            Theme.motion = true;
            const target = componentSet(false);
            const hint = findChild(target.button, "glyphHitHint");
            mouseMove(scene, scene.width / 2, 2);
            tryVerify(() => hint.color.a === 0);
            if (captureDir) verify(shell.captureWindow(scene.Window.window, captureDir + "/clock-idle.png"));
            mouseMove(target.button, target.button.width / 2, target.button.height / 2);
            tryVerify(() => target.glyph.scale > 1.075 && target.glyph.hoverLift < -1);
            compare(target.button.scale, 1);
            tryVerify(() => hint.color.a > .055 && hint.color.a < .075);
            if (captureDir) verify(shell.captureWindow(scene.Window.window, captureDir + "/clock-hover.png"));
            compare(hint.border.width, 0);
            compare(target.glyph.rot, 0);
            compare(target.glyph.offsetY, 0);
            compare(target.button.active, false);
            compare(model.updates, 0);
            open(target, false);
            select(target, 5, false);
            compare(target.choiceSpy.count, 1);
            compare(target.glyph.rot, 0);
            compare(model.sleepMode.minutes, 45);
            tryCompare(target.glyph, "offsetY", 0);
            mouseMove(scene, scene.width / 2, 2);
            tryVerify(() => hint.color.a === 0);
            verify(!findChild(target.button, "glyphKeyFocus").visible);
            compare(target.button.active, true);
            scene.restoreKeyboardFocus(qa, target.button);
            tryVerify(() => findChild(target.button, "glyphKeyFocus").visible);
        }

        function test_hover_drops_data() {
            return [{tag: "dock", full: false}, {tag: "ahora-suena", full: true}];
        }

        function test_hover_drops(row) {
            Theme.motion = true;
            const target = componentSet(row.full);
            const animation = findChild(target.button, "sleepDropFlight");
            const spy = createTemporaryObject(watch, qa, {target: animation});
            const drops = [0, 1, 2].map(i => findChild(target.button, "sleepDrop" + i));
            verify(spy.valid && drops.every(drop => !!drop));
            const box = target.button.mapToItem(scene, 0, 0);
            mouseMove(scene, 4, 3);
            tryCompare(target.button, "hovering", false);
            verify(drops.every(drop => !drop.visible));
            mouseMove(target.button, target.button.width / 2, target.button.height / 2);
            tryCompare(spy, "count", 1);
            tryVerify(() => animation.running && animation.target.jumpY < -2);
            tryVerify(() => drops.every(drop => drop.visible && drop.opacity > .15));
            tryCompare(animation, "running", false);
            verify(drops.every(drop => !drop.visible));
            wait(430); // More than one complete flight without leaving the hitbox.
            compare(spy.count, 1);
            compare(target.button.mapToItem(scene, 0, 0), box);
            compare(target.button.scale, 1);
            compare(model.updates, 0);
            compare(target.menu.opened, false);
            // Closing the menu over a stationary pointer isn't another entry.
            mouseClick(target.button);
            tryCompare(target.menu, "opened", true);
            keyClick(Qt.Key_Escape);
            tryCompare(target.menu, "opened", false);
            wait(425);
            compare(spy.count, 1);
            mouseMove(scene, 4, 3);
            tryCompare(target.button, "hovering", false);

            target.button.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            tryCompare(target.menu, "opened", true);
            compare(spy.count, 1);
            keyClick(Qt.Key_Escape);
            tryCompare(target.menu, "opened", false);

            mouseMove(target.button, target.button.width / 2, target.button.height / 2);
            tryCompare(spy, "count", 2);
            Theme.motion = false;
            compare(animation.running, false);
            verify(drops.every(drop => !drop.visible));
            compare(animation.target.jumpY, 0);
            mouseMove(scene, 4, 3);
            tryCompare(target.button, "hovering", false);
            mouseMove(target.button, target.button.width / 2, target.button.height / 2);
            tryCompare(target.button, "hovering", true);
            compare(spy.count, 2);
            verify(drops.every(drop => !drop.visible));
            compare(model.updates, 0);
        }

        function test_rejected_choice_stays_off() {
            Theme.motion = true;
            model.reject = true;
            const target = componentSet(false);
            open(target, true);
            select(target, 3, true);
            compare(model.updates, 1);
            compare(model.sleepMode.kind, "off");
            compare(target.button.active, false);
            compare(target.choiceSpy.count, 0);
            compare(target.glyph.offsetY, 0);
            open(target, true);
            compare(target.menu.itemAt(0).checked, true);
            compare(target.menu.itemAt(3).checked, false);
            keyClick(Qt.Key_Escape);
        }

        function test_reducing_motion_while_menu_open_clears_tick() {
            Theme.motion = true;
            const target = componentSet(true);
            open(target, true);
            compare(target.openSpy.count, 1);
            Theme.motion = false;
            compare(target.glyph.rot, 0);
            compare(target.glyph.offsetY, 0);
            compare(target.menu.opened, true);
            compare(model.updates, 0);
            keyClick(Qt.Key_Escape);
        }
    }

    TestCase {
        id: transport
        name: "TransportGestures"
        when: windowShown
        property bool savedMotion: false
        Component { id: motionStart; SignalSpy { signalName: "started" } }

        function init() {
            savedMotion = Theme.motion;
            Theme.motion = false;
            scene.full = false;
            model.queueOpen = false;
            model.playing = false;
            model.loved = false;
            model.fixtureTrack = 1;
            model.loveRequests = 0;
            model.playRequests = 0;
            Theme.motion = true;
        }

        function cleanup() {
            Theme.motion = savedMotion;
        }

        function observeStart(animation) {
            const result = createTemporaryObject(motionStart, transport, {target: animation});
            verify(result.valid);
            return result;
        }

        function test_queue_moves_as_one_icon_and_has_no_pointer_selection() {
            const button = findChild(dock, "dockQueue");
            const glyph = findChild(button, "transportGlyph");
            const hint = findChild(button, "glyphHitHint");
            const keyFocus = findChild(button, "glyphKeyFocus");
            const move = findChild(button, "queueGlyphMotion");
            const spy = transport.observeStart(move);
            mouseClick(button);
            compare(model.queueOpen, true);
            compare(spy.count, 1);
            tryVerify(() => glyph.offsetY > 1.0);
            compare(button.scale, 1);
            compare(hint.border.width, 0);
            compare(keyFocus.visible, false);
            tryCompare(move, "running", false);
            compare(glyph.offsetY, 0);
            mouseMove(findChild(dock, "dock-play"));
            tryVerify(() => hint.color.a === 0);
            scene.restoreKeyboardFocus(transport, button);
            tryCompare(keyFocus, "visible", true);
            Theme.motion = false;
            keyClick(Qt.Key_Space);
            compare(model.queueOpen, false);
            compare(spy.count, 1);
            compare(glyph.offsetY, 0);
        }

        function test_queue_release_tracks_panel_not_button() {
            Theme.motion = true;
            const button = findChild(dock, "dockQueue");
            mouseMove(scene, scene.width / 2, 2);
            tryVerify(() => !button.hovering);
            mouseMove(button, button.width / 2, button.height / 2);
            tryCompare(button.gesture, "action", "hover");
            mouseClick(button);
            compare(model.queueOpen, true);
            compare(button.gesture.action, "press");
            model.queueOpen = false; // Escape, close button or another panel.
            compare(button.gesture.action, "close");
            tryVerify(() => button.gesture.release > .25);
            compare(button.Accessible.expanded, false);
            Theme.motion = false;
            compare(button.gesture.running, false);
            compare(button.gesture.release, 0);
        }

        function test_favorite_confirmation_data() {
            return [{tag: "dock-mouse", full: false}, {tag: "stage-keyboard", full: true}];
        }

        function test_favorite_confirmation(row) {
            scene.full = row.full;
            const button = findChild(row.full ? playing : dock, row.full ? "nowLove" : "dock-love");
            tryVerify(() => !!button && button.visible && button.width >= 20);
            const move = findChild(button, "favoriteConfirmationMotion");
            const spy = transport.observeStart(move);
            if (row.full) {
                button.forceActiveFocus(Qt.TabFocusReason);
                keyClick(Qt.Key_Space);
            } else {
                mouseClick(button);
            }
            compare(model.loveRequests, 1);
            compare(spy.count, 0);
            compare(button.filledIcon, false);
            model.loved = true;
            tryCompare(spy, "count", 1);
            compare(move.running, true);
            // A second already-favorited track must not inherit the sparks.
            model.fixtureTrack = 2;
            compare(move.running, false);
            tryCompare(button, "favoriteFill", 1);
            model.loved = false;
            compare(spy.count, 1);

            mouseClick(button);
            compare(model.loveRequests, 2);
            model.fixtureTrack = 3;
            model.loved = true;
            tryCompare(button, "favoriteFill", 1);
            compare(spy.count, 1);
        }

        function test_favorite_double_beat_requires_save_and_settles() {
            const button = findChild(dock, "dock-love");
            const glyph = findChild(button, "transportGlyph");
            const echo = findChild(button, "savedHeartEcho");
            const move = findChild(button, "favoriteConfirmationMotion");
            const box = button.mapToItem(scene, 0, 0, button.width, button.height);
            let beat = 0;
            function observe() {
                if (beat === 0 && glyph.sy > 1.3) beat++;
                else if (beat === 1 && glyph.sy < 1) beat++;
                else if (beat === 2 && glyph.sy > 1.14) beat++;
            }
            glyph.syChanged.connect(observe);
            try {
                mouseClick(button);
                compare(model.loveRequests, 1);
                verify(!move.running && !echo.active);
                model.loved = true;
                tryCompare(echo, "active", true);
                tryCompare(move, "running", false);
                compare(beat, 3);
                compare(glyph.sx, 1);
                compare(glyph.sy, 1);
                verify(!echo.active && !echo.visible);
                compare(button.mapToItem(scene, 0, 0, button.width, button.height), box);
                model.loved = false;
                mouseClick(button);
                model.loved = true;
                tryCompare(echo, "active", true);
                Theme.motion = false;
                verify(!echo.active && !move.running);
                compare(glyph.sy, 1);
            } finally {
                glyph.syChanged.disconnect(observe);
            }
        }

        function test_play_winds_up_pause_hops_and_press_lands_together() {
            const button = findChild(dock, "dock-play");
            const glyph = findChild(button, "playGlyphMorph").target;
            const mark = findChild(button, "transportMark");
            const box = button.mapToItem(scene, 0, 0, button.width, button.height);
            // The previous case can leave the mouse over this very button.
            // Cross another real target so Qt delivers a fresh hover edge.
            mouseMove(button, button.width / 2, button.height / 2);
            mouseMove(findChild(dock, "dock-love"), 12, 10);
            tryCompare(glyph, "hovered", false);
            tryCompare(glyph, "morphProgress", 0);
            mouseMove(button, button.width / 2, button.height / 2);
            tryCompare(glyph.gesture, "action", "hover");
            glyph.gesture.phase = .15;
            verify(mark.flight < -1 && mark.wake === 0);
            glyph.gesture.phase = .5;
            verify(mark.flight > 5 && mark.wake > .9);
            compare(glyph.morphProgress, 0);
            mouseMove(findChild(dock, "dock-love"), 12, 10);
            tryCompare(glyph, "hovered", false);
            model.playing = true;
            tryCompare(glyph, "morphProgress", 1);
            mouseMove(button, button.width / 2, button.height / 2);
            tryCompare(glyph.gesture, "action", "hover");
            glyph.gesture.phase = .36;
            verify(mark.leftFoot + 5 < mark.rightFoot);
            glyph.gesture.phase = .74;
            verify(mark.rightFoot + 5 < mark.leftFoot);
            compare(mark.wake, 0);
            mousePress(button, button.width / 2, button.height / 2);
            compare(glyph.gesture.action, "press");
            glyph.gesture.phase = .5;
            compare(mark.leftFoot, mark.rightFoot);
            verify(mark.leftTop > 7);
            mouseRelease(button, button.width / 2, button.height / 2);
            compare(model.playRequests, 1);
            compare(glyph.morphProgress, 1);
            compare(button.mapToItem(scene, 0, 0, button.width, button.height), box);
            Theme.motion = false;
            compare(mark.leftTop, 3);
            compare(mark.rightTop, 3);
            compare(mark.flight, 0);
        }

        function test_play_morph_follows_confirmed_state_and_reduced_motion() {
            const button = findChild(dock, "dock-play");
            const move = findChild(button, "playGlyphMorph");
            const glyph = move.target;
            const spy = transport.observeStart(move);
            mouseClick(button);
            compare(model.playRequests, 1);
            compare(glyph.morphProgress, 0);
            compare(spy.count, 0);
            if (captureDir) verify(shell.captureWindow(scene.Window.window, captureDir + "/play-glyph.png"));
            model.playing = true;
            tryCompare(spy, "count", 1);
            tryVerify(() => glyph.morphProgress > 0 && glyph.morphProgress < 1);
            tryCompare(glyph, "morphProgress", 1);
            if (captureDir) verify(shell.captureWindow(scene.Window.window, captureDir + "/pause-glyph.png"));
            model.playing = false;
            tryCompare(spy, "count", 2);
            Theme.motion = false;
            compare(move.running, false);
            compare(glyph.morphProgress, 0);
            model.playing = true;
            compare(spy.count, 2);
            compare(glyph.morphProgress, 1);
        }
    }
}
