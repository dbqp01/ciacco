.pragma library

// The v4.6.2 BloomCanvas envelopes and palette. One bounded scene per canvas;
// the clock and paint backend are owned by QML, not by this module.
const MAX_ORBS = 28;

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
                if (orbs[i].kind === 'sustained' || orbs[i].kind === 'ambient') continue;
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
        const pos = pickPos(pan * 0.25, 0, 0.44);
        const toneShift = (random() - 0.5) * 1.4;
        const peak = (full ? 0.65 : 0.36) + strength * (full ? 0.72 : 0.34);
        pushOrb({
            x: pos.x,
            y: pos.y,
            targetX: pos.x,
            targetY: pos.y,
            vx: (random() - 0.5) * 0.015,
            vy: (random() - 0.5) * 0.015,
            rStart: 0.055,
            rEnd: (full ? 0.22 : 0.18) + strength * (full ? 0.22 : 0.14),
            radius: 0.055,
            softness: 1.9,
            color: pickSynestheticColor(palette, 0, toneShift),
            peakAlpha: peak,
            alpha: peak * 0.78,
            band: 0,
            kind: 'kick',
            age: 0,
            life: 0.68 + strength * 0.38,
            silentTime: 0,
        });
    };

    const spawnSpark = (band, strength, pan, yBias) => {
        const pos = pickPos(band === 2 ? pan * 1.15 : pan, band, yBias);
        const toneShift = (yBias - 0.5) * 1.6 + (random() - 0.5) * 0.8;
        const r = band === 2 ? 0.026 + strength * 0.042 : 0.066 + strength * 0.072;
        const peak = ((band === 2 ? 0.52 : 0.34) + strength * 0.58) * (full ? 1.0 : 0.58);
        pushOrb({
            x: pos.x,
            y: pos.y,
            targetX: pos.x,
            targetY: pos.y,
            vx: (random() - 0.5) * (band === 2 ? 0.038 : 0.022),
            vy: (random() - 0.5) * (band === 2 ? 0.038 : 0.02),
            rStart: r * 0.72,
            rEnd: r * 1.15,
            radius: r * 0.72,
            softness: band === 2 ? 3.2 : 2.2,
            color: pickSynestheticColor(palette, band, toneShift),
            peakAlpha: peak,
            alpha: band === 2 ? peak * 0.65 : 0,
            band,
            kind: 'spark',
            age: 0,
            life: band === 2 ? 0.18 + random() * 0.14 : 0.52 + random() * 0.32,
            silentTime: 0,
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

    function updateVoice(dt, tonalBias, pan, flowSpeed, separation, vibrance) {
        if (!sustainedVoice && liveNorm[1] > 0.14) {
            const pos = pickPos(pan, 1, tonalBias);
            sustainedVoice = {
                x: pos.x,
                y: pos.y,
                targetX: pos.x,
                targetY: pos.y,
                vx: 0,
                vy: 0,
                rStart: 0.06,
                rEnd: 0.18,
                radius: 0.06 + liveNorm[1] * 0.1,
                softness: 2.0,
                color: pickSynestheticColor(palette, 1, tonalBias - 0.5),
                peakAlpha: 0.85,
                alpha: liveNorm[1] * 0.65,
                band: 1,
                kind: 'sustained',
                age: 0,
                life: 999,
                silentTime: 0,
            };
            pushOrb(sustainedVoice);
        } else if (sustainedVoice) {
            if (liveNorm[1] > 0.08) {
                sustainedVoice.silentTime = 0;
                sustainedVoice.age += dt;
                sustainedVoice.targetX = 0.5 + pan * 0.36;
                sustainedVoice.targetY = 0.24 + tonalBias * 0.54;
                const follow = 1 - Math.exp(-dt * 4.5 * flowSpeed);
                sustainedVoice.x += (sustainedVoice.targetX - sustainedVoice.x) * follow;
                sustainedVoice.y += (sustainedVoice.targetY - sustainedVoice.y) * follow;
                // Held high/bright vocal notes ("aaaaaa") swell into a more vivid, luminous color.
                const sepLift = 0.5 + separation * 0.6;
                const vocalLift =
                    Math.max(0, Math.min(1, (tonalBias - 0.44) * 2.2)) *
                    Math.min(1, sustainedVoice.age * 1.4) *
                    sepLift;
                if (vocalLift > 0.08) {
                    const vivid = pickSynestheticColor(palette, 2, (tonalBias - 0.5) * 1.4);
                    const cLerp = 1 - Math.exp(-dt * 3.2);
                    const liftGlow = Math.min(0.45, vocalLift * 0.25 * vibrance);
                    sustainedVoice.color[0] += (Math.min(1, vivid[0] * (1 + liftGlow)) - sustainedVoice.color[0]) * cLerp;
                    sustainedVoice.color[1] += (Math.min(1, vivid[1] * (1 + liftGlow)) - sustainedVoice.color[1]) * cLerp;
                    sustainedVoice.color[2] += (Math.min(1, vivid[2] * (1 + liftGlow)) - sustainedVoice.color[2]) * cLerp;
                }
                const targetR = 0.048 + liveNorm[1] * 0.15 + Math.min(0.06, vocalLift * 0.045);
                const targetA = Math.min(0.94, (liveNorm[1] * 0.9 + vocalLift * 0.18) * (0.78 + vibrance * 0.22));
                const envFollow = 1 - Math.exp(-dt * 15.0);
                sustainedVoice.radius += (targetR - sustainedVoice.radius) * envFollow;
                sustainedVoice.alpha += (targetA - sustainedVoice.alpha) * envFollow;
            } else {
                sustainedVoice.silentTime += dt;
                sustainedVoice.alpha *= Math.exp(-dt * 7.5);
                sustainedVoice.radius *= Math.exp(-dt * 2.2);
                if (sustainedVoice.alpha < 0.008 || sustainedVoice.silentTime > 0.55) {
                    const idx = orbs.indexOf(sustainedVoice);
                    if (idx >= 0) orbs.splice(idx, 1);
                    sustainedVoice = null;
                }
            }
        }
    }

    function react(dt, tuning, rawKick, pan) {
        const { kickBoost, flowSpeed, vibrance, separation } = tuning;
        if (isPlaying) {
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

            // 2) Living sustained voice / mid orb (only in 'full' Now Playing / MiniPlayer)
            const tonalBias = Math.max(
                0.15,
                Math.min(0.85, 0.48 + (liveNorm[2] - liveNorm[0]) * 0.42),
            );
            if (full) updateVoice(dt, tonalBias, pan, flowSpeed, separation, vibrance);

            // Melodic attack sparks
            const midJump = Math.max(0, liveNorm[1] - fastBase[1]);
            if (midJump > 0.11 && liveNorm[1] > 0.18 && cooldown[1] <= 0) {
                spawnSpark(1, Math.min(1, liveNorm[1] * 0.92), pan, tonalBias);
                cooldown[1] = full ? 0.16 : 0.42;
            }

            // 3) Crisp stereo-panned high-band sparkles
            const highJump = Math.max(0, liveNorm[2] - fastBase[2]);
            if (highJump > 0.085 && liveNorm[2] > 0.14 && cooldown[2] <= 0) {
                spawnSpark(2, Math.min(1, liveNorm[2] * 0.98), pan, 0.68 + random() * 0.24);
                cooldown[2] = full ? 0.08 : 0.32;
            }
        } else {
            bassDuckEnv *= Math.exp(-dt * 8.0);
            if (sustainedVoice) {
                sustainedVoice.alpha *= Math.exp(-dt * 7.5);
                if (sustainedVoice.alpha < 0.008) {
                    const idx = orbs.indexOf(sustainedVoice);
                    if (idx >= 0) orbs.splice(idx, 1);
                    sustainedVoice = null;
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
            if (o.kind === 'sustained') {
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
                o.alpha = o.peakAlpha * (0.55 + 0.45 * phase);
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
                const decay = Math.pow(1 - t, 1.85);
                o.radius = o.rStart + (o.rEnd - o.rStart) * explode;
                o.alpha = o.peakAlpha * attack * decay;
            } else {
                const attackEnd = o.band === 2 ? 0.04 : 0.08;
                const env =
                    t < attackEnd
                        ? Math.sin((t / attackEnd) * Math.PI * 0.5)
                        : Math.pow(1 - (t - attackEnd) / (1 - attackEnd), 2.1);
                const grow = 1 - Math.pow(1 - t, 2.5);
                o.radius = o.rStart + (o.rEnd - o.rStart) * grow;
                o.alpha = o.peakAlpha * env;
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
        react(dt, tuning, rawKick, pan);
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
