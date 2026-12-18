pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "SynesthesiaMeters"
    when: windowShown

    property bool initialMotion: false
    function initTestCase() { initialMotion = Theme.motion }
    property var view
    property var session
    property int shellReads: 0
    property int playerReads: 0
    property int sampledId: -1
    property bool crossDuringRead: false
    property bool silent: false

    function sample(id) {
        sampledId = id
        if (crossDuringRead) {
            crossDuringRead = false
            session.currentId = 7
            silent = true
        }
        return silent && id !== 2 ? ({}) : ({ low: 0.12, mid: 0.06, high: 0.04, kick: 0.7, pan: -0.6 })
    }

    QtObject {
        id: collectionReader
        function sampleVisualMeters(id) {
            ++qa.shellReads
            return qa.sample(id)
        }
    }
    QtObject {
        id: immersiveReader
        function sampleVisualMeters(id) {
            ++qa.playerReads
            return qa.sample(id)
        }
    }

    Component {
        id: scene
        Window {
            id: frame
            width: 360
            height: 210
            property alias shellCanvas: collection
            property alias playerCanvas: immersive
            property alias state: playback
            QtObject {
                id: playback
                property bool playing: false
                property bool nowPlayingOpen: false
                property bool studioOpen: false
                property bool onboardingOpen: false
                property int currentId: 2
                property int currentQueueIndex: 0
                property string remotePath: "one"
                readonly property string playbackInteractionKey: currentId === 0 ? "0:" + remotePath : String(currentId)
                property var settings: ({ bloomIntensity: "intense", bloomStyle: "bokeh" })
                readonly property bool effectsVisible: settings.bloomIntensity !== "off"
                                                       && !settings.liteMode && !settings.reducedMotion
                readonly property var meters: ({ low: 0.08, mid: 0.2, high: 0.09, kick: 0.3, pan: 0.4 })
                readonly property var currentTrack: null
            }
            // Deliberately leave both parents visible, just as during the fade.
            EffectCanvas {
                id: collection
                store: playback
                anchors.fill: parent
                intensity: 0.35
            }
            EffectCanvas {
                id: immersive
                store: playback
                anchors.fill: parent
                intensity: 0.62
            }
        }
    }

    Component {
        id: other
        Window { width: 64; height: 64 }
    }

    function init() {
        shellReads = playerReads = 0
        sampledId = -1
        crossDuringRead = silent = false
        Theme.motion = true
        view = createTemporaryObject(scene, null)
        verify(!!view)
        session = view.state
        view.shellCanvas.meterSource = collectionReader
        view.playerCanvas.meterSource = immersiveReader
        view.show()
        view.requestActivate()
        tryCompare(view, "active", true)
    }

    function cleanup() {
        if (view) view.hide()
        Theme.motion = initialMotion
        view = session = null
    }

    function assertQuiet() {
        const reads = [shellReads, playerReads]
        wait(85)
        compare([shellReads, playerReads], reads)
    }

    function test_only_foreground_reads() {
        assertQuiet()
        session.playing = true
        tryVerify(() => shellReads >= 2)
        compare(playerReads, 0)
        compare(sampledId, 2)
        compare(view.shellCanvas.visualMeters.pan, -0.6)
        session.nowPlayingOpen = true
        const stopped = shellReads
        compare(view.shellCanvas.visualMeters.kick, undefined)
        tryVerify(() => playerReads >= 3)
        compare(shellReads, stopped)
        compare(view.playerCanvas.visualMeters.kick, 0.7)
        session.playing = false
        compare(view.playerCanvas.visualMeters.kick, undefined)
        assertQuiet()
        session.playing = true
        tryVerify(() => view.playerCanvas.visualMeters.kick === 0.7)
        session.studioOpen = true
        assertQuiet()
        session.studioOpen = false
        session.onboardingOpen = true
        assertQuiet()
        session.onboardingOpen = false
        session.nowPlayingOpen = false
        tryVerify(() => shellReads > stopped)
    }

    function test_motion_focus_and_hidden_surfaces() {
        session.playing = true
        tryVerify(() => shellReads > 0)
        for (const settings of [{ bloomIntensity: "off" }, { reducedMotion: true }, { liteMode: true }]) {
            session.settings = settings
            assertQuiet()
            compare(view.shellCanvas.visualMeters.low, undefined)
            session.settings = { bloomStyle: "aurora" }
            tryVerify(() => view.shellCanvas.visualMeters.low > 0)
        }
        const overlay = createTemporaryObject(other, null)
        overlay.show()
        overlay.requestActivate()
        tryCompare(view, "active", false)
        assertQuiet()
        overlay.hide()
        view.requestActivate()
        tryCompare(view, "active", true)
        tryVerify(() => view.shellCanvas.visualMeters.low > 0)
        view.hide()
        assertQuiet()
    }

    function test_glass_follows_actual_motion_not_transport() {
        silent = true
        session.currentId = 7
        session.playing = true
        tryVerify(() => shellReads > 2)
        compare(view.shellCanvas.animating, false)
        silent = false
        tryCompare(view.shellCanvas, "animating", true)
        silent = true
        tryCompare(view.shellCanvas, "animating", false, 2500)
        verify(session.playing)
        verify(shellReads > 2)
    }

    function test_context_handoff_and_rorschach() {
        session.playing = true
        tryVerify(() => shellReads > 0)
        session.currentQueueIndex = 2
        compare(view.shellCanvas.visualMeters.pan, undefined)
        compare(view.shellCanvas.visualMeters.kick, undefined)
        tryVerify(() => view.shellCanvas.visualMeters.low > 0)
        session.currentId = 0
        compare(view.shellCanvas.visualMeters.low, undefined)
        tryCompare(qa, "sampledId", 0)
        session.remotePath = "two"
        compare(view.shellCanvas.visualMeters.pan, undefined)
        tryVerify(() => view.shellCanvas.visualMeters.low > 0)
        session.currentId = 2
        crossDuringRead = true
        tryCompare(qa, "sampledId", 7)
        compare(view.shellCanvas.visualMeters.kick, undefined)
        session.settings = { bloomStyle: "rorschach" }
        // Rorschach must not pick up stale values from Store's slow 0.3 packet.
        compare(view.shellCanvas.visualMeters.kick, undefined)
        session.currentId = 2
        tryCompare(qa, "sampledId", 2)
        compare(view.shellCanvas.visualMeters.kick, .7)
        session.nowPlayingOpen = true
        const handoff = shellReads
        tryVerify(() => playerReads >= 3)
        compare(shellReads, handoff)
        session.playing = false
        assertQuiet()
    }

    function test_no_hidden_readers_in_any_style() {
        const visual = findChild(view.shellCanvas, "synesthesiaShell")
        session.playing = true
        for (const style of ["bokeh", "lava", "rorschach"]) {
            session.settings = { bloomStyle: style, bloomIntensity: "subtle" }
            tryVerify(() => visual.animating && visual.scene.frame.rorschach === (style === "rorschach")
                            && visual.scene.frame.lava === (style === "lava"))
            view.shellCanvas.highContrast = true
            tryVerify(() => !visual.animating && !view.shellCanvas.visible)
            assertQuiet()
            view.shellCanvas.highContrast = false
            tryVerify(() => visual.animating)
            view.showMinimized()
            tryVerify(() => !visual.animating && !view.shellCanvas.visible)
            assertQuiet()
            view.showNormal()
            view.requestActivate()
            tryVerify(() => view.active && visual.animating)
            session.playing = false
            tryVerify(() => !visual.animating && visual.scene.frame.settled)
            assertQuiet()
            session.playing = true
        }
    }

    SignalSpy { id: progressSpy; target: core; signalName: "progressChanged" }
    SignalSpy { id: playerSpy; target: core; signalName: "playerChanged" }

    function test_native_reader_does_not_publish() {
        verify(!core.player.playing)
        compare(Object.keys(core.sampleVisualMeters(-1)).length, 0)
        verify(core.patchSettings({ downloadArtistInformation: false, downloadLyricsOnline: false,
                                      autoCheckUpdates: false }))
        verify(core.addFolder(shell.localFolderPath(musicFolder)))
        verify(core.scanLibrary(false))
        tryVerify(() => core.library.tracks?.length > 0, 10000)
        const id = core.library.tracks[0].id
        verify(core.playTracks([id], 0))
        tryVerify(() => core.player.playing && core.player.trackId === id)
        // The isolated test engine intentionally has no output device. Its queue
        // is playing, but the audio thread has no current track to sample.
        progressSpy.clear()
        playerSpy.clear()
        compare(Object.keys(core.sampleVisualMeters(id + 1)).length, 0)
        compare(Object.keys(core.sampleVisualMeters(id)).length, 0)
        compare(progressSpy.count, 0)
        compare(playerSpy.count, 0)
        verify(core.command({ kind: "pause" }))
        compare(Object.keys(core.sampleVisualMeters(id)).length, 0)
    }
}
