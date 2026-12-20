pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// The shell, Now Playing and the two silent previews share a single contract.
// No mode falls back to Store's slower progress snapshot or polls in the dark.
Item {
    id: root

    required property var store
    property real intensity: 1.0
    property Item displayedInkCover: null
    property vector2d inkReadingOrigin: Qt.vector2d(-1, -1)
    property vector4d lavaSleeve: Qt.vector4d(0, 0, 0, 0)
    property bool synOn: true
    property string style: store ? (store.settings.bloomStyle || "bokeh") : "bokeh"
    property var meterSource: core
    property bool highContrast: Qt.HighContrast !== undefined
                                && Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
    readonly property bool isLava: style === "lava" || style === "aurora"
    readonly property bool isRorschach: style === "rorschach"
    readonly property bool fullSurface: intensity >= 0.5
    readonly property bool foreground: !!store && !store.studioOpen && !store.onboardingOpen
                                       && fullSurface === store.nowPlayingOpen
    readonly property bool surfaceAvailable: synOn && !!store && !!parent && parent.visible
                                             && !!Window.window && Window.window.visible
                                             && Window.window.visibility !== Window.Minimized
    readonly property bool canRun: surfaceAvailable && visible && foreground && Theme.motion && store.effectsVisible
                                  && !store.settings.liteMode && !store.settings.reducedMotion
                                  && Window.window.active && !highContrast
    readonly property string entryKey: store && store.currentId >= 0
                                       ? store.currentQueueIndex + "/" + store.playbackInteractionKey : ""
    readonly property string meterKey: canRun && store.playing ? entryKey : ""
    readonly property var visualMeters: sampleClock.sample
    // The glass follows produced frames, not just a running transport.
    readonly property bool animating: renderer.animating

    visible: surfaceAvailable && store.settings.bloomIntensity !== "off" && !highContrast
    clip: true

    Timer {
        id: sampleClock
        property var sample: ({})
        property string key: root.meterKey
        interval: root.fullSurface ? 22 : 33
        repeat: true
        running: key !== ""
        onKeyChanged: sample = ({})
        onTriggered: {
            const expected = key;
            if (!expected) return;
            const packet = root.meterSource.sampleVisualMeters(root.store.currentId);
            if (key === expected) sample = packet;
        }
    }

    SynesthesiaField {
        id: renderer
        objectName: root.fullSurface ? "synesthesiaFull" : "synesthesiaShell"
        anchors.fill: parent
        presenting: root.foreground && root.visible
        focused: !!root.Window.window && root.Window.window.active
        levels: root.visualMeters
        immersive: root.fullSurface
        playing: !!root.store && root.store.playing
        lava: root.isLava
        rorschach: root.isRorschach
        displayedInkCover: root.fullSurface && root.isRorschach && root.store?.settings.followAlbumCoverColor
                           ? root.displayedInkCover : null
        inkReadingOrigin: root.inkReadingOrigin
        lavaSleeve: root.lavaSleeve
        lite: !!root.store && root.store.settings.liteMode === true
        reduced: !Theme.motion || (!!root.store && root.store.settings.reducedMotion === true)
        subtle: !!root.store && root.store.settings.bloomIntensity === "subtle"
        entryKey: root.entryKey
        coverPath: root.store && root.store.settings.followAlbumCoverColor
                   ? root.store.currentTrack?.artworkId || "" : ""
    }
}
