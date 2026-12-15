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

    for (let i = 0; i < data.length; i += 4) {
        if (data[i + 3] < 128) continue;
        opaquePixels++;
        const r = data[i];
        const g = data[i + 1];
        const b = data[i + 2];
        const [h, s, l] = rgbToHsl(r, g, b);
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

    // A tiny saturated logo must not paint a whole white cover.
    if (colorfulPixels < 20 || colorfulPixels * 100 < opaquePixels * 6) {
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

// Randomness is injectable so a trace from the old renderer can be replayed.
function createScene(palette, randomSource) {
    const random = randomSource || Math.random;
    const orbs = [];
    const frame = { orbs, settled: true };
    let sustainedVoice = null;
    let auroraCur = buildAuroraColors(palette, false);
    let auroraTarget = auroraCur;
    let auroraPhase = 0;
    let paletteVersion = 0;
    let seenPaletteVersion = 0;
    let lastReducedPaletteVersion = -1;
    let full = false;
    let isPlaying = false;
    let isLight = false;
    let userSubtle = false;
    let style = "bokeh";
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
    let prevRawKick = 0;
    let bassDuckEnv = 0;
    let ambientGain = 1;
    // Director de orquesta: habituación en graves, base tonal adaptativa, microcortes y ecos laterales.
    let lowFloor = 0;
    let pitchBase = 0.45;
    let smoothPitch = 0.5;
    let prevPitch = 0.5;
    let vocalSustain = 0;
    let lowSustain = 0;
    let recentEnergy = 0;
    let cutGate = 1;
    let reentryBoost = 0;
    let trailTimer = 0;
    let bassBeds = [];
    let echoOrbs = [];

    function pickSynestheticColor(pal, band, toneShift) {
        let base;
        if (band === 0) {
            base = pal[0];
        } else if (band === 1) {
            base = pal[Math.min(1, pal.length - 1)];
            if (pal.length > 2 && random() < 0.45) {
                base = pal[1 + Math.floor(random() * (pal.length - 1))];
            }
        } else {
            base = pal[Math.min(2, pal.length - 1)];
            if (pal.length > 3 && random() < 0.55) {
                base = pal[2 + Math.floor(random() * (pal.length - 2))];
            }
        }

        // 100% tonal variation calibrated to user preference: keeps cover harmony while coloring each event.
        const chromatic = base.s >= 0.02;
        const hueSpread = band === 0 ? 18 : band === 1 ? 46 : 72;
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
                rStart: full ? 0.28 : 0.34,
                rEnd: full ? 0.42 : 0.48,
                radius: full ? 0.32 : 0.4,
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
        paletteVersion++;
    }

    function tintOrbs() {
        for (const orb of orbs) {
            orb.color = pickSynestheticColor(palette, orb.band, (random() - 0.5) * 0.6);
        }
    }

    function resetEntry() {
        // Never carry a vocal, a kick, or a stale remote source into the next song.
        orbs.length = 0;
        sustainedVoice = null;
        bassBeds = [];
        echoOrbs = [];
        bandCeiling[0] = 0.1;
        bandCeiling[1] = 0.09;
        bandCeiling[2] = 0.06;
        lowFloor = 0;
        pitchBase = 0.45;
        smoothPitch = 0.5;
        prevPitch = 0.5;
        vocalSustain = 0;
        lowSustain = 0;
        recentEnergy = 0;
        cutGate = 1;
        reentryBoost = 0;
        lastReducedPaletteVersion = -1;
    }

    function begin(now, mode) {
        isLight = mode.light;
        userSubtle = mode.subtle;
        isPlaying = mode.playing;
        full = mode.immersive && !userSubtle;
        style = mode.lava ? "aurora" : "bokeh";
        auroraTarget = buildAuroraColors(palette, isLight);
        // A settled scene has no next tick to consume an updated palette.
        if (seenPaletteVersion !== paletteVersion && !mode.reduced) tintOrbs();
        if (orbs.length === 0 || !isPlaying || !full) seedAmbientOrbs();
        seenPaletteVersion = paletteVersion;
        liveNorm.fill(0);
        fastBase.fill(0);
        cooldown.fill(0);
        kickEnv = prevRawKick = bassDuckEnv = 0;
        ambientGain = isPlaying && full ? 0 : 1;
        frameInterval = mode.immersive && isPlaying ? 1000 / 60 - 1.5 : 1000 / 24;
        lastTs = now - frameInterval;
        frame.settled = false;
    }

    function drawScene(bassDuck, timeSec, ambient, kick, low, mid, high, pan, vibrance, separation) {
        const subtleScale = userSubtle ? 0.65 : 1;
        const vibOpacity = 0.72 + vibrance * 0.28;
        frame.light = isLight;
        frame.full = full;
        frame.lava = style === "aurora";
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
        frame.auroraCur = auroraCur;
        frame.auroraPhase = auroraPhase;
        frame.organic = 0.65;
        frame.timbre = 0.25;
        frame.power = 1.05;
        frame.optBlur = full ? 1.9 : 1.45;
        // One broad tint under the orbs so the surface reads colored even between hits.
        const base = palette[Math.min(1, palette.length - 1)];
        frame.base = hslToRgb01(base.h, Math.max(0.26, base.s * 0.9), Math.min(0.58, base.l));
    }

    function still(tuning) {
        if (lastReducedPaletteVersion !== paletteVersion) {
            lastReducedPaletteVersion = paletteVersion;
            for (const orb of orbs) orb.color = pickSynestheticColor(palette, orb.band, 0);
        }
        auroraCur = buildAuroraColors(palette, isLight);
        drawScene(0, 0, isPlaying ? 0.85 : 0.65, 0, 0.15, 0.2, 0.1, 0, tuning.vibrance, tuning.separation);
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

    const spawnKick = (strength, pan) => {
        // En modo inmersivo, el bombo revienta desde los bordes hacia adentro para no tapar la voz central.
        let pos;
        let vx = (random() - 0.5) * 0.015;
        let vy = (random() - 0.5) * 0.015;
        if (full) {
            const edge = Math.floor(random() * 4);
            if (edge === 0)      { pos = { x: 0.06 + random() * 0.14, y: 0.18 + random() * 0.62 }; vx = 0.028; vy = 0; }
            else if (edge === 1) { pos = { x: 0.80 + random() * 0.14, y: 0.18 + random() * 0.62 }; vx = -0.028; vy = 0; }
            else if (edge === 2) { pos = { x: 0.18 + random() * 0.64, y: 0.06 + random() * 0.10 }; vx = 0; vy = 0.022; }
            else                 { pos = { x: 0.18 + random() * 0.64, y: 0.84 + random() * 0.10 }; vx = 0; vy = -0.022; }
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
        const rawBands = [Math.max(0, packet.low || 0), Math.max(0, packet.mid || 0), Math.max(0, packet.high || 0)];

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

    function updateVoice(dt, tonalBias, pan, flowSpeed, separation, vibrance, packet) {
        // Base tonal adaptativa (EMA 3.5 s): si llega centroid real de Rust, el movimiento
        // vertical sigue la melodía completa en vez de quedar comprimido en el centro.
        const hasCentroid = packet && typeof packet.centroid === 'number' && packet.centroid > 0;
        const rawPitch = hasCentroid ? packet.centroid : tonalBias;
        pitchBase += (rawPitch - pitchBase) * (1 - Math.exp(-dt / 3.5));
        const relPitch = Math.min(0.92, Math.max(0.08, 0.5 + (rawPitch - pitchBase) * (hasCentroid ? 3.6 : 1.4)));
        smoothPitch += (relPitch - smoothPitch) * (1 - Math.exp(-dt * 11.0));
        const pitchVel = Math.abs(smoothPitch - prevPitch) / Math.max(0.004, dt);
        prevPitch = smoothPitch;

        const isSteady = pitchVel < 1.2;
        const highExpr = liveNorm[1] > 0.24 && smoothPitch > 0.50 && isSteady
            ? Math.min(1, (smoothPitch - 0.50) / 0.28) : 0;
        const lowExpr = liveNorm[1] > 0.24 && smoothPitch < 0.38 && kickEnv < 0.35 && isSteady
            ? Math.min(1, (0.38 - smoothPitch) / 0.24) : 0;
        vocalSustain = Math.min(1, Math.max(0, vocalSustain + (highExpr > 0.1 ? dt * (0.65 + highExpr * 0.6) : -dt * 1.5)));
        lowSustain = Math.min(1, Math.max(0, lowSustain + (lowExpr > 0.1 ? dt * (0.55 + lowExpr * 0.5) : -dt * 1.4)));

        if (!sustainedVoice && liveNorm[1] > 0.14) {
            sustainedVoice = {
                x: 0.5 + pan * 0.14,
                y: 0.18 + smoothPitch * 0.64,
                targetX: 0.5,
                targetY: 0.5,
                vx: 0,
                vy: 0,
                rStart: 0.08,
                rEnd: 0.20,
                radius: 0.08 + liveNorm[1] * 0.11,
                softness: 1.95,
                color: pickSynestheticColor(palette, 1, smoothPitch - 0.5),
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
            pushOrb(sustainedVoice);
        } else if (sustainedVoice) {
            if (liveNorm[1] > 0.08) {
                sustainedVoice.silentTime = 0;
                sustainedVoice.age += dt;
                sustainedVoice.targetX = 0.5 + pan * 0.16;
                sustainedVoice.targetY = 0.18 + smoothPitch * 0.64;
                const follow = 1 - Math.exp(-dt * 8.0 * flowSpeed);
                sustainedVoice.x += (sustainedVoice.targetX - sustainedVoice.x) * follow;
                sustainedVoice.y += (sustainedVoice.targetY - sustainedVoice.y) * follow;

                // Floración vocal expresiva: blanco tintado de la paleta (ej. blanquecino-índigo)
                // en "aaa" sostenido agudo; tono grave denso en "aaa" sostenido grave.
                const baseCol = pickSynestheticColor(palette, 1, (smoothPitch - 0.5) * 0.8);
                const lowCol = pickSynestheticColor(palette, 0, 0);
                const chromatic = palette[0] && palette[0].s >= 0.02;
                const wh = Math.min(0.80, vocalSustain * 0.66 + reentryBoost * 0.22);
                const lo = lowSustain * 0.72;
                const cLerp = 1 - Math.exp(-dt * 4.5);
                for (let ch = 0; ch < 3; ch++) {
                    const mixed = baseCol[ch] * (1 - lo) + lowCol[ch] * lo;
                    const tintW = chromatic ? (0.74 + baseCol[ch] * 0.26) : Math.min(1, mixed + 0.28);
                    const tgt = Math.min(1, mixed * (1 - wh) + tintW * wh);
                    sustainedVoice.color[ch] += (tgt - sustainedVoice.color[ch]) * cLerp;
                }

                const cutShrink = 0.38 + 0.62 * cutGate;
                const targetR = (0.075 + liveNorm[1] * 0.145 + lowSustain * 0.10 - vocalSustain * 0.02 + reentryBoost * 0.06) * cutShrink;
                const targetA = Math.min(0.95, (liveNorm[1] * 0.88 + vocalSustain * 0.16 + lowSustain * 0.12 + reentryBoost * 0.16) * (0.78 + vibrance * 0.22)) * cutGate;
                sustainedVoice.softness = 2.0 - lowSustain * 0.55 + vocalSustain * 0.5;
                const envFollow = 1 - Math.exp(-dt * (cutGate < 0.3 ? 45.0 : 14.0));
                sustainedVoice.radius += (targetR - sustainedVoice.radius) * envFollow;
                sustainedVoice.alpha += (targetA - sustainedVoice.alpha) * envFollow;

                // Estela sutil de frase al moverse
                trailTimer -= dt;
                if (trailTimer <= 0 && liveNorm[1] > 0.28) {
                    spawnTrail(sustainedVoice);
                    trailTimer = 0.085;
                }
            } else {
                sustainedVoice.silentTime += dt;
                const rel = Math.max(vocalSustain, lowSustain) > 0.2 ? 6.5 : 13.0;
                sustainedVoice.alpha *= Math.exp(-dt * rel);
                sustainedVoice.radius *= Math.exp(-dt * 2.5);
                if (sustainedVoice.alpha < 0.008 || sustainedVoice.silentTime > 0.45) {
                    const idx = orbs.indexOf(sustainedVoice);
                    if (idx >= 0) orbs.splice(idx, 1);
                    sustainedVoice = null;
                }
            }
        }

        // Ecos laterales anclados a la pelusa central según ancho estéreo (sideLevel)
        const midLvl = packet && typeof packet.midLevel === 'number' ? packet.midLevel : 0;
        const sideLvl = packet && typeof packet.sideLevel === 'number' ? packet.sideLevel : 0;
        const sideWidth = (midLvl + sideLvl) > 0.01
            ? Math.min(1, Math.max(0, (sideLvl / (midLvl + sideLvl) - 0.18) / 0.45)) : 0;
        if (sustainedVoice && sideWidth > 0.08 && liveNorm[1] > 0.16) {
            if (echoOrbs.length === 0) {
                for (let s = -1; s <= 1; s += 2) {
                    const eo = {
                        x: sustainedVoice.x + s * 0.12,
                        y: sustainedVoice.y,
                        targetX: sustainedVoice.x,
                        targetY: sustainedVoice.y,
                        vx: 0,
                        vy: 0,
                        rStart: 0.07,
                        rEnd: 0.14,
                        radius: 0.08,
                        softness: 1.72,
                        color: [sustainedVoice.color[0], sustainedVoice.color[1], sustainedVoice.color[2]],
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
                const tx = sustainedVoice.x + eo.side * (0.09 + sideWidth * 0.11);
                const ty = sustainedVoice.y + eo.side * Math.sin(sustainedVoice.age * 1.4) * 0.04;
                eo.x += (tx - eo.x) * (1 - Math.exp(-dt * 8));
                eo.y += (ty - eo.y) * (1 - Math.exp(-dt * 8));
                eo.radius += ((0.065 + liveNorm[1] * 0.11 * sideWidth) - eo.radius) * (1 - Math.exp(-dt * 10));
                eo.alpha += ((sideWidth * liveNorm[1] * 0.56 * panBias * cutGate) - eo.alpha) * (1 - Math.exp(-dt * 11));
                eo.color[0] = sustainedVoice.color[0];
                eo.color[1] = sustainedVoice.color[1];
                eo.color[2] = sustainedVoice.color[2];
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

    function react(dt, tuning, rawKick, pan, packet, timeSec) {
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
            const kickEdge = rawKick > 0.14 && rawKick - prevRawKick > 0.04;
            const kickJump = Math.max(0, liveNorm[0] - fastBase[0]);
            const kickTriggered =
                kickEdge || rawKick > 0.24 || (kickJump > 0.075 && liveNorm[0] > 0.22);
            if (kickTriggered && cooldown[0] <= 0) {
                const baseStrength = Math.min(
                    1,
                    Math.max(0.35, rawKick * 1.15, liveNorm[0] * 0.8 + kickJump * 1.15),
                );
                const strength = Math.min(1.65, baseStrength * kickBoost);
                spawnKick(strength, pan);
                bassDuckEnv = Math.min(1, Math.max(bassDuckEnv, 0.55 + Math.min(1, strength) * 0.45));
                cooldown[0] = full ? 0.11 : 0.24;
            } else {
                bassDuckEnv = Math.max(bassDuckEnv * Math.exp(-dt / 0.085), kickEnv * 0.72);
            }

            // 2) Living sustained voice / mid orb + lateral echoes + habituated bass beds
            const tonalBias = Math.max(
                0.15,
                Math.min(0.85, 0.48 + (liveNorm[2] - liveNorm[0]) * 0.42),
            );
            if (full) updateVoice(dt, tonalBias, pan, flowSpeed, separation, vibrance, packet);
            updateBassBeds(dt, timeSec);

            // Melodic / guitar pluck sparks on real positive jump
            const midJump = Math.max(0, liveNorm[1] - fastBase[1]);
            const transient = packet && typeof packet.transient === 'number' ? packet.transient : 0;
            if ((midJump > 0.095 || transient > 0.45) && liveNorm[1] > 0.18 && cooldown[1] <= 0) {
                spawnSpark(1, Math.min(1, liveNorm[1] * 0.92), pan, smoothPitch);
                cooldown[1] = full ? 0.15 : 0.40;
            }

            // 3) Crisp stereo-panned high-band sparkles (claps / hi-hats: solo en ataques reales)
            const highJump = Math.max(0, liveNorm[2] - fastBase[2]);
            if ((highJump > 0.08 || (transient > 0.52 && liveNorm[2] > 0.22)) && liveNorm[2] > 0.14 && cooldown[2] <= 0) {
                spawnSpark(2, Math.min(1, liveNorm[2] * 0.98 + transient * 0.25), pan, 0.64 + random() * 0.28);
                cooldown[2] = full ? 0.08 : 0.30;
            }
        } else {
            cutGate = 1;
            recentEnergy = 0;
            reentryBoost = 0;
            bassDuckEnv *= Math.exp(-dt * 8.0);
            updateBassBeds(dt, timeSec);
            if (sustainedVoice) {
                sustainedVoice.alpha *= Math.exp(-dt * 9.0);
                if (sustainedVoice.alpha < 0.008) {
                    const idx = orbs.indexOf(sustainedVoice);
                    if (idx >= 0) orbs.splice(idx, 1);
                    sustainedVoice = null;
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
        prevRawKick = rawKick;
    }

    function moveOrbs(dt, flowSpeed) {
        // Advance orbs and prune expired transients.
        let activeTransients = 0;
        for (let i = orbs.length - 1; i >= 0; i--) {
            const o = orbs[i];
            if (o.kind === 'sustained' || o.kind === 'bassBed' || o.kind === 'echo') {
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
            if (o.kind === 'kick') {
                const attack = Math.min(1, 0.72 + t / 0.03);
                const explode = 1 - Math.pow(1 - t, 4.8);
                const decay = Math.pow(1 - t, 1.8);
                o.radius = o.rStart + (o.rEnd - o.rStart) * explode;
                o.alpha = o.peakAlpha * attack * decay * cutGate;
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
            auroraTarget = buildAuroraColors(palette, isLight);
            tintOrbs();
        }
        const rawKick = isPlaying ? Math.max(0, Math.min(1, packet.kick || 0)) : 0;
        const pan = isPlaying ? Math.max(-1, Math.min(1, packet.pan || 0)) : 0;
        updateBands(dt, packet, rawKick);
        // A bed remains in the collection and at rest, even after the clock stops.
        const targetAmbient = !isPlaying ? (full ? 0.82 : 0.78) : full ? 0.0 : 0.68;
        ambientGain += (targetAmbient - ambientGain) * (1 - Math.exp(-dt / 0.45));
        const kickBoost = tuning.kickBoost;
        const flowSpeed = tuning.flowSpeed;
        const vibrance = tuning.vibrance;
        const separation = tuning.separation;

        let auroraColorDelta = 0;
        if (style === 'aurora') {
            const boostedKick = Math.min(1.8, kickEnv * kickBoost);
            // Organic lava-lamp drift speed: clearly alive while playing, gentle slow breath when paused.
            const driftRate =
                (isPlaying
                    ? (full ? 0.88 : 0.56) + liveNorm[1] * 0.62 + boostedKick * 0.52
                    : 0.22) * flowSpeed;
            auroraPhase += dt * driftRate;

            const colorLerp = 1 - Math.exp(-dt * 2.8);
            for (let c = 0; c < 4; c++) {
                for (let ch = 0; ch < 3; ch++) {
                    const diff = auroraTarget[c][ch] - auroraCur[c][ch];
                    auroraCur[c][ch] += diff * colorLerp;
                    auroraColorDelta = Math.max(auroraColorDelta, Math.abs(diff));
                }
            }

            prevRawKick = rawKick;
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
        react(dt, tuning, rawKick, pan, packet, now * 0.001);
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

function paintOrb(ctx, cx, cy, radius, color, alpha, lava) {
    if (alpha <= 0.004) return;
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, radius);
    const [red, green, blue] = color;
    g.addColorStop(0, Qt.rgba(red, green, blue, Math.min(1, alpha * 0.85)));
    g.addColorStop(lava ? 0.55 : 0.5, Qt.rgba(red, green, blue, alpha * (lava ? 0.28 : 0.3)));
    g.addColorStop(1, Qt.rgba(red, green, blue, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.fill();
}

// Native Canvas.Image fallback; coordinates are in the same small FBO space.
function paint(ctx, width, height, frame) {
    ctx.globalCompositeOperation = "source-over";
    ctx.clearRect(0, 0, width, height);
    ctx.globalCompositeOperation = frame.light ? "source-over" : "lighter";
    if (frame.lava) {
        const { pan: panVal, kick: kickVal, low: lowVal, mid: midVal, high: highVal,
                auroraCur, auroraPhase, auroraOpacity } = frame;
        const spots = [
            [
                0.5 + panVal * 0.14,
                0.72 - kickVal * 0.08,
                0.72 + kickVal * 0.25 + lowVal * 0.12,
                auroraCur[0],
                (0.48 + kickVal * 0.35 + lowVal * 0.18) * auroraOpacity,
            ],
            [
                0.32 + Math.sin(auroraPhase * 0.35) * 0.16,
                0.46 + Math.cos(auroraPhase * 0.28) * 0.12,
                0.62 + midVal * 0.2,
                auroraCur[1],
                (0.42 + midVal * 0.36) * auroraOpacity,
            ],
            [
                0.68 + Math.cos(auroraPhase * 0.31) * 0.16,
                0.42 + Math.sin(auroraPhase * 0.25) * 0.14,
                0.58 + midVal * 0.18,
                auroraCur[2],
                (0.36 + midVal * 0.34) * auroraOpacity,
            ],
            [
                0.5 + panVal * 0.38,
                0.28 + Math.sin(auroraPhase * 0.45) * 0.08,
                0.36 + highVal * 0.22,
                auroraCur[3],
                (0.18 + highVal * 0.55) * auroraOpacity,
            ],
        ];
        const r = Math.max(width, height);
        for (const spot of spots) {
            paintOrb(ctx, spot[0] * width, spot[1] * height, spot[2] * r,
                     spot[3], Math.min(1, Math.max(0, spot[4])), true);
        }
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
                 orb.color, orb.alpha * gain * frame.opacityScale, false);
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
