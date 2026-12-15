pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../../qml/effects/Synesthesia.js" as Syn

// Replay a known signal, not a screenshot: colour alone cannot pass these tests.
TestCase {
    name: "SynesthesiaScore"
    readonly property var tuning: ({ kickBoost: 1, flowSpeed: 1, vibrance: 1, separation: .85 })
    readonly property var centre: ({ mid: .08, midLevel: .08, sideLevel: 0, centroid: .52 })
    readonly property var stereo: ({ mid: .08, midLevel: .08, sideLevel: .09, centroid: .52, pan: -.84 })
    readonly property var hit: ({ low: .13, midLevel: .13, kick: .92, transient: .7 })

    function scene(style) {
        const s = Syn.createScene(Syn.neutralPalette(false), () => .5)
        s.begin(0, { immersive: true, playing: true, light: false, subtle: false,
                     lava: style === "lava", rorschach: style === "rorschach" })
        return s
    }

    function play(s, packet, a, b) {
        for (let i = a; i < b; ++i) s.advance(17 * i, packet, tuning)
        return s.frame.score
    }

    function test_rehearsal() {
        for (const t of [0, 1, -1, 42, NaN]) {
            const packet = Syn.demoMeters(t)
            compare(packet.low + packet.mid + packet.high + packet.sideLevel + packet.kick, 0)
        }
        const first = Syn.demoMeters(.17)
        const second = Syn.demoMeters(.5)
        const third = Syn.demoMeters(.84)
        verify(first.low > first.mid && first.kick > second.kick)
        verify(second.mid > second.low && second.sideLevel === 0)
        verify(third.sideLevel > .025 && third.high > second.high)
    }

    function test_shared_score_not_shared_state() {
        const scenes = ["bokeh", "lava", "rorschach"].map(scene)
        for (let i = 0; i <= 200; ++i) {
            const packet = Syn.demoMeters(i / 200)
            for (const s of scenes) s.advance(17 * i, packet, tuning)
            const a = scenes[0].frame.score
            compare(a.version, 1)
            verify(a !== scenes[1].frame.score)
            compare(a, scenes[1].frame.score)
            compare(a, scenes[2].frame.score)
        }
        verify(scenes[1].frame.lava && !scenes[2].frame.lava && scenes[2].frame.rorschach)
    }

    function test_lava_has_mass_not_a_volume_knob() {
        const a = scene("lava")
        const b = scene("lava")
        const first = play(a, hit, 0, 1)
        verify(first.pulse > .7)
        const initial = first.lift
        const after = play(a, hit, 1, 18)
        verify(after.lift > initial + .15)
        verify(after.lift > play(b, centre, 0, 18).lift + .12)
        // A held kick is one attack, not an automatic machine gun.
        verify(play(a, hit, 18, 48).pulse < .03)
        verify(play(a, {}, 48, 100).lift < .08)
        verify(play(a, hit, 100, 101).pulse > .7)
    }

    function test_ink_opens_for_side_even_when_mono_cancels() {
        const s = scene("rorschach")
        const body = play(s, centre, 0, 28)
        verify(body.phrase > .5 && body.width < .01)
        const open = play(s, stereo, 28, 50)
        verify(open.width > .70 && open.pan < -.6)
        verify(play(s, { sideLevel: .1 }, 50, 70).width > .8)
        verify(s.frame.score.energy > .15)
        verify(play(s, centre, 70, 120).width < .05)
    }

    function test_sustained_note_with_bass_bleed_is_not_a_kick() {
        // Explicit zero is from the native onset detector. A legato passage
        // can have a strong fundamental and vibrato without a single beat.
        for (const style of ["bokeh", "lava", "rorschach"]) {
            const s = scene(style)
            for (let i = 0; i < 180; ++i) {
                const packet = { low: .062 + .017 * Math.sin(i / 2), mid: .082,
                                 midLevel: .104, kick: 0, centroid: .34 }
                s.advance(i * 17, packet, tuning)
                compare(s.frame.score.pulse, 0)
                verify(!s.frame.orbs.some(o => o.kind === "kick"))
            }
            verify(s.frame.score.phrase > .5)
        }
    }

    function test_pan_carries_music_not_just_colour() {
        for (const style of ["bokeh", "lava", "rorschach"]) {
            const a = scene(style)
            const b = scene(style)
            play(a, { mid: .082, midLevel: .11, pan: -.9, kick: 0 }, 0, 60)
            play(b, { mid: .082, midLevel: .11, pan: .9, kick: 0 }, 0, 60)
            const x = s => s.frame.orbs.find(o => o.kind === "sustained").x
            if (style === "bokeh") verify(x(b) - x(a) > .25)
            if (style === "lava") verify(b.frame.lenses[1][0] - a.frame.lenses[1][0] > .14)
            if (style === "rorschach") {
                // The folded silhouette stays intact; the lighting follows pan.
                compare(a.frame.lenses, b.frame.lenses)
                verify(a.frame.score.pan < -.85 && b.frame.score.pan > .85)
            }
        }
    }

    function test_ink_ten_poses_without_repeat_or_clock() {
        const cycle = Syn.createInkCycle()
        compare(Syn.inkFamilyCount(), 10)
        for (let i = 0; i < 18000; ++i)
            cycle.step(.017, {energy:0, formX:1, formY:1, pulse:1})
        compare(cycle.cue.to, 0)
        const reached = [0]
        let last = 0
        let complete = 1
        for (let i = 0; i < 7600 && reached.length < 11; ++i) {
            const t = i * .017
            const cue = cycle.cue
            cycle.step(.017, {energy:.72+.22*Math.sin(t*.35), formX:.5+.48*Math.sin(t*.21),
                              formY:.5+.48*Math.cos(t*.17), pulse:i % 157 === 0 ? .9 : 0})
            if (cue.to !== last) {
                compare(cue.progress, 0)
                verify(complete >= 1)
                if (reached.length === 10) verify(cue.to !== last)
                else verify(!reached.includes(cue.to))
                reached.push(cue.to)
                last = cue.to
            } else {
                verify(cue.progress - complete <= .021)
            }
            complete = cue.progress
        }
        compare(reached.length, 11)
    }

    function test_ink_local_attack() {
        const s = scene("rorschach")
        play(s, centre, 0, 28)
        const a = s.frame.lenses.map(l => l.slice())
        play(s, {mid:.08, midLevel:.08, low:.14, kick:.90}, 28, 29)
        verify(s.frame.lenses[3][2] - a[3][2] > .04)
        for (const i of [0,1,2,4,5])
            for (let j = 0; j < 4; ++j)
                verify(Math.abs(s.frame.lenses[i][j] - a[i][j]) < .012)
    }

    function test_ink_retains_stage_at_rest() {
        const s = scene("rorschach")
        for (let i=0; i<480; ++i)
            s.advance(i*17, i%91===0 ? hit : stereo, tuning)
        const snapshot = JSON.stringify(s.frame.inkCue)
        verify(s.frame.inkCue.to !== 0)
        s.begin(9000,{immersive:true,playing:false,rorschach:true,light:false,subtle:false,reduced:true})
        s.still(tuning)
        play(s,hit,540,720)
        compare(JSON.stringify(s.frame.inkCue),snapshot)
    }

    function test_lava_roundtrip() {
        const s = scene("lava")
        let min = 1, max = 0, rose = false, returned = false
        for (let i = 0; i < 1700; ++i) {
            play(s, {low:.13, kick:0}, i, i+1)
            const y = s.frame.lenses[1][1]
            min = Math.min(min, y)
            max = Math.max(max, y)
            if (y < .24) rose = true
            if (rose && y > .9) returned = true
            compare(s.frame.score.pulse, 0)
        }
        verify(min < .24 && max > .9 && returned)
    }

    function test_bokeh_does_not_invent_attacks() {
        const s = scene("bokeh")
        play(s, hit, 0, 40)
        compare(s.frame.orbs.filter(o => o.kind === "kick").length, 1)
        play(s, centre, 40, 86)
        verify(s.frame.orbs.some(o => o.kind === "sustained"))
        verify(!s.frame.orbs.some(o => o.kind === "kick"))
        play(s, stereo, 86, 120)
        compare(s.frame.orbs.filter(o => o.kind === "echo").length, 2)
        verify(s.frame.orbs.length <= 28)
        verify(s.frame.orbs.every(o => o.color[0] === o.color[1] && o.color[1] === o.color[2]))
    }

    function test_optical_reflection_and_high_glass() {
        const s = scene("bokeh")
        const packets = x => ({mid:.096,midLevel:.12,pan:x,kick:0})
        play(s,packets(-.90),0,40)
        const a = s.frame.orbs.find(o=>o.kind==="reflection")
        verify(a && a.x<.18 && a.alpha>.075)
        play(s,packets(.90),40,80)
        const b = s.frame.orbs.find(o=>o.kind==="reflection")
        verify(a===b && b.x>.82)
        play(s,{low:.16,midLevel:.14,kick:0},80,101)
        verify(!s.frame.orbs.some(o=>o.kind==="glint"))
        play(s,{high:.20,midLevel:.10,kick:0,transient:.88},101,109)
        verify(s.frame.orbs.some(o=>o.kind==="glint"&&o.alpha>.07))
        compare(s.frame.score.pulse,0)
        play(s,{high:.20,midLevel:.10,kick:0,transient:.88},109,155)
        verify(!s.frame.orbs.some(o=>o.kind==="glint"))
        compare(s.frame.score.pulse,0)
    }

    function test_resets_and_bad_packets() {
        for (const style of ["bokeh", "lava", "rorschach"]) {
            const s = scene(style)
            play(s, stereo, 0, 60)
            s.resetEntry()
            verify(s.frame.score.width === 0 && s.frame.score.phrase === 0 && s.frame.score.pan === 0)
            const data = { low: NaN, mid: Infinity, high: -1, transient: 92, centroid: -Infinity,
                           midLevel: NaN, sideLevel: Infinity, pan: NaN }
            play(s, data, 60, 75)
            const score = s.frame.score
            for (const field of ["lift", "width", "phrase", "pulse", "energy", "air", "tone", "pan"])
                verify(Number.isFinite(score[field]) && Math.abs(score[field]) <= 1, field)
            verify(s.frame.orbs.every(o => Number.isFinite(o.radius) && Number.isFinite(o.alpha)))
        }
    }
}
