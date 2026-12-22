.pragma library

// The v4.6.2 BloomCanvas envelopes and palette. One bounded scene per canvas;
// the clock and paint backend are owned by QML, not by this module.
const MAX_ORBS = 28;

// One silent rehearsal shared by onboarding and Settings. No synthetic data is
// ever fed to the player. From left to right: pulse, centre, stereo + air.
function demoMeters(part) {
    const t = Number.isFinite(part) ? Math.max(0, Math.min(1, part)) : 0;
    const fade = Math.min(1, 48 * t, 16 * (1 - t));
    const beat = t * 6;
    const offset = beat % 1;
    const pulse = Math.exp(-offset * 7.5);
    const opening = Math.max(0, Math.min(1, (t - 0.29) * 12));
    const spread = Math.max(0, Math.min(1, (t - 0.61) * 8));
    const low = fade * (.012 + .128 * Math.exp(-offset * 3.6)) * (1 - .85 * opening + .54 * spread);
    const mid = fade * (.009 + opening * (.065 + .022 * Math.sin(beat * Math.PI * 2)));
    const high = fade * (.002 + spread * (.013 + .051 * Math.exp(-(beat * 2 % 1) * 5)));
    return {
        low, mid, high,
        kick: fade * pulse * (.81 - .72 * opening + .44 * spread),
        pan: spread * Math.sin((t - .62) * 21) * .74,
        midLevel: Math.sqrt(low * low + mid * mid + high * high),
        sideLevel: spread * mid * .96,
        transient: fade * Math.max(.48 * pulse, spread * .78 * Math.exp(-(beat * 2 % 1) * 8)),
        centroid: (.08 * low + .50 * mid + high) / Math.max(.0001, low + mid + high)
    };
}

function unit(x) {
    return Number.isFinite(x) ? Math.min(1, Math.max(0, x)) : 0;
}

function audible(packet) {
    return packet && Math.max(unit(packet.low), unit(packet.mid), unit(packet.high),
                              unit(packet.sideLevel), unit(packet.kick)) > .0008;
}

// A compact, per-surface score. All cues use elapsed seconds, never tick counts.
// "Phrase" is sustained mid-band energy, not a separated vocal. The centroid
// describes brightness, not a pitch estimate; stereo width comes from M/S RMS.
function createScore() {
    return { version: 1, pulse: 0, lift: 0, phrase: 0, air: 0, width: 0,
             tone: .45, pan: 0, energy: 0, phase: 0, formX: 0, formY: 0 };
}

function follow(x, target, dt, attack, release) {
    return target + (x - target) * Math.exp(-dt / (target > x ? attack : release));
}

function createConductor() {
    const score = createScore();
    let velocity = 0, floor = 0, refractory = 0, previousKick = 0, previousLow = 0;
    function reset() {
        Object.assign(score, createScore());
        velocity = floor = refractory = previousKick = previousLow = 0;
    }
    function step(dt, packet, bands, speed) {
        const low = bands[0], mid = bands[1], high = bands[2];
        const kick = unit(packet.kick);
        const middle = unit(packet.midLevel), side = unit(packet.sideLevel);
        const sideShare = side / Math.max(.012, middle + side);
        const tilt = unit(packet.centroid) || unit(.46 + .4 * (high - low));
        const pan = Number.isFinite(packet.pan) ? Math.max(-1, Math.min(1, packet.pan)) : 0;
        const strength = unit(Math.max(low, mid, high, side * 8));
        score.energy = follow(score.energy, strength, dt, .035, .18);
        score.width = follow(score.width, unit((sideShare - .035) * 2.02), dt, .078, .19);
        score.pan = follow(score.pan, pan, dt, .075, .075);
        score.tone = follow(score.tone, strength > .018 ? tilt : .45, dt, .095, .13);
        score.phrase = follow(score.phrase, mid * (1 - sideShare * .35), dt, .118, .265);
        score.air = follow(score.air, unit(high * (.82 + .7 * unit(packet.transient))), dt, .022, .14);

        // Refractory time alone retriggers held kick packets. Require a *rise*.
        refractory = Math.max(0, refractory - dt);
        // Zero is a real decision from the onset meter. Fall back to a bass
        // edge only for old packets which lack this channel entirely.
        const attack = Number.isFinite(packet.kick)
                     ? kick > .14 && kick - previousKick > .048
                     : low > .24 && low - previousLow > .135;
        const onset = attack && refractory === 0 ? unit(Math.max(kick, low * .79)) : 0;
        if (onset > 0) refractory = .11;
        score.pulse = Math.max(onset, score.pulse * Math.exp(-dt / .115));
        previousKick = kick;
        previousLow = low;

        // Heat accumulates under sustained bass. A strike displaces the liquid
        // immediately, but it must climb and fall with its own inertia.
        floor = follow(floor, low, dt, .5, .34);
        const pressure = unit(.47 * low + .3 * floor + .34 * score.pulse);
        velocity += 2.45 * onset;
        velocity += ((pressure - score.lift) * 82 - velocity * 13) * dt;
        score.lift = unit(score.lift + velocity * dt);
        if (score.lift === 0 || score.lift === 1) velocity = 0;
        // Two continuous musical axes. They move the whole silhouette slowly,
        // leaving the individual regions free to react to faster events.
        score.formX = follow(score.formX, unit(.94 * score.width + .76 * score.air), dt, .87, 1.13);
        score.formY = follow(score.formY, unit(.68 * score.phrase + .85 * score.air), dt, .91, 1.18);
        score.phase += dt * speed * (.48 * score.energy + .51 * score.phrase + .56 * score.pulse);
        return onset;
    }
    return { score, step, reset };
}

function rgbToHsl(r, g, b) {
    r /= 255;
    g /= 255;
    b /= 255;
    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    const l = (max + min) / 2;
    if (max === min) return [0, 0, l];
    const d = max - min;
    const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    let h = 0;
    if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
    else if (max === g) h = ((b - r) / d + 2) / 6;
    else h = ((r - g) / d + 4) / 6;
    return [h * 360, s, l];
}

function hslToRgb01(h, s, l) {
    h = (((h % 360) + 360) % 360) / 360;
    if (s === 0) return [l, l, l];
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    const hue2rgb = (t) => {
        if (t < 0) t += 1;
        if (t > 1) t -= 1;
        if (t < 1 / 6) return p + (q - p) * 6 * t;
        if (t < 1 / 2) return q;
        if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
        return p;
    };
    return [hue2rgb(h + 1 / 3), hue2rgb(h), hue2rgb(h - 1 / 3)];
}

function themePalette(low, mid, high) {
    const values = [low, mid, high];
    return values.map((color, i) => {
        const [h, s, l] = rgbToHsl(color.r * 255, color.g * 255, color.b * 255);
        const min = 0.38 + 0.02 * i;
        const max = [0.58, 0.6, 0.64][i];
        return { h, s, l: Math.min(max, Math.max(min, l)), w: [0.48, 0.32, 0.2][i] };
    });
}

// Achromatic artwork should never introduce an invented hue.
function neutralPalette(light) {
    const stops = light ? [0.4, 0.48, 0.56] : [0.55, 0.62, 0.68];
    return stops.map((l, index) => ({
        h: 0,
        s: 0,
        l,
        w: [0.48, 0.32, 0.2][index],
    }));
}

// One 44 × 44 RGBA sample per cover, not a pixel readback on each frame.
function coverPalette(data, light) {
    const buckets = Array.from({ length: 24 }, () => ({
        score: 0,
        hSin: 0,
        hCos: 0,
        sSum: 0,
        lSum: 0,
    }));
    let colorfulPixels = 0;
    let opaquePixels = 0;
    let darkPixels = 0;

    for (let i = 0; i < data.length; i += 4) {
        if (data[i + 3] < 128) continue;
        opaquePixels++;
        const r = data[i];
        const g = data[i + 1];
        const b = data[i + 2];
        const [h, s, l] = rgbToHsl(r, g, b);
        if (l < .14) darkPixels++;
        // Absolute sRGB chroma: HSL saturation is inflated near white, so pale
        // paper/cream casts would otherwise pass as “colorful”.
        const spread = (Math.max(r, g, b) - Math.min(r, g, b)) / 255;
        if (l < 0.06 || l > 0.94 || spread < 0.15) continue;
        colorfulPixels++;
        const idx = Math.floor(h / 15) % 24;
        const weight = (0.35 + s * 1.45) * (1 - Math.abs(l - 0.5) * 0.85);
        const bucket = buckets[idx];
        const rad = (h * Math.PI) / 180;
        bucket.score += weight;
        bucket.hSin += Math.sin(rad) * weight;
        bucket.hCos += Math.cos(rad) * weight;
        bucket.sSum += s * weight;
        bucket.lSum += l * weight;
    }

    // Small accents on black sleeves carry their colour. On white sleeves
    // keep the stricter threshold so a tiny logo cannot tint the whole scene.
    const minimum = darkPixels > opaquePixels * .65 ? 2 : 6;
    if (colorfulPixels < 20 || colorfulPixels * 100 < opaquePixels * minimum) {
        return neutralPalette(light);
    }

    const candidates = buckets
        .filter((b) => b.score > 0.5)
        .map((b) => {
            let h = (Math.atan2(b.hSin, b.hCos) * 180) / Math.PI;
            if (h < 0) h += 360;
            const s = Math.min(0.94, Math.max(0.3, b.sSum / b.score));
            const l = Math.min(0.6, Math.max(0.4, b.lSum / b.score));
            return { h, s, l, score: b.score };
        })
        .sort((a, b) => b.score - a.score);

    const picked = [];
    for (const c of candidates) {
        const tooClose = picked.some((p) => {
            const diff = Math.abs(p.h - c.h);
            return Math.min(diff, 360 - diff) < 22;
        });
        if (!tooClose) picked.push(c);
        if (picked.length >= 6) break;
    }

    if (picked.length === 0) return neutralPalette(light);
    const total = picked.reduce((acc, p) => acc + p.score, 0);
    return picked.map((p) => ({ h: p.h, s: p.s, l: p.l, w: p.score / total }));
}

