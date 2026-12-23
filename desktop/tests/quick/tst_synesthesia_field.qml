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
        compare(surface.width, 256)
        compare(surface.height, 144)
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

    function test_clock_cadence() {
        const clock = findChild(field, "synesthesiaClock")
        verify(!!clock)
        compare(clock.interval, 22)
        field.immersive = false
        tryCompare(clock, "interval", 33)
        compare(clock.running, false)
        field.playing = true
        field.levels = beat
        tryCompare(clock, "running", true)
        compare(clock.running, field.wantClock)
        field.focused = false
        tryCompare(clock, "running", false)
        compare(clock.running, field.wantClock)
        field.focused = true
        tryCompare(clock, "running", true)
        compare(clock.running, field.wantClock)
        field.immersive = true
        tryCompare(clock, "interval", 22)
    }

    function test_shell_scenes_advance_every_33ms_tick() {
        const scene = field.scene
        const tuning = { kickBoost: 1, flowSpeed: 1, vibrance: 1, separation: .85 }
        const low = { low: .022, mid: .010, high: .008, kick: 0 }
        for (const rorschach of [false, true]) {
            const mode = { immersive: false, playing: true, light: false, subtle: false,
                           lava: false, rorschach: rorschach, useGpu: false }
            scene.begin(0, mode)
            verify(scene.advance(0, low, tuning))
            for (let i = 1; i <= 30; ++i)
                verify(scene.advance(i * 33, low, tuning),
                       "shell scene skipped tick " + i + " (rorschach=" + rorschach + ")")
            verify(!scene.advance(30 * 33 + 31, low, tuning))
        }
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
        compare(surface.width, 160)
        compare(surface.height, 90)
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

    function test_lava_tracks_shell_cadence_and_freezes_in_place() {
        const scene = field.scene
        const mode = { immersive: false, playing: true, light: false, subtle: false, lava: true }
        const tuning = { kickBoost: 1, flowSpeed: 1, vibrance: 1, separation: .85 }
        const low = { low: .022, mid: .010, high: .008, kick: 0 }
        scene.begin(0, mode)
        verify(scene.advance(0, low, tuning))
        const start = JSON.stringify(scene.frame.lenses)
        for (let i = 1; i <= 90; ++i)
            verify(scene.advance(i * 33, low, tuning), "Lava skipped shell tick " + i)
        const before = JSON.stringify(scene.frame.lenses)
        verify(before !== start)
        verify(scene.frame.lavaMotion.phase > 2.0)
        scene.begin(2970, Object.assign({}, mode, { playing: false }))
        scene.still(tuning)
        compare(JSON.stringify(scene.frame.lenses), before)
        verify(!scene.advance(3300, low, tuning))
        scene.begin(3300, mode)
        verify(scene.advance(3300, low, tuning))
        const old = JSON.parse(before)
        for (let i = 0; i < old.length; ++i)
            verify(Math.hypot(scene.frame.lenses[i][0] - old[i][0],
                              scene.frame.lenses[i][1] - old[i][1]) < .025)
    }

    function test_lava_draws_moving_pigment_and_stops_in_silence() {
        field.lava = true
        field.playing = true
        field.levels = { low: .022, mid: .010, high: .008, kick: 0 }
        tryVerify(() => field.animating && !!field.scene.frame.lavaMotion && field.scene.frame.lava)
        const samplePixels = () => {
            const image = grabImage(view.contentItem)
            const values = [];
            for (let y = 60; y < 350; y += 47)
                for (let x = 40; x < 620; x += 71)
                    values.push(image.red(x,y) + image.green(x,y) + image.blue(x,y))
            return values;
        };
        tryVerify(() => samplePixels().some(value => value > 20), 1500, "Lava must render pigment")
        const first = samplePixels()
        tryVerify(() => samplePixels().some((value, i) => Math.abs(first[i] - value) > 9),
                  2800, "Quiet Lava must visibly move")
        field.levels = {}
        tryVerify(() => !field.animating && field.scene.frame.settled, 2400)
        const frozen = field.scene.frame.lavaMotion.phase
        wait(150)
        compare(field.scene.frame.lavaMotion.phase, frozen)
    }

    function test_lava_background_fills_gaps_without_washing_out_sleeve() {
        if (!field.useGpu) skip("Requires the native Lava shader")
        view.width = 1917
        view.height = 1023
        field.lava = true
        field.playing = false
        field.inkReadingOrigin = Qt.vector2d(.54,.09)
        const palettes = [
            [{ h: 39,s: .53,l: .68 },{ h: 190,s: .55,l: .37 },{ h: 15,s: .70,l: .46 }],
            [{ h: 210,s: .84,l: .22 },{ h: 265,s: .76,l: .32 },{ h: 171,s: .68,l: .35 }],
            [{ h: 0,s: 0,l: .13 },{ h: 0,s: 0,l: .35 },{ h: 0,s: 0,l: .63 }],
            [{ h: 48,s: .98,l: .77 },{ h: 56,s: .95,l: .62 },{ h: 24,s: .86,l: .66 }]
        ]
        const at = (image, x, y) => {
            const px = Math.round(x * (image.width - 1))
            const py = Math.round(y * (image.height - 1))
            return .2126 * image.red(px,py) + .7152 * image.green(px,py) + .0722 * image.blue(px,py)
        }
        for (let i = 0; i < palettes.length; ++i) {
            field.lavaSleeve = Qt.vector4d(0,0,0,0)
            field.scene.setPalette(palettes[i])
            field.restart()
            tryVerify(() => field.scene.frame.lava && field.scene.frame.settled)
            verify(waitForRendering(field))
            const bare = grabImage(view.contentItem)
            field.lavaSleeve = Qt.vector4d(.10,.12,.30,.54)
            verify(waitForRendering(field))
            const framed = grabImage(view.contentItem)
            let covered = 0, points = 0, coverFade = 0, lettersPeak = 0
            for (let x = .05; x < .99; x += .067) {
                for (let y = .04; y < .99; y += .079) {
                    const light = at(framed,x,y)
                    if (light >= (i === 2 ? 5 : 9)) ++covered
                    ++points
                    if (x < .47 && x > .04 && y > .07 && y < .74)
                        coverFade = Math.max(coverFade, at(bare,x,y) - light)
                    if (x > .76 && y > .25) lettersPeak = Math.max(lettersPeak, light)
                }
            }
            console.log("Lava palette", i, covered + "/" + points, "sleeve fade", coverFade, "read peak", lettersPeak)
            verify(covered / points >= .72, "Pigment should bridge the dark gaps: " + i)
            verify(coverFade >= (i === 2 ? 2 : 5), "Highlights should recede around the sleeve: " + i)
            verify(lettersPeak < 49, "Watch the contrast behind the lyrics: " + i)
        }
    }

    function test_ink_lite_and_reduced_motion() {
        field.rorschach = true
        field.playing = true
        field.levels = beat
        field.lite = true
        const f = field.scene.frame
        tryVerify(() => f.rorschach && f.settled && !!f.inkSlit && illuminated())
        verify(!field.animating)
        field.reduced = true
        field.lite = false
        tryVerify(() => f.settled && !field.animating && illuminated())
        field.reduced = false
        tryVerify(() => field.animating && f.kick > 0)
        field.lite = true
        tryVerify(() => f.settled && !field.animating && illuminated())
        field.rorschach = false
        field.lava = true
        tryVerify(() => f.lava && f.settled && !field.animating && illuminated())
    }

    function test_wallpaper_fold_and_lyric_mask() {
        if (!field.useGpu) skip("Requires the native ink shader")
        field.rorschach = true
        field.coverPath = artwork
        tryVerify(() => field.coverReady && field.scene.frame.rorschach
                         && field.scene.frame.settled && illuminated())
        function halves() {
            const image = grabImage(view.contentItem)
            const sum = (x, y) => image.red(x, y) + image.green(x, y) + image.blue(x, y)
            let left = 0, right = 0, delta = 0, black = 0, samples = 0
            for (let y = 5; y < image.height; y += 9) {
                for (let x = 5; x < image.width / 2; x += 9) {
                    const a = sum(x, y), b = sum(image.width - x - 1, y)
                    left += a
                    right += b
                    delta += Math.abs(a - b)
                    if (a === 0) ++black
                    ++samples
                }
            }
            return { left, right, delta, blackFraction: black / samples }
        }
        tryVerify(() => {
            const f = halves()
            return f.left > 0 && f.delta < f.left * .02 && f.blackFraction > .35
        })
        field.inkReadingOrigin = Qt.vector2d(.5, 0)
        tryVerify(() => {
            const f = halves()
            return f.right < f.left * .95
        })
        verify(!field.animating)
    }

    function test_rorschach_moves_on_quiet_music_without_changing_its_pose_family() {
        if (!field.useGpu) skip("Requires the native ink shader")
        field.rorschach = true
        field.coverPath = artwork
        field.playing = true
        // Audible to the field, but below the old ink-motion gate.
        field.levels = { low: .003, mid: .003, high: .001, kick: 0, midLevel: .004 }
        tryVerify(() => field.animating && field.coverReady && field.scene.frame.rorschach && illuminated())
        wait(550)
        const originalFamily = field.scene.frame.inkCue.to
        const silhouette = () => {
            const image = grabImage(view.contentItem)
            const cells = []
            for (let y = 12; y < image.height - 12; y += 7)
                for (let x = 12; x < image.width - 12; x += 7)
                    cells.push(image.red(x,y) + image.green(x,y) + image.blue(x,y) > 33)
            return cells
        }
        const first = silhouette()
        const phase = field.scene.frame.inkMotion.phase
        tryVerify(() => field.scene.frame.inkMotion.phase > phase + .35, 2800, "Ink phase slept during quiet music")
        tryVerify(() => silhouette().filter((solid, i) => solid !== first[i]).length > 20,
                  2400, "The visible contour must move even though the shape family stays")
        compare(field.scene.frame.inkCue.to, originalFamily)
        field.levels = {}
        tryVerify(() => !field.animating && field.scene.frame.settled, 2400)
    }

    function test_rorschach_reads_existing_cover_without_a_local_artwork_path() {
        field.rorschach = true
        tryVerify(() => field.scene.frame.rorschach && field.scene.frame.settled)
        verify(waitForRendering(field))
        const initial = field.scene.frame.auroraCur[0].slice()
        const loaded = Qt.createQmlObject(
            'import QtQuick; Image { width: 64; height: 64; z: 1; asynchronous: true }',
            view.contentItem, "RenderedFixtureCover")
        verify(loaded)
        try {
            loaded.source = field.localArtwork(artwork)
            tryCompare(loaded, "status", Image.Ready)
            compare(field.coverPath, "")
            field.displayedInkCover = loaded
            tryVerify(() => {
                const ink = field.scene.frame.auroraCur[0];
                return ink.some((v,i) => Math.abs(v-initial[i]) > .09);
            }, 2600, "The already-rendered cover should replace theme fallback colors")
            field.displayedInkCover = null
            tryVerify(() => field.scene.frame.auroraCur[0]
                       .every((v,i) => Math.abs(v-initial[i]) < .001),
                      2600, "A removed cover must not color the next song")
        } finally {
            field.displayedInkCover = null
            loaded.destroy()
        }
    }

    function test_rorschach_print_preserves_cyan_and_magenta_pixels() {
        if (!field.useGpu) skip("Requires the native ink shader")
        field.rorschach = true
        tryVerify(() => field.scene.frame.rorschach && field.scene.frame.settled)
        verify(waitForRendering(field))
        field.scene.setPalette([{ h:46,s:.94,l:.52,w:.36 },{ h:192,s:.87,l:.48,w:.33 },
                                { h:312,s:.88,l:.49,w:.25 },{ h:4,s:.8,l:.5,w:.06 }])
        field.restart()
        verify(waitForRendering(field))
        const pixels = () => {
            const image = grabImage(view.contentItem)
            let cyan = 0, magenta = 0
            for (let y = 12; y < image.height-12; y += 4) {
                for (let x = 12; x < image.width-12; x += 4) {
                    const r=image.red(x,y), g=image.green(x,y), b=image.blue(x,y)
                    if (g>r+8 && b>r+12) ++cyan
                    if (r>g+8 && b>g+10) ++magenta
                }
            }
            return { cyan,magenta }
        }
        tryVerify(() => {
            const a=pixels()
            if (a.cyan < 45 || a.magenta < 12)
                return false
            return a.cyan > a.magenta
        }, 1800, "The folded ink needs a cyan body and a distinct magenta rim")
    }

    function test_rorschach_rare_accents_change_contour_not_palette() {
        if (!field.useGpu) skip("Requires the native ink shader")
        field.rorschach = true
        field.coverPath = artwork
        field.playing = true
        const held = { low:.095, mid:.063, high:.037, kick:0, midLevel:.085, transient:0 }
        field.levels = held
        tryVerify(() => field.animating && field.coverReady && field.scene.frame.rorschach && illuminated())
        wait(850)
        const f = field.scene.frame
        const colors = JSON.stringify(f.base)
        const pose = f.inkCue.to
        const mask = () => {
            const image = grabImage(view.contentItem)
            const v = [];
            for (let y = 12; y < image.height-12; y += 8)
                for (let x = 12; x < image.width-12; x += 8)
                    v.push(image.red(x,y) + image.green(x,y) + image.blue(x,y) > 40)
            return v;
        };
        const before = mask()
        field.levels = Object.assign({}, held, { transient: .87 })
        tryVerify(() => f.inkAccent.amount > .60, 1400)
        tryVerify(() => mask().filter((on,i) => on !== before[i]).length > 35, 1200)
        compare(f.inkCue.to, pose)
        compare(JSON.stringify(f.base), colors)
        const first = f.inkAccent.kind
        tryVerify(() => f.inkAccent.amount === 0, 1600)
        wait(265)
        compare(f.inkAccent.kind, first)
    }

    function test_fbo_loaders_release_when_hidden_or_disabled() {
        const pass1Loader = findChild(field, "synesthesiaPass1Loader")
        const bokehLoader = findChild(field, "synesthesiaBokehLoader")
        const lavaLoader = findChild(field, "synesthesiaLavaLoader")
        verify(!!pass1Loader && !!bokehLoader && !!lavaLoader)
        try {
            const verifyInactive = () => {
                compare(field.sceneEnabled, false)
                compare(pass1Loader.active, false)
                compare(bokehLoader.active, false)
                compare(lavaLoader.active, false)
                compare(pass1Loader.item, null)
                compare(bokehLoader.item, null)
                compare(lavaLoader.item, null)
                compare(findChild(field, "synesthesiaFboA"), null)
                compare(findChild(field, "synesthesiaFboB"), null)
                compare(findChild(field, "synesthesiaFluidSource"), null)
            }
            if (field.useGpu) {
                field.rorschach = false
                field.lava = false
                tryVerify(() => pass1Loader.active && bokehLoader.active && !lavaLoader.active)
                verify(!!findChild(field, "synesthesiaFboA"))
                verify(!!findChild(field, "synesthesiaFboB"))
                compare(findChild(field, "synesthesiaFluidSource"), null)
                field.rorschach = true
                tryVerify(() => pass1Loader.active && !bokehLoader.active && !lavaLoader.active)
                verify(!!findChild(field, "synesthesiaFboA"))
                compare(findChild(field, "synesthesiaFboB"), null)
                field.rorschach = false
                field.lava = true
                tryVerify(() => !pass1Loader.active && !bokehLoader.active && lavaLoader.active)
                verify(!!findChild(field, "synesthesiaFluidSource"))
                compare(findChild(field, "synesthesiaFboA"), null)
                field.lava = false
            } else {
                verify(!pass1Loader.active && !bokehLoader.active && !lavaLoader.active)
            }
            field.presenting = false
            verifyInactive()
            field.presenting = true
            tryCompare(field, "sceneEnabled", true)
            field.visible = false
            verifyInactive()
            field.visible = true
            tryCompare(field, "sceneEnabled", true)
            view.hide()
            tryCompare(field, "windowVisible", false)
            verifyInactive()
            view.show()
            tryCompare(field, "windowVisible", true)
            tryCompare(field, "sceneEnabled", true)
        } finally {
            field.presenting = true
            field.visible = true
            field.rorschach = false
            field.lava = false
            view.show()
        }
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
