pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "SynesthesiaField"
    when: windowShown
    property int windowsReleased: 0
    property var view
    property var field
    readonly property var beat: ({ low: 0.24, mid: 0.069, high: 0.05, kick: 1, pan: 0.7 })
    readonly property string plainCover: shell.localFolderPath(musicFolder) + ".Neutral.png"
    readonly property string artwork: shell.localFolderPath(musicFolder) + ".Prisma #20%.png"

    Component {
        id: sample
        Window {
            width: 640
            height: 360
            color: "black"
            property alias layer: visual
            Component.onDestruction: ++qa.windowsReleased
            SynesthesiaField {
                id: visual
                anchors.fill: parent
                levels: ({})
                presenting: true
                focused: true
                playing: false
                immersive: true
                subtle: false
                lite: false
                reduced: false
                lava: false
                entryKey: "0/1"
                coverPath: ""
                MouseArea {
                    anchors.fill: parent
                    onClicked: visual.tuning = { kickBoost: 1.65, flowSpeed: 1.35, vibrance: 1.25, separation: 0.65 }
                }
            }
        }
    }

    Component {
        id: cover
        Window {
            width: 88
            height: 88
            property alias pale: neutral.visible
            color: "#ad2654"
            Rectangle { width: 36; height: 88; color: "#2e68d4" }
            Rectangle { x: 36; y: 44; width: 52; height: 44; color: "#ffaa42" }
            Rectangle { id: neutral; visible: false; anchors.fill: parent; color: "#efefef" }
        }
    }

    function initTestCase() {
        const art = createTemporaryObject(cover, null)
        art.show()
        tryVerify(() => art.visible)
        tryVerify(() => shell.captureWindow(art, artwork))
        art.pale = true
        tryVerify(() => grabImage(art.contentItem).red(12, 12) === 239)
        tryVerify(() => shell.captureWindow(art, plainCover))
        art.hide()
    }

    function init() {
        view = createTemporaryObject(sample, null)
        verify(!!view)
        field = view.layer
        view.show()
        tryVerify(() => !!field.scene && field.visible)
    }

    function cleanup() {
        if (view) view.hide()
        field = view = null
    }

    function illuminated() {
        const image = grabImage(view.contentItem)
        for (let i = 1; i < 15; ++i) {
            for (let j = 1; j < 10; ++j) {
                const x = Math.floor(i * image.width / 15)
                const y = Math.floor(j * image.height / 10)
                if (image.red(x, y) + image.green(x, y) + image.blue(x, y) > 20) return true
            }
        }
        return false
    }

    function capture(name) {
        if (captureDir.length) verify(shell.captureWindow(view, captureDir + "/" + name + ".png"))
    }

    function test_reactive_and_paused() {
        field.coverPath = artwork
        tryVerify(() => field.coverReady && !field.loadingCover && field.colors.length >= 3
                         && field.colors.every(c => c.s > 0.25))
        field.playing = true
        field.levels = beat
        const scene = field.scene
        const surface = findChild(field, "synesthesiaSurface")
        verify(!!surface)
        compare(surface.width, 360)
        compare(surface.height, 210)
        tryVerify(() => scene.frame.kick > 0.8 && scene.frame.orbs.some(o => o.kind === "kick"))
        tryVerify(() => scene.frame.orbs.some(o => o.kind === "sustained"))
        tryVerify(illuminated)
        capture("syn-playing")
        mouseClick(field, 150, 60)
        tryVerify(() => scene.frame.vibrance === 1.25)
        compare(findChild(field, "synesthesiaSurface"), surface)
        field.playing = false
        field.levels = {}
        tryVerify(() => !field.animating && scene.frame.settled, 4000)
        verify(Math.abs(scene.frame.ambientGain - 0.82) < 0.01)
        compare(scene.frame.orbs.length, 3)
        tryVerify(illuminated)
        const time = scene.frame.time
        wait(120)
        compare(scene.frame.time, time)
        capture("syn-paused")
        field.playing = true
        field.levels = beat
        tryVerify(() => field.animating && scene.frame.kick > 0.8)
        compare(field.scene, scene)
        compare(findChild(field, "synesthesiaSurface"), surface)
    }

    function test_local_cover_and_stale_request() {
        for (const path of ["https://fixture.invalid/art", "file://host/share", "\\\\host\\share", "remote://album",
                            "plugin://artist", "./image.png", "file:///C:/cover.png"]) {
            compare(field.localArtwork(path), "")
        }
        verify(field.localArtwork("C:\\Música #20%\\café.png").endsWith("M%C3%BAsica%20%2320%25/caf%C3%A9.png"))
        tryVerify(() => !field.animating && field.scene.frame.settled)
        field.coverPath = artwork
        field.refreshCover()
        // In a newly exposed, paused window the image sampler may still be
        // waiting for a scene graph. The first paint must not require playback.
        tryVerify(() => !!field.loadingCover || field.coverReady)
        field.coverPath = "plugin://other"
        field.refreshCover()
        wait(60)
        verify(!field.coverReady && !field.loadingCover)
        field.coverPath = artwork
        tryVerify(() => field.coverReady && !field.loadingCover && field.colors.length >= 3
                         && field.colors.every(c => c.s > 0.25))
        field.coverPath = ""
        tryVerify(() => !field.coverReady)
        tryVerify(illuminated)
    }

    function test_settled_artwork_change() {
        // No clock is running to notice a new palette after the final frame.
        field.coverPath = plainCover
        const frame = field.scene.frame
        const neutral = o => o.color[0] === o.color[1] && o.color[1] === o.color[2]
        // The texture may be ready before the asynchronous sample reaches
        // the settled scene. Wait for the actual new palette, not an old frame.
        tryVerify(() => field.coverReady && !field.animating && frame.settled
                      && frame.orbs.length === 3 && frame.orbs.every(neutral), 4000)
        field.coverPath = artwork
        tryVerify(() => field.coverReady && frame.orbs.every(o => !neutral(o)), 2000)
        tryVerify(() => !field.animating && frame.settled, 4000)
        const previous = frame.orbs[0].color.join()
        field.coverPath = ""
        tryVerify(() => !field.coverReady && frame.orbs[0].color.join() !== previous, 2000)
        field.coverPath = plainCover
        tryVerify(() => field.coverReady && frame.orbs.every(neutral), 2000)
        compare(field.scene.frame, frame)
        tryVerify(illuminated)
    }

    function test_bounded_orbs_and_replacement() {
        field.focused = false
        tryVerify(() => !field.animating)
        const scene = field.scene
        const mode = { immersive: true, playing: true, light: false, subtle: false, lava: false }
        scene.begin(0, mode)
        let peak = 0
        const quiet = {}
        for (let i = 0; i < 1200; ++i) {
            scene.advance(i * 1000 / 60, i % 7 === 0 ? beat : quiet, field.tuning)
            peak = Math.max(peak, scene.frame.orbs.length)
        }
        verify(peak >= 10 && peak <= 28)
        verify(scene.frame.orbs.every(o => Number.isFinite(o.radius) && Number.isFinite(o.alpha)))
        field.entryKey = "1/2"
        compare(scene.frame.orbs.length, 0)
        scene.begin(20000, mode)
        scene.advance(20017, quiet, field.tuning)
        compare(scene.frame.kick, 0)
        verify(scene.frame.orbs.every(o => o.kind === "ambient"))
    }

    function test_destroy_with_cover_pending() {
        for (let i = 0; i < 4; ++i) {
            const temporary = createTemporaryObject(sample, null)
            temporary.show()
            tryVerify(() => temporary.layer.scene && temporary.layer.scene.frame.settled)
            temporary.layer.coverPath = i % 2 ? artwork : plainCover
            temporary.layer.refreshCover()
            const released = windowsReleased
            temporary.destroy()
            tryCompare(qa, "windowsReleased", released + 1)
        }
        verify(!!field.scene && field.visible)
    }

    function test_lite_reduced_lava_and_focus() {
        field.immersive = false
        field.playing = true
        field.levels = beat
        field.reduced = true
        tryVerify(() => field.scene.frame.settled && !field.animating && field.scene.frame.kick === 0)
        compare(field.scene.frame.ambientGain, 0.85)
        const surface = findChild(field, "synesthesiaSurface")
        compare(surface.width, 240)
        compare(surface.height, 140)
        tryVerify(illuminated)
        capture("syn-reduced")
        field.lite = true
        field.coverPath = artwork
        tryVerify(() => surface.opacity === (Theme.light ? 0.16 : 0.34))
        tryVerify(illuminated)
        wait(100)
        verify(!field.animating && !field.coverReady)
        capture("syn-lite")
        field.lava = true
        field.lite = false
        field.reduced = false
        tryVerify(() => field.animating && field.scene.frame.lava && field.coverReady)
        tryVerify(illuminated)
        capture("syn-lava")
        field.focused = false
        tryVerify(() => !field.animating)
        const time = field.scene.frame.time
        wait(125)
        compare(field.scene.frame.time, time)
        field.focused = true
        tryVerify(() => field.animating && field.scene.frame.time > time)
        compare(findChild(field, "synesthesiaSurface"), surface)
        field.presenting = false
        tryVerify(() => !field.animating)
    }

    function test_folds_pressure_and_sleep() {
        field.playing = true
        field.coverPath = artwork
        tryVerify(() => field.coverReady)
        for (const style of ["rorschach", "lava", "bokeh"]) {
            field.rorschach = style === "rorschach"
            field.lava = style === "lava"
            field.levels = { low: .11, mid: .085, high: .05, kick: .8, midLevel: .1, sideLevel: .09 }
            const f = field.scene.frame
            tryVerify(() => field.animating && f.score.width > .65 && f.score.lift > .2
                            && f.lava === field.lava && f.rorschach === field.rorschach)
            tryVerify(illuminated)
            capture("syn-live-" + style)
            field.playing = false
            tryVerify(() => !field.animating && f.settled && f.score.pulse === 0 && f.score.width === 0)
            tryVerify(illuminated)
            field.playing = true
            tryVerify(() => field.animating && !f.settled)
            field.levels = {}
            tryVerify(() => !field.animating && f.settled, 3000)
            const t = f.time
            wait(60)
            compare(f.time, t)
        }
    }
}
