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
        uniform vec4 uOrbMeta[MAX_ORBS];  // band (0/1/2), isAmbient (0/1), reserved, reserved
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
            mapped = mix(vec3(lum), mapped, 1.18);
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

    interface GlPipeline {
        gl: WebGL2RenderingContext;
        progOrbs: WebGLProgram;
        progBlurH: WebGLProgram;
        progComp: WebGLProgram;
        vao: WebGLVertexArrayObject;
        fboA: { fb: WebGLFramebuffer; tex: WebGLTexture };
        fboB: { fb: WebGLFramebuffer; tex: WebGLTexture };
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
        };
        destroy: () => void;
    }

    function initWebGl2(canvas: HTMLCanvasElement, fboW: number, fboH: number): GlPipeline | null {
        const gl = canvas.getContext('webgl2', {
            alpha: true,
            premultipliedAlpha: true,
            antialias: false,
            depth: false,
            stencil: false,
            powerPreference: 'high-performance',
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
        const vao = gl.createVertexArray();
        if (!progOrbs || !progBlurH || !progComp || !vao) {
            if (progOrbs) gl.deleteProgram(progOrbs);
            if (progBlurH) gl.deleteProgram(progBlurH);
            if (progComp) gl.deleteProgram(progComp);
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
            gl.deleteVertexArray(vao);
            return null;
        }

        return {
            gl,
            progOrbs,
            progBlurH,
            progComp,
            vao,
            fboA,
            fboB,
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
            },
            destroy() {
                gl.deleteFramebuffer(fboA.fb);
                gl.deleteTexture(fboA.tex);
                gl.deleteFramebuffer(fboB.fb);
                gl.deleteTexture(fboB.tex);
                gl.deleteProgram(progOrbs);
                gl.deleteProgram(progBlurH);
                gl.deleteProgram(progComp);
                gl.deleteVertexArray(vao);
            },
        };
    }

    let canvasEl = $state<HTMLCanvasElement | null>(null);
    let palette: HslColor[] = readFallbackPalette();
    let paletteVersion = $state(0);

    function bumpPaletteVersion() {
        paletteVersion = untrack(() => paletteVersion) + 1;
    }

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
        // The Tauri asset protocol sends ACAO; without CORS mode the canvas is
        // tainted and getImageData throws, silently falling back to fake colors.
        img.crossOrigin = 'anonymous';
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

    // Compact FBO dimensions: fast 144Hz GPU bokeh with low Android thermal budget.
    const W = $derived(intensity === 'full' ? 360 : 240);
    const H = $derived(intensity === 'full' ? 210 : 140);

    let rafId = 0;
    let orbs: SynOrb[] = [];
    let sustainedVoice: SynOrb | null = null;
    let lastReducedPaletteVersion = -1;

    $effect(() => {
        const off = isOff;
        const inactive = isHidden || !isFocused;
        const canvas = canvasEl;
        const isPlaying = appStore.playback.isPlaying && !appStore.playback.isPaused;
        const isLight = appStore.effectiveTheme === 'light';
        const reduced = reduceMotion.current;
        const userSubtle = effectiveBloom === 'subtle';
        const full = intensity === 'full' && !userSubtle;
        const width = W;
        const height = H;

        if (off || !canvas) return;

        // Try WebGL2 bokeh pipeline; fall back to Canvas 2D if the context is unavailable.
        // shortcut: if WebGL2 context creation succeeds but shader/FBO setup fails, the
        // canvas cannot switch to 2d and stays blank; recreate the element if that matters.
        const pipe = initWebGl2(canvas, width, height);
        const ctx2d = pipe ? null : canvas.getContext('2d');
        if (!pipe && !ctx2d) return;

        const arrPos = new Float32Array(MAX_ORBS * 4);
        const arrColor = new Float32Array(MAX_ORBS * 4);
        const arrMeta = new Float32Array(MAX_ORBS * 4);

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

        const drawScene = (bassDuck: number, timeSec: number, ambientGain: number) => {
            const subtleScale = userSubtle ? 0.65 : 1.0;
            const opacityScale = (isLight ? 0.44 : full ? 1.0 : 0.64) * subtleScale;
            const ceiling = full ? 0.92 : 0.76;
            const bokehScale = full ? 1.9 : 1.45;
            const aspect = Math.max(0.5, (canvas.clientWidth || width) / Math.max(1, canvas.clientHeight || height));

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
                gl.uniform1f(pipe.locOrbs.duckDepth, full ? 0.98 : 0.55);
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
            return () => {
                pipe?.destroy();
            };
        }

        if (reduced) {
            const ver = paletteVersion;
            if (lastReducedPaletteVersion !== ver) {
                lastReducedPaletteVersion = ver;
                for (let i = 0; i < orbs.length; i++) {
                    orbs[i].color = pickSynestheticColor(palette, orbs[i].band, 0);
                }
            }
            drawScene(0, 0, isPlaying ? 0.85 : 0.65);
            return () => {
                pipe?.destroy();
            };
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
                peakAlpha: (full ? 0.65 : 0.36) + strength * (full ? 0.72 : 0.34),
                alpha: 0,
                band: 0,
                kind: 'kick',
                age: 0,
                life: 0.78 + strength * 0.42,
                silentTime: 0,
            });
        };

        const spawnSpark = (band: 1 | 2, strength: number, pan: number, yBias: number) => {
            const pos = pickPos(pan, band, yBias);
            const toneShift = (yBias - 0.5) * 1.6 + (Math.random() - 0.5) * 0.8;
            const r = band === 2 ? 0.032 + strength * 0.048 : 0.068 + strength * 0.075;
            pushOrb({
                x: pos.x,
                y: pos.y,
                targetX: pos.x,
                targetY: pos.y,
                vx: (Math.random() - 0.5) * (band === 2 ? 0.035 : 0.022),
                vy: (Math.random() - 0.5) * (band === 2 ? 0.035 : 0.02),
                rStart: r * 0.7,
                rEnd: r * 1.15,
                radius: r * 0.7,
                softness: band === 2 ? 2.8 : 2.2,
                color: pickSynestheticColor(palette, band, toneShift),
                peakAlpha: ((band === 2 ? 0.45 : 0.34) + strength * 0.55) * (full ? 1.0 : 0.58),
                alpha: 0,
                band,
                kind: 'spark',
                age: 0,
                life: band === 2 ? 0.22 + Math.random() * 0.18 : 0.55 + Math.random() * 0.35,
                silentTime: 0,
            });
        };

        const bandCeiling = [0.06, 0.06, 0.04];
        const liveNorm = [0, 0, 0];
        const fastBase = [0, 0, 0];
        const cooldown = [0, 0, 0];
        let bassDuckEnv = 0;
        // Ambient immersion stays visible in Home ('subtle') and when paused; recedes cleanly during full playback.
        let ambientGain = isPlaying && full ? 0.0 : 1.0;
        let seenPaletteVersion = untrack(() => paletteVersion);
        let lastTs = performance.now();
        // Soft bokeh does not need 60 fps; 30 halves the canvas updates and the
        // glass backdrop re-blur that each update triggers.
        const frameInterval = 1000 / 30;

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
            const pan = isPlaying ? Math.max(-1, Math.min(1, appStore.playback.stereoPan || 0)) : 0;

            for (let b = 0; b < 3; b++) {
                if (isPlaying) {
                    bandCeiling[b] = Math.max(0.035, bandCeiling[b] * Math.exp(-dt / 4.5));
                    if (rawBands[b] > bandCeiling[b]) {
                        bandCeiling[b] += (rawBands[b] - bandCeiling[b]) * (1 - Math.exp(-dt / 0.06));
                    }
                    const target = Math.min(1, rawBands[b] / bandCeiling[b]);
                    const tau = target > liveNorm[b] ? 0.015 : b === 2 ? 0.08 : 0.12;
                    liveNorm[b] += (target - liveNorm[b]) * (1 - Math.exp(-dt / tau));
                    fastBase[b] += (liveNorm[b] - fastBase[b]) * (1 - Math.exp(-dt / (b === 0 ? 0.12 : 0.14)));
                } else {
                    liveNorm[b] *= Math.exp(-dt * 6.0);
                    fastBase[b] *= Math.exp(-dt * 5.0);
                }
                cooldown[b] = Math.max(0, cooldown[b] - dt);
            }

            // Target ambient bed: 0 during active full playback (AMOLED pure), 0.75 in Home shell, 0.85 when paused.
            const targetAmbient = !isPlaying ? (full ? 0.82 : 0.78) : full ? 0.0 : 0.68;
            ambientGain += (targetAmbient - ambientGain) * (1 - Math.exp(-dt / 0.45));

            if (isPlaying) {
                // 1) Explosive kick / bass (calibrated to 2.00x sensitivity, 98% duck, 80ms release)
                const kickJump = Math.max(0, liveNorm[0] - fastBase[0]);
                if (kickJump > 0.07 && liveNorm[0] > 0.22 && cooldown[0] <= 0) {
                    const strength = Math.min(1, Math.max(0.35, liveNorm[0] * 0.85 + kickJump * 1.1));
                    spawnKick(strength, pan);
                    bassDuckEnv = Math.min(1, Math.max(bassDuckEnv, 0.6 + strength * 0.4));
                    cooldown[0] = full ? 0.13 : 0.28;
                } else {
                    bassDuckEnv *= Math.exp(-dt / 0.08);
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
                            sustainedVoice.targetX = 0.5 + pan * 0.36;
                            sustainedVoice.targetY = 0.24 + tonalBias * 0.54;
                            const follow = 1 - Math.exp(-dt * 4.5);
                            sustainedVoice.x += (sustainedVoice.targetX - sustainedVoice.x) * follow;
                            sustainedVoice.y += (sustainedVoice.targetY - sustainedVoice.y) * follow;
                            const targetR = 0.045 + liveNorm[1] * 0.145;
                            const targetA = Math.min(0.86, liveNorm[1] * 0.9);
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
                if (midJump > 0.12 && liveNorm[1] > 0.2 && cooldown[1] <= 0) {
                    spawnSpark(1, Math.min(1, liveNorm[1] * 0.9), pan, tonalBias);
                    cooldown[1] = full ? 0.17 : 0.45;
                }

                // 3) Ultra-ephemeral stereo highs
                const highJump = Math.max(0, liveNorm[2] - fastBase[2]);
                if (highJump > 0.1 && liveNorm[2] > 0.16 && cooldown[2] <= 0) {
                    spawnSpark(2, Math.min(1, liveNorm[2] * 0.95), pan, 0.68 + Math.random() * 0.24);
                    cooldown[2] = full ? 0.09 : 0.35;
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

            // Advance orbs and prune expired transients.
            let activeTransients = 0;
            for (let i = orbs.length - 1; i >= 0; i--) {
                const o = orbs[i];
                if (o.kind === 'sustained') {
                    activeTransients++;
                    continue;
                }

                if (o.kind === 'ambient') {
                    o.age += dt * (isPlaying ? 0.85 : 0.35);
                    o.x += o.vx * dt;
                    o.y += o.vy * dt;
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
                o.x += o.vx * dt;
                o.y += o.vy * dt;
                if (o.age >= o.life) {
                    orbs.splice(i, 1);
                    continue;
                }

                const t = o.age / o.life;
                if (o.kind === 'kick') {
                    const attack = Math.min(1, t / 0.04);
                    const explode = 1 - Math.pow(1 - t, 4.2);
                    const decay = Math.pow(1 - t, 1.9);
                    o.radius = o.rStart + (o.rEnd - o.rStart) * explode;
                    o.alpha = o.peakAlpha * attack * decay;
                } else {
                    const attackEnd = 0.08;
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

            drawScene(bassDuckEnv, now * 0.001, ambientGain);

            // Stop spinning rAF once paused and settled to save battery on Android/laptop.
            const settled =
                !isPlaying &&
                activeTransients === 0 &&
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
            pipe?.destroy();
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
