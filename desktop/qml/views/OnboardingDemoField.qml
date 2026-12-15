pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop
import "../effects/Synesthesia.js" as Syn

// One production renderer with the shared, deterministic demonstration score.
// Outside this short sample the caller unloads the entire component.
Item {
    id: field
    required property real part
    required property var preferences
    objectName: "onboardingDemoField"
    opacity: (Theme.light ? .26 : .42) * Math.max(0, Math.min(1, part * 9, (1 - part) * 7))
    EffectCanvas {
        anchors.fill: parent
        intensity: 1
        meterSource: store
        store: QtObject {
            readonly property bool nowPlayingOpen: true
            readonly property bool studioOpen: false
            readonly property bool onboardingOpen: false
            readonly property bool effectsVisible: !settings.liteMode && !settings.reducedMotion && settings.bloomIntensity !== "off"
            readonly property bool playing: true
            readonly property int currentId: 1
            readonly property int currentQueueIndex: 0
            readonly property string playbackInteractionKey: "demo"
            readonly property var settings: field.preferences
            readonly property var currentTrack: null
            readonly property var meters: Syn.demoMeters(field.part)
            function sampleVisualMeters(id) { return meters; }
        }
    }
}
