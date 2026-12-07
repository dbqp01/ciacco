<script lang="ts">
    import { onDestroy, onMount, untrack } from 'svelte';
    import { MediaQuery } from 'svelte/reactivity';
    import { appStore } from '../stores/app.svelte';
    import type { BloomIntensity } from '../types';

    const reduceMotion = new MediaQuery('(prefers-reduced-motion: reduce)');

    interface Props {
        /** Resolved artwork URL used to extract weighted cover colors. */
        artworkSrc?: string | null;
        /** 'full' for Now Playing / MiniPlayer, 'subtle' for the main collection shell. */
        intensity?: 'full' | 'subtle';
        /** User preference: 'off' | 'subtle' | 'intense'. Defaults to store setting. */
        bloomIntensity?: BloomIntensity;
        /** Extra class for positioning/masking. */
        class?: string;
    }

    let {
        artworkSrc = null,
        intensity = 'full',
        bloomIntensity,
        class: className = '',
    }: Props = $props();

    let effectiveBloom = $derived<BloomIntensity>(
        bloomIntensity ?? appStore.settings.bloomIntensity ?? 'intense',
    );
    let isOff = $derived(effectiveBloom === 'off');
    let isHidden = $state(
        typeof document !== 'undefined' ? document.visibilityState === 'hidden' : false,
    );

    onMount(() => {
        if (typeof document === 'undefined') return;
        const onVis = () => {
            isHidden = document.visibilityState === 'hidden';
        };
        document.addEventListener('visibilitychange', onVis);
        return () => document.removeEventListener('visibilitychange', onVis);
    });

    interface PaletteColor {
        r: number;
        g: number;
        b: number;
        w: number;
    }

    interface BloomOrb {
        x: number;
        y: number;
        vx: number;
        vy: number;
        rMin: number;
        rMax: number;
        age: number;
        life: number;
        alpha: number;
        band: 0 | 1 | 2;
        color: PaletteColor;
    }

    // Shared in-memory cache so re-visiting tracks costs 0ms.
    const paletteCache = new Map<string, PaletteColor[]>();
    const MAX_CACHE = 48;

    function parseHexRgb(raw: string): [number, number, number] | null {
        const str = raw.trim();
        if (!str) return null;
        const rgbMatch = str.match(
            /^rgba?\(\s*([\d.]+)\s*[,\s]\s*([\d.]+)\s*[,\s]\s*([\d.]+)/i,
        );
        if (rgbMatch) {
            const r = Math.round(Number(rgbMatch[1]));
            const g = Math.round(Number(rgbMatch[2]));
            const b = Math.round(Number(rgbMatch[3]));
            if (Number.isFinite(r) && Number.isFinite(g) && Number.isFinite(b)) {
                return [
                    Math.max(0, Math.min(255, r)),
                    Math.max(0, Math.min(255, g)),
                    Math.max(0, Math.min(255, b)),
                ];
            }
        }
        const clean = str.replace(/^#/, '');
        if (/^[0-9a-f]{3}$/i.test(clean)) {
            return [
                parseInt(clean[0] + clean[0], 16),
                parseInt(clean[1] + clean[1], 16),
                parseInt(clean[2] + clean[2], 16),
            ];
        }
        if (/^[0-9a-f]{6,8}$/i.test(clean)) {
            return [
                parseInt(clean.slice(0, 2), 16),
                parseInt(clean.slice(2, 4), 16),
                parseInt(clean.slice(4, 6), 16),
            ];
        }
        return null;
    }

    function readFallbackPalette(): PaletteColor[] {
        const cs = typeof document !== 'undefined' ? getComputedStyle(document.documentElement) : null;
        const lows = parseHexRgb(cs?.getPropertyValue('--bloom-low') ?? '') ?? [82, 118, 224];
        const mids = parseHexRgb(cs?.getPropertyValue('--bloom-mid') ?? '') ?? [142, 86, 212];
        const highs = parseHexRgb(cs?.getPropertyValue('--bloom-high') ?? '') ?? [64, 188, 202];
        return [
            { r: lows[0], g: lows[1], b: lows[2], w: 0.48 },
            { r: mids[0], g: mids[1], b: mids[2], w: 0.32 },
            { r: highs[0], g: highs[1], b: highs[2], w: 0.2 },
        ];
    }

    function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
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

    function hslToRgb(h: number, s: number, l: number): [number, number, number] {
        h = ((h % 360) + 360) % 360 / 360;
        if (s === 0) {
            const v = Math.round(l * 255);
            return [v, v, v];
        }
        const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
        const p = 2 * l - q;
        const hue2rgb = (t: number) => {
            if (t < 0) t += 1;
            if (t > 1) t -= 1;
            if (t < 1 / 6) return p + (q - p) * 6 * t;
            if (t < 1 / 2) return q;
            if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
            return p;
        };
        return [
            Math.round(hue2rgb(h + 1 / 3) * 255),
            Math.round(hue2rgb(h) * 255),
            Math.round(hue2rgb(h - 1 / 3) * 255),
        ];
    }

    function extractWeightedPaletteFromImage(img: HTMLImageElement): PaletteColor[] {
        const S = 44;
        const off = document.createElement('canvas');
        off.width = S;
        off.height = S;
        const ctx = off.getContext('2d', { willReadFrequently: true });
        if (!ctx) return readFallbackPalette();
        ctx.drawImage(img, 0, 0, S, S);

        let data: Uint8ClampedArray;
        try {
            data = ctx.getImageData(0, 0, S, S).data;
        } catch {
            return readFallbackPalette();
        }

        // 24 hue buckets (15° each) weighted by pixel saturation & non-extreme luminance.
        const buckets = Array.from({ length: 24 }, () => ({
            score: 0,
            hSin: 0,
            hCos: 0,
            sSum: 0,
            lSum: 0,
        }));
        let colorfulPixels = 0;

        for (let i = 0; i < data.length; i += 4) {
            if (data[i + 3] < 128) continue;
            const [h, s, l] = rgbToHsl(data[i], data[i + 1], data[i + 2]);
            if (l < 0.08 || l > 0.94 || s < 0.14) continue;
            colorfulPixels++;
            const idx = Math.floor(h / 15) % 24;
            const weight = (0.35 + s * 1.45) * (1 - Math.abs(l - 0.5) * 0.9);
            const b = buckets[idx];
            const rad = (h * Math.PI) / 180;
            b.score += weight;
            b.hSin += Math.sin(rad) * weight;
            b.hCos += Math.cos(rad) * weight;
            b.sSum += s * weight;
            b.lSum += l * weight;
        }

        // Monochrome / B&W covers: calm silver-slate glow instead of invented rainbow colors.
        if (colorfulPixels < 24) {
            return [
                { r: 175, g: 180, b: 192, w: 0.55 },
                { r: 120, g: 126, b: 140, w: 0.3 },
                { r: 215, g: 218, b: 226, w: 0.15 },
            ];
        }

        const candidates = buckets
            .filter((b) => b.score > 0.5)
            .map((b) => {
                let h = (Math.atan2(b.hSin, b.hCos) * 180) / Math.PI;
                if (h < 0) h += 360;
                const s = Math.min(0.92, Math.max(0.42, (b.sSum / b.score) * 1.15));
                const l = Math.min(0.64, Math.max(0.42, b.lSum / b.score));
                const [r, g, bl] = hslToRgb(h, s, l);
                return { h, r, g, b: bl, score: b.score };
            })
            .sort((a, b) => b.score - a.score);

        // Pick up to 6 distinct hues (>= 22° apart) so multi-color covers shine.
        const picked: typeof candidates = [];
        for (const c of candidates) {
            const tooClose = picked.some((p) => {
                const diff = Math.abs(p.h - c.h);
                return Math.min(diff, 360 - diff) < 22;
            });
            if (!tooClose) picked.push(c);
            if (picked.length >= 6) break;
        }

        if (picked.length === 0) return readFallbackPalette();
        const total = picked.reduce((acc, p) => acc + p.score, 0);
        return picked.map((p) => ({
            r: p.r,
            g: p.g,
            b: p.b,
            w: p.score / total,
        }));
    }

    function pickWeightedColor(pal: PaletteColor[]): PaletteColor {
        let roll = Math.random();
        for (const c of pal) {
            roll -= c.w;
            if (roll <= 0) return c;
        }
        return pal[0];
    }

    let canvasEl = $state<HTMLCanvasElement | null>(null);
    let palette: PaletteColor[] = readFallbackPalette();
    let paletteVersion = $state(0);

    function bumpPaletteVersion() {
        paletteVersion = untrack(() => paletteVersion) + 1;
    }

    // Update weighted palette when artwork or theme accent changes.
    $effect(() => {
        if (isOff) return;
        const src = artworkSrc;
        const followCover = appStore.settings.followAlbumCoverColor;
        void appStore.activeAccentColor;
        void appStore.effectiveTheme;

        if (!followCover || !src) {
            palette = readFallbackPalette();
            bumpPaletteVersion();
            return;
        }

        const cached = paletteCache.get(src);
        if (cached) {
            palette = cached;
            bumpPaletteVersion();
            return;
        }

        let cancelled = false;
        const img = new Image();
        img.decoding = 'async';
        img.onload = () => {
            if (cancelled) return;
            const extracted = extractWeightedPaletteFromImage(img);
            if (paletteCache.size >= MAX_CACHE) {
                const firstKey = paletteCache.keys().next().value;
                if (firstKey) paletteCache.delete(firstKey);
            }
            paletteCache.set(src, extracted);
            palette = extracted;
            bumpPaletteVersion();
        };
        img.onerror = () => {
            if (cancelled) return;
            palette = readFallbackPalette();
            bumpPaletteVersion();
        };
        img.src = src;

        return () => {
            cancelled = true;
            img.onload = null;
            img.onerror = null;
        };
    });

    // Low-res canvas dimensions: GPU bilinearly upscales to 144Hz with zero CSS filter:blur().
    const W = $derived(intensity === 'full' ? 320 : 240);
    const H = $derived(intensity === 'full' ? 200 : 150);

    let rafId = 0;
    let orbs: BloomOrb[] = [];
    let lastReducedPaletteVersion = -1;

    $effect(() => {
        const off = isOff;
        const hidden = isHidden;
        const canvas = canvasEl;
        const isPlaying = appStore.playback.isPlaying && !appStore.playback.isPaused;
        const isLight = appStore.effectiveTheme === 'light';
        const reduced = reduceMotion.current;
        const userSubtle = effectiveBloom === 'subtle';
        const full = intensity === 'full' && !userSubtle;
        const width = W;
        const height = H;

        if (off || !canvas) return;
        const ctx = canvas.getContext('2d');
        if (!ctx) return;

        // Seed 3 gentle ambient blooms on first paint so it never starts dead black.
        if (orbs.length === 0) {
            for (let i = 0; i < (full ? 4 : 3); i++) {
                orbs.push({
                    x: (0.18 + i * 0.24 + (Math.random() - 0.5) * 0.1) * width,
                    y: (0.25 + (i % 2) * 0.42 + (Math.random() - 0.5) * 0.1) * height,
                    vx: (Math.random() - 0.5) * 6,
                    vy: (Math.random() - 0.5) * 4,
                    rMin: Math.min(width, height) * (full ? 0.3 : 0.34),
                    rMax: Math.min(width, height) * (full ? 0.62 : 0.68),
                    age: Math.random() * 2,
                    life: 5.2 + Math.random() * 2.4,
                    alpha: full ? 0.36 : 0.22,
                    band: (i % 3) as 0 | 1 | 2,
                    color: pickWeightedColor(palette),
                });
            }
        }

        const drawFrame = (
            eLow: number,
            eMid: number,
            eHigh: number,
            presence: number,
        ) => {
            ctx.globalCompositeOperation = 'source-over';
            ctx.clearRect(0, 0, width, height);
            if (presence <= 0.004) return;

            ctx.globalCompositeOperation = isLight ? 'source-over' : 'lighter';
            const bands = [eLow, eMid, eHigh];
            const subtleScale = userSubtle ? 0.62 : 1.0;
            const themeScale = (isLight ? 0.46 : full ? 1.0 : 0.62) * subtleScale;

            for (const o of orbs) {
                const t = Math.max(0, Math.min(1, o.age / o.life));
                // Smooth inhale (0..0.28), long velvet sustain & exhale (0.28..1).
                const env =
                    t < 0.28
                        ? Math.sin((t / 0.28) * (Math.PI * 0.5))
                        : Math.cos(((t - 0.28) / 0.72) * (Math.PI * 0.5));
                const bEnergy = bands[o.band];
                const radius = (o.rMin + (o.rMax - o.rMin) * (0.45 + 0.55 * env)) * (0.9 + bEnergy * 0.26);
                const alpha = o.alpha * env * presence * themeScale * (0.68 + bEnergy * 0.62);
                if (alpha <= 0.003 || radius <= 2) continue;

                const g = ctx.createRadialGradient(o.x, o.y, 0, o.x, o.y, radius);
                const { r, g: gr, b } = o.color;
                g.addColorStop(0, `rgba(${r},${gr},${b},${(alpha * 0.88).toFixed(3)})`);
                g.addColorStop(0.42, `rgba(${r},${gr},${b},${(alpha * 0.38).toFixed(3)})`);
                g.addColorStop(0.75, `rgba(${r},${gr},${b},${(alpha * 0.1).toFixed(3)})`);
                g.addColorStop(1, `rgba(${r},${gr},${b},0)`);

                ctx.fillStyle = g;
                ctx.beginPath();
                ctx.arc(o.x, o.y, radius, 0, Math.PI * 2);
                ctx.fill();
            }
        };

        // Reduced motion or hidden document: zero rAF loop.
        if (hidden) return;
        if (reduced) {
            const ver = paletteVersion;
            if (lastReducedPaletteVersion !== ver) {
                lastReducedPaletteVersion = ver;
                for (let i = 0; i < orbs.length; i++) {
                    orbs[i].color = pickWeightedColor(palette);
                }
            }
            drawFrame(0.35, 0.3, 0.25, isPlaying ? 0.75 : 0.38);
            return;
        }

        // Pick the darkest empty gap away from active blooms.
        const spawnInGap = (band: 0 | 1 | 2, strength: number) => {
            let bestX = width * 0.5;
            let bestY = height * 0.5;
            let bestScore = -1;
            const tries = 9;
            for (let i = 0; i < tries; i++) {
                const cx = (0.08 + Math.random() * 0.84) * width;
                const cy = (0.08 + Math.random() * 0.84) * height;
                let nearest = Infinity;
                for (const o of orbs) {
                    const d = Math.hypot(cx - o.x, cy - o.y);
                    if (d < nearest) nearest = d;
                }
                if (nearest > bestScore) {
                    bestScore = nearest;
                    bestX = cx;
                    bestY = cy;
                }
            }

            const baseMin = Math.min(width, height);
            // Bass blooms are wider and linger calmly; highs are smaller crisp accents.
            const sizeMult = band === 0 ? 1.18 : band === 1 ? 0.92 : 0.68;
            const life =
                band === 0
                    ? 4.4 + Math.random() * 2.4
                    : band === 1
                      ? 3.4 + Math.random() * 1.8
                      : 2.5 + Math.random() * 1.4;

            orbs.push({
                x: bestX,
                y: bestY,
                vx: (Math.random() - 0.5) * (band === 0 ? 7 : 12),
                vy: (Math.random() - 0.5) * (band === 0 ? 5 : 9),
                rMin: baseMin * 0.18 * sizeMult,
                rMax: baseMin * (0.46 + strength * 0.28) * sizeMult,
                age: 0,
                life,
                alpha: (full ? 0.34 : 0.24) + strength * (full ? 0.26 : 0.14),
                band,
                color: pickWeightedColor(palette),
            });

            const cap = full ? 14 : 8;
            if (orbs.length > cap) orbs.shift();
        };

        let lastTs = performance.now();
        let eLow = 0;
        let eMid = 0;
        let eHigh = 0;
        let slowLow = 0;
        let slowMid = 0;
        let slowHigh = 0;
        let presence = isPlaying ? 0.85 : 0.42;
        let cooldownLow = 0;
        let cooldownMid = 0;
        let cooldownHigh = 0;
        let ambientTimer = 0;
        let seenPaletteVersion = untrack(() => paletteVersion);

        const ease = (cur: number, target: number, dtMs: number, attack: number, release: number) => {
            const tau = target > cur ? attack : release;
            return cur + (target - cur) * (1 - Math.exp(-dtMs / tau));
        };

        const tick = (now: number) => {
            const dtMs = Math.min(64, Math.max(4, now - lastTs));
            const dt = dtMs / 1000;
            lastTs = now;

            // Smoothly re-tint new blooms when cover changes.
            if (seenPaletteVersion !== paletteVersion) {
                seenPaletteVersion = paletteVersion;
                for (let i = 0; i < orbs.length; i++) {
                    orbs[i].color = pickWeightedColor(palette);
                }
            }

            const rawLow = isPlaying ? Math.min(1, Math.pow(appStore.playback.levelLow * 3.8, 0.82)) : 0;
            const rawMid = isPlaying ? Math.min(1, Math.pow(appStore.playback.levelMid * 4.2, 0.84)) : 0;
            const rawHigh = isPlaying ? Math.min(1, Math.pow(appStore.playback.levelHigh * 5.0, 0.86)) : 0;

            eLow = ease(eLow, rawLow, dtMs, 65, 340);
            eMid = ease(eMid, rawMid, dtMs, 70, 300);
            eHigh = ease(eHigh, rawHigh, dtMs, 55, 240);

            // Slower baseline lets both slow-bass swells and fast hits trigger spawns.
            slowLow = ease(slowLow, eLow, dtMs, 420, 900);
            slowMid = ease(slowMid, eMid, dtMs, 380, 820);
            slowHigh = ease(slowHigh, eHigh, dtMs, 320, 700);

            const targetPresence = isPlaying ? 1 : full ? 0.34 : 0.28;
            presence = ease(presence, targetPresence, dtMs, 260, 520);

            cooldownLow = Math.max(0, cooldownLow - dt);
            cooldownMid = Math.max(0, cooldownMid - dt);
            cooldownHigh = Math.max(0, cooldownHigh - dt);
            ambientTimer += dt;

            if (isPlaying) {
                if (eLow > 0.22 && eLow - slowLow > 0.05 && cooldownLow <= 0) {
                    spawnInGap(0, eLow);
                    cooldownLow = full ? 0.55 : 0.95;
                }
                if (eMid > 0.2 && eMid - slowMid > 0.055 && cooldownMid <= 0) {
                    spawnInGap(1, eMid);
                    cooldownMid = full ? 0.65 : 1.15;
                }
                if (eHigh > 0.2 && eHigh - slowHigh > 0.06 && cooldownHigh <= 0) {
                    spawnInGap(2, eHigh);
                    cooldownHigh = full ? 0.72 : 1.3;
                }
                // Keep calm slow tracks alive even without sharp transients.
                if (ambientTimer > (full ? 1.55 : 2.3) && orbs.length < (full ? 8 : 5)) {
                    ambientTimer = 0;
                    spawnInGap(0, Math.max(0.28, eLow));
                }
            }

            // Advance living blooms and prune expired ones.
            for (let i = orbs.length - 1; i >= 0; i--) {
                const o = orbs[i];
                o.age += dt * (isPlaying ? 1 : 0.35);
                o.x += o.vx * dt;
                o.y += o.vy * dt;
                if (o.age >= o.life) {
                    orbs.splice(i, 1);
                }
            }

            // Ensure at least 2 soft ambient blooms remain when resting.
            if (orbs.length < 2) {
                spawnInGap(0, 0.25);
            }

            drawFrame(eLow, eMid, eHigh, presence);

            // Stop spinning rAF once paused and settled to save battery on Android/laptop.
            const settled =
                !isPlaying &&
                eLow < 0.005 &&
                eMid < 0.005 &&
                eHigh < 0.005 &&
                Math.abs(presence - targetPresence) < 0.006;

            if (!settled) {
                rafId = requestAnimationFrame(tick);
            } else {
                rafId = 0;
            }
        };

        rafId = requestAnimationFrame(tick);
        return () => {
            if (rafId) cancelAnimationFrame(rafId);
            rafId = 0;
        };
    });

    onDestroy(() => {
        if (rafId) cancelAnimationFrame(rafId);
    });
</script>

{#if !isOff}
    <canvas
        bind:this={canvasEl}
        class="bloom-canvas {className}"
        width={W}
        height={H}
        aria-hidden="true"
    ></canvas>
{/if}

<style>
    .bloom-canvas {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        pointer-events: none;
        display: block;
    }
</style>
