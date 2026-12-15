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
        readonly property var currentTrack: ({ id: 1, title: "Umbral", artists: [] })
        readonly property int currentId: currentTrack.id
        readonly property var settings: ({ karaokeHeuristic: true, liteMode: true, ambientMode: false,
                                            downloadLyricsOnline: false, localSyncPlan: "lite" })
        readonly property var queue: [currentTrack]
        readonly property int currentQueueIndex: 0
        readonly property int trackCount: 1
        readonly property var nextUpTrack: null
        readonly property bool shuffle: false
        readonly property bool queueOpen: false
        readonly property bool eqOpen: false
        readonly property bool nowPlayingOpen: scene.full
        readonly property bool effectsVisible: false
        readonly property string loopMode: "off"
        readonly property bool playing: false
        readonly property var meters: ({ low: 0, mid: 0, high: 0, level: 0 })
        readonly property var player: ({ volume: .65, muted: false })
        readonly property int positionMs: 0
        readonly property int durationMs: 47000
        readonly property real progressFraction: 0
        readonly property string playbackInteractionKey: "1"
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

        function hasControl(which) { return which === "sleep" }
        function formatTime(ms) { return Math.floor(ms / 60000) + ":" + String(Math.floor(ms / 1000) % 60).padStart(2, "0") }
        function setSleep(next) {
            ++updates;
            if (!reject) sleepMode = next;
        }
        function sleepOff() { setSleep({ kind: "off" }); }
        function sleepEndOfTrack() { setSleep({ kind: "end_of_track" }); }
        function sleepMinutes(minutes) { setSleep({ kind: "minutes", minutes }); }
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
            mouseMove(target.button, target.button.width / 2, target.button.height / 2);
            tryVerify(() => target.button.scale > 1.025);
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
}
