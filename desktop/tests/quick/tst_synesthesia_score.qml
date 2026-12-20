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

    function test_ink_changes_with_texture_not_elapsed_time() {
        const cycle = Syn.createInkCycle()
        compare(Syn.inkFamilyCount(),10)
        const a={energy:.77,width:.14,tone:.27,phrase:.23,lift:.83,air:.15,pulse:0}
        const b={energy:.76,width:.89,tone:.82,phrase:.29,lift:.13,air:.86,pulse:0}
        const c={energy:.76,width:.31,tone:.52,phrase:.93,lift:.1,air:.31,pulse:0}
        const rest={energy:0,width:0,tone:0,phrase:0,lift:0,air:0,pulse:0}
        const advance=(p,seconds)=> {
            for(let i=0;i<Math.round(seconds*60);++i) cycle.step(1/60,p)
        }
        advance(a,27)
        compare(cycle.cue.to,0)
        advance(b,.18)
        advance(a,2.7)
        compare(cycle.cue.to,0)
        advance(b,6)
        const mid=cycle.cue.to
        verify(mid!==0)
        compare(cycle.cue.progress,1)
        advance(b,19)
        compare(cycle.cue.to,mid)
        advance(c,6)
        const next=cycle.cue.to
        verify(next!==mid && next!==0)
        advance(rest,12)
        compare(cycle.cue.to,next)
        advance(a,6)
        compare(cycle.cue.to,0)
        advance(b,6)
        compare(cycle.cue.to,mid)
    }

    function test_ink_climax_ignores_sustained_bass() {
        const newPass = () => ({director:Syn.createInkDynamics(), score:{air:.14}})
        const held={low:.16, mid:.048, high:.020, sideLevel:.013, transient:.05}
        const bassOnly={low:.81, mid:.048, high:.020, sideLevel:.013, transient:.05}
        const wideMix={low:.16,mid:.116,high:.046,sideLevel:.09,transient:.45}
        const a=newPass(), b=newPass()
        const go=(case_,packet,n)=> {
            for(let i=0;i<n;++i) case_.director.step(.017,packet,case_.score)
            return case_.director.motion
        }
        go(a,held,650)
        go(b,held,650)
        const sustain = go(a,bassOnly,250)
        const climax = go(b,wideMix,250)
        verify(sustain.breadth < .035 && sustain.weight > climax.weight + .35)
        verify(climax.breadth>.60)
        verify(sustain.grain < .1)
        verify(go(b,held,320).breadth < .15)
        const s=scene("rorschach")
        play(s,held,0,540)
        const baseline=s.frame.lenses[1][2]
        play(s,wideMix,540,660)
        verify(s.frame.inkMotion.breadth>.45)
        verify(s.frame.lenses[1][2]>baseline*1.08)
    }

    function test_small_accent_on_black_sleeve() {
        function sample(bg, accents) {
            const pixels = []
            for (let i = 0; i < 1000; ++i) {
                if (i < accents) pixels.push(255, 94, 63, 255)
                else pixels.push(bg, bg, bg, 255)
            }
            return Syn.coverPalette(pixels, false)
        }
        const dark = sample(5, 32)
        verify(dark[0].s > .8 && dark[0].h < 20)
        compare(sample(250, 32)[0].s, 0)
        compare(sample(0, 0)[0].s, 0)
    }

    function test_ink_multicolour_print_keeps_separated_pigments() {
        const pixels = [];
        const swatches = [[255,193,7],[21,191,222],[224,22,172],[247,247,247]];
        for (const rgb of swatches) {
            for (let i=0;i<150;++i) pixels.push(rgb[0],rgb[1],rgb[2],255);
        }
        const palette = Syn.coverPalette(pixels,false);
        const colors = Syn.inkAtmosphere(palette,false);
        verify(colors[0][1] - colors[0][0] > .31 && colors[0][2] - colors[0][0] > .42);
        verify(colors[3][0] - colors[3][1] > .50 && colors[3][2] - colors[3][1] > .35);
        verify(colors[2][0] > colors[2][1] && colors[2][1] > colors[2][2] + .46);
        const green = [{h:156,s:.83,l:.41,w:.70},{h:49,s:.70,l:.48,w:.21},{h:210,s:.37,l:.43,w:.09}];
        compare(Syn.inkPrintRoles(green),null);
        compare(Syn.inkAtmosphere(green,false)[0],Syn.hslToRgb01(156,.83,.41));
        compare(Syn.inkPrintRoles(Syn.neutralPalette(false)),null);
    }

    function test_ink_sleeve_keeps_cool_atmosphere_over_ochre() {
        const colors=Syn.inkAtmosphere([{h:58,s:.91,l:.75,w:.51},
              {h:9,s:.94,l:.37,w:.28},{h:273,s:.56,l:.15,w:.21}],false)
        verify(colors[0][2] > colors[0][0] + .07)
        verify(colors[1][2] > colors[1][1] + .17)
        verify(colors[3][0] > colors[3][1])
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

    function test_wallpaper_ink_flows_and_releases_events() {
        const s = Syn.createScene(Syn.neutralPalette(false), () => .5)
        const mode = { immersive:true, playing:true, rorschach:true, useGpu:true }
        s.begin(0, mode)
        play(s, centre, 0, 10)
        const f = s.frame
        const phase = f.inkMotion.phase
        verify(f.orbs.some(o => o.kind === "sustained"))
        verify(!f.orbs.some(o => o.kind === "kick"))
        play(s, { low:.13, mid:.08, high:.06, kick:.92, transient:.8 }, 10, 11)
        const burst = f.orbs.find(o => o.kind === "kick")
        verify(!!burst && Math.abs(burst.x - .5) < .3)
        verify(f.orbs.some(o => o.band === 2 && o.kind === "spark"))
        verify(f.inkMotion.phase - phase > .017 * 1.5)
        const radius = burst.radius
        play(s, centre, 11, 22)
        verify(burst.radius > radius && burst.alpha > 0)
        play(s, centre, 22, 120)
        verify(!f.orbs.includes(burst))
        const end = f.inkMotion.phase
        s.begin(2040, Object.assign({}, mode, { playing:false }))
        s.still(tuning)
        verify(f.orbs.every(o => o.kind === "ambient"))
        verify(!s.advance(3000, hit, tuning))
        compare(f.inkMotion.phase, end)
    }

    function test_ink_accents_are_seeded_bounded_and_never_repeat_on_held_audio() {
        const score = { energy: .4 };
        const active = { low: .12, mid: .07, high: .04, transient: .85 };
        const drive = random => {
            const director = Syn.createInkAccents(random)
            const tick = (count, packet, onset=0) => {
                for(let i=0;i<count;++i) director.step(.017,packet,score,onset)
            }
            tick(50, {})
            tick(1,active,.8)
            const first = director.accent.kind
            verify(first >= 0)
            compare(director.accent.amount,0)
            tick(9,active)
            verify(director.accent.amount > .85 && director.accent.amount <= 1)
            const lens = [.23,.68,.1,.14]
            Syn.applyInkAccent(lens,director.accent,4)
            verify(Math.abs(lens[0]-.23) > .015)
            tick(400,active)
            compare(director.accent.kind,first)
            compare(director.accent.amount,0)
            tick(1,{mid:.07})
            tick(1,active,.8)
            verify(director.accent.kind !== first)
            director.reset()
            tick(400,{low:.004})
            compare(director.accent.kind,-1)
            compare(director.accent.amount,0)
            return first
        }
        compare(drive(() => .08),0)
        compare(drive(() => .50),1)
    }

    function test_ink_retains_stage_at_rest() {
        const s = scene("rorschach")
        for (let i=0; i<480; ++i) {
            const packet=i<200?{low:.15,midLevel:.14,kick:0,centroid:.14}
                              :{sideLevel:.16,high:.24,midLevel:.05,kick:0,centroid:.93}
            s.advance(i*17,packet,tuning)
        }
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