function buildAuroraColors(pal, isLight) {
    const p0 = pal[0] ?? { h: 220, s: 0.4, l: 0.45, w: 1 };
    const chromatic = p0.s >= 0.02;
    const p1 = pal[1] ?? {
        h: chromatic ? (p0.h + 28) % 360 : p0.h,
        s: chromatic ? Math.min(0.95, p0.s * 1.08) : 0,
        l: p0.l,
        w: 0.3,
    };
    const p2 = pal[2] ?? {
        h: chromatic ? (p0.h + 58) % 360 : p0.h,
        s: chromatic ? Math.min(0.92, Math.max(0.42, p0.s * 0.95)) : 0,
        l: p0.l,
        w: 0.2,
    };
    const p3 = pal[3] ?? {
        h: chromatic ? (p0.h - 34 + 360) % 360 : p0.h,
        s: chromatic ? Math.min(0.96, p0.s * 1.1) : 0,
        l: p0.l,
        w: 0.15,
    };

    const sat = (s, boost) =>
        chromatic ? Math.max(0.38, Math.min(0.96, s * boost)) : 0;

    if (isLight) {
        return [
            hslToRgb01(p0.h, sat(p0.s, 0.9), Math.min(0.62, Math.max(0.46, p0.l + 0.06))),
            hslToRgb01(p1.h, sat(p1.s, 1.05), Math.min(0.66, Math.max(0.48, p1.l + 0.08))),
            hslToRgb01(p2.h, sat(p2.s, 1.0), Math.min(0.68, Math.max(0.5, p2.l + 0.1))),
            hslToRgb01(p3.h, sat(p3.s, 1.1), Math.min(0.76, Math.max(0.58, p3.l + 0.16))),
        ];
    }
    return [
        hslToRgb01(p0.h, sat(p0.s, 1.05), Math.min(0.34, Math.max(0.2, p0.l * 0.58))),
        hslToRgb01(p1.h, sat(p1.s, 1.12), Math.min(0.56, Math.max(0.38, p1.l * 1.02))),
        hslToRgb01(p2.h, sat(p2.s, 1.08), Math.min(0.58, Math.max(0.4, p2.l * 1.06))),
        hslToRgb01(p3.h, sat(p3.s, 1.14), Math.min(0.72, Math.max(0.54, p3.l * 1.28))),
    ];
}

// A colorful print with three substantial pigments is not a dark violet
// sleeve with a few warm highlights. Keep its inks separate so they do not
// average to slate. Everything else keeps the existing palette treatment.
function inkPrintRoles(pal) {
    function strongest(low, high) {
        return pal.reduce((best,c) => c.h>=low && c.h<high && c.s>=.68
            && c.w>=.115 && (!best || c.w>best.w) ? c : best, null);
    }
    const cyan=strongest(172,218), pink=strongest(273,340), amber=strongest(32,79);
    if (!cyan || !pink || !amber || cyan.w+pink.w+amber.w<.54) return null;
    return [cyan,pink,amber];
}

function inkAtmosphere(pal,light) {
    const print = inkPrintRoles(pal);
    if (print) {
        const [cyan,pink,amber] = print;
        // Cyan shadows, magenta ridges, briefly lit warm details.
        // Respect the existing renderer's contrast ceiling under lyrics.
        return [hslToRgb01(cyan.h, .83, light ? .40 : .34),
                hslToRgb01(pink.h, .81, light ? .51 : .43),
                hslToRgb01(amber.h, .76, light ? .53 : .44),
                hslToRgb01(pink.h, .86, light ? .57 : .51)];
    }
    // Yellow/red highlights in a dark sleeve should not colour its whole body.
    const chosen=pal.filter(c=>c.s>.17);
    const warm=c=>c.h<83 || c.h>345;
    const violet=chosen.filter(c=>c.h>=228&&c.h<=325)
                       .sort((a,b)=>(a.l+.18*(1-a.w))-(b.l+.18*(1-b.w)))[0];
    const clash=violet && chosen.some(c=>c.h>=36&&c.h<83) && chosen.some(c=>c.h<28||c.h>345);
    if (!clash && !(violet && chosen[0] && warm(chosen[0]))) {
        // The wallpaper tints its treble colour for the wet rim. A fourth
        // unrelated swatch would disconnect the highlights from the artwork.
        const colors = buildAuroraColors(pal,light);
        const base = pal[0], edge = pal[Math.min(2, pal.length - 1)];
        colors[0] = hslToRgb01(base.h, base.s, base.l);
        colors[3] = edge.s < .06 ? hslToRgb01(edge.h, edge.s, edge.l)
            : hslToRgb01(edge.h + 24, Math.min(.92, Math.max(.42, edge.s * 1.18)),
                         Math.min(.64, Math.max(.36, edge.l * 1.14)));
        return colors;
    }
    const h=Math.max(250,Math.min(303,violet.h));
    const body=[[h,.37,.285],[h+12,.49,.43],[h-19,.34,.46],[h+25,.43,.52]];
    return body.map((c,i)=> {
        const rgb=hslToRgb01(c[0],c[1],c[2]);
        if (i!==3) return rgb;
        const accent=hslToRgb01(23,.46,.54);
        return rgb.map((v,k)=>.83*v+.17*accent[k]);
    });
}

// Six analytic lenses give Lava its bulbs and ink its changing silhouette.
// In Rorschach x is the distance to the fold; each lens is stamped twice.
// Original analytic reinterpretations I–X, not artwork copies. Reference:
// Smithsonian NMAH 694556; Commons File:Rorschach inkblots.jpg (1921).
// Six roles persist between poses: bridge, mid body, lower body, roots,
// crest, and side islands. Pose data can be rendered without the shader.
const inkPoses = [
    [[0.019,0.49,0.06,0.22],[0.16,0.42,0.11,0.16],[0.115,0.57,0.1,0.13],[0.032,0.71,0.043,0.08],[0.25,0.32,0.07,0.08],[0.16,0.62,0.053,0.07]],
    [[0.09,0.64,0.055,0.1],[0.208,0.47,0.108,0.17],[0.16,0.66,0.077,0.08],[0.065,0.76,0.06,0.066],[0.204,0.296,0.063,0.085],[0.26,0.37,0.052,0.065]],
    [[0.02,0.57,0.053,0.057],[0.117,0.51,0.056,0.125],[0.19,0.6,0.084,0.067],[0.129,0.72,0.059,0.069],[0.191,0.302,0.047,0.07],[0.238,0.408,0.065,0.078]],
    [[0.018,0.515,0.103,0.24],[0.12,0.374,0.108,0.115],[0.144,0.608,0.097,0.168],[0.223,0.786,0.103,0.072],[0.048,0.238,0.051,0.082],[0.17,0.406,0.067,0.115]],
    [[0.012,0.51,0.062,0.178],[0.168,0.513,0.14,0.097],[0.318,0.513,0.104,0.063],[0.091,0.682,0.046,0.056],[0.049,0.335,0.045,0.104],[0.384,0.468,0.05,0.051]],
    [[0.011,0.55,0.115,0.276],[0.093,0.522,0.085,0.173],[0.145,0.715,0.096,0.133],[0.05,0.799,0.062,0.066],[0.017,0.229,0.025,0.121],[0.137,0.373,0.038,0.076]],
    [[0.023,0.735,0.082,0.066],[0.116,0.569,0.093,0.073],[0.185,0.449,0.101,0.067],[0.12,0.697,0.074,0.055],[0.15,0.327,0.082,0.064],[0.232,0.382,0.04,0.049]],
    [[0.026,0.448,0.053,0.192],[0.108,0.475,0.067,0.088],[0.284,0.503,0.09,0.089],[0.071,0.696,0.089,0.062],[0.065,0.297,0.051,0.076],[0.214,0.555,0.077,0.056]],
    [[0.02,0.648,0.082,0.16],[0.105,0.448,0.092,0.118],[0.105,0.58,0.074,0.103],[0.079,0.754,0.102,0.074],[0.154,0.269,0.069,0.076],[0.211,0.372,0.072,0.068]],
    [[0.023,0.401,0.043,0.112],[0.149,0.254,0.055,0.081],[0.264,0.516,0.062,0.101],[0.06,0.733,0.045,0.064],[0.077,0.266,0.032,0.06],[0.148,0.625,0.054,0.056]]
];
const inkSlits = [
    [.099,.404,.035,.046], [.018,.495,.038,.127], [.031,.383,.037,.095],
    [.091,.464,.020,.043], [.053,.483,.009,.028], [.069,.35,.016,.033],
    [.035,.48,.043,.139], [.114,.591,.021,.050], [.049,.308,.030,.056], [.020,.625,.025,.064]
];
const inkAffinities = [[.28,.36],[.46,.32],[.61,.58],[.15,.71],[.92,.24],
                       [.06,.21],[.43,.78],[.69,.65],[.36,.90],[.91,.95]];

