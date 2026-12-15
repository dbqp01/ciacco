pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// One finite clock per surface, never one per delegate. The surface owns its
// geometry and uses the same path in both directions, even after an interruption.
QtObject {
    id: motion

    property bool open: true
    property bool enabled: true
    property int enterMs: 230
    property int exitMs: 170
    property int curve: Easing.OutCubic
    readonly property bool allowed: enabled && Theme.motion
    readonly property bool running: tween.running
    readonly property real remaining: 1 - progress
    property real progress: 1
    property bool initialized: false

    property NumberAnimation tween: NumberAnimation {
        target: motion
        property: "progress"
        easing.type: motion.curve
    }

    function finish() {
        tween.stop();
        progress = open ? 1 : 0;
    }

    function travel() {
        if (!initialized) return;
        if (!allowed) {
            finish();
            return;
        }
        tween.stop();
        const end = open ? 1 : 0;
        const distance = Math.abs(end - progress);
        // A double press should cross only the part already travelled.
        if (distance < .001) {
            progress = end;
            return;
        }
        tween.from = progress;
        tween.to = end;
        tween.duration = Math.max(55, Math.round(distance * (open ? enterMs : exitMs)));
        tween.start();
    }

    function replay() {
        if (!initialized || !allowed || !open) return;
        tween.stop();
        progress = 0;
        travel();
    }

    Component.onCompleted: {
        finish();
        initialized = true;
    }
    onOpenChanged: travel()
    onAllowedChanged: if (initialized && !allowed) finish()
}
