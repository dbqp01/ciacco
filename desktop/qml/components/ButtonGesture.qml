import QtQuick
import Ciacco.Desktop

// One finite score drives a button's artwork. This item never handles input;
// it lives inside the fixed target (or as an AppIcon property for window chrome).
Item {
    id: root

    property bool hovered: false
    property bool held: false
    property bool panelOpen: false
    property bool choicePending: false
    property bool cue: false
    property color ink: Theme.ink
    readonly property bool canMove: enabled && visible && Theme.motion
    readonly property bool running: score.running
    readonly property bool returning: (action === "close" || action === "choice") && running
    readonly property real approach: action === "hover" ? wave : 0
    readonly property real press: action === "press" ? wave : 0
    readonly property real choice: action === "choice" ? wave : 0
    readonly property real release: action === "close" ? wave : 0
    readonly property real wave: running ? Math.sin(Math.PI * phase) : 0
    // Asymmetric curve: quicker snap-in and softer elastic tail than wave.
    readonly property real impulse: running ? Math.sin(Math.PI * Math.pow(Math.max(0, Math.min(1, phase)), 0.72)) : 0
    readonly property real hoverImpulse: action === "hover" ? impulse : 0
    readonly property real pressImpulse: action === "press" ? impulse : 0
    property real phase: 1
    property string action: ""
    property bool ready: false

    signal started(string gesture)

    Component.onCompleted: ready = true
    onCanMoveChanged: if (!canMove) settle()
    onHoveredChanged: {
        // Closing a popup can expose its trigger under a stationary pointer.
        if (hovered && !panelOpen && !held && !returning && !(running && action === "press"))
            play("hover");
    }
    onHeldChanged: if (held) play("press")
    onPanelOpenChanged: {
        if (!panelOpen && !choicePending) play("close");
        choicePending = false;
    }

    // A Menu can emit triggered before or after its popup closes, depending
    // on style. The committed outcome takes precedence in either order.
    function acceptChoice() {
        choicePending = panelOpen;
        play("choice");
    }

    function activate() {
        // Mouse/touch press anticipates release. A keyboard/AT action has no
        // press event, but still takes the exact same visual route.
        if (!returning && !(running && action === "press")) play("press");
    }
    function play(next) {
        if (!ready || !canMove) return;
        score.stop();
        action = next;
        score.duration = next === "hover" ? 390 : next === "close" ? 285 : 230;
        score.start();
        started(next);
    }
    function settle() {
        score.stop();
        choicePending = false;
        action = "";
        phase = 1;
    }

    NumberAnimation {
        id: score
        target: root
        property: "phase"
        from: 0
        to: 1
    }

    // A short cue mark for text-only actions. On entry it reads left to right;
    // on activation it folds inward; when closing it rewinds to the start.
    Loader {
        active: root.cue && root.running && root.width > 12 && root.height > 8
        anchors.fill: parent
        sourceComponent: Item {
            readonly property real span: Math.min(width - 10, 36)
            Rectangle {
                height: 1.6
                radius: .8
                color: root.ink
                width: Math.max(0, parent.span * root.wave * (root.action === "press" ? .84 : .46))
                x: (parent.width - width) / 2 + (root.action === "press" ? 0 :
                      (root.phase - .5) * (parent.span - width) * (root.action === "close" ? -1 : 1))
                y: parent.height - 4
                opacity: .85 * root.wave
            }
        }
    }
}