function createInkCycle() {
    const cue = { from: 0, to: 0, progress: 1 };
    let heard, elapsed, evidence, profile, home, learned, attack;
    const weights = [.25,.20,.15,.15,.12,.08,.05];
    function gap(a,b) {
        let d=0;
        for (let i=0;i<weights.length;++i) d += weights[i]*Math.abs(a[i]-b[i]);
        return d;
    }
    function reset() {
        cue.from=cue.to=0; cue.progress=1;
        elapsed=evidence=attack=0; heard=1; profile=home=null;
        learned=Array(10).fill(null);
    }
    function step(dt, s) {
        if (s.energy < .035) { evidence=Math.max(0,evidence-dt*.84); return; }
        elapsed+=dt;
        attack=follow(attack,unit(s.pulse),dt,.29,1.17);
        const obs=[unit(s.width),unit(s.tone),unit(s.phrase),unit(s.lift),
                   unit(s.air),unit(s.energy),attack];
        if (!profile) profile=obs.slice();
        for (let i=0;i<weights.length;++i) profile[i]=follow(profile[i],obs[i],dt,.64,.86);
        if (!home) home=profile.slice();
        if (cue.progress<1) {
            cue.progress=unit(cue.progress+dt*(.68+.23*s.energy));
            return;
        }
        const d=gap(profile,home);
        // Stable texture does not spend a clock. Small drifts move the reference.
        if (elapsed<2.05 || d<.098) {
            if (d<.115 || elapsed<1.32)
                for (let i=0;i<weights.length;++i) home[i]=follow(home[i],profile[i],dt,.73,.73);
            evidence=Math.max(0,evidence-dt*1.65);
            return;
        }
        const entry=.146+Math.max(0,.39-s.energy)*.065;
        if (d>=entry) evidence+=dt;
        else if (d<.121) evidence=Math.max(0,evidence-dt*1.25);
        if (evidence<1.16) return;
        // A returned texture can return to its remembered ink; new forms
        // explore unseen families with similar geometry before reusing them.
        learned[cue.to]=home.slice();
        let best=-1, similar=.100;
        for (let i=0;i<learned.length;++i) {
            if (i===cue.to || !learned[i]) continue;
            const delta=gap(profile,learned[i]);
            if (delta<similar) { similar=delta; best=i; }
        }
        if (best<0) {
            if (heard===1023) heard=1<<cue.to;
            const x=unit(.86*profile[0]+.48*profile[4]);
            const y=unit(.64*profile[2]+.62*profile[4]+.37*profile[1]-.25*profile[3]);
            let bestFit=-Infinity;
            for (let i=0;i<inkPoses.length;++i) {
                if (heard & (1<<i)) continue;
                const f=inkAffinities[i], prev=inkAffinities[cue.to];
                const jump=Math.abs(f[0]-prev[0])+Math.abs(f[1]-prev[1]);
                const fit=.25*jump-Math.abs(f[0]-x)-Math.abs(f[1]-y);
                if (fit>bestFit) {bestFit=fit;best=i;}
            }
        }
        cue.from=cue.to; cue.to=best; cue.progress=0; heard|=1<<best;
        home=profile.slice(); elapsed=evidence=0;
    }
    reset();
    return { cue, step, reset };
}
// Expressive aperture is separate from shape memory and ignores sustained
// sub-bass loudness. Compare the running non-bass ensemble to its own floor.
function createInkDynamics() {
    const motion = { breadth:0, weight:0, phase:0, grain:0 };
    let floor=0, airFloor=0, fast=0, heard=0;
    function reset() { Object.assign(motion,{breadth:0,weight:0,phase:0,grain:0}); floor=airFloor=fast=heard=0; }
    function step(dt,p,s,speed=1) {
        const mid=unit(p.mid), treble=unit(p.high), side=unit(p.sideLevel);
        const transient=unit(p.transient);
        // The texture detector's quiet threshold is not silence. Keep
        // the contour flowing on audible passages without triggering a pose.
        if (audible(p))
            motion.phase+=dt*speed*(.75+.65*unit(p.low)+.45*mid+1.4*unit(s.pulse));
        if (mid+treble+side<.009 && unit(p.low)<.009) {
            motion.breadth=follow(motion.breadth,0,dt,.3,.95);
            return;
        }
        // Stronger arrangement contribution from active stereo separation,
        // not M/S share alone (quiet antiphase noise can't create a climax).
        const ensemble=.49*mid+.22*treble+.38*side+.027*transient*Math.min(1,(mid+treble)*4);
        if (floor===0 && ensemble>.004) floor=ensemble;
        heard+=dt;
        fast=follow(fast,ensemble,dt,.38,.70);
        const relative=(fast+0.018)/(floor+0.018);
        const support=unit((mid+side+treble-.024)*8);
        const opening=unit((relative-1.045)*3.7)*support*unit((heard-1.1)/1.6);
        floor=follow(floor,fast,dt,heard<2.6?.65:12.0,6.5);
        motion.breadth=follow(motion.breadth,opening,dt,.68,1.50);
        motion.weight=follow(motion.weight,Math.sqrt(unit(p.low)),dt,1.4,2.6);
        airFloor=follow(airFloor,treble,dt,1.30,.75);
        const air=unit((treble-airFloor)*7.5+.27*s.air);
        motion.grain=follow(motion.grain,air*support,dt,.075,.40);
    }
    return { motion, step, reset };
}

// Short, seeded gestures ride on top of the shape director. They never write
// a palette or pick a new pose, and a held packet cannot keep triggering them.
function createInkAccents(random) {
    const accent = { kind: -1, amount: 0, direction: 1 };
    const smooth = x => x*x*(3-2*x);
    let age, span, strength, cooldown, lastTransient;
    function reset() {
        accent.kind = -1; accent.amount = 0; accent.direction = 1;
        age = span = strength = lastTransient = 0;
        cooldown = .65;
    }
    function step(dt, packet, score, onset) {
        age += dt;
        cooldown = Math.max(0, cooldown - dt);
        const transient = unit(packet.transient);
        const spectralEdge = transient > .39 && transient - lastTransient > .11
            && Math.max(unit(packet.mid),unit(packet.high)) > .032;
        lastTransient = transient;
        if (cooldown === 0 && score.energy > .085 && (onset > .34 || spectralEdge)) {
            accent.kind = accent.kind < 0 ? Math.min(2,Math.floor(random()*3))
                : (accent.kind + 1 + Math.min(1,Math.floor(random()*2))) % 3;
            accent.direction = random() < .5 ? -1 : 1;
            span = .80 + .48*random();
            strength = .78 + .22*unit(Math.max(onset,transient));
            cooldown = 3.2 + 3.2*random();
            age = 0;
        }
        const attack = smooth(unit(age/.15));
        const release = smooth(unit((age-.15)/Math.max(.1,span-.15)));
        accent.amount = strength * attack * (1-release);
    }
    reset();
    return { accent, step, reset };
}

function applyInkAccent(lens, accent, rank) {
    const a = accent.amount * accent.direction;
    if (a === 0) return;
    const y = lens[1] - .5;
    if (accent.kind === 0) {
        // Split a crest and its roots in opposing directions around the fold.
        lens[0] *= 1 + a*.88*y;
        lens[1] += a*(lens[0]-.15)*.46;
        lens[2] *= 1 + a*.24*y;
    } else if (accent.kind === 1) {
        // An elastic opening or inward pinch; never a luminance impulse.
        const wing = .55 + .45*Math.min(1,lens[0]*4);
        lens[0] *= 1 + a*.39*wing;
        lens[1] = .5+y*(1-a*.27);
        lens[2] *= 1 + a*.19*wing;
        lens[3] *= 1 - a*.14;
    } else {
        // Let alternating lobes swell while their neighbours recede.
        const ripple = Math.sin(rank*1.65 + y*4.1)*a;
        lens[0] *= 1 + .27*ripple;
        lens[1] += .052*ripple;
        lens[2] *= 1 + .33*ripple;
        lens[3] *= 1 - .23*ripple;
    }
}

function inkFamilyCount() { return inkPoses.length; }

function arrangeLenses(f) {
    const a = f.lenses, s = f.rorschach ? f.score : f.lavaMotion;
    const t = s.phase;
    if (f.rorschach) {
        const cue = f.inkCue;
        const p = cue.progress;
        const easing = p * p * (3 - 2 * p);
        const from = inkPoses[cue.from], to = inkPoses[cue.to];
        const aHole = inkSlits[cue.from], bHole = inkSlits[cue.to];
        f.inkSlit = aHole.map((x,k) => x + (bHole[k]-x) * easing);
        for (let i = 0; i < 6; ++i) {
            const lens = a[i] = new Array(4);
            for (let k = 0; k < 4; ++k)
                lens[k] = from[i][k] + (to[i][k] - from[i][k]) * easing;
        }
        // Spine and brows (mid envelope), jaw and roots (heat and kick),
        // crown (treble), outer filaments (stereo width). Pan only lights a side.
        a[0][3] += .084 * s.phrase;
        a[1][1] -= .047 * s.phrase;
        const m=f.inkMotion;
        a[2][1] += .044 * m.weight;
        a[2][3] += .024 * m.weight;
        a[3][2] += .065 * s.pulse;
        a[4][1] -= .147 * s.air;
        a[4][3] += .083 * s.air;
        a[5][0] += .054 * s.width;
        a[5][2] += .062 * s.width;
        // Room opens across the whole print as orchestration opens, even
        // when the bass is unchanged. Negative space opens along with it.
        // Breathe around the existing fold even when the musical texture
        // holds one pose. This changes geometry only, not the ink palette.
        const breathX = .088 * Math.sin(m.phase * .88);
        const breathY = .057 * Math.sin(m.phase * .71);
        for(let i=0;i<6;++i) {
            a[i][0] *= 1 + .22*m.breadth + breathX;
            a[i][1] = .5+(a[i][1]-.5)*(1+.135*m.breadth+breathY);
            a[i][2] *= 1+.28*m.breadth;
            a[i][3] *= 1+.19*m.breadth;
            applyInkAccent(a[i], f.inkAccent, i);
        }
        f.inkSlit[0] *= 1 + .22*m.breadth + breathX;
        f.inkSlit[1] = .5+(f.inkSlit[1]-.5)*(1+.135*m.breadth+breathY);
        f.inkSlit[2] *= 1+.15*m.breadth;
        f.inkSlit[3] *= 1+.10*m.breadth;
        applyInkAccent(f.inkSlit, f.inkAccent, -1);
    } else {
        // Phased closed paths, all starting in a reservoir. The same bulbs
        // ascend, cool, and return. The implicit field welds nearby edges.
        const lean = s.pan * .103;
        a[0] = [.50 + .11 * Math.sin(t * .6), 1.12 - .091 * s.lift, .59, .20 + .046 * s.pulse];
        for (let i = 1; i < 5; ++i) {
            const p = t * (.91 - i * .105) + (i-1)*1.54;
            const warm = .5 - .5*Math.cos(p);
            const centre = [.18,.38,.63,.83][i-1];
            a[i] = [centre + .105*Math.sin(p) + (i === 1 ? lean : lean * .43),
                    1.04 - warm * (.90 + .23 * s.lift),
                    .069 + .043 * warm + .024 * s.lift,
                    .11 + .073 * warm + .043 * s.lift];
        }
        a[5] = [.59 + .23 * Math.sin(t * .39) + lean, -.14 + .11 * s.air, .46, .175 + .038 * s.air];
    }
}

