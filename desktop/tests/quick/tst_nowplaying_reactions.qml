pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "NowPlayingReactions"
    when: windowShown
    readonly property string upper: "plugin://fixture/Ab2"
    readonly property string lower: "plugin://fixture/ab2"

    Window {
        id: frame
        width: 1917
        height: 1023
        visible: true

        NowPlayingView { id: stage; anchors.fill: parent; store: model; visible: model.nowPlayingOpen }
        Item { id: focusWitness }

        QtObject {
            id: model
            property string path: qa.upper
            property string title: "Umbral de medianoche"
            property bool persistent: true
            property var votes: ({ Ab2: "none", ab2: "dislike" })
            property var writes: []
            property bool rejectNext: false
            property int localLoveCalls: 0
            property var exclusions: ({})
            function isLocalTrackDisliked(track) { return exclusions[track.path] === true; }
            function setLocalTrackDisliked(track, disliked) {
                exclusions = Object.assign({}, exclusions, {[track.path]: disliked});
                return true;
            }
            property bool nowPlayingOpen: true
            readonly property var currentTrack: ({ id: currentId, path: path, title: model.title,
                                                    artists: [], albumTitle: "Para después", love: 0 })
            readonly property int currentId: path.startsWith("plugin://") ? 0 : 1
            readonly property var settings: ({ karaokeHeuristic: true, liteMode: true, ambientMode: false,
                                                downloadLyricsOnline: false, localSyncPlan: "lite" })
            readonly property var plugins: [{manifest: {id: "fixture", name: "Fuente simulada"}}]
            readonly property var queue: [currentTrack]
            readonly property int currentQueueIndex: 0
            readonly property int trackCount: 1
            readonly property var nextUpTrack: null
            readonly property bool shuffle: false
            readonly property bool queueOpen: false
            readonly property bool eqOpen: false
            readonly property bool effectsVisible: false
            readonly property string loopMode: "off"
            readonly property bool playing: false
            readonly property var meters: ({ low: 0, mid: 0, high: 0, level: 0 })
            readonly property var player: ({ volume: .65, muted: false })
            readonly property int positionMs: 0
            readonly property int durationMs: 47000
            readonly property real progressFraction: 0
            readonly property string playbackInteractionKey: path
            readonly property string artistInfoLoading: ""
            readonly property string lyricsError: ""
            readonly property string lyricsAlignmentState: "idle"
            readonly property string lyricsAlignmentStatus: ""
            readonly property bool lyricsAligning: false
            readonly property bool lyricsLoading: false
            readonly property bool hasSyncedLyrics: false
            readonly property var lyricsData: ({})
            readonly property bool studioOpen: false
            readonly property var sleepMode: ({ kind: "off" })
            readonly property int sleepRemainingSec: 0

            function hasControl(which) { return which === "sleep" || which === "queue"; }
            function toggleLove() { ++localLoveCalls; }
            function formatTime() { return "0:00"; }
            function pluginReferenceForPath(path) {
                return path.startsWith("plugin://fixture/")
                    ? {pluginId: "fixture", remoteId: path.slice("plugin://fixture/".length)} : null;
            }
            function canReactToPluginTrack(plugin) { return persistent && plugin === "fixture"; }
            function pluginTrackReaction(plugin, remoteId) {
                return canReactToPluginTrack(plugin) ? votes[remoteId] || "none" : "";
            }
            function setPluginTrackReaction(plugin, remoteId, vote) {
                if (!canReactToPluginTrack(plugin) || rejectNext) return false;
                writes = writes.concat([[plugin, remoteId, vote]]);
                votes = Object.assign({}, votes, {[remoteId]: vote});
                return true;
            }
        }
    }

    function init() {
        model.path = upper;
        model.title = "Umbral de medianoche";
        model.persistent = true;
        model.votes = {Ab2: "none", ab2: "dislike"};
        model.writes = [];
        model.rejectNext = false;
        model.localLoveCalls = 0;
        model.exclusions = {};
        model.nowPlayingOpen = false;
        model.nowPlayingOpen = true;
        frame.requestActivate();
        tryCompare(frame, "active", true);
    }

    function test_long_title_keeps_both_actions_beside_first_line() {
        frame.width = 960;
        frame.height = 620;
        model.title = "Umbral de medianoche para una grabación bastante larga en directo";
        const title = findChild(stage, "nowTrackTitle");
        const like = findChild(stage, "nowPluginLike");
        const dislike = findChild(stage, "nowPluginDislike");
        const hero = findChild(stage, "nowHero");
        tryVerify(() => like.visible && like.enabled && dislike.visible && dislike.enabled);
        tryCompare(title, "lineCount", 2);
        waitForPolish(frame);
        const t = title.mapToItem(hero, 0, 0);
        const a = like.mapToItem(hero, 0, 0);
        const b = dislike.mapToItem(hero, 0, 0);
        verify(t.x + title.width <= a.x - 8);
        compare(a.y, b.y);
        verify(b.x + dislike.width <= hero.width);
        verify(Math.abs((a.y + like.height / 2) - (t.y + title.lineHeight / 2)) <= 8);
    }

    function test_direct_reactions_without_layout_or_focus_changes_data() {
        return [{tag: "maximized", w: 1917, h: 1023}, {tag: "compact", w: 960, h: 620}];
    }

    function test_direct_reactions_without_layout_or_focus_changes(row) {
        frame.width = row.w;
        frame.height = row.h;
        const like = findChild(stage, "nowPluginLike");
        const dislike = findChild(stage, "nowPluginDislike");
        const heart = findChild(stage, "nowLove");
        const title = findChild(stage, "nowTrackTitle");
        const hero = findChild(stage, "nowHero");
        tryVerify(() => like.visible && like.enabled && dislike.visible && dislike.enabled);
        waitForPolish(frame);
        const stableTitleWidth = title.width;
        const likePoint = like.mapToItem(hero, 0, 0);
        const dislikePoint = dislike.mapToItem(hero, 0, 0);
        const titlePoint = title.mapToItem(hero, 0, 0);
        compare(likePoint.y, dislikePoint.y);
        verify(dislikePoint.x >= likePoint.x + like.width);
        verify(dislikePoint.x - likePoint.x - like.width <= 8);
        verify(titlePoint.x + Math.min(title.contentWidth, title.width) <= likePoint.x - 8);
        verify(Math.abs((likePoint.y + like.height / 2)
                        - (titlePoint.y + title.lineHeight / 2)) <= 8);
        for (const button of [like, dislike]) {
            const point = button.mapToItem(hero, 0, 0);
            verify(point.x >= 0 && point.y >= 0 && point.x + button.width <= hero.width
                && point.y + button.height <= hero.height);
            compare(button.focusPolicy, Qt.NoFocus);
            verify(!button.activeFocusOnTab);
        }
        compare(like.Accessible.name, "Me gusta");
        compare(dislike.Accessible.name, "No me gusta");
        verify(!heart.visible && !like.selected && !dislike.selected);
        if (captureDir.length)
            verify(shell.captureWindow(frame, captureDir + "/now-reactions-" + row.tag + ".png"));

        focusWitness.forceActiveFocus();
        tryCompare(frame, "activeFocusItem", focusWitness);
        mouseClick(like);
        tryVerify(() => like.selected && !dislike.selected);
        compare(model.writes, [["fixture", "Ab2", "like"]]);
        compare(like.Accessible.checked, true);
        compare(frame.activeFocusItem, focusWitness);
        if (row.tag === "maximized" && captureDir.length)
            verify(shell.captureWindow(frame, captureDir + "/now-reactions-selected.png"));

        mouseClick(like);
        tryCompare(like, "selected", false);
        compare(model.writes[1], ["fixture", "Ab2", "none"]);
        model.path = lower;
        tryVerify(() => dislike.selected && !like.selected);
        mouseClick(dislike);
        tryCompare(dislike, "selected", false);
        compare(model.writes[2], ["fixture", "ab2", "none"]);
        title.parent.forceActiveFocus();
        mousePress(like);
        model.path = upper;
        mouseRelease(like);
        compare(model.writes.length, 3); // A press for the former recording cannot vote on the new one.
        compare(title.width, stableTitleWidth);

        model.rejectNext = true;
        mouseClick(dislike);
        verify(!dislike.selected && model.writes.length === 3);
        model.nowPlayingOpen = false;
        model.votes = {Ab2: "dislike", ab2: "none"}; // Changed by Search while this scene was closed.
        model.nowPlayingOpen = true;
        tryCompare(dislike, "selected", true);

        model.persistent = false;
        tryVerify(() => !like.visible && !dislike.visible && !heart.visible);
        model.path = "D:/Música/Local.flac";
        tryVerify(() => heart.visible && !like.visible && dislike.visible);
        compare(title.width, stableTitleWidth);
        mouseClick(dislike);
        tryCompare(dislike, "selected", true);
        verify(model.isLocalTrackDisliked(model.currentTrack));
        compare(model.localLoveCalls, 0);
        mouseClick(dislike);
        tryCompare(dislike, "selected", false);
        mouseClick(heart);
        compare(model.localLoveCalls, 1);
        compare(model.writes.length, 3);
    }
}
