<script module lang="ts">
    // Parked BloomCanvas canvases keep their WebGL2 context and compiled shaders alive
    // across view swaps. WebView2 spends 100–250 ms compiling these shaders on mount,
    // which stalled every Now Playing transition and any interaction right after it.
    // Bounded: one parked canvas per pipeline variant (intensity + size + power pref).
    interface BloomCacheEntry {
        canvas: HTMLCanvasElement;
        pipe: unknown;
    }
    const bloomGlCache = new Map<string, BloomCacheEntry>();
    let bloomParking: HTMLDivElement | null = null;

    function bloomParkCanvas(canvas: HTMLCanvasElement): void {
        if (typeof document === 'undefined' || !document.body) return;
        if (!bloomParking) {
            bloomParking = document.createElement('div');
            // Kept connected and off-screen so the context is never dropped for being detached.
            bloomParking.style.cssText =
                'position:fixed;left:-20000px;top:0;width:1px;height:1px;overflow:hidden;pointer-events:none;';
            document.body.appendChild(bloomParking);
        }
        bloomParking.appendChild(canvas);
    }
</script>

<script lang="ts">
    import { onDestroy, onMount, untrack } from 'svelte';
    import { MediaQuery } from 'svelte/reactivity';
    import { appStore } from '../stores/app.svelte';
    import { isAndroidUA } from '../mobile';
    import type { BloomIntensity } from '../types';

    const reduceMotion = new MediaQuery('(prefers-reduced-motion: reduce)');

    type BloomStyle = 'bokeh' | 'aurora';

    interface Props {
        /** Resolved artwork URL used to extract weighted cover colors. */
        artworkSrc?: string | null;
        /** 'full' for Now Playing / MiniPlayer, 'subtle' for the main collection shell. */
        intensity?: 'full' | 'subtle';
        /** User preference: 'off' | 'subtle' | 'intense'. Defaults to store setting. */
        bloomIntensity?: BloomIntensity;
        /** Visual style: 'bokeh' or 'aurora'. Defaults to store setting. */
        bloomStyle?: BloomStyle;
        /** Extra class for positioning/masking. */
        class?: string;
    }

    let {
        artworkSrc = null,
        intensity = 'full',
        bloomIntensity,
        bloomStyle,
        class: className = '',
    }: Props = $props();

    let effectiveBloom = $derived<BloomIntensity>(
        bloomIntensity ?? appStore.settings.bloomIntensity ?? 'intense',
    );
    let effectiveStyle = $derived<BloomStyle>(
        bloomStyle ?? appStore.settings.bloomStyle ?? 'bokeh',
    );
    let isLite = $derived(Boolean(appStore.settings.liteMode));
    let isOff = $derived(effectiveBloom === 'off');
    let isHidden = $state(
        typeof document !== 'undefined' ? document.visibilityState === 'hidden' : false,
    );
    let isFocused = $state(typeof document !== 'undefined' ? document.hasFocus() : true);

    onMount(() => {
        if (typeof document === 'undefined') return;
        const onVis = () => {
            isHidden = document.visibilityState === 'hidden';
        };
        const onFocus = () => {
            isFocused = true;
        };
        const onBlur = () => {
            isFocused = false;
        };
        document.addEventListener('visibilitychange', onVis);
        window.addEventListener('focus', onFocus);
        window.addEventListener('blur', onBlur);
        return () => {
            document.removeEventListener('visibilitychange', onVis);
            window.removeEventListener('focus', onFocus);
            window.removeEventListener('blur', onBlur);
        };
    });

    interface HslColor {
        h: number;
        s: number;
        l: number;
        w: number;
    }

    interface SynOrb {
        x: number;
        y: number;
        targetX: number;
        targetY: number;
        vx: number;
        vy: number;
        rStart: number;
        rEnd: number;
        radius: number;
        softness: number;
        color: [number, number, number];
        peakAlpha: number;
        alpha: number;
        band: 0 | 1 | 2;
        kind: 'kick' | 'spark' | 'sustained' | 'ambient';
        age: number;
        life: number;
        silentTime: number;
    }

    const MAX_ORBS = 28;
    const paletteCache = new Map<string, HslColor[]>();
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

    function hslToRgb01(h: number, s: number, l: number): [number, number, number] {
        h = (((h % 360) + 360) % 360) / 360;
        if (s === 0) return [l, l, l];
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
        return [hue2rgb(h + 1 / 3), hue2rgb(h), hue2rgb(h - 1 / 3)];
    }

    function readFallbackPalette(): HslColor[] {
        const cs = typeof document !== 'undefined' ? getComputedStyle(document.documentElement) : null;
        // Theme tokens are authoritative; the neutral defaults only cover a missing root.
        const lows = parseHexRgb(cs?.getPropertyValue('--bloom-low') ?? '') ?? [107, 107, 107];
        const mids = parseHexRgb(cs?.getPropertyValue('--bloom-mid') ?? '') ?? [154, 154, 154];
        const highs = parseHexRgb(cs?.getPropertyValue('--bloom-high') ?? '') ?? [200, 200, 200];
        const [h0, s0, l0] = rgbToHsl(lows[0], lows[1], lows[2]);
        const [h1, s1, l1] = rgbToHsl(mids[0], mids[1], mids[2]);
        const [h2, s2, l2] = rgbToHsl(highs[0], highs[1], highs[2]);
        return [
            { h: h0, s: s0, l: Math.min(0.58, Math.max(0.38, l0)), w: 0.48 },
            { h: h1, s: s1, l: Math.min(0.6, Math.max(0.4, l1)), w: 0.32 },
            { h: h2, s: s2, l: Math.min(0.64, Math.max(0.42, l2)), w: 0.2 },
        ];
    }

    /** Grayscale covers bloom in the theme's own light, never in an invented hue. */
    function readNeutralPalette(): HslColor[] {
        const light =
            typeof document !== 'undefined' &&
            document.documentElement.dataset.theme === 'light';
        const stops = light ? [0.4, 0.48, 0.56] : [0.55, 0.62, 0.68];
        return stops.map((l, index) => ({
            h: 0,
            s: 0,
            l,
            w: [0.48, 0.32, 0.2][index],
        }));
    }

    function extractWeightedPaletteFromImage(img: HTMLImageElement): HslColor[] {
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
            return readNeutralPalette();
        }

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
            return readNeutralPalette();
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
        return picked.map((p) => ({ h: p.h, s: p.s, l: p.l, w: p.score / total }));
    }

    function pickSynestheticColor(
        pal: HslColor[],
        band: 0 | 1 | 2,
        toneShift: number,
    ): [number, number, number] {
        let base: HslColor;
        if (band === 0) {
            base = pal[0];
        } else if (band === 1) {
            base = pal[Math.min(1, pal.length - 1)];
            if (pal.length > 2 && Math.random() < 0.45) {
                base = pal[1 + Math.floor(Math.random() * (pal.length - 1))];
            }
        } else {
            base = pal[Math.min(2, pal.length - 1)];
            if (pal.length > 3 && Math.random() < 0.55) {
                base = pal[2 + Math.floor(Math.random() * (pal.length - 2))];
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

    type AuroraPalette = [
        [number, number, number],
        [number, number, number],
        [number, number, number],
        [number, number, number],
    ];

    function buildAuroraColors(pal: HslColor[], isLight: boolean): AuroraPalette {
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

        const sat = (s: number, boost: number) =>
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

    // --- WebGL2 renderer (transparent premultiplied alpha for AMOLED + Light + BlurredArt) ---
    const VS_QUAD = `#version 300 es
        precision highp float;
        out vec2 vUv;
        void main() {
            vec2 pos = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
            vUv = pos;
            gl_Position = vec4(pos * 2.0 - 1.0, 0.0, 1.0);
        }
    `;

    const FS_BOKEH_ORBS = `#version 300 es
        precision highp float;
        in vec2 vUv;
        out vec4 fragColor;

        const int MAX_ORBS = ${MAX_ORBS};
        uniform vec4 uOrbPos[MAX_ORBS];   // x, y, radius, softness
        uniform vec4 uOrbColor[MAX_ORBS]; // r, g, b, alpha
        uniform vec4 uOrbMeta[MAX_ORBS];  // band (0/1/2), isAmbient (0/1), kickProgress (0..1), reserved
        uniform int uOrbCount;
        uniform float uAspect;
        uniform float uBassDuck;
        uniform float uDuckDepth;

        void main() {
            vec3 bassAcc = vec3(0.0);
            vec3 midAcc = vec3(0.0);
            vec3 highAcc = vec3(0.0);
            vec3 ambientAcc = vec3(0.0);

            for (int i = 0; i < MAX_ORBS; i++) {
                if (i >= uOrbCount) break;

                vec4 pos = uOrbPos[i];
                vec4 col = uOrbColor[i];
                vec4 meta = uOrbMeta[i];
                float alpha = col.a;
                if (alpha <= 0.001) continue;

                vec2 d = vUv - pos.xy;
                d.x *= uAspect;

                float radius = max(0.004, pos.z);
                float bound = radius * 2.4;
                if (abs(d.x) > bound || abs(d.y) > bound) continue;

                float rNorm = length(d) / radius;
                float k = pos.w;
                float core = exp(-rNorm * rNorm * k);
                float halo = exp(-rNorm * rNorm * (k * 0.36)) * 0.34;
                float field = (core * 0.82 + halo) * alpha;
                vec3 contrib = col.rgb * field;

                if (meta.y > 0.5) {
                    ambientAcc += contrib;
                } else if (meta.x < 0.5) {
                    bassAcc += contrib;
                } else if (meta.x < 1.5) {
                    midAcc += contrib;
                } else {
                    highAcc += contrib;
                }
            }

            float duckMid = mix(1.0, max(0.02, 1.0 - uDuckDepth), uBassDuck);
            float duckHigh = mix(1.0, max(0.10, 1.0 - uDuckDepth * 0.78), uBassDuck);
            float duckAmb = mix(1.0, max(0.18, 1.0 - uDuckDepth * 0.65), uBassDuck);

            vec3 sum =
                bassAcc * (1.0 + uBassDuck * 0.45) +
                midAcc * duckMid +
                highAcc * duckHigh +
                ambientAcc * duckAmb;

            fragColor = vec4(sum, 1.0);
        }
    `;

    const FS_BLUR_H = `#version 300 es
        precision highp float;
        in vec2 vUv;
        out vec4 fragColor;
        uniform sampler2D uTex;
        uniform vec2 uDir;

        void main() {
            const float w0 = 0.148;
            const float w1 = 0.136;
            const float w2 = 0.114;
            const float w3 = 0.086;
            const float w4 = 0.056;
            const float w5 = 0.032;
            const float w6 = 0.015;

            vec3 c = texture(uTex, vUv).rgb * w0;
            c += (texture(uTex, vUv + uDir * 1.0).rgb + texture(uTex, vUv - uDir * 1.0).rgb) * w1;
            c += (texture(uTex, vUv + uDir * 2.1).rgb + texture(uTex, vUv - uDir * 2.1).rgb) * w2;
            c += (texture(uTex, vUv + uDir * 3.3).rgb + texture(uTex, vUv - uDir * 3.3).rgb) * w3;
            c += (texture(uTex, vUv + uDir * 4.6).rgb + texture(uTex, vUv - uDir * 4.6).rgb) * w4;
            c += (texture(uTex, vUv + uDir * 6.0).rgb + texture(uTex, vUv - uDir * 6.0).rgb) * w5;
            c += (texture(uTex, vUv + uDir * 7.5).rgb + texture(uTex, vUv - uDir * 7.5).rgb) * w6;
            fragColor = vec4(c, 1.0);
        }
    `;

    const FS_COMPOSITE = `#version 300 es
        precision highp float;
        in vec2 vUv;
        out vec4 fragColor;
        uniform sampler2D uTex;
        uniform vec2 uDir;
        uniform float uCeiling;
        uniform float uTime;
        uniform float uOpacityScale;
        uniform float uVibrance;

        float hash12(vec2 p) {
            vec3 p3 = fract(vec3(p.xyx) * 0.1031);
            p3 += dot(p3, p3.yzx + 33.33);
            return fract((p3.x + p3.y) * p3.z);
        }

        void main() {
            const float w0 = 0.148;
            const float w1 = 0.136;
            const float w2 = 0.114;
            const float w3 = 0.086;
            const float w4 = 0.056;
            const float w5 = 0.032;
            const float w6 = 0.015;

            vec3 col = texture(uTex, vUv).rgb * w0;
            col += (texture(uTex, vUv + uDir * 1.0).rgb + texture(uTex, vUv - uDir * 1.0).rgb) * w1;
            col += (texture(uTex, vUv + uDir * 2.1).rgb + texture(uTex, vUv - uDir * 2.1).rgb) * w2;
            col += (texture(uTex, vUv + uDir * 3.3).rgb + texture(uTex, vUv - uDir * 3.3).rgb) * w3;
            col += (texture(uTex, vUv + uDir * 4.6).rgb + texture(uTex, vUv - uDir * 4.6).rgb) * w4;
            col += (texture(uTex, vUv + uDir * 6.0).rgb + texture(uTex, vUv - uDir * 6.0).rgb) * w5;
            col += (texture(uTex, vUv + uDir * 7.5).rgb + texture(uTex, vUv - uDir * 7.5).rgb) * w6;

            float maxC = max(col.r, max(col.g, col.b));
            if (maxC < 0.0018) {
                fragColor = vec4(0.0);
                return;
            }

            float compressedMax = (maxC * uCeiling) / (maxC + 0.56);
            vec3 mapped = col * (compressedMax / max(maxC, 1e-5));

            float lum = dot(mapped, vec3(0.2126, 0.7152, 0.0722));
            mapped = mix(vec3(lum), mapped, 1.18 * uVibrance);
            mapped = clamp(mapped, 0.0, uCeiling);
            mapped = pow(mapped, vec3(1.06));

            float n1 = hash12(gl_FragCoord.xy + fract(uTime * 13.7));
            float n2 = hash12(gl_FragCoord.xy + fract(uTime * 29.3) + 17.1);
            float dither = (n1 + n2 - 1.0) / 255.0;
            float activeMask = smoothstep(0.002, 0.014, lum);
            mapped = max(vec3(0.0), mapped + dither * activeMask) * uOpacityScale;

            float outAlpha = clamp(max(mapped.r, max(mapped.g, mapped.b)) * 1.18, 0.0, 1.0);
            // Premultiplied alpha: blends cleanly over AMOLED #000, blurred art, and light themes.
            fragColor = vec4(mapped, outAlpha);
        }
    `;

    // Single-pass lava-lamp Aurora: samples distinct vivid pockets of the actual album cover
    // and flows them as living, merging & separating colored liquid blobs (no flat color averaging).
    const FS_AURORA = `#version 300 es
        precision highp float;
        in vec2 vUv;
        out vec4 fragColor;

        uniform sampler2D uCoverTex;
        uniform float uHasCover;
        uniform float uTime;
        uniform float uAspect;
        uniform vec3 uC0;
        uniform vec3 uC1;
        uniform vec3 uC2;
        uniform vec3 uC3;
        uniform vec4 uBands;  // x: kick, y: low, z: mid, w: high
        uniform float uPan;
        uniform vec4 uParams; // x: opacityScale, y: ceiling, z: isLight, w: isFull
        uniform float uVibrance;

        float hash12(vec2 p) {
            vec3 p3 = fract(vec3(p.xyx) * 0.1031);
            p3 += dot(p3, p3.yzx + 33.33);
            return fract((p3.x + p3.y) * p3.z);
        }

        // Sample a localized pocket of the cover with minimal blur so each hue stays vivid & distinct.
        vec3 samplePocket(vec2 uv) {
            vec2 c = clamp(uv, 0.06, 0.94);
            vec3 acc = texture(uCoverTex, c).rgb * 0.52;
            acc += texture(uCoverTex, clamp(c + vec2( 0.032,  0.022), 0.04, 0.96)).rgb * 0.12;
            acc += texture(uCoverTex, clamp(c + vec2(-0.032,  0.022), 0.04, 0.96)).rgb * 0.12;
            acc += texture(uCoverTex, clamp(c + vec2( 0.022, -0.032), 0.04, 0.96)).rgb * 0.12;
            acc += texture(uCoverTex, clamp(c + vec2(-0.022, -0.032), 0.04, 0.96)).rgb * 0.12;
            return acc;
        }

        void main() {
            float kick = uBands.x;
            float low  = uBands.y;
            float mid  = uBands.z;
            float high = uBands.w;
            float isLight = uParams.z;
            float isFull  = uParams.w;
            float t = uTime;

            vec2 uv = vec2(vUv.x, 1.0 - vUv.y);
            vec2 p = (uv - 0.5) * vec2(uAspect, 1.0);

            // Liquid fluid warp so blob boundaries undulate like warm wax in a lava lamp.
            float flow = 0.09 + mid * 0.075;
            vec2 q = vec2(
                sin(p.y * 2.4 + t * 0.65 + cos(p.x * 1.7 - t * 0.42)),
                cos(p.x * 2.1 - t * 0.54 + sin(p.y * 1.9 + t * 0.48))
            );
            vec2 pw = p + q * flow;

            // 4 independent lava-lamp blobs drifting across the viewport in organic Lissajous paths.
            float spreadX = 0.36 * uAspect;
            vec2 b0 = vec2(sin(t * 0.41) * spreadX + uPan * 0.12 * uAspect, cos(t * 0.33) * 0.30 - 0.08);
            vec2 b1 = vec2(cos(t * 0.37 + 1.4) * spreadX,                    sin(t * 0.46 + 0.8) * 0.32 + 0.06);
            vec2 b2 = vec2(sin(t * 0.51 + 2.9) * spreadX * 0.92,             cos(t * 0.43 + 2.1) * 0.34);
            vec2 b3 = vec2(cos(t * 0.47 + 4.3) * spreadX * 0.85 - uPan * 0.18 * uAspect, sin(t * 0.39 + 3.7) * 0.28);

            // Metaball-style soft radial fields: bass/kick swells blobs, mids stretch them.
            float swell = 1.0 + kick * 0.28 + low * 0.14;
            float w0 = exp(-dot(pw - b0, pw - b0) / (0.28 * swell));
            float w1 = exp(-dot(pw - b1, pw - b1) / (0.24 * (1.0 + mid * 0.24)));
            float w2 = exp(-dot(pw - b2, pw - b2) / (0.22 * (1.0 + mid * 0.20)));
            float w3 = exp(-dot(pw - b3, pw - b3) / (0.18 * (1.0 + high * 0.32)));

            // Sharpen blob competition slightly so each lava pocket keeps its own distinct hue!
            float p0 = pow(w0, 1.35) + 0.04;
            float p1 = pow(w1, 1.35) + 0.04;
            float p2 = pow(w2, 1.35) + 0.04;
            float p3 = pow(w3, 1.35) + 0.03;
            float wSum = p0 + p1 + p2 + p3;

            vec3 col;
            if (uHasCover > 0.5) {
                // Each lava blob carries a different real color quadrant of the album cover
                // (slowly touring the cover so every hue—cyan sky, pink, violet, gold—stays vivid).
                vec2 s0 = vec2(0.24 + 0.14 * sin(t * 0.19), 0.24 + 0.14 * cos(t * 0.15));
                vec2 s1 = vec2(0.76 + 0.14 * cos(t * 0.17), 0.28 + 0.14 * sin(t * 0.21));
                vec2 s2 = vec2(0.26 + 0.14 * cos(t * 0.23), 0.74 + 0.14 * sin(t * 0.16));
                vec2 s3 = vec2(0.74 + 0.14 * sin(t * 0.20), 0.72 + 0.14 * cos(t * 0.18));

                vec3 c0 = samplePocket(s0);
                vec3 c1 = samplePocket(s1);
                vec3 c2 = samplePocket(s2);
                vec3 c3 = samplePocket(s3);

                // Liquid carrier + glowing lava blobs blended by normalized metaball weights
                vec3 lava = (c0 * p0 + c1 * p1 + c2 * p2 + c3 * p3) / wSum;
                float blobEnergy = clamp(w0 + w1 + w2 + w3, 0.0, 2.2);
                // Deepen the surrounding liquid so the colored lava pops with rich contrast
                float depthShade = mix(0.42, 1.18, smoothstep(0.18, 1.35, blobEnergy));
                col = lava * depthShade;

                // Musical reactivity: kick warms/brightens core, highs illuminate stereo lava edges
                col *= (0.90 + kick * 0.34 + low * 0.14 + mid * 0.12);
                float highRim = smoothstep(0.35, 0.95, w3 + w1 * 0.4) * high * (isFull > 0.5 ? 0.38 : 0.18);
                col += c3 * highRim;
            } else {
                vec3 lava = (uC0 * p0 + uC1 * p1 + uC2 * p2 + uC3 * p3) / wSum;
                float blobEnergy = clamp(w0 + w1 + w2 + w3, 0.0, 2.2);
                col = lava * mix(0.45, 1.15, smoothstep(0.18, 1.35, blobEnergy)) * (0.90 + kick * 0.28);
            }

            float edgeFade = 1.0 - smoothstep(0.24, 1.38, length((uv - 0.5) * vec2(1.08, 1.04)));
            col *= mix(0.62, 1.0, edgeFade);

            float lum = dot(col, vec3(0.2126, 0.7152, 0.0722));
            float satBoost = ((isLight > 0.5 ? 1.22 : 1.48) + kick * 0.22 + high * 0.18) * uVibrance;
            vec3 mapped = mix(vec3(lum), col, satBoost);

            float ceiling = uParams.y;
            float maxC = max(mapped.r, max(mapped.g, mapped.b));
            if (maxC > 1e-4) {
                float compressedMax = (maxC * ceiling) / (maxC + 0.58);
                mapped *= compressedMax / maxC;
            }
            mapped = clamp(mapped, 0.0, ceiling);
            mapped = pow(mapped, vec3(isLight > 0.5 ? 0.94 : 1.05));

            float n1 = hash12(gl_FragCoord.xy + fract(t * 13.7));
            float n2 = hash12(gl_FragCoord.xy + fract(t * 29.3) + 17.1);
            float dither = (n1 + n2 - 1.0) / 255.0;
            mapped = max(vec3(0.0), mapped + dither) * uParams.x;

            float outAlpha = clamp((isFull > 0.5 ? 0.92 : 0.66) * uParams.x, 0.0, 1.0);
            fragColor = vec4(mapped * outAlpha, outAlpha);
        }
    `;

    interface GlPipeline {
        gl: WebGL2RenderingContext;
        progOrbs: WebGLProgram;
        progBlurH: WebGLProgram;
        progComp: WebGLProgram;
        progAurora: WebGLProgram;
        vao: WebGLVertexArrayObject;
        fboA: { fb: WebGLFramebuffer; tex: WebGLTexture };
        fboB: { fb: WebGLFramebuffer; tex: WebGLTexture };
        coverTex: WebGLTexture;
        fboW: number;
        fboH: number;
        locOrbs: {
            orbPos: WebGLUniformLocation | null;
            orbColor: WebGLUniformLocation | null;
            orbMeta: WebGLUniformLocation | null;
            orbCount: WebGLUniformLocation | null;
            aspect: WebGLUniformLocation | null;
            bassDuck: WebGLUniformLocation | null;
            duckDepth: WebGLUniformLocation | null;
        };
        locBlurH: {
            tex: WebGLUniformLocation | null;
            dir: WebGLUniformLocation | null;
        };
        locComp: {
            tex: WebGLUniformLocation | null;
            dir: WebGLUniformLocation | null;
            ceiling: WebGLUniformLocation | null;
            time: WebGLUniformLocation | null;
            opacityScale: WebGLUniformLocation | null;
            vibrance: WebGLUniformLocation | null;
        };
        locAurora: {
            coverTex: WebGLUniformLocation | null;
            hasCover: WebGLUniformLocation | null;
            time: WebGLUniformLocation | null;
            aspect: WebGLUniformLocation | null;
            c0: WebGLUniformLocation | null;
            c1: WebGLUniformLocation | null;
            c2: WebGLUniformLocation | null;
            c3: WebGLUniformLocation | null;
            bands: WebGLUniformLocation | null;
            pan: WebGLUniformLocation | null;
            params: WebGLUniformLocation | null;
            vibrance: WebGLUniformLocation | null;
        };
        destroy: () => void;
    }

    function initWebGl2(
        canvas: HTMLCanvasElement,
        fboW: number,
        fboH: number,
        powerPreference: WebGLPowerPreference = 'default',
    ): GlPipeline | null {
        const gl = canvas.getContext('webgl2', {
            alpha: true,
            premultipliedAlpha: true,
            antialias: false,
            depth: false,
            stencil: false,
            powerPreference,
        });
        if (!gl) return null;

        const compile = (type: number, src: string) => {
            const sh = gl.createShader(type);
            if (!sh) return null;
            gl.shaderSource(sh, src);
            gl.compileShader(sh);
            if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
                gl.deleteShader(sh);
                return null;
            }
            return sh;
        };

        const createProgram = (vsSrc: string, fsSrc: string) => {
            const vs = compile(gl.VERTEX_SHADER, vsSrc);
            const fs = compile(gl.FRAGMENT_SHADER, fsSrc);
            if (!vs || !fs) {
                if (vs) gl.deleteShader(vs);
                if (fs) gl.deleteShader(fs);
                return null;
            }
            const p = gl.createProgram();
            if (!p) return null;
            gl.attachShader(p, vs);
            gl.attachShader(p, fs);
            gl.linkProgram(p);
            gl.deleteShader(vs);
            gl.deleteShader(fs);
            if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
                gl.deleteProgram(p);
                return null;
            }
            return p;
        };

        const progOrbs = createProgram(VS_QUAD, FS_BOKEH_ORBS);
        const progBlurH = createProgram(VS_QUAD, FS_BLUR_H);
        const progComp = createProgram(VS_QUAD, FS_COMPOSITE);
        const progAurora = createProgram(VS_QUAD, FS_AURORA);
        const vao = gl.createVertexArray();
        if (!progOrbs || !progBlurH || !progComp || !progAurora || !vao) {
            if (progOrbs) gl.deleteProgram(progOrbs);
            if (progBlurH) gl.deleteProgram(progBlurH);
            if (progComp) gl.deleteProgram(progComp);
            if (progAurora) gl.deleteProgram(progAurora);
            if (vao) gl.deleteVertexArray(vao);
            return null;
        }

        const floatExt = gl.getExtension('EXT_color_buffer_float');
        const makeFbo = () => {
            const tryFmt = (internalFmt: number, type: number) => {
                const tex = gl.createTexture();
                if (!tex) return null;
                gl.bindTexture(gl.TEXTURE_2D, tex);
                gl.texImage2D(gl.TEXTURE_2D, 0, internalFmt, fboW, fboH, 0, gl.RGBA, type, null);
                gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
                gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
                gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
                gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
                const fb = gl.createFramebuffer();
                if (!fb) {
                    gl.deleteTexture(tex);
                    return null;
                }
                gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
                gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
                const ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
                gl.bindFramebuffer(gl.FRAMEBUFFER, null);
                if (!ok) {
                    gl.deleteFramebuffer(fb);
                    gl.deleteTexture(tex);
                    return null;
                }
                return { fb, tex };
            };
            if (floatExt) {
                const hdr = tryFmt(gl.RGBA16F, gl.HALF_FLOAT);
                if (hdr) return hdr;
            }
            return tryFmt(gl.RGBA8, gl.UNSIGNED_BYTE);
        };

        const fboA = makeFbo();
        const fboB = makeFbo();
        if (!fboA || !fboB) {
            for (const f of [fboA, fboB]) {
                if (f) {
                    gl.deleteFramebuffer(f.fb);
                    gl.deleteTexture(f.tex);
                }
            }
            gl.deleteProgram(progOrbs);
            gl.deleteProgram(progBlurH);
            gl.deleteProgram(progComp);
            gl.deleteProgram(progAurora);
            gl.deleteVertexArray(vao);
            return null;
        }

        const coverTex = gl.createTexture();
        if (!coverTex) {
            for (const f of [fboA, fboB]) {
                gl.deleteFramebuffer(f.fb);
                gl.deleteTexture(f.tex);
            }
            gl.deleteProgram(progOrbs);
            gl.deleteProgram(progBlurH);
            gl.deleteProgram(progComp);
            gl.deleteProgram(progAurora);
            gl.deleteVertexArray(vao);
            return null;
        }
        gl.bindTexture(gl.TEXTURE_2D, coverTex);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        gl.texImage2D(
            gl.TEXTURE_2D,
            0,
            gl.RGBA,
            1,
            1,
            0,
            gl.RGBA,
            gl.UNSIGNED_BYTE,
            new Uint8Array([16, 16, 20, 255]),
        );

        return {
            gl,
            progOrbs,
            progBlurH,
            progComp,
            progAurora,
            vao,
            fboA,
            fboB,
            coverTex,
            fboW,
            fboH,
            locOrbs: {
                orbPos: gl.getUniformLocation(progOrbs, 'uOrbPos'),
                orbColor: gl.getUniformLocation(progOrbs, 'uOrbColor'),
                orbMeta: gl.getUniformLocation(progOrbs, 'uOrbMeta'),
                orbCount: gl.getUniformLocation(progOrbs, 'uOrbCount'),
                aspect: gl.getUniformLocation(progOrbs, 'uAspect'),
                bassDuck: gl.getUniformLocation(progOrbs, 'uBassDuck'),
                duckDepth: gl.getUniformLocation(progOrbs, 'uDuckDepth'),
            },
            locBlurH: {
                tex: gl.getUniformLocation(progBlurH, 'uTex'),
                dir: gl.getUniformLocation(progBlurH, 'uDir'),
            },
            locComp: {
                tex: gl.getUniformLocation(progComp, 'uTex'),
                dir: gl.getUniformLocation(progComp, 'uDir'),
                ceiling: gl.getUniformLocation(progComp, 'uCeiling'),
                time: gl.getUniformLocation(progComp, 'uTime'),
                opacityScale: gl.getUniformLocation(progComp, 'uOpacityScale'),
                vibrance: gl.getUniformLocation(progComp, 'uVibrance'),
            },
            locAurora: {
                coverTex: gl.getUniformLocation(progAurora, 'uCoverTex'),
                hasCover: gl.getUniformLocation(progAurora, 'uHasCover'),
                time: gl.getUniformLocation(progAurora, 'uTime'),
                aspect: gl.getUniformLocation(progAurora, 'uAspect'),
                c0: gl.getUniformLocation(progAurora, 'uC0'),
                c1: gl.getUniformLocation(progAurora, 'uC1'),
                c2: gl.getUniformLocation(progAurora, 'uC2'),
                c3: gl.getUniformLocation(progAurora, 'uC3'),
                bands: gl.getUniformLocation(progAurora, 'uBands'),
                pan: gl.getUniformLocation(progAurora, 'uPan'),
                params: gl.getUniformLocation(progAurora, 'uParams'),
                vibrance: gl.getUniformLocation(progAurora, 'uVibrance'),
            },
            destroy() {
                gl.deleteFramebuffer(fboA.fb);
                gl.deleteTexture(fboA.tex);
                gl.deleteFramebuffer(fboB.fb);
                gl.deleteTexture(fboB.tex);
                gl.deleteTexture(coverTex);
                gl.deleteProgram(progOrbs);
                gl.deleteProgram(progBlurH);
                gl.deleteProgram(progComp);
                gl.deleteProgram(progAurora);
                gl.deleteVertexArray(vao);
                // Free the GPU context now; repeated NP↔shell swaps otherwise pile up
                // contexts until Chromium starts force-losing the oldest ones.
                gl.getExtension('WEBGL_lose_context')?.loseContext();
            },
        };
    }

    // Plain (not $state): effect A assigns it before glPipe flips, and $state would
    // re-run the mounting effect on its own assignment.
    let canvasEl: HTMLCanvasElement | null = null;
    let hostEl = $state<HTMLElement | null>(null);
    let palette: HslColor[] = readFallbackPalette();
    let paletteVersion = $state(0);
    let coverBlurCanvas: HTMLCanvasElement | null = null;
    let coverTextureReady = $state(false);
    let coverTextureVersion = $state(0);

    function bumpPaletteVersion() {
        paletteVersion = untrack(() => paletteVersion) + 1;
    }

    function updateBlurredCoverSource(img: HTMLImageElement | null) {
        if (!img || typeof document === 'undefined') {
            coverTextureReady = false;
            coverTextureVersion = untrack(() => coverTextureVersion) + 1;
            return;
        }
        if (!coverBlurCanvas) {
            coverBlurCanvas = document.createElement('canvas');
            coverBlurCanvas.width = 64;
            coverBlurCanvas.height = 64;
        }
        const ctx = coverBlurCanvas.getContext('2d');
        if (!ctx) return;
        ctx.clearRect(0, 0, 64, 64);
        // Keep cover pockets crisp & vibrant so lava blobs never average into flat mauve.
        ctx.filter = 'saturate(1.35) contrast(1.08)';
        ctx.drawImage(img, 0, 0, 64, 64);
        ctx.filter = 'none';
        coverTextureReady = true;
        coverTextureVersion = untrack(() => coverTextureVersion) + 1;
    }

    $effect(() => {
        if (isOff || isLite) return;
        const src = artworkSrc;
        const followCover = appStore.settings.followAlbumCoverColor;
        void appStore.activeAccentColor;
        void appStore.effectiveTheme;

        if (!followCover || !src) {
            palette = readFallbackPalette();
            updateBlurredCoverSource(null);
            bumpPaletteVersion();
            return;
        }

        const cached = paletteCache.get(src);
        if (cached) {
            palette = cached;
            bumpPaletteVersion();
        }

        let cancelled = false;
        const img = new Image();
        // The Tauri asset protocol sends ACAO; without CORS mode the canvas is
        // tainted and getImageData throws, silently falling back to fake colors.
        img.crossOrigin = 'anonymous';
        img.decoding = 'async';
        img.onload = () => {
            if (cancelled) return;
            updateBlurredCoverSource(img);
            if (!cached) {
                const extracted = extractWeightedPaletteFromImage(img);
                if (paletteCache.size >= MAX_CACHE) {
                    const firstKey = paletteCache.keys().next().value;
                    if (firstKey) paletteCache.delete(firstKey);
                }
                paletteCache.set(src, extracted);
                palette = extracted;
                bumpPaletteVersion();
            }
        };
        img.onerror = () => {
            if (cancelled) return;
            updateBlurredCoverSource(null);
            if (!cached) {
                palette = readFallbackPalette();
                bumpPaletteVersion();
            }
        };
        img.src = src;

        return () => {
            cancelled = true;
            img.onload = null;
            img.onerror = null;
        };
    });

    // Compact FBO dimensions: smaller on Android to cut mobile GPU fillrate 4x.
    const W = $derived(isAndroidUA ? (intensity === 'full' ? 180 : 120) : intensity === 'full' ? 360 : 240);
    const H = $derived(isAndroidUA ? (intensity === 'full' ? 105 : 70) : intensity === 'full' ? 210 : 140);

    let rafId = 0;
    let orbs: SynOrb[] = [];
    let sustainedVoice: SynOrb | null = null;
    let lastReducedPaletteVersion = -1;
    let glPipe = $state.raw<GlPipeline | null>(null);
    let ctx2dRef = $state.raw<CanvasRenderingContext2D | null>(null);
    let glRestoreTick = $state(0);
    let cachedAspect = 16 / 9;
    let auroraPhase = 0;
    let auroraCur: AuroraPalette = buildAuroraColors(palette, false);
    const bandCeiling = [0.1, 0.09, 0.06];

    const arrPos = new Float32Array(MAX_ORBS * 4);
    const arrColor = new Float32Array(MAX_ORBS * 4);
    const arrMeta = new Float32Array(MAX_ORBS * 4);

    // Keep the WebGL2 pipeline alive across play/pause, focus, theme changes, and view
    // swaps: the canvas is adopted from the parked cache when one exists for this variant.
    $effect(() => {
        const off = isOff || isLite;
        const host = hostEl;
        const width = W;
        const height = H;
        const pref: WebGLPowerPreference =
            isAndroidUA || intensity === 'subtle' ? 'low-power' : 'default';
        void glRestoreTick;

        if (off || !host) {
            canvasEl = null;
            glPipe = null;
            ctx2dRef = null;
            return;
        }

        const key = `bloom:${intensity}:${width}x${height}:${pref}`;
        let cached = bloomGlCache.get(key) ?? null;
        const cachedGl = cached
            ? (cached.canvas.getContext('webgl2') as WebGL2RenderingContext | null)
            : null;
        // A parked context can die while off-screen (GPU reset, driver pressure).
        if (cached && (!cachedGl || cachedGl.isContextLost())) {
            (cached.pipe as GlPipeline).destroy();
            bloomGlCache.delete(key);
            cached = null;
        }

        const canvas = cached?.canvas ?? document.createElement('canvas');
        canvas.width = width;
        canvas.height = height;
        canvas.style.cssText =
            'position:absolute;inset:0;width:100%;height:100%;display:block;pointer-events:none;';
        host.appendChild(canvas);
        canvasEl = canvas;

        const updateAspect = () => {
            cachedAspect = Math.max(
                0.5,
                (canvas.clientWidth || width) / Math.max(1, canvas.clientHeight || height),
            );
        };
        updateAspect();

        let ro: ResizeObserver | null = null;
        if (typeof ResizeObserver !== 'undefined') {
            ro = new ResizeObserver(updateAspect);
            ro.observe(canvas);
        }

        let contextLost = false;
        const onContextLost = (e: Event) => {
            e.preventDefault();
            contextLost = true;
            bloomGlCache.delete(key);
            glPipe = null;
        };
        const onContextRestored = () => {
            glRestoreTick += 1;
        };
        canvas.addEventListener('webglcontextlost', onContextLost);
        canvas.addEventListener('webglcontextrestored', onContextRestored);

        // Try WebGL2 bokeh pipeline; fall back to Canvas 2D if the context is unavailable.
        // shortcut: if WebGL2 context creation succeeds but shader/FBO setup fails, the
        // canvas cannot switch to 2d and stays blank; recreate the element if that matters.
        // A parked canvas already owns its compiled pipeline: adopt it with zero compile.
        // A fresh canvas compiles after the entry animation (dp-view-enter 210 ms /
        // dp-immersion-in 220 ms): compiling inside the slide froze it to ~5 fps in WebView2.
        let pipe: GlPipeline | null = cached ? (cached.pipe as GlPipeline) : null;
        let initTimer: ReturnType<typeof setTimeout> | null = null;
        if (pipe) {
            glPipe = pipe;
            ctx2dRef = null;
        } else {
            initTimer = setTimeout(() => {
                pipe = initWebGl2(canvas, width, height, pref);
                glPipe = pipe;
                ctx2dRef = pipe ? null : canvas.getContext('2d');
            }, 320);
        }

        return () => {
            if (initTimer !== null) clearTimeout(initTimer);
            ro?.disconnect();
            canvas.removeEventListener('webglcontextlost', onContextLost);
            canvas.removeEventListener('webglcontextrestored', onContextRestored);
            if (pipe && !contextLost) {
                bloomGlCache.set(key, { canvas, pipe });
                bloomParkCanvas(canvas);
            } else {
                if (pipe) pipe.destroy();
                canvas.remove();
            }
            glPipe = null;
            ctx2dRef = null;
        };
    });

    // Upload blurred 64x64 cover art to WebGL2 texture whenever the artwork or GL pipeline changes.
    $effect(() => {
        const pipe = glPipe;
        const ready = coverTextureReady;
        void coverTextureVersion;
        if (!pipe || !ready || !coverBlurCanvas) return;
        const { gl } = pipe;
        gl.bindTexture(gl.TEXTURE_2D, pipe.coverTex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, coverBlurCanvas);
    });

    $effect(() => {
        const off = isOff || isLite;
        const inactive = isHidden || !isFocused;
        const canvas = canvasEl;
        const pipe = glPipe;
        const ctx2d = ctx2dRef;
        const isPlaying = appStore.playback.isPlaying && !appStore.playback.isPaused;
        const isLight = appStore.effectiveTheme === 'light';
        const style = effectiveStyle;
        const reduced = reduceMotion.current;
        const userSubtle = effectiveBloom === 'subtle';
        const full = intensity === 'full' && !userSubtle;
        const width = W;
        const height = H;

        if (off || !canvas || (!pipe && !ctx2d)) return;

        let auroraTarget: AuroraPalette = buildAuroraColors(palette, isLight);

        const seedAmbientOrbs = () => {
            const targetAmbient = full ? 3 : 3;
            const existing = orbs.filter((o) => o.kind === 'ambient').length;
            for (let i = existing; i < targetAmbient; i++) {
                const band = (i % 3) as 0 | 1 | 2;
                const x = 0.16 + i * 0.32 + (Math.random() - 0.5) * 0.12;
                const y = 0.24 + (i % 2) * 0.46 + (Math.random() - 0.5) * 0.12;
                orbs.push({
                    x,
                    y,
                    targetX: x,
                    targetY: y,
                    vx: (Math.random() - 0.5) * 0.016,
                    vy: (Math.random() - 0.5) * 0.012,
                    rStart: full ? 0.24 : 0.28,
                    rEnd: full ? 0.36 : 0.4,
                    radius: full ? 0.28 : 0.32,
                    softness: 1.7,
                    color: pickSynestheticColor(palette, band, (Math.random() - 0.5) * 0.5),
                    peakAlpha: full ? 0.34 : 0.26,
                    alpha: full ? 0.3 : 0.24,
                    band,
                    kind: 'ambient',
                    age: Math.random() * 3,
                    life: 7.5 + Math.random() * 3.0,
                    silentTime: 0,
                });
            }
        };

        // Always keep subtle ambient immersion ready for Home/shell and paused states.
        if (orbs.length === 0 || !isPlaying || !full) {
            seedAmbientOrbs();
        }

        const drawScene = (
            bassDuck: number,
            timeSec: number,
            ambientGain: number,
            kickVal: number,
            lowVal: number,
            midVal: number,
            highVal: number,
            panVal: number,
            vibrance: number,
            separation: number,
        ) => {
            const subtleScale = userSubtle ? 0.65 : 1.0;
            const vibOpacity = 0.72 + vibrance * 0.28;
            const opacityScale = Math.min(
                1.15,
                (isLight ? (full ? 0.36 : 0.18) : full ? 1.0 : 0.64) * subtleScale * vibOpacity,
            );
            const ceiling = Math.min(0.96, (full ? 0.92 : 0.76) * (0.88 + vibrance * 0.12));
            const bokehScale = full ? 1.9 : 1.45;
            const aspect = cachedAspect;

            if (style === 'aurora') {
                const auroraOpacity = Math.min(
                    1.0,
                    (isLight ? (full ? 0.42 : 0.2) : full ? 0.96 : 0.56) * subtleScale * vibOpacity,
                );
                if (pipe) {
                    const { gl } = pipe;
                    gl.bindVertexArray(pipe.vao);
                    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
                    gl.viewport(0, 0, canvas.width, canvas.height);
                    gl.useProgram(pipe.progAurora);
                    gl.activeTexture(gl.TEXTURE0);
                    gl.bindTexture(gl.TEXTURE_2D, pipe.coverTex);
                    gl.uniform1i(pipe.locAurora.coverTex, 0);
                    gl.uniform1f(pipe.locAurora.hasCover, coverTextureReady ? 1.0 : 0.0);
                    gl.uniform1f(pipe.locAurora.time, auroraPhase);
                    gl.uniform1f(pipe.locAurora.aspect, aspect);
                    gl.uniform3fv(pipe.locAurora.c0, auroraCur[0]);
                    gl.uniform3fv(pipe.locAurora.c1, auroraCur[1]);
                    gl.uniform3fv(pipe.locAurora.c2, auroraCur[2]);
                    gl.uniform3fv(pipe.locAurora.c3, auroraCur[3]);
                    gl.uniform4f(pipe.locAurora.bands, kickVal, lowVal, midVal, highVal);
                    gl.uniform1f(pipe.locAurora.pan, panVal);
                    gl.uniform4f(
                        pipe.locAurora.params,
                        auroraOpacity,
                        ceiling,
                        isLight ? 1.0 : 0.0,
                        full ? 1.0 : 0.0,
                    );
                    gl.uniform1f(pipe.locAurora.vibrance, vibrance);
                    gl.drawArrays(gl.TRIANGLES, 0, 3);
                    return;
                }

                if (ctx2d) {
                    ctx2d.globalCompositeOperation = 'source-over';
                    ctx2d.clearRect(0, 0, width, height);
                    ctx2d.globalCompositeOperation = isLight ? 'source-over' : 'lighter';
                    const spots: Array<[number, number, number, [number, number, number], number]> = [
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
                    const maxDim = Math.max(width, height);
                    for (const [nx, ny, nr, col, a] of spots) {
                        const alpha = Math.min(1, Math.max(0, a));
                        if (alpha <= 0.004) continue;
                        const cx = nx * width;
                        const cy = ny * height;
                        const r = nr * maxDim;
                        const [cr, cg, cb] = col.map((v) => Math.round(v * 255));
                        const g = ctx2d.createRadialGradient(cx, cy, 0, cx, cy, r);
                        g.addColorStop(0, `rgba(${cr},${cg},${cb},${(alpha * 0.85).toFixed(3)})`);
                        g.addColorStop(0.55, `rgba(${cr},${cg},${cb},${(alpha * 0.28).toFixed(3)})`);
                        g.addColorStop(1, `rgba(${cr},${cg},${cb},0)`);
                        ctx2d.fillStyle = g;
                        ctx2d.beginPath();
                        ctx2d.arc(cx, cy, r, 0, Math.PI * 2);
                        ctx2d.fill();
                    }
                }
                return;
            }

            if (pipe) {
                const { gl } = pipe;
                let activeCount = 0;

                for (let i = 0; i < orbs.length && activeCount < MAX_ORBS; i++) {
                    const o = orbs[i];
                    const a = o.kind === 'ambient' ? o.alpha * ambientGain : o.alpha;
                    if (a <= 0.002) continue;

                    const base = activeCount * 4;
                    arrPos[base] = o.x;
                    arrPos[base + 1] = o.y;
                    arrPos[base + 2] = o.radius;
                    arrPos[base + 3] = o.softness;

                    arrColor[base] = o.color[0];
                    arrColor[base + 1] = o.color[1];
                    arrColor[base + 2] = o.color[2];
                    arrColor[base + 3] = a;

                    arrMeta[base] = o.band;
                    arrMeta[base + 1] = o.kind === 'ambient' ? 1.0 : 0.0;
                    arrMeta[base + 2] = 0;
                    arrMeta[base + 3] = 0;
                    activeCount++;
                }

                gl.bindVertexArray(pipe.vao);

                // Pass 1: bokeh orb field -> fboA
                gl.bindFramebuffer(gl.FRAMEBUFFER, pipe.fboA.fb);
                gl.viewport(0, 0, pipe.fboW, pipe.fboH);
                gl.useProgram(pipe.progOrbs);
                gl.uniform4fv(pipe.locOrbs.orbPos, arrPos);
                gl.uniform4fv(pipe.locOrbs.orbColor, arrColor);
                gl.uniform4fv(pipe.locOrbs.orbMeta, arrMeta);
                gl.uniform1i(pipe.locOrbs.orbCount, activeCount);
                gl.uniform1f(pipe.locOrbs.aspect, aspect);
                gl.uniform1f(pipe.locOrbs.bassDuck, bassDuck);
                // Keep bass ducking subtle when separation is high so mids, vocals & highs stay independent.
                const duckDepth = Math.max(0.02, Math.min(0.65, 0.65 - separation * 0.58));
                gl.uniform1f(pipe.locOrbs.duckDepth, full ? duckDepth : duckDepth * 0.75);
                gl.drawArrays(gl.TRIANGLES, 0, 3);

                const dynBokeh = bokehScale * (1.0 + bassDuck * 0.14);
                const pxX = (dynBokeh * 1.65) / pipe.fboW;
                const pxY = (dynBokeh * 1.65) / pipe.fboH;

                // Pass 2: horizontal bokeh -> fboB
                gl.bindFramebuffer(gl.FRAMEBUFFER, pipe.fboB.fb);
                gl.useProgram(pipe.progBlurH);
                gl.activeTexture(gl.TEXTURE0);
                gl.bindTexture(gl.TEXTURE_2D, pipe.fboA.tex);
                gl.uniform1i(pipe.locBlurH.tex, 0);
                gl.uniform2f(pipe.locBlurH.dir, pxX, 0.0);
                gl.drawArrays(gl.TRIANGLES, 0, 3);

                // Pass 3: vertical bokeh + anti-white + AMOLED dither -> screen
                gl.bindFramebuffer(gl.FRAMEBUFFER, null);
                gl.viewport(0, 0, canvas.width, canvas.height);
                gl.useProgram(pipe.progComp);
                gl.bindTexture(gl.TEXTURE_2D, pipe.fboB.tex);
                gl.uniform1i(pipe.locComp.tex, 0);
                gl.uniform2f(pipe.locComp.dir, 0.0, pxY);
                gl.uniform1f(pipe.locComp.ceiling, ceiling);
                gl.uniform1f(pipe.locComp.time, timeSec);
                gl.uniform1f(pipe.locComp.opacityScale, opacityScale);
                gl.uniform1f(pipe.locComp.vibrance, vibrance);
                gl.drawArrays(gl.TRIANGLES, 0, 3);
                return;
            }

            if (ctx2d) {
                ctx2d.globalCompositeOperation = 'source-over';
                ctx2d.clearRect(0, 0, width, height);
                ctx2d.globalCompositeOperation = isLight ? 'source-over' : 'lighter';
                const minDim = Math.min(width, height);
                for (const o of orbs) {
                    const a = (o.kind === 'ambient' ? o.alpha * ambientGain : o.alpha) * opacityScale;
                    if (a <= 0.004) continue;
                    const cx = o.x * width;
                    const cy = (1 - o.y) * height;
                    const r = o.radius * minDim;
                    const [cr, cg, cb] = o.color.map((v) => Math.round(v * 255));
                    const g = ctx2d.createRadialGradient(cx, cy, 0, cx, cy, r);
                    g.addColorStop(0, `rgba(${cr},${cg},${cb},${(a * 0.85).toFixed(3)})`);
                    g.addColorStop(0.5, `rgba(${cr},${cg},${cb},${(a * 0.3).toFixed(3)})`);
                    g.addColorStop(1, `rgba(${cr},${cg},${cb},0)`);
                    ctx2d.fillStyle = g;
                    ctx2d.beginPath();
                    ctx2d.arc(cx, cy, r, 0, Math.PI * 2);
                    ctx2d.fill();
                }
            }
        };

        if (inactive) {
            return;
        }

        if (reduced) {
            const ver = paletteVersion;
            if (lastReducedPaletteVersion !== ver) {
                lastReducedPaletteVersion = ver;
                for (let i = 0; i < orbs.length; i++) {
                    orbs[i].color = pickSynestheticColor(palette, orbs[i].band, 0);
                }
            }
            auroraCur = buildAuroraColors(palette, isLight);
            const t = appStore.synesthesiaTuning;
            drawScene(0, 0, isPlaying ? 0.85 : 0.65, 0, 0.15, 0.2, 0.1, 0, t.vibrance, t.separation);
            return;
        }

        const pickPos = (pan: number, band: 0 | 1 | 2, yBias: number) => {
            let bestX = 0.5;
            let bestY = yBias;
            let bestScore = -1;
            const pull = Math.abs(pan) > 0.06 ? Math.min(1, Math.abs(pan) * 1.45) : 0;

            for (let i = 0; i < 6; i++) {
                let cx = 0.1 + Math.random() * 0.8;
                let cy = 0.12 + Math.random() * 0.76;
                if (band === 0) {
                    cx = 0.24 + Math.random() * 0.52;
                    cy = 0.22 + Math.random() * 0.54;
                } else {
                    if (pull > 0.02) {
                        const side = pan < 0 ? 0.08 + Math.random() * 0.34 : 0.58 + Math.random() * 0.34;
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
                const score = minD * (0.7 + Math.random() * 0.6);
                if (score > bestScore) {
                    bestScore = score;
                    bestX = cx;
                    bestY = cy;
                }
            }
            return { x: bestX, y: bestY };
        };

        const pushOrb = (orb: SynOrb) => {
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

        const spawnKick = (strength: number, pan: number) => {
            const pos = pickPos(pan * 0.25, 0, 0.44);
            const toneShift = (Math.random() - 0.5) * 1.4;
            const peak = (full ? 0.65 : 0.36) + strength * (full ? 0.72 : 0.34);
            pushOrb({
                x: pos.x,
                y: pos.y,
                targetX: pos.x,
                targetY: pos.y,
                vx: (Math.random() - 0.5) * 0.015,
                vy: (Math.random() - 0.5) * 0.015,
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

        const spawnSpark = (band: 1 | 2, strength: number, pan: number, yBias: number) => {
            const pos = pickPos(band === 2 ? pan * 1.15 : pan, band, yBias);
            const toneShift = (yBias - 0.5) * 1.6 + (Math.random() - 0.5) * 0.8;
            const r = band === 2 ? 0.026 + strength * 0.042 : 0.066 + strength * 0.072;
            const peak = ((band === 2 ? 0.52 : 0.34) + strength * 0.58) * (full ? 1.0 : 0.58);
            pushOrb({
                x: pos.x,
                y: pos.y,
                targetX: pos.x,
                targetY: pos.y,
                vx: (Math.random() - 0.5) * (band === 2 ? 0.038 : 0.022),
                vy: (Math.random() - 0.5) * (band === 2 ? 0.038 : 0.02),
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
                life: band === 2 ? 0.18 + Math.random() * 0.14 : 0.52 + Math.random() * 0.32,
                silentTime: 0,
            });
        };

        const bandFloors = [0.08, 0.07, 0.05];
        const bandContrast = [1.35, 1.25, 1.4];
        const bandRelease = [0.1, 0.13, 0.065];
        const liveNorm = [0, 0, 0];
        const fastBase = [0, 0, 0];
        const cooldown = [0, 0, 0];
        let kickEnv = 0;
        let prevRawKick = 0;
        let bassDuckEnv = 0;
        // Ambient immersion stays visible in Home ('subtle') and when paused; recedes cleanly during full playback.
        let ambientGain = isPlaying && full ? 0.0 : 1.0;
        let seenPaletteVersion = untrack(() => paletteVersion);
        // Desktop: 60 fps in full playback, 24 fps in subtle/paused.
        // Android: 24 fps in full playback, 15 fps in subtle/paused to keep mobile WebView fluid.
        const frameInterval = isAndroidUA
            ? intensity === 'full' && isPlaying
                ? 1000 / 24
                : 1000 / 15
            : intensity === 'full' && isPlaying
              ? 1000 / 60 - 1.5
              : 1000 / 24;
        let lastTs = performance.now() - frameInterval;

        const tick = (now: number) => {
            if (now - lastTs < frameInterval) {
                rafId = requestAnimationFrame(tick);
                return;
            }
            const dtMs = Math.min(64, Math.max(4, now - lastTs));
            const dt = dtMs / 1000;
            lastTs = now;

            if (seenPaletteVersion !== paletteVersion) {
                seenPaletteVersion = paletteVersion;
                auroraTarget = buildAuroraColors(palette, isLight);
                for (let i = 0; i < orbs.length; i++) {
                    orbs[i].color = pickSynestheticColor(palette, orbs[i].band, (Math.random() - 0.5) * 0.6);
                }
            }

            const rawBands = isPlaying
                ? [
                      Math.max(0, appStore.playback.levelLow || 0),
                      Math.max(0, appStore.playback.levelMid || 0),
                      Math.max(0, appStore.playback.levelHigh || 0),
                  ]
                : [0, 0, 0];
            const rawKick = isPlaying
                ? Math.max(0, Math.min(1, appStore.playback.kickImpulse || 0))
                : 0;
            const pan = isPlaying ? Math.max(-1, Math.min(1, appStore.playback.stereoPan || 0)) : 0;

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

            // Target ambient bed: 0 during active full playback (AMOLED pure), 0.75 in Home shell, 0.85 when paused.
            const targetAmbient = !isPlaying ? (full ? 0.82 : 0.78) : full ? 0.0 : 0.68;
            ambientGain += (targetAmbient - ambientGain) * (1 - Math.exp(-dt / 0.45));

            const tuning = appStore.synesthesiaTuning;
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

                const settled =
                    !isPlaying &&
                    kickEnv < 0.005 &&
                    liveNorm[0] < 0.005 &&
                    liveNorm[1] < 0.005 &&
                    liveNorm[2] < 0.005 &&
                    auroraColorDelta < 0.004;

                if (!settled) {
                    rafId = requestAnimationFrame(tick);
                } else {
                    rafId = 0;
                }
                return;
            }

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
                if (full) {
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

                // Melodic attack sparks
                const midJump = Math.max(0, liveNorm[1] - fastBase[1]);
                if (midJump > 0.11 && liveNorm[1] > 0.18 && cooldown[1] <= 0) {
                    spawnSpark(1, Math.min(1, liveNorm[1] * 0.92), pan, tonalBias);
                    cooldown[1] = full ? 0.16 : 0.42;
                }

                // 3) Crisp stereo-panned high-band sparkles
                const highJump = Math.max(0, liveNorm[2] - fastBase[2]);
                if (highJump > 0.085 && liveNorm[2] > 0.14 && cooldown[2] <= 0) {
                    spawnSpark(2, Math.min(1, liveNorm[2] * 0.98), pan, 0.68 + Math.random() * 0.24);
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
                        o.color = pickSynestheticColor(palette, o.band, (Math.random() - 0.5) * 0.5);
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

            // Stop spinning rAF once paused and settled to save battery on Android/laptop.
            const settled =
                !isPlaying &&
                activeTransients === 0 &&
                kickEnv < 0.005 &&
                liveNorm[0] < 0.005 &&
                liveNorm[1] < 0.005 &&
                liveNorm[2] < 0.005 &&
                Math.abs(ambientGain - targetAmbient) < 0.01;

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

{#if !isOff && isLite}
    <div
        class="bloom-lite-wash {className}"
        class:subtle={intensity === 'subtle'}
        aria-hidden="true"
    ></div>
{:else if !isOff}
    <div
        bind:this={hostEl}
        class="bloom-canvas {className}"
        class:ready={glPipe !== null || ctx2dRef !== null}
        aria-hidden="true"
    ></div>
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

    /* The pipeline may initialize after the view-entry animation; fade the bloom in
       instead of popping it, and never paint an empty (black) first frame. */
    .bloom-canvas > :global(canvas) {
        opacity: 0;
        transition: opacity 480ms var(--ease-out-quart);
    }

    .bloom-canvas.ready > :global(canvas) {
        opacity: 1;
    }

    .bloom-lite-wash {
        position: absolute;
        inset: 0;
        pointer-events: none;
        opacity: 0.56;
        background:
            radial-gradient(52% 58% at 24% 34%, var(--bloom-low), transparent 72%),
            radial-gradient(48% 54% at 74% 62%, var(--bloom-mid), transparent 74%),
            radial-gradient(42% 46% at 62% 24%, var(--bloom-high), transparent 76%);
    }

    .bloom-lite-wash.subtle {
        opacity: 0.34;
    }

    :global(:root[data-theme='light']) .bloom-lite-wash {
        opacity: 0.24;
    }

    :global(:root[data-theme='light']) .bloom-lite-wash.subtle {
        opacity: 0.16;
    }
</style>