// Randomness is injectable so a trace from the old renderer can be replayed.
function createScene(palette, randomSource) {
    const random = randomSource || Math.random;
    const orbs = [];
    const conductor = createConductor();
    const score = conductor.score;
    const inkCycle = createInkCycle();
    const inkDynamics = createInkDynamics();
    const inkAccents = createInkAccents(random);
    // Keep convection separate from the shared audio score: quiet music
    // still moves, and a pause or a new track does not teleport the bulbs.
    const lavaMotion = createScore(); lavaMotion.phase = .82;
    const frame = { orbs, score, lenses: [], settled: true, inkCue: inkCycle.cue, inkMotion: inkDynamics.motion, inkAccent: inkAccents.accent, lavaMotion };
    let phraseOrb = null;
    let reflectionOrb = null;
    let lastGlintHigh = 0, glintCooldown = 0;
    let auroraCur = buildAuroraColors(palette, false);
    let auroraTarget = auroraCur;
    let inkPrint = inkPrintRoles(palette);
    let paletteVersion = 0;
    let seenPaletteVersion = 0;
    let lastReducedPaletteVersion = -1;
    let full = false;
    let isPlaying = false;
    let isLight = false;
    let userSubtle = false;
    let style = "bokeh";
    let fluidInk = false;
    let frameInterval = 0;
    let lastTs = 0;
    const bandCeiling = [0.1, 0.09, 0.06];
    const bandFloors = [0.08, 0.07, 0.05];
    const bandContrast = [1.35, 1.25, 1.4];
    const bandRelease = [0.1, 0.13, 0.065];
    const liveNorm = [0, 0, 0];
    const fastBase = [0, 0, 0];
    const cooldown = [0, 0, 0];
    let kickEnv = 0;
    let bassDuckEnv = 0;
    let ambientGain = 1;
    // Director de orquesta: habituación en graves, base tonal adaptativa, microcortes y ecos laterales.
    let lowFloor = 0;
    let toneBase = 0.45;
    let smoothTone = 0.5;
    let prevTone = 0.5;
    let brightSustain = 0;
    let lowSustain = 0;
    let recentEnergy = 0;
    let cutGate = 1;
    let reentryBoost = 0;
    let trailTimer = 0;
    let bassBeds = [];
    let echoOrbs = [];

    function pickSynestheticColor(pal, band, toneShift) {
        let base;
        if (style === "rorschach" && inkPrint) {
            // Do not spread the three hues together on each event; let their
            // opacity and the shape do the variation instead.
            base = inkPrint[band];
            toneShift *= .25;
        } else if (band === 0) {
            base = pal[0];
        } else if (band === 1) {
            base = pal[Math.min(1, pal.length - 1)];
            if (!fluidInk && pal.length > 2 && random() < 0.45) {
                base = pal[1 + Math.floor(random() * (pal.length - 1))];
            }
        } else {
            base = pal[Math.min(2, pal.length - 1)];
            if (!fluidInk && pal.length > 3 && random() < 0.55) {
                base = pal[2 + Math.floor(random() * (pal.length - 2))];
            }
        }

        // 100% tonal variation calibrated to user preference: keeps cover harmony while coloring each event.
        const chromatic = base.s >= 0.02;
        const hueSpread = band === 0 ? 16 : band === 1 ? 29 : 42;
        const h = chromatic ? base.h + toneShift * hueSpread : base.h;
        const s = chromatic ? Math.max(0.35, Math.min(0.96, base.s * 1.06)) : 0;
        const l = Math.max(0.34, Math.min(0.66, base.l * (band === 0 ? 1.04 : band === 2 ? 1.14 : 1.0)));
        return hslToRgb01(h, s, l);
    }

    function seedAmbientOrbs() {
        const targetAmbient = 3;
        const existing = orbs.filter((o) => o.kind === 'ambient').length;
        for (let i = existing; i < targetAmbient; i++) {
            const band = (i % 3);
            const x = 0.16 + i * 0.32 + (random() - 0.5) * 0.12;
            const y = 0.24 + (i % 2) * 0.46 + (random() - 0.5) * 0.12;
            orbs.push({
                x,
                y,
                targetX: x,
                targetY: y,
                vx: (random() - 0.5) * 0.016,
                vy: (random() - 0.5) * 0.012,
                rStart: fluidInk ? .24 : full ? 0.28 : 0.34,
                rEnd: fluidInk ? .36 : full ? 0.42 : 0.48,
                radius: fluidInk ? .28 : full ? 0.32 : 0.4,
                softness: 1.7,
                color: pickSynestheticColor(palette, band, (random() - 0.5) * 0.5),
                peakAlpha: full ? 0.4 : 0.34,
                alpha: full ? 0.36 : 0.3,
                band,
                kind: 'ambient',
                age: random() * 3,
                life: 7.5 + random() * 3.0,
                silentTime: 0,
                seed: random(),
                focusZ: 0.15,
            });
        }
    }

    function setPalette(next) {
        // Re-entering an unchanged surface must not reshuffle its colors.
        if (palette.length === next.length && palette.every((color, i) =>
            color.h === next[i].h && color.s === next[i].s &&
            color.l === next[i].l && color.w === next[i].w)) return;
        palette = next;
        inkPrint = inkPrintRoles(palette);
        paletteVersion++;
    }

    function tintOrbs() {
        for (const orb of orbs) {
            orb.color = pickSynestheticColor(palette, orb.band, (random() - 0.5) * 0.6);
        }
    }

    function clearExpression() {
        conductor.reset();
        phraseOrb = reflectionOrb = null;
        lastGlintHigh = glintCooldown = 0;
        bassBeds = [];
        echoOrbs = [];
        lowFloor = 0;
        toneBase = 0.45;
        smoothTone = 0.5;
        prevTone = 0.5;
        brightSustain = 0;
        lowSustain = 0;
        recentEnergy = 0;
        cutGate = 1;
        reentryBoost = 0;
        trailTimer = 0;
    }

    function resetEntry() {
        // A new track starts with its own headroom and no lingering accents.
        orbs.length = 0;
        clearExpression();
        inkDynamics.reset();
        inkAccents.reset();
        bandCeiling[0] = 0.1;
        bandCeiling[1] = 0.09;
        bandCeiling[2] = 0.06;
        lastReducedPaletteVersion = -1;
    }

    function begin(now, mode) {
        isLight = mode.light;
        userSubtle = mode.subtle;
        isPlaying = mode.playing;
        full = mode.immersive && !userSubtle;
        const nextStyle = mode.rorschach ? "rorschach" : mode.lava ? "aurora" : "bokeh";
        const nextFluidInk = nextStyle === "rorschach" && !!mode.useGpu;
        if (style !== nextStyle || fluidInk !== nextFluidInk) {
            resetEntry(); inkCycle.reset();
        }
        fluidInk = nextFluidInk;
        style = nextStyle;
        auroraTarget = style === "rorschach" ? inkAtmosphere(palette,isLight) : buildAuroraColors(palette,isLight);
        // A settled scene has no next tick to consume an updated palette.
        if (seenPaletteVersion !== paletteVersion && !mode.reduced) tintOrbs();
        if (orbs.length === 0 || !isPlaying || !full) seedAmbientOrbs();
        seenPaletteVersion = paletteVersion;
        liveNorm.fill(0);
        fastBase.fill(0);
        cooldown.fill(0);
        kickEnv = bassDuckEnv = 0;
        if (!isPlaying) { reflectionOrb = null; lastGlintHigh = glintCooldown = 0; }
        ambientGain = isPlaying && fluidInk ? .24 : isPlaying && full ? 0 : 1;
        // The QML timer already budgets Lava to 22/33 ms. Keep the shell gate
        // under the 33 ms tick so every tick advances (~30 fps), not every other.
        const scoreInterval = mode.immersive && isPlaying ? 1000 / 60 - 1.5 : 1000 / 30 - 1.5;
        frameInterval = style === "aurora" && !mode.immersive ? 24 : scoreInterval;
        lastTs = now - scoreInterval;
        frame.settled = false;
    }

    function drawScene(bassDuck, timeSec, ambient, kick, low, mid, high, pan, vibrance, separation) {
        const subtleScale = userSubtle ? 0.65 : 1;
        const vibOpacity = 0.72 + vibrance * 0.28;
        frame.light = isLight;
        frame.full = full;
        frame.lava = style === "aurora";
        frame.rorschach = style === "rorschach";
        frame.bassDuck = bassDuck;
        frame.time = timeSec;
        frame.ambientGain = ambient;
        frame.kick = kick;
        frame.low = low;
        frame.mid = mid;
        frame.high = high;
        frame.pan = pan;
        frame.vibrance = vibrance;
        frame.separation = separation;
        frame.opacityScale = Math.min(1.15, (isLight ? (full ? 0.44 : 0.26) : full ? 1 : 0.88) * subtleScale * vibOpacity);
        frame.ceiling = Math.min(0.96, (full ? 0.92 : 0.76) * (0.88 + vibrance * 0.12));
        frame.auroraOpacity = Math.min(1, (isLight ? (full ? 0.5 : 0.28) : full ? 0.96 : 0.72) * subtleScale * vibOpacity);
        if (!isLight && palette[0].s === 0) frame.auroraOpacity *= .48;
        frame.auroraCur = auroraCur;
        if (frame.lava || frame.rorschach) arrangeLenses(frame);
        frame.organic = .42 + .5 * score.phrase;
        frame.timbre = .2 + .66 * score.air;
        frame.power = 1.05;
        frame.optBlur = full ? 1.9 : 1.45;
        // One broad tint under the orbs so the surface reads colored even between hits.
        const base = palette[Math.min(1, palette.length - 1)];
        frame.base = hslToRgb01(base.h, base.s < .02 ? 0 : Math.max(0.26, base.s * 0.9), Math.min(0.58, base.l));
    }

    function still(tuning) {
        // Keep the ambient composition, not transients from the frozen frame.
        for (let i = orbs.length - 1; i >= 0; --i)
            if (orbs[i].kind !== "ambient") orbs.splice(i, 1);
        clearExpression();
        seedAmbientOrbs();
        if (lastReducedPaletteVersion !== paletteVersion) {
            lastReducedPaletteVersion = paletteVersion;
            for (const orb of orbs) orb.color = pickSynestheticColor(palette, orb.band, 0);
        }
        auroraCur = style === "rorschach" ? inkAtmosphere(palette,isLight) : buildAuroraColors(palette,isLight);
        drawScene(0, 0, isPlaying ? 0.85 : (full ? .82 : .78), 0, 0, 0, 0, 0, tuning.vibrance, tuning.separation);
        frame.settled = true;
    }

    const pickPos = (pan, band, yBias) => {
        let bestX = 0.5;
        let bestY = yBias;
        let bestScore = -1;
        const pull = Math.abs(pan) > 0.06 ? Math.min(1, Math.abs(pan) * 1.45) : 0;

        for (let i = 0; i < 6; i++) {
            let cx = 0.1 + random() * 0.8;
            let cy = 0.12 + random() * 0.76;
            if (band === 0) {
                cx = 0.24 + random() * 0.52;
                cy = 0.22 + random() * 0.54;
            } else {
                if (pull > 0.02) {
                    const side = pan < 0 ? 0.08 + random() * 0.34 : 0.58 + random() * 0.34;
                    cx = cx * (1 - pull) + side * pull;
                }
                cy = cy * 0.55 + (0.16 + yBias * 0.68) * 0.45;
            }
            let minD = Infinity;
            for (const o of orbs) {
                if (o.kind === 'ambient') continue;
                const dx = cx - o.x;
                const dy = cy - o.y;
                const d = dx * dx + dy * dy;
                if (d < minD) minD = d;
            }
            const score = minD * (0.7 + random() * 0.6);
            if (score > bestScore) {
                bestScore = score;
                bestX = cx;
                bestY = cy;
            }
        }
        return { x: bestX, y: bestY };
    };

    const pushOrb = (orb) => {
        orbs.push(orb);
        if (orbs.length > MAX_ORBS) {
            let dropIdx = -1;
            let worst = -1;
            for (let i = 0; i < orbs.length; i++) {
                const k = orbs[i].kind;
                if (k === 'sustained' || k === 'ambient' || k === 'bassBed' || k === 'echo') continue;
                const p = orbs[i].age / orbs[i].life;
                if (p > worst) {
                    worst = p;
                    dropIdx = i;
                }
            }
            if (dropIdx >= 0) orbs.splice(dropIdx, 1);
        }
    };

    // Wallpaper bursts expand gradually. High notes illuminate existing ink.
    function spawnInk(band, strength, pan, tone) {
        const bass = band === 0, high = band === 2;
        const pos = pickPos(pan * (bass ? .25 : high ? 1.1 : 1), band, tone);
        const radius = high ? .045 + strength * .055 : .08 + strength * .08;
        const rStart = bass ? .08 : radius * (high ? .72 : .75);
        const rEnd = bass ? .26 + strength * .20 : radius * (high ? 1.22 : 1.25);
        const peakAlpha = bass ? .52 + strength * .48 : high ? .42 + strength * .44 : .34 + strength * .42;
        const life = bass ? 1.1 + strength * .45 : high ? .58 + random() * .28 : .85 + random() * .4;
        const shift = bass ? (random() - .5) * 1.1 : (tone - .5) * 1.2;
        pushOrb({
            x: pos.x, y: pos.y, vx: (random() - .5) * .02, vy: (random() - .5) * .018,
            kind: bass ? "kick" : "spark", band, age: 0, life, rStart, rEnd, radius: rStart,
            color: pickSynestheticColor(palette, band, shift), peakAlpha, alpha: 0,
        });
    }

    const spawnKick = (strength, pan) => {
        // En modo inmersivo, el bombo revienta desde los bordes hacia adentro para no tapar la voz central.
        let pos;
        let vx = (random() - 0.5) * 0.015;
        let vy = (random() - 0.5) * 0.015;
        if (full) {
            const edge = pan < -.18 ? 0 : pan > .18 ? 1 : Math.floor(random() * 3);
            if (edge === 0)      { pos = { x: 0.06 + random() * 0.14, y: 0.14 + random() * 0.26 }; vx = 0.028; vy = 0; }
            else if (edge === 1) { pos = { x: 0.80 + random() * 0.14, y: 0.14 + random() * 0.26 }; vx = -0.028; vy = 0; }
            else                 { pos = { x: 0.18 + random() * 0.64, y: 0.06 + random() * 0.10 }; vx = 0; vy = 0.022; }
        } else {
            pos = pickPos(pan * 0.25, 0, 0.44);
        }
        const toneShift = (random() - 0.5) * 1.4;
        const peak = (full ? 0.65 : 0.36) + strength * (full ? 0.72 : 0.34);
        pushOrb({
            x: pos.x,
            y: pos.y,
            targetX: pos.x,
            targetY: pos.y,
            vx,
            vy,
            rStart: 0.06,
            rEnd: (full ? 0.24 : 0.18) + strength * (full ? 0.22 : 0.14),
            radius: 0.06,
            softness: 1.8,
            color: pickSynestheticColor(palette, 0, toneShift),
            peakAlpha: peak,
            alpha: peak * 0.82,
            band: 0,
            kind: 'kick',
            age: 0,
            life: 0.68 + strength * 0.36,
            silentTime: 0,
            seed: random(),
            focusZ: 0.6,
        });
    };

    const spawnSpark = (band, strength, pan, yBias) => {
        const pos = pickPos(band === 2 ? pan * 1.15 : pan, band, yBias);
        if (band === 2) pos.y = .57 + pos.y * .41;
        const toneShift = (yBias - 0.5) * 1.6 + (random() - 0.5) * 0.8;
        const r = band === 2 ? 0.032 + strength * 0.044 : 0.062 + strength * 0.070;
        const peak = ((band === 2 ? 0.56 : 0.38) + strength * 0.56) * (full ? 1.0 : 0.58);
        pushOrb({
            x: pos.x,
            y: pos.y,
            targetX: pos.x,
            targetY: pos.y,
            vx: (random() - 0.5) * (band === 2 ? 0.038 : 0.022),
            vy: (random() - 0.5) * (band === 2 ? 0.038 : 0.02),
            rStart: r * 0.78,
            rEnd: r * 1.18,
            radius: r * 0.78,
            softness: band === 2 ? 2.8 : 2.25,
            color: pickSynestheticColor(palette, band, toneShift),
            peakAlpha: peak,
            // Ataque instantáneo en agudos (0 ms lag en aplausos/hi-hats)
            alpha: band === 2 ? peak : peak * 0.65,
            band,
            kind: 'spark',
            age: 0,
            life: band === 2 ? 0.18 + random() * 0.12 : 0.44 + random() * 0.24,
            silentTime: 0,
            seed: random(),
            focusZ: band === 2 ? 0.85 : 0.72,
        });
    };

    const spawnTrail = (src) => {
        if (!src || src.alpha < 0.18 || cutGate < 0.4) return;
        pushOrb({
            x: src.x,
            y: src.y,
            targetX: src.x,
            targetY: src.y,
            vx: 0,
            vy: 0.008,
            rStart: src.radius * 0.84,
            rEnd: src.radius * 0.46,
            radius: src.radius * 0.84,
            softness: src.softness * 0.9,
            color: [src.color[0], src.color[1], src.color[2]],
            peakAlpha: Math.min(0.42, src.alpha * 0.28),
            alpha: Math.min(0.42, src.alpha * 0.26),
            band: 3,
            kind: 'trail',
            age: 0,
            life: 0.46,
            silentTime: 0,
            seed: (src.seed || 0.37) + random() * 0.1,
            focusZ: 0.25,
        });
    };

    function updateBands(dt, packet, rawKick) {
        const rawBands = [unit(packet.low), unit(packet.mid), unit(packet.high)];

        // Instant attack on kickImpulse (zero smoothing lag), snappy 110ms release.
        if (rawKick > kickEnv) {
            kickEnv = rawKick;
        } else {
            kickEnv *= Math.exp(-dt / 0.11);
        }

        for (let b = 0; b < 3; b++) {
            if (isPlaying) {
                // Slow ceiling decay (12s) + moderate attack (220ms) preserves dynamic headroom across drops.
                bandCeiling[b] = Math.max(bandFloors[b], bandCeiling[b] * Math.exp(-dt / 12.0));
                if (rawBands[b] > bandCeiling[b]) {
                    bandCeiling[b] += (rawBands[b] - bandCeiling[b]) * (1 - Math.exp(-dt / 0.22));
                }
                const linear = Math.min(1, rawBands[b] / bandCeiling[b]);
                const target = Math.pow(linear, bandContrast[b]);
                const tau = target > liveNorm[b] ? 0.008 : bandRelease[b];
                liveNorm[b] += (target - liveNorm[b]) * (1 - Math.exp(-dt / tau));
                fastBase[b] += (liveNorm[b] - fastBase[b]) * (1 - Math.exp(-dt / (b === 0 ? 0.11 : 0.14)));
            } else {
                liveNorm[b] *= Math.exp(-dt * 6.0);
                fastBase[b] *= Math.exp(-dt * 5.0);
            }
            cooldown[b] = Math.max(0, cooldown[b] - dt);
        }
    }

    function updatePhrase(dt, tonalBias, pan, flowSpeed, separation, vibrance, packet) {
        // A moving centroid baseline expands small changes in colour without
        // claiming to identify singers or estimate fundamental frequency.
        const hasCentroid = unit(packet.centroid) > 0;
        const rawTone = hasCentroid ? score.tone : tonalBias;
        toneBase += (rawTone - toneBase) * (1 - Math.exp(-dt / 3.5));
        const relTone = Math.min(0.92, Math.max(0.08, 0.5 + (rawTone - toneBase) * (hasCentroid ? 3.6 : 1.4)));
        smoothTone += (relTone - smoothTone) * (1 - Math.exp(-dt * 11.0));
        const toneVelocity = Math.abs(smoothTone - prevTone) / Math.max(0.004, dt);
        prevTone = smoothTone;

        const isSteady = toneVelocity < 1.2;
        const highExpr = liveNorm[1] > 0.24 && smoothTone > 0.50 && isSteady
            ? Math.min(1, (smoothTone - 0.50) / 0.28) : 0;
        const lowExpr = liveNorm[1] > 0.24 && smoothTone < 0.38 && kickEnv < 0.35 && isSteady
            ? Math.min(1, (0.38 - smoothTone) / 0.24) : 0;
        brightSustain = Math.min(1, Math.max(0, brightSustain + (highExpr > 0.1 ? dt * (0.65 + highExpr * 0.6) : -dt * 1.5)));
        lowSustain = Math.min(1, Math.max(0, lowSustain + (lowExpr > 0.1 ? dt * (0.55 + lowExpr * 0.5) : -dt * 1.4)));

        if (!phraseOrb && liveNorm[1] > 0.14) {
            phraseOrb = {
                x: 0.5 + pan * 0.14,
                y: 0.18 + smoothTone * 0.64,
                targetX: 0.5,
                targetY: 0.5,
                vx: 0,
                vy: 0,
                rStart: 0.08,
                rEnd: 0.20,
                radius: 0.08 + liveNorm[1] * 0.11,
                softness: 1.95,
                color: pickSynestheticColor(palette, 1, smoothTone - 0.5),
                peakAlpha: 0.88,
                alpha: liveNorm[1] * 0.68,
                band: 1,
                kind: 'sustained',
                age: 0,
                life: 999,
                silentTime: 0,
                seed: 0.37,
                focusZ: 0.78,
            };
            pushOrb(phraseOrb);
        } else if (phraseOrb) {
            if (liveNorm[1] > 0.08) {
                phraseOrb.silentTime = 0;
                phraseOrb.age += dt;
                phraseOrb.targetX = 0.5 + score.pan * (0.16 + .11 * score.width);
                phraseOrb.targetY = 0.18 + smoothTone * 0.64;
                const follow = 1 - Math.exp(-dt * 8.0 * flowSpeed);
                phraseOrb.x += (phraseOrb.targetX - phraseOrb.x) * follow;
                phraseOrb.y += (phraseOrb.targetY - phraseOrb.y) * follow;

                // Floración vocal expresiva: blanco tintado de la paleta (ej. blanquecino-índigo)
                // en "aaa" sostenido agudo; tono grave denso en "aaa" sostenido grave.
                const baseCol = pickSynestheticColor(palette, 1, (smoothTone - 0.5) * 0.8);
                const lowCol = pickSynestheticColor(palette, 0, 0);
                const chromatic = palette[0] && palette[0].s >= 0.02;
                const wh = Math.min(0.80, brightSustain * 0.66 + reentryBoost * 0.22);
                const lo = lowSustain * 0.72;
                const cLerp = 1 - Math.exp(-dt * 4.5);
                for (let ch = 0; ch < 3; ch++) {
                    const mixed = baseCol[ch] * (1 - lo) + lowCol[ch] * lo;
                    const tintW = chromatic ? (0.74 + baseCol[ch] * 0.26) : Math.min(1, mixed + 0.28);
                    const tgt = Math.min(1, mixed * (1 - wh) + tintW * wh);
                    phraseOrb.color[ch] += (tgt - phraseOrb.color[ch]) * cLerp;
                }

                const cutShrink = 0.38 + 0.62 * cutGate;
                const targetR = (0.075 + liveNorm[1] * 0.145 + lowSustain * 0.10 - brightSustain * 0.02 + reentryBoost * 0.06) * cutShrink;
                const targetA = Math.min(0.95, (liveNorm[1] * 0.88 + brightSustain * 0.16 + lowSustain * 0.12 + reentryBoost * 0.16) * (0.78 + vibrance * 0.22)) * cutGate;
                phraseOrb.softness = 2.0 - lowSustain * 0.55 + brightSustain * 0.5;
                phraseOrb.focusZ = .44 + .51 * score.phrase;
                const envFollow = 1 - Math.exp(-dt * (cutGate < 0.3 ? 45.0 : 14.0));
                phraseOrb.radius += (targetR - phraseOrb.radius) * envFollow;
                phraseOrb.alpha += (targetA - phraseOrb.alpha) * envFollow;

                // Estela sutil de frase al moverse
                trailTimer -= dt;
                if (!fluidInk && trailTimer <= 0 && liveNorm[1] > 0.28) {
                    spawnTrail(phraseOrb);
                    trailTimer = 0.085;
                }
            } else {
                phraseOrb.silentTime += dt;
                const rel = Math.max(brightSustain, lowSustain) > 0.2 ? 6.5 : 13.0;
                phraseOrb.alpha *= Math.exp(-dt * rel);
                phraseOrb.radius *= Math.exp(-dt * 2.5);
                if (phraseOrb.alpha < 0.008 || phraseOrb.silentTime > 0.45) {
                    const idx = orbs.indexOf(phraseOrb);
                    if (idx >= 0) orbs.splice(idx, 1);
                    phraseOrb = null;
                }
            }
        }

        // Stereo opens the whole ink field in the shader.
        if (fluidInk) return;

        // Ecos laterales anclados a la pelusa central según ancho estéreo (sideLevel)
        const sideWidth = unit(score.width * separation);
        if (phraseOrb && sideWidth > 0.08 && liveNorm[1] > 0.16) {
            if (echoOrbs.length === 0) {
                for (let s = -1; s <= 1; s += 2) {
                    const eo = {
                        x: phraseOrb.x + s * 0.12,
                        y: phraseOrb.y,
                        targetX: phraseOrb.x,
                        targetY: phraseOrb.y,
                        vx: 0,
                        vy: 0,
                        rStart: 0.07,
                        rEnd: 0.14,
                        radius: 0.08,
                        softness: 1.72,
                        color: [phraseOrb.color[0], phraseOrb.color[1], phraseOrb.color[2]],
                        peakAlpha: 0.62,
                        alpha: 0,
                        band: 1,
                        kind: 'echo',
                        side: s,
                        age: 0,
                        life: 999,
                        silentTime: 0,
                        seed: s < 0 ? 0.61 : 0.83,
                        focusZ: 0.42,
                    };
                    echoOrbs.push(eo);
                    pushOrb(eo);
                }
            }
            for (const eo of echoOrbs) {
                const panBias = eo.side < 0 ? Math.max(0.35, 1 - pan * 0.6) : Math.max(0.35, 1 + pan * 0.6);
                const tx = phraseOrb.x + eo.side * (0.09 + sideWidth * 0.11);
                const ty = phraseOrb.y + eo.side * Math.sin(phraseOrb.age * 1.4) * 0.04;
                eo.x += (tx - eo.x) * (1 - Math.exp(-dt * 8));
                eo.y += (ty - eo.y) * (1 - Math.exp(-dt * 8));
                eo.radius += ((0.065 + liveNorm[1] * 0.11 * sideWidth) - eo.radius) * (1 - Math.exp(-dt * 10));
                eo.alpha += ((sideWidth * liveNorm[1] * 0.56 * panBias * cutGate) - eo.alpha) * (1 - Math.exp(-dt * 11));
                eo.color[0] = phraseOrb.color[0];
                eo.color[1] = phraseOrb.color[1];
                eo.color[2] = phraseOrb.color[2];
            }
        } else if (echoOrbs.length > 0) {
            for (let i = echoOrbs.length - 1; i >= 0; i--) {
                const eo = echoOrbs[i];
                eo.alpha *= Math.exp(-dt * 12);
                if (eo.alpha < 0.008) {
                    const idx = orbs.indexOf(eo);
                    if (idx >= 0) orbs.splice(idx, 1);
                    echoOrbs.splice(i, 1);
                }
            }
        }
    }

    function updateBassBeds(dt, timeSec) {
        // Habituación perceptual en LOW: bajo constante se relaja, cada variación rítmica resalta.
        lowFloor += (liveNorm[0] - lowFloor) * (1 - Math.exp(-dt / 0.75));
        const lowVar = Math.max(0, liveNorm[0] - lowFloor);
        const lowEff = Math.min(1.2, liveNorm[0] * 0.28 + lowVar * 2.5 + kickEnv * 0.5);

        if (isPlaying && full && lowEff > 0.12) {
            if (bassBeds.length === 0) {
                for (let idx = 0; idx < 2; idx++) {
                    const bb = {
                        x: idx === 0 ? 0.13 : 0.87,
                        y: 0.19,
                        targetX: idx === 0 ? 0.13 : 0.87,
                        targetY: 0.19,
                        vx: 0,
                        vy: 0,
                        rStart: 0.14,
                        rEnd: 0.34,
                        radius: 0.16,
                        softness: 1.55,
                        color: pickSynestheticColor(palette, 0, idx === 0 ? -0.3 : 0.3),
                        peakAlpha: 0.76,
                        alpha: 0,
                        band: 0,
                        kind: 'bassBed',
                        idx,
                        age: 0,
                        life: 999,
                        silentTime: 0,
                        seed: idx === 0 ? 0.19 : 0.73,
                        focusZ: 0.4,
                    };
                    bassBeds.push(bb);
                    pushOrb(bb);
                }
            }
            for (const bb of bassBeds) {
                const sgn = bb.idx === 0 ? -1 : 1;
                const drift = Math.sin(timeSec * (0.45 + bb.idx * 0.12) + bb.idx * 2.1);
                bb.x += (((sgn < 0 ? 0.12 : 0.88) + drift * 0.06) - bb.x) * (1 - Math.exp(-dt * 3.5));
                bb.y += ((0.18 + Math.cos(timeSec * 0.38 + bb.idx * 1.7) * 0.12 + liveNorm[0] * 0.08) - bb.y) * (1 - Math.exp(-dt * 3.5));
                const tR = (0.12 + lowEff * 0.22) * (0.4 + 0.6 * cutGate);
                const tA = Math.min(0.84, lowEff * 0.72 * cutGate);
                bb.radius += (tR - bb.radius) * (1 - Math.exp(-dt * 12));
                bb.alpha += (tA - bb.alpha) * (1 - Math.exp(-dt * 14));
            }
        } else if (bassBeds.length > 0) {
            for (let i = bassBeds.length - 1; i >= 0; i--) {
                const bb = bassBeds[i];
                bb.alpha *= Math.exp(-dt * 12);
                if (bb.alpha < 0.008) {
                    const idx = orbs.indexOf(bb);
                    if (idx >= 0) orbs.splice(idx, 1);
                    bassBeds.splice(i, 1);
                }
            }
        }
    }

    function playOpticalGestures(dt, packet) {
        // A soft off-axis reflection tracks actual L/R balance. Width alone
        // can't move it (an antiphase stereo signal needn't be panned).
        const angle = score.pan;
        const mag = unit((Math.abs(angle)-.12)*1.13) * score.energy;
        if (reflectionOrb && !orbs.includes(reflectionOrb)) reflectionOrb = null;
        if (!reflectionOrb && mag > .035) {
            reflectionOrb = { kind:'reflection', x:.5+angle*.40, y:.38, radius:.18,
                alpha:0, softness:2.55, band:1, focusZ:.37, seed:.68, age:0, life:1,
                color:pickSynestheticColor(palette,1,-.23) };
            pushOrb(reflectionOrb);
        }
        if (reflectionOrb) {
            reflectionOrb.x = follow(reflectionOrb.x, .5+angle*.43, dt, .075, .075);
            reflectionOrb.y = .41+.08*score.phrase;
            reflectionOrb.radius = .15 + .045 * score.phrase;
            reflectionOrb.alpha = follow(reflectionOrb.alpha, .47*mag, dt, .09, .14);
            if (reflectionOrb.alpha < .004 && mag <= .035) {
                const idx = orbs.indexOf(reflectionOrb);
                if (idx >= 0) orbs.splice(idx,1);
                reflectionOrb = null;
            }
        }

        // A little high glass crown; sustained brightness alone isn't an attack.
        const high = liveNorm[2], low = liveNorm[0];
        glintCooldown = Math.max(0,glintCooldown-dt);
        const rise = high-lastGlintHigh;
        lastGlintHigh = high;
        if (glintCooldown > 0 || high < .44 || rise < .13 || unit(packet.transient) < .16
            || score.pulse > .25 || high < low*.82) return;
        glintCooldown = .24;
        pushOrb({kind:'glint', x:.57+angle*.26, y:.78, vx:.009*angle, vy:.015,
                 rStart:.038,rEnd:.14,radius:.038, softness:3.65,
                 color:pickSynestheticColor(palette,2,.6), peakAlpha:.49,
                 alpha:0, band:2,age:0,life:.38,seed:.25,focusZ:.86});
    }

    function react(dt, tuning, onset, pan, packet, timeSec) {
        const { kickBoost, flowSpeed, vibrance, separation } = tuning;
        // Detector de microcortes en clímax: caída seca de energía desde clímax apaga la escena en ~25 ms.
        const instEnergy = Math.min(1, liveNorm[0] * 0.4 + liveNorm[1] * 0.45 + liveNorm[2] * 0.25);
        if (isPlaying) {
            recentEnergy = Math.max(instEnergy, recentEnergy * Math.exp(-dt / 0.42));
            if (recentEnergy > 0.45 && instEnergy < 0.055) {
                cutGate += (0.04 - cutGate) * (1 - Math.exp(-dt * 75));
            } else {
                if (cutGate < 0.25 && instEnergy > 0.26) reentryBoost = 0.85;
                cutGate += (1.0 - cutGate) * (1 - Math.exp(-dt * 28));
            }
            reentryBoost *= Math.exp(-dt * 5.5);

            // 1) Immediate kick onset via kickImpulse (with levelLow delta fallback)
            if (onset > 0 && cooldown[0] <= 0) {
                const baseStrength = Math.min(1, Math.max(.35, onset * 1.15));
                const strength = Math.min(1.65, baseStrength * kickBoost);
                if (fluidInk) spawnInk(0, Math.min(1, strength), pan, .46);
                else spawnKick(strength, pan);
                bassDuckEnv = Math.min(1, Math.max(bassDuckEnv, 0.55 + Math.min(1, strength) * 0.45));
                cooldown[0] = fluidInk ? .28 : full ? 0.11 : 0.24;
            } else {
                bassDuckEnv = Math.max(bassDuckEnv * Math.exp(-dt / 0.085), score.pulse * 0.72);
            }

            // 2) Sustained mid-band phrase + lateral echoes + habituated bass beds
            const tonalBias = Math.max(
                0.15,
                Math.min(0.85, 0.48 + (liveNorm[2] - liveNorm[0]) * 0.42),
            );
            if (full || fluidInk) {
                updatePhrase(dt, tonalBias, pan, flowSpeed, separation, vibrance, packet);
                if (!fluidInk) playOpticalGestures(dt, packet);
            }
            if (!fluidInk) updateBassBeds(dt, timeSec);

            // Melodic / guitar pluck sparks on real positive jump
            const midJump = Math.max(0, liveNorm[1] - fastBase[1]);
            const transient = unit(packet.transient);
            if ((midJump > 0.095 || transient > 0.45) && liveNorm[1] > 0.18 && cooldown[1] <= 0) {
                if (fluidInk) spawnInk(1, Math.min(1, midJump * 2.2 + liveNorm[1] * .4), pan, tonalBias);
                else spawnSpark(1, Math.min(1, liveNorm[1] * 0.92), pan, smoothTone);
                cooldown[1] = fluidInk ? .32 : full ? 0.15 : 0.40;
            }

            // 3) Crisp stereo-panned high-band sparkles (claps / hi-hats: solo en ataques reales)
            const highJump = Math.max(0, liveNorm[2] - fastBase[2]);
            if ((highJump > 0.08 || (transient > 0.52 && liveNorm[2] > 0.22)) && liveNorm[2] > 0.14 && cooldown[2] <= 0) {
                if (fluidInk) spawnInk(2, Math.min(1, highJump * 2.2 + liveNorm[2] * .45), pan, tonalBias);
                else spawnSpark(2, Math.min(1, liveNorm[2] * 0.98 + transient * 0.25), pan, 0.64 + random() * 0.28);
                cooldown[2] = fluidInk ? .20 : full ? 0.08 : 0.30;
            }
        } else {
            cutGate = 1;
            recentEnergy = 0;
            reentryBoost = 0;
            bassDuckEnv *= Math.exp(-dt * 8.0);
            updateBassBeds(dt, timeSec);
            if (phraseOrb) {
                phraseOrb.alpha *= Math.exp(-dt * 9.0);
                if (phraseOrb.alpha < 0.008) {
                    const idx = orbs.indexOf(phraseOrb);
                    if (idx >= 0) orbs.splice(idx, 1);
                    phraseOrb = null;
                }
            }
            for (let i = echoOrbs.length - 1; i >= 0; i--) {
                const eo = echoOrbs[i];
                eo.alpha *= Math.exp(-dt * 12);
                if (eo.alpha < 0.008) {
                    const idx = orbs.indexOf(eo);
                    if (idx >= 0) orbs.splice(idx, 1);
                    echoOrbs.splice(i, 1);
                }
            }
        }
    }

    function moveOrbs(dt, flowSpeed) {
        // Advance orbs and prune expired transients.
        let activeTransients = 0;
        for (let i = orbs.length - 1; i >= 0; i--) {
            const o = orbs[i];
            if (o.kind === 'sustained' || o.kind === 'bassBed' || o.kind === 'echo' || o.kind === 'reflection') {
                activeTransients++;
                continue;
            }

            if (o.kind === 'ambient') {
                o.age += dt * (isPlaying ? 0.85 : 0.35) * flowSpeed;
                o.x += o.vx * dt * flowSpeed;
                o.y += o.vy * dt * flowSpeed;
                if (o.x < 0.08 || o.x > 0.92) o.vx *= -1;
                if (o.y < 0.12 || o.y > 0.88) o.vy *= -1;
                if (o.age >= o.life) {
                    o.age = 0;
                    o.color = pickSynestheticColor(palette, o.band, (random() - 0.5) * 0.5);
                }
                const phase = Math.sin((o.age / o.life) * Math.PI);
                o.radius = o.rStart + (o.rEnd - o.rStart) * (0.4 + 0.6 * phase);
                o.alpha = o.peakAlpha * (0.55 + 0.45 * phase) * cutGate;
                continue;
            }

            activeTransients++;
            o.age += dt;
            o.x += o.vx * dt * flowSpeed;
            o.y += o.vy * dt * flowSpeed;
            if (o.age >= o.life) {
                orbs.splice(i, 1);
                continue;
            }

            const t = o.age / o.life;
            if (fluidInk) {
                const attack = o.band === 0 ? .14 : o.band === 2 ? .20 : .25;
                const decay = o.band === 0 ? 1.5 : o.band === 2 ? 1.45 : 1.15;
                o.radius = o.rStart + (o.rEnd - o.rStart) * Math.pow(t, o.band === 0 ? .55 : .7);
                o.alpha = o.peakAlpha * Math.min(1, t / attack) * Math.pow(1 - t, decay) * cutGate;
            } else if (o.kind === 'kick') {
                const attack = Math.min(1, 0.72 + t / 0.03);
                const explode = 1 - Math.pow(1 - t, 4.8);
                const decay = Math.pow(1 - t, 1.8);
                o.radius = o.rStart + (o.rEnd - o.rStart) * explode;
                o.alpha = o.peakAlpha * attack * decay * cutGate;
            } else if (o.kind === 'glint') {
                o.radius = o.rStart + (o.rEnd-o.rStart)*(1-Math.pow(1-t,2.7));
                const bloom = Math.min(1,t*9) * Math.pow(1-t,1.68);
                o.alpha = o.peakAlpha * bloom * cutGate;
            } else if (o.kind === 'trail') {
                o.radius = o.rStart + (o.rEnd - o.rStart) * t;
                o.alpha = o.peakAlpha * Math.pow(1 - t, 1.8) * cutGate;
            } else {
                // Ataque instantáneo en agudos (band === 2) para cero lag en aplausos/hi-hats
                const env = o.band === 2
                    ? Math.pow(1 - t, 2.3)
                    : (t < 0.08 ? Math.sin((t / 0.08) * Math.PI * 0.5) : Math.pow(1 - (t - 0.08) / 0.92, 2.1));
                const grow = 1 - Math.pow(1 - t, 2.5);
                o.radius = o.rStart + (o.rEnd - o.rStart) * grow;
                o.alpha = o.peakAlpha * env * cutGate;
            }
        }

        if (ambientGain > 0.02) {
            seedAmbientOrbs();
        }

        return activeTransients;
    }

    function advance(now, packet, tuning) {
        if (frame.settled || now - lastTs < frameInterval) return false;
        const dt = Math.min(64, Math.max(4, now - lastTs)) / 1000;
        lastTs = now;
        if (seenPaletteVersion !== paletteVersion) {
            seenPaletteVersion = paletteVersion;
            auroraTarget = style === "rorschach" ? inkAtmosphere(palette,isLight) : buildAuroraColors(palette,isLight);
            tintOrbs();
        }
        packet = isPlaying && packet ? packet : {};
        const rawKick = unit(packet.kick);
        updateBands(dt, packet, rawKick);
        const onset = conductor.step(dt, packet, liveNorm, tuning.flowSpeed);
        if (style === "aurora") {
            lavaMotion.pulse = follow(lavaMotion.pulse, score.pulse, dt, .085, .30);
            lavaMotion.lift = follow(lavaMotion.lift, score.lift, dt, .26, .48);
            lavaMotion.air = follow(lavaMotion.air, score.air, dt, .20, .42);
            lavaMotion.pan = follow(lavaMotion.pan, score.pan, dt, .24, .32);
            lavaMotion.phrase = follow(lavaMotion.phrase, score.phrase, dt, .22, .38);
            lavaMotion.energy = follow(lavaMotion.energy, score.energy, dt, .18, .38);
            lavaMotion.width = score.width;
            lavaMotion.tone = score.tone;
            lavaMotion.phase += dt * tuning.flowSpeed * (.62 + .72 * lavaMotion.energy
                                   + .36 * lavaMotion.phrase + .24 * lavaMotion.pulse);
        }
        if (style === "rorschach" && isPlaying) {
            inkCycle.step(dt,score);
            inkDynamics.step(dt,packet,score,tuning.flowSpeed);
            inkAccents.step(dt,packet,score,onset);
        }
        const pan = score.pan;
        // A bed remains in the collection and at rest, even after the clock stops.
        const targetAmbient = !isPlaying ? (full ? 0.82 : 0.78) : fluidInk ? .24 : full ? 0.0 : 0.68;
        ambientGain += (targetAmbient - ambientGain) * (1 - Math.exp(-dt / 0.45));
        const kickBoost = tuning.kickBoost;
        const flowSpeed = tuning.flowSpeed;
        const vibrance = tuning.vibrance;
        const separation = tuning.separation;

        let auroraColorDelta = 0;
        if (style !== 'bokeh') {
            const boostedKick = Math.min(1.8, score.pulse * kickBoost);

            const colorLerp = 1 - Math.exp(-dt * 2.8);
            for (let c = 0; c < 4; c++) {
                for (let ch = 0; ch < 3; ch++) {
                    const diff = auroraTarget[c][ch] - auroraCur[c][ch];
                    auroraCur[c][ch] += diff * colorLerp;
                    auroraColorDelta = Math.max(auroraColorDelta, Math.abs(diff));
                }
            }

            if (fluidInk) {
                react(dt, tuning, onset, pan, packet, now * .001);
                moveOrbs(dt, flowSpeed);
            }
            drawScene(
                boostedKick,
                now * 0.001,
                ambientGain,
                boostedKick,
                liveNorm[0],
                liveNorm[1],
                liveNorm[2],
                pan,
                vibrance,
                separation,
            );

            frame.settled =
                !isPlaying &&
                kickEnv < 0.005 &&
                liveNorm[0] < 0.005 &&
                liveNorm[1] < 0.005 &&
                liveNorm[2] < 0.005 &&
                auroraColorDelta < 0.004;

            return true;
        }
        react(dt, tuning, onset, pan, packet, now * 0.001);
        const activeTransients = moveOrbs(dt, flowSpeed);
        drawScene(
            bassDuckEnv,
            now * 0.001,
            ambientGain,
            kickEnv,
            liveNorm[0],
            liveNorm[1],
            liveNorm[2],
            pan,
            vibrance,
            separation,
        );

        // Stop the clock once the paused scene has settled.
        frame.settled =
            !isPlaying &&
            activeTransients === 0 &&
            kickEnv < 0.005 &&
            liveNorm[0] < 0.005 &&
            liveNorm[1] < 0.005 &&
            liveNorm[2] < 0.005 &&
            Math.abs(ambientGain - targetAmbient) < 0.01;
        return true;
    }

    return { frame, setPalette, resetEntry, begin, still, advance };
}

function paintOrb(ctx, cx, cy, radius, color, alpha, focus) {
    if (alpha <= .004) return;
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, radius);
    const [red, green, blue] = color;
    g.addColorStop(0, Qt.rgba(red, green, blue, Math.min(.78, alpha * .78)));
    g.addColorStop(.5, Qt.rgba(red, green, blue, alpha * .3));
    if (focus > .55) {
        g.addColorStop(.72, Qt.rgba(red, green, blue, alpha * .09));
        g.addColorStop(.82, Qt.rgba(red, green, blue, alpha * .26 * focus));
    }
    g.addColorStop(1, Qt.rgba(red, green, blue, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.fill();
}

// The software path keeps the same six lenses, gravitation, fold and colour
// roles. Fixed-size gradient primitives avoid pixel loops and image readback.
function paintInk(ctx, width, height, frame, reading, sleeve) {
    const fold=frame.rorschach, s=fold ? frame.score : frame.lavaMotion;
    const gain=frame.auroraOpacity*(.43+.43*s.energy+.10*s.pulse+.08*s.phrase);
    const roles=[0,1,2,0,3,2];
    if (!fold) {
        const bed = ctx.createLinearGradient(0,0,width,height);
        const low = frame.auroraCur[1], high = frame.auroraCur[2];
        const muted = (rgb,gain) => Qt.rgba(rgb[0] * .65, rgb[1] * .65, rgb[2] * .65, gain * frame.auroraOpacity);
        bed.addColorStop(0,muted(low,.26));
        bed.addColorStop(.50,muted(high,.19));
        bed.addColorStop(1,muted(low,.27));
        ctx.fillStyle = bed;
        ctx.fillRect(0,0,width,height);
    }
    const ramp=(a,b,x)=>{const u=unit((x-a)/(b-a));return u*u*(3-2*u);};
    for (let n=0;n<frame.lenses.length;++n) {
        const [x,y,rx,ry]=frame.lenses[n];
        const [r,g,b]=frame.auroraCur[roles[n]];
        const limit=Math.min(1,.53/Math.max(.001,Math.sqrt(.2126*r*r+.7152*g*g+.0722*b*b)));
        const angle=.29*Math.sin((fold?frame.inkMotion.phase:s.phase)*.72+n*1.8)+(fold?.35:0);
        const original = fold ? null : ctx.createRadialGradient(0,0,0,0,0,1);
        let restraint = 1;
        if (!fold) {
            if (sleeve && sleeve.z > 0) {
                const dx = Math.max(0, Math.abs(x - sleeve.x - sleeve.z * .5) - sleeve.z * .5) * 1.35;
                const dy = Math.max(0, Math.abs(y - sleeve.y - sleeve.w * .5) - sleeve.w * .5);
                restraint *= 1 - .36 * (1 - ramp(.008,.11,Math.hypot(dx,dy)));
            }
            if (reading && reading.x >= 0)
                restraint *= 1 - .32 * ramp(reading.x-.042,reading.x+.19,x) * ramp(reading.y-.025,reading.y+.135,y);
        }
        const pigment=a=>Qt.rgba(r,g,b,a*gain*limit*restraint);
        if (original) {
            original.addColorStop(0,pigment(.68));
            original.addColorStop(.4,pigment(.47));
            original.addColorStop(.52,pigment(.73));
            original.addColorStop(.57,pigment(.27));
            original.addColorStop(1,pigment(0));
        }
        for(let side=fold?-1:1;side<=1;side+=2) {
            const px=fold?.5+side*x:x;
            const inLyric=fold&&reading&&reading.x>=0
                         ?ramp(reading.x-.042,reading.x+.19,px)*ramp(reading.y-.025,reading.y+.135,y):0;
            const glare=ramp(.31,.69,.2126*r+.7152*g+.0722*b);
            let grad=original;
            if(fold) {
                grad=ctx.createRadialGradient(0,0,0,0,0,1);
                const base=frame.light?.52:.66;
                const shade=1-inLyric*glare*.34;
                grad.addColorStop(0,pigment(base*shade));
                grad.addColorStop(.4,pigment(.42*shade));
                grad.addColorStop(.52,pigment(.69*(1-inLyric*(.50+.31*glare))));
                grad.addColorStop(.60,pigment(.22*(1-inLyric*.45)));
                grad.addColorStop(1,pigment(0));
            }
            ctx.save();
            if(fold) ctx.globalAlpha=1-.30*(Math.abs(s.pan)-side*s.pan);
            ctx.translate(px*width,y*height);
            ctx.rotate(angle*side);
            ctx.scale(rx*width*1.87,ry*height*1.87);
            ctx.fillStyle=grad;
            ctx.beginPath();
            ctx.arc(0,0,1,0,Math.PI*2);
            ctx.fill();
            ctx.restore();
        }
    }
    if (fold) {
        const [x,y,rx,ry] = frame.inkSlit;
        ctx.save();
        ctx.globalCompositeOperation = "destination-out";
        const cut = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
        cut.addColorStop(0, "black");
        cut.addColorStop(.57, "black");
        cut.addColorStop(1, "transparent");
        ctx.fillStyle = cut;
        for (let side = -1; side <= 1; side += 2) {
            ctx.save();
            ctx.translate((.5 + side*x) * width,y * height);
            ctx.scale(rx * width,ry * height);
            ctx.fillRect(-1,-1,2,2);
            ctx.restore();
        }
        ctx.restore();
    }
}

// Native Canvas.Image fallback; coordinates are in the same small FBO space.
function paint(ctx, width, height, frame, reading, sleeve) {
    ctx.globalCompositeOperation = "source-over";
    ctx.clearRect(0, 0, width, height);
    ctx.globalCompositeOperation = frame.light ? "source-over" : "lighter";
    if (frame.lava || frame.rorschach) {
        paintInk(ctx, width, height, frame, reading, sleeve);
        return;
    }
    const r = Math.min(width, height);
    if (frame.base) {
        paintOrb(ctx, 0.5 * width, 0.42 * height, 0.9 * r, frame.base,
                 (frame.light ? 0.07 : 0.1) * frame.opacityScale, false);
    }
    for (const orb of frame.orbs) {
        const gain = orb.kind === "ambient" ? frame.ambientGain : 1;
        paintOrb(ctx, orb.x * width, (1 - orb.y) * height, orb.radius * r,
                 orb.color, orb.alpha * gain * frame.opacityScale, orb.band === 1 || orb.band === 2 ? orb.focusZ : 0);
    }
}

function paintWash(ctx, w, h, low, mid, high) {
    ctx.globalCompositeOperation = "source-over";
    ctx.clearRect(0, 0, w, h);
    // CSS radial gradients are elliptical and the first layer is on top.
    for (const [x, y, rx, ry, end, tint] of [
        [0.62, 0.24, 0.42, 0.46, 0.76, high],
        [0.74, 0.62, 0.48, 0.54, 0.74, mid],
        [0.24, 0.34, 0.52, 0.58, 0.72, low]
    ]) {
        ctx.save();
        ctx.translate(x * w, y * h);
        ctx.scale(rx * w, ry * h);
        const gradient = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
        gradient.addColorStop(0, tint);
        gradient.addColorStop(end, Qt.rgba(tint.r, tint.g, tint.b, 0));
        ctx.fillStyle = gradient;
        ctx.fillRect(-1, -1, 2, 2);
        ctx.restore();
    }
}
