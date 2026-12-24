package io.ciacco.app.ui.components

import android.graphics.RuntimeShader
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.FloatState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import io.ciacco.app.ui.theme.BloomPalette
import io.ciacco.app.ui.theme.CiaccoTheme
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive

/**
 * Ciacco v6 signature atmospheric AGSL shader (Android 13+ / API 33+).
 *
 * Implements the 3 real desktop modes from `SynesthesiaField.qml` / `syn_orbs.frag` / `syn_ink.frag`:
 * - **Sinestesia (`bokeh`)**: 6 layered organic luminous bokeh orbs with soft optical halos,
 *   warm iris rims on sustained energy, deep album wash, and anti-banding triangular dither.
 * - **Lava (`lava`)**: 6 molten metaball convection lenses (`1 / (1 + q*(1 + 0.36*q))`) with
 *   slow fluid domain warp, weighted pigment fusion, pearlescent rims, and flowing strata veins.
 * - **Rorschach (`rorschach`)**: Smooth bilateral symmetry fold (`sqrt(x*x + eps)`), rotated
 *   3-octave domain-warped FBM ink flow, mirrored pigment stains, capillary paper-break veins,
 *   and luminous wet borders.
 *
 * Performance design for 120 Hz OLED panels (e.g. MediaTek Dimensity 7200-Ultra @ 1220x2712):
 * - Rasterized at 1/4 resolution inside a persistent Offscreen RenderNode (16x fewer shaded
 *   pixels) and bilinearly upscaled by HWUI for velvety, genuine wide-radius blur.
 * - Zero `RenderNode` recreation and zero black flash on track change: palette colors glide
 *   smoothly via `animateColorAsState(650ms, EaseInOut)` read strictly inside the draw phase.
 * - Mode switches crossfade smoothly via `uStyleWeights` while running only active modes.
 * - Always returns opaque alpha (`1.0`) so underlying screens can never bleed through.
 * - Locked to ~60 fps (`delay(14L)` + `withFrameNanos`) with 0% CPU/GPU when paused or stopped.
 * - Strictly ascending `smoothstep(low, high, x)` bounds for MediaTek/Mali SkSL safety.
 */
private const val COVER_BLOOM_AGSL = """
uniform float2 uResolution;
uniform float uTime;
uniform float uEnergy;
uniform float uMid;
uniform float uHigh;
uniform float uKick;
uniform float uIntensity;
uniform float uDark;
uniform float3 uStyleWeights; // x = Sinestesia (Bokeh), y = Lava, z = Rorschach
// Precomputed orbiting centers/radii on CPU (saves millions of sin/cos ops per frame).
uniform float4 uLobe0; // x, y, radiusX, radiusY
uniform float4 uLobe1;
uniform float4 uLobe2;
uniform float4 uLobe3;
uniform float4 uLobe4;
uniform float4 uLobe5;
layout(color) uniform half4 uColor1;
layout(color) uniform half4 uColor2;
layout(color) uniform half4 uColor3;
layout(color) uniform half4 uAccent;
layout(color) uniform half4 uBase;

float hash12(float2 p) {
    float3 p3 = fract(float3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float vnoise(float2 p) {
    float2 i = floor(p);
    float2 f = fract(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + float2(1.0, 0.0));
    float c = hash12(i + float2(0.0, 1.0));
    float d = hash12(i + float2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float inkFbm(float2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 3; i++) {
        v += a * vnoise(p);
        p = float2(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y) * 2.03 + float2(1.7, 9.2);
        a *= 0.5;
    }
    return v;
}

float bokehOrb(float2 p, float4 lobe, float softness, float irisGain, out float irisOut) {
    float2 d = p - lobe.xy;
    float r = max(0.06, lobe.z);
    float dist2 = dot(d, d);
    float rn2 = dist2 / (r * r);
    // Soft luminous core + generous optical bokeh halo
    float core = exp(-rn2 * softness);
    float halo = exp(-rn2 * (softness * 0.30)) * 0.52;
    // Delicate optical iris ring when sustained energy blooms the lens
    float rn = sqrt(rn2 + 0.0001);
    float offset = rn - 0.86;
    irisOut = exp(-offset * offset * 34.0) * irisGain;
    return core * 0.88 + halo;
}

float3 evalBokeh(
    float2 uv,
    float2 p,
    float3 base,
    float3 c1,
    float3 c2,
    float3 c3,
    float3 accent
) {
    float t = uTime;
    float bass = uEnergy;
    float kick = uKick;
    float duckMid = mix(1.0, 0.86, kick);
    float duckHigh = mix(1.0, 0.80, kick);

    // Subtle organic wave drift on the coordinate field so orbs breathe like molten glass lenses.
    float2 wp = p + float2(
        sin(p.y * 2.0 + t * 0.28),
        cos(p.x * 1.8 - t * 0.24)
    ) * (0.045 + bass * 0.025);

    float i0 = 0.0;
    float i1 = 0.0;
    float i2 = 0.0;
    float i3 = 0.0;
    float i4 = 0.0;
    float i5 = 0.0;

    float irisMid = (0.14 + uMid * 0.30) * smoothstep(0.06, 0.55, uEnergy + uMid);
    float irisHi = (0.12 + uHigh * 0.26) * smoothstep(0.04, 0.50, uHigh + uMid);

    float b0 = bokehOrb(wp, uLobe0, 1.95, 0.0, i0);         // Deep bass anchor
    float b1 = bokehOrb(wp, uLobe1, 2.20, irisMid + 0.16, i1); // Mid hero lens
    float b2 = bokehOrb(wp, uLobe2, 2.40, irisHi + 0.14, i2);  // High shimmer orb
    float b3 = bokehOrb(wp, uLobe3, 1.65, 0.0, i3);         // Broad ambient bloom
    float b4 = bokehOrb(wp, uLobe4, 2.65, irisMid * 0.8 + 0.12, i4);
    float b5 = bokehOrb(wp, uLobe5, 1.85, 0.0, i5);         // Bottom valley echo

    float3 sum = float3(0.0);
    // Low/bass orbs swell on kicks
    float bassGain = (1.06 + kick * 0.40 + bass * 0.24);
    sum += c1 * ((b0 * 0.88 + b3 * 0.56) * bassGain);
    sum += c2 * ((b1 * 0.92 + b4 * 0.58 + (i1 + i4) * 0.52) * duckMid);
    sum += c3 * ((b2 * 0.82 + b5 * 0.54 + i2 * 0.44) * duckHigh);
    sum += accent * ((i1 + i2) * 0.34 + b4 * 0.20 * (0.45 + uHigh));

    // Darker velvety bed so luminous bokeh spheres pop sharply even over bright yellow covers.
    float bedGrad = clamp(0.20 + 0.58 * (1.0 - uv.y) + 0.14 * sin(p.x * 2.2 + t * 0.18), 0.0, 1.0);
    float3 bed = mix(c3, mix(c1, c2, 0.45), bedGrad) * (uDark > 0.5 ? 0.16 : 0.18);

    float3 raw = bed + sum * 0.76;
    // Soft tone curve matching desktop syn_comp.frag so highlights stay luminous without clipping white text.
    float maxC = max(raw.r, max(raw.g, raw.b));
    float ceiling = uDark > 0.5 ? 0.86 : 0.92;
    float mappedMax = (maxC * ceiling) / (maxC + 0.56);
    float3 mapped = raw * (mappedMax / max(maxC, 0.0001));
    float lum = dot(mapped, float3(0.2126, 0.7152, 0.0722));
    mapped = max(float3(0.0), mix(float3(lum), mapped, uDark > 0.5 ? 1.24 : 1.08));

    // Subtle vertical readability falloff so bottom controls sit crisply while color stays alive.
    float topToBottom = mix(0.68, 1.0, 1.0 - smoothstep(0.18, 1.08, uv.y));
    float3 outCol = mix(base, mix(base, mapped, 0.94), topToBottom * uIntensity);
    if (uDark > 0.5) {
        // Gentle glare cap keeps white lyrics and transport icons ultra-legible over bright yellow/green covers.
        float glare = sqrt(dot(outCol * outCol, float3(0.2126, 0.7152, 0.0722)) + 0.00001);
        outCol *= min(1.0, 0.48 / max(0.001, glare));
    }
    return clamp(outCol, 0.0, 1.0);
}

float lavaLens(float2 uv, float4 l) {
    float2 d = (uv - l.xy) / max(l.zw, float2(0.04));
    float q = dot(d, d);
    return 1.0 / (1.0 + q * (1.0 + 0.36 * q));
}

float3 evalLava(
    float2 uv,
    float2 p,
    float3 base,
    float3 c1,
    float3 c2,
    float3 c3,
    float3 accent
) {
    float t = uTime * 0.48;
    // Domain convection warp inspired directly by desktop syn_ink.frag.
    float2 wuv = uv;
    float heat = 0.048 + uEnergy * 0.024;
    wuv.x += heat * sin(uv.y * 5.8 + t * 0.78) + 0.022 * sin(uv.y * 11.5 - t * 0.58);
    wuv.y += heat * sin(uv.x * 6.4 - t * 0.70) + 0.018 * sin(uv.x * 12.2 + t * 0.92)
           + 0.020 * uKick * cos(uv.x * 15.0 - t) * smoothstep(0.32, 0.96, uv.y);

    // Map CPU-precomputed aspect-centered lobes into portrait-friendly [0..1] convection coords
    // while scaling X radius by aspectScale so molten bulbs stay lush and organic (never skinny ovals).
    float invAspect = uResolution.y / max(uResolution.x, 1.0);
    float2 centerScale = float2(invAspect * 0.68, 0.96);
    float2 radScale = float2(invAspect * 0.40, 0.42);
    float4 l0 = float4(uLobe0.xy * centerScale + 0.5, uLobe0.zw * radScale * 1.06);
    float4 l1 = float4(uLobe1.xy * centerScale + 0.5, uLobe1.zw * radScale * 1.10);
    float4 l2 = float4(uLobe2.xy * centerScale + 0.5, uLobe2.zw * radScale * 0.98);
    float4 l3 = float4(uLobe3.xy * centerScale + 0.5, uLobe3.zw * radScale * 1.14);
    float4 l4 = float4(uLobe4.xy * centerScale + 0.5, uLobe4.zw * radScale * 0.90);
    float4 l5 = float4(uLobe5.xy * centerScale + 0.5, uLobe5.zw * radScale * 1.02);

    float r0 = lavaLens(wuv, l0);
    float r1 = lavaLens(wuv, l1);
    float r2 = lavaLens(wuv, l2);
    float r3 = lavaLens(wuv, l3);
    float r4 = lavaLens(wuv, l4);
    float r5 = lavaLens(wuv, l5);

    float density = r0 + r1 + r2 + r3 + r4 + r5;
    float3 pigment = (c1 * (r0 + 0.58 * r3)
                    + c2 * (r1 + 0.42 * r3)
                    + c3 * (r2 + 0.50 * r5)
                    + accent * (r4 + 0.50 * r5)) / max(0.001, density);

    float cut = 0.80 - uEnergy * 0.10 - uKick * 0.06;
    float edge = density - cut;
    float pool = smoothstep(-0.20, 0.12, edge);
    float rim = exp(-abs(edge) * 12.5);
    float glow = smoothstep(0.10, max(0.16, cut), density);

    float current = wuv.x * 5.6 + wuv.y * 8.4 - t;
    float pearl = 0.5 + 0.5 * cos(current);
    float strata = pow(max(0.5 + 0.5 * cos(density * 26.0 + current * 0.48), 0.0001), 4.0);
    float veins = strata * 0.30 * pool * (0.45 + 0.55 * pearl);

    // Deeper valley bath creates crisp contrast against glowing molten lava bulbs.
    float drift = clamp(0.22 + 0.52 * wuv.y + 0.17 * sin(wuv.x * 4.2 - wuv.y * 2.7 + t * 0.23), 0.0, 1.0);
    float3 bath = mix(mix(c2, accent, 0.22), mix(c3, c1, 0.52), drift);
    float bathPeak = max(0.14, max(bath.r, max(bath.g, bath.b)));
    bath = mix(bath, bath * (0.20 / bathPeak), 0.48);
    bath = mix(bath, pigment, 0.24 * glow);
    float veil = (uDark > 0.5 ? 0.16 : 0.18) + 0.07 * glow + 0.04 * sin(wuv.x * 5.2 + wuv.y * 2.6 + t * 0.26);
    float3 bed = bath * veil;

    float highlight = rim * (0.34 + 0.58 * pearl) + veins * 1.05;
    float3 hue = pigment * (0.14 * glow + (0.64 + 0.22 * pearl) * pool);
    hue += mix(pigment, accent, 0.36) * highlight;

    float lum = dot(hue, float3(0.2126, 0.7152, 0.0722));
    hue = max(float3(0.0), mix(float3(lum), hue, uDark > 0.5 ? 1.32 : 1.12));
    hue *= 0.72 + uEnergy * 0.26 + uKick * 0.16;

    float3 combined = mix(base, bed + hue, uIntensity);
    if (uDark > 0.5) {
        float glare = sqrt(dot(combined * combined, float3(0.2126, 0.7152, 0.0722)) + 0.00001);
        combined *= min(1.0, 0.44 / max(0.001, glare));
    }
    return clamp(combined, 0.0, 1.0);
}

float inkStain(float2 p, float2 center, float2 radii, float width) {
    float2 d = (p - center) / max(float2(0.04), radii * float2(width, 0.86));
    return exp(-dot(d, d));
}

float3 evalRorschach(
    float2 uv,
    float2 p,
    float3 base,
    float3 c1,
    float3 c2,
    float3 c3,
    float3 accent
) {
    float t = uTime * 0.36;
    float aspect = uResolution.x / max(uResolution.y, 1.0);
    // Smooth bilateral fold from desktop syn_orbs.frag (zero hard seam down the center).
    float2 sp = float2(sqrt(p.x * p.x + 0.0008), p.y);
    float2 flow = sp * 1.45;
    float2 q = float2(
        inkFbm(flow * 1.40 + t * float2(-0.11, 0.18)),
        inkFbm(flow * 1.40 + float2(4.3, 1.9) + t * float2(-0.08, 0.14))
    );
    float2 r = float2(
        inkFbm(flow * 1.80 + q * 1.60 + t * float2(-0.14, 0.22)),
        inkFbm(flow * 1.80 + float2(q.y, -q.x) * 1.60 + float2(6.7, 3.1 + t * 0.16))
    );
    float2 wp = sp + (r - 0.44) * (0.28 + uMid * 0.16);

    // Fine marbled capillaries carried by the flow.
    float2 fibres = sp * float2(6.8, 5.6) + 3.2 * r + float2(-0.15, 0.20) * t;
    float grain = inkFbm(fibres);
    float fleck = vnoise(fibres * 2.1 + q * 3.4);
    wp += float2(grain - 0.44, fleck - 0.5) * float2(0.055, 0.020);

    float pressure = 0.62 + 0.26 * uEnergy + 0.18 * uKick;

    // 6 mirrored ink stains anchored smoothly around the vertical symmetry axis
    // with sculpted negative space so the butterfly silhouette reads clearly on portrait OLED.
    float s0 = inkStain(wp, float2(0.06 + 0.05 * sin(t * 0.35), -0.22 + 0.07 * cos(t * 0.27)), uLobe0.zw * 0.46, pressure);
    float s1 = inkStain(wp, float2(0.14 + 0.06 * cos(t * 0.31),  0.00 + 0.08 * sin(t * 0.23)), uLobe1.zw * 0.44, pressure);
    float s2 = inkStain(wp, float2(0.08 + 0.05 * sin(t * 0.41),  0.22 + 0.08 * cos(t * 0.29)), uLobe2.zw * 0.42, pressure * 0.90);
    float s3 = inkStain(wp, float2(0.19 + 0.04 * cos(t * 0.22), -0.10 + 0.10 * sin(t * 0.19)), uLobe3.zw * 0.38, 0.72);
    float s4 = inkStain(wp, float2(0.04 + 0.03 * sin(t * 0.48),  0.06 + 0.05 * cos(t * 0.36)), uLobe4.zw * 0.36, pressure * 0.95);
    float s5 = inkStain(wp, float2(0.16 + 0.05 * sin(t * 0.25),  0.18 + 0.07 * cos(t * 0.33)), uLobe5.zw * 0.34, 0.68);

    float density = 0.48 * (s0 + s1 + s2 * 0.92 + s3 * 0.78 + s4 * 0.85 + s5 * 0.65);
    float3 tint = (c1 * (s0 + 0.7 * s4)
                 + c2 * (s1 + 0.6 * s3)
                 + c3 * (s2 + 0.8 * s5)
                 + accent * (0.25 * s4)) / max(0.08, s0 + s1 + s2 + s3 + s4 + s5);

    float n = 0.5 * (r.x + r.y);
    float radialDist = length(sp * float2(0.76, 1.02)) / max(aspect, 0.45);
    float falloff = 1.0 - smoothstep(0.28, 1.06, radialDist);
    density *= (0.78 + 0.56 * n);
    float fringe = smoothstep(0.01, 0.14, density);
    float dry = (grain - 0.44) * 0.36 + (fleck - 0.5) * 0.06;
    density += ((n - 0.46) * 0.24 + dry) * falloff * fringe;

    // Sculpted paper breaks & high-contrast inkblot silhouette so symmetry pops unmistakably.
    float vein = abs(grain + 0.30 * n - 0.57);
    density *= mix(0.28 + 0.26 * uEnergy, 1.0, smoothstep(0.022, 0.105, vein));

    float contour = pow(max(0.5 + 0.5 * sin(length(r) * 14.0 + density * 7.2 - t * 1.2), 0.0001), 2.0);
    float3 body = mix(c1 * 0.10, tint * (0.86 + uMid * 0.34), 0.32 + 0.68 * contour);
    body = mix(body, c1 * 0.04, smoothstep(0.42, 0.86, density) * 0.52);

    // Distinct wet luminous ink perimeter.
    float wet = smoothstep(0.18, 0.28, density) * (1.0 - smoothstep(0.28, 0.40, density));
    float dots = smoothstep(0.80, 0.96, fleck) * fringe * (1.0 - smoothstep(0.24, 0.36, density));
    float3 wetLight = mix(tint, accent, 0.42) * wet * (0.82 + uHigh * 0.26 + uKick * 0.22);
    wetLight += accent * (0.30 * dots + 0.18 * uKick * smoothstep(0.12, 0.36, density));

    // Deeper negative space paper wash so the mirrored Rorschach butterfly reads instantly.
    float3 paperWash = mix(base, c1 * (uDark > 0.5 ? 0.08 : 0.10) + c2 * (uDark > 0.5 ? 0.06 : 0.08), 0.48 * falloff);
    float3 inkRgb = mix(paperWash, body, smoothstep(0.18, 0.32, density)) + wetLight;

    float peak = max(inkRgb.r, max(inkRgb.g, inkRgb.b));
    inkRgb *= 1.15 / (peak + 0.48);
    float lum = dot(inkRgb, float3(0.2126, 0.7152, 0.0722));
    inkRgb = max(float3(0.0), mix(float3(lum), inkRgb, uDark > 0.5 ? 1.38 : 1.12));

    float3 combined = mix(base, inkRgb, uIntensity);
    if (uDark > 0.5) {
        float glare = sqrt(dot(combined * combined, float3(0.2126, 0.7152, 0.0722)) + 0.00001);
        combined *= min(1.0, 0.45 / max(0.001, glare));
    }
    return clamp(combined, 0.0, 1.0);
}

half4 main(float2 fragCoord) {
    float2 res = max(uResolution, float2(1.0));
    float2 uv = fragCoord / res;
    float aspect = res.x / res.y;
    float2 p = (uv - 0.5) * float2(aspect, 1.0);

    float3 c1 = float3(uColor1.rgb);
    float3 c2 = float3(uColor2.rgb);
    float3 c3 = float3(uColor3.rgb);
    float3 accent = float3(uAccent.rgb);
    float3 base = float3(uBase.rgb);

    float3 col = float3(0.0);
    float totalW = 0.0;

    if (uStyleWeights.x > 0.004) {
        col += evalBokeh(uv, p, base, c1, c2, c3, accent) * uStyleWeights.x;
        totalW += uStyleWeights.x;
    }
    if (uStyleWeights.y > 0.004) {
        col += evalLava(uv, p, base, c1, c2, c3, accent) * uStyleWeights.y;
        totalW += uStyleWeights.y;
    }
    if (uStyleWeights.z > 0.004) {
        col += evalRorschach(uv, p, base, c1, c2, c3, accent) * uStyleWeights.z;
        totalW += uStyleWeights.z;
    }

    col = totalW > 0.001 ? (col / totalW) : base;

    // Gentle triangular dither kills 8-bit OLED banding in smooth dark gradients.
    float n1 = hash12(fragCoord + fract(uTime * 13.7));
    float n2 = hash12(fragCoord + fract(uTime * 29.3) + 17.1);
    float dither = (n1 + n2 - 1.0) / 255.0;
    col = clamp(col + dither, 0.0, 1.0);

    return half4(half3(col), 1.0);
}
"""

private const val BLOOM_DOWNSCALE = 4
private const val BLOOM_FRAME_INTERVAL_NANOS = 14_500_000L // ~60 fps silky motion locked to 120 Hz vsync
private const val GLOW_FRAME_INTERVAL_NANOS = 14_500_000L  // ~60 fps soft cover halo breathing
private val PALETTE_EASE = CubicBezierEasing(0.4f, 0.0f, 0.2f, 1.0f)
private const val PALETTE_TRANSITION_MS = 650
private const val STYLE_TRANSITION_MS = 520

private fun bloomIntensityFactor(intensity: String): Float = when (intensity.lowercase()) {
    "off" -> 0f
    "subtle" -> 0.62f
    else -> 1.0f
}

private fun normalizeStyleKey(style: String): String = when (style.lowercase()) {
    "lava" -> "lava"
    "rorschach" -> "rorschach"
    else -> "bokeh"
}

/**
 * Full-bleed atmospheric backdrop implementing Ciacco's real visualizers (`bokeh` Sinestesia,
 * `lava` convection fluid, `rorschach` mirrored inkblot) driven by the track's OKLCH [BloomPalette].
 *
 * Guarantees:
 * - 100% opaque base under every frame (never lets underlying screens bleed through).
 * - Smooth 650 ms EaseInOut color interpolation across track changes (zero black flash).
 * - Persistent 1/4-res AGSL Offscreen RenderNode (zero recreation on track/style switch).
 * - Silky 60 fps loop while playing, and 0% CPU/GPU at rest when paused/stopped/off.
 */
@Composable
fun CoverBloomBackdrop(
    palette: BloomPalette = CiaccoTheme.bloom,
    playing: Boolean = false,
    intensity: String = "intense",
    style: String = "bokeh",
    energy: Float = 0f,
    kick: Float = 0f,
    modifier: Modifier = Modifier,
    mid: Float = 0f,
    high: Float = 0f,
) {
    val tokens = CiaccoTheme.tokens
    val reduced = CiaccoTheme.reducedMotion
    val baseFactor = bloomIntensityFactor(intensity)
    val targetIntensity = if (palette.isNeutral) baseFactor * 0.48f else baseFactor
    val styleKey = normalizeStyleKey(style)
    val lifecycleOwner = LocalLifecycleOwner.current

    // Smooth palette transitions read strictly in draw phase (zero black flash & zero recomposition).
    val targetBase = if (tokens.dark) tokens.void else tokens.bg
    val animC1 = animateColorAsState(
        targetValue = palette.primary,
        animationSpec = tween(PALETTE_TRANSITION_MS, easing = PALETTE_EASE),
        label = "bloomC1",
    )
    val animC2 = animateColorAsState(
        targetValue = palette.secondary,
        animationSpec = tween(PALETTE_TRANSITION_MS, easing = PALETTE_EASE),
        label = "bloomC2",
    )
    val animC3 = animateColorAsState(
        targetValue = palette.tertiary,
        animationSpec = tween(PALETTE_TRANSITION_MS, easing = PALETTE_EASE),
        label = "bloomC3",
    )
    val animAccent = animateColorAsState(
        targetValue = palette.accent,
        animationSpec = tween(PALETTE_TRANSITION_MS, easing = PALETTE_EASE),
        label = "bloomAccent",
    )
    val animBase = animateColorAsState(
        targetValue = targetBase,
        animationSpec = tween(PALETTE_TRANSITION_MS, easing = PALETTE_EASE),
        label = "bloomBase",
    )
    val animIntensity = animateFloatAsState(
        targetValue = targetIntensity,
        animationSpec = tween(480, easing = FastOutSlowInEasing),
        label = "bloomIntensity",
    )

    // Smooth morph weights across Sinestesia / Lava / Rorschach.
    val wBokeh = animateFloatAsState(
        targetValue = if (styleKey == "bokeh") 1f else 0f,
        animationSpec = tween(STYLE_TRANSITION_MS, easing = FastOutSlowInEasing),
        label = "wBokeh",
    )
    val wLava = animateFloatAsState(
        targetValue = if (styleKey == "lava") 1f else 0f,
        animationSpec = tween(STYLE_TRANSITION_MS, easing = FastOutSlowInEasing),
        label = "wLava",
    )
    val wRorschach = animateFloatAsState(
        targetValue = if (styleKey == "rorschach") 1f else 0f,
        animationSpec = tween(STYLE_TRANSITION_MS, easing = FastOutSlowInEasing),
        label = "wRorschach",
    )

    val animate = playing && !reduced && targetIntensity > 0.01f

    val latestEnergy = rememberUpdatedState(energy)
    val latestMid = rememberUpdatedState(mid)
    val latestHigh = rememberUpdatedState(high)
    val latestKick = rememberUpdatedState(kick)

    // Time and smoothed audio envelopes read strictly inside draw phase.
    val timeState = remember { mutableFloatStateOf(12.4f) }
    val smoothEnergy = remember { mutableFloatStateOf(0f) }
    val smoothMid = remember { mutableFloatStateOf(0f) }
    val smoothHigh = remember { mutableFloatStateOf(0f) }
    val smoothKick = remember { mutableFloatStateOf(0f) }

    LaunchedEffect(animate, lifecycleOwner) {
        if (!animate) {
            smoothEnergy.floatValue = 0f
            smoothMid.floatValue = 0f
            smoothHigh.floatValue = 0f
            smoothKick.floatValue = 0f
            return@LaunchedEffect
        }
        lifecycleOwner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            var lastTickNanos = withFrameNanos { it }
            while (isActive) {
                delay(14L)
                val now = withFrameNanos { it }
                val elapsed = now - lastTickNanos
                if (elapsed < BLOOM_FRAME_INTERVAL_NANOS) continue
                val dt = (elapsed / 1_000_000_000f).coerceIn(0.004f, 0.06f)
                lastTickNanos = now
                timeState.floatValue += dt * 0.92f
                val eLerp = (dt * 7.5f).coerceAtMost(1f)
                val eTarget = (latestEnergy.value * 2.2f).coerceIn(0f, 1f)
                smoothEnergy.floatValue += (eTarget - smoothEnergy.floatValue) * eLerp
                val mTarget = (latestMid.value * 2.8f).coerceIn(0f, 1f)
                smoothMid.floatValue += (mTarget - smoothMid.floatValue) * eLerp
                val hTarget = (latestHigh.value * 4.2f).coerceIn(0f, 1f)
                smoothHigh.floatValue += (hTarget - smoothHigh.floatValue) * eLerp
                val kTarget = latestKick.value.coerceIn(0f, 1f)
                val kLerp = (dt * if (kTarget > smoothKick.floatValue) 20f else 6.5f).coerceAtMost(1f)
                smoothKick.floatValue += (kTarget - smoothKick.floatValue) * kLerp
            }
        }
    }

    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        CoverBloomAgslLayer(
            c1State = animC1,
            c2State = animC2,
            c3State = animC3,
            accentState = animAccent,
            baseState = animBase,
            timeState = timeState,
            energyState = smoothEnergy,
            midState = smoothMid,
            highState = smoothHigh,
            kickState = smoothKick,
            intensityState = animIntensity,
            wBokehState = wBokeh,
            wLavaState = wLava,
            wRorschachState = wRorschach,
            darkTheme = tokens.dark,
            modifier = modifier,
        )
    } else {
        CoverBloomFallbackLayer(
            c1State = animC1,
            c2State = animC2,
            c3State = animC3,
            baseState = animBase,
            timeState = timeState,
            energyState = smoothEnergy,
            kickState = smoothKick,
            intensityState = animIntensity,
            styleKey = styleKey,
            modifier = modifier,
        )
    }
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
@Composable
private fun CoverBloomAgslLayer(
    c1State: State<Color>,
    c2State: State<Color>,
    c3State: State<Color>,
    accentState: State<Color>,
    baseState: State<Color>,
    timeState: FloatState,
    energyState: FloatState,
    midState: FloatState,
    highState: FloatState,
    kickState: FloatState,
    intensityState: State<Float>,
    wBokehState: State<Float>,
    wLavaState: State<Float>,
    wRorschachState: State<Float>,
    darkTheme: Boolean,
    modifier: Modifier,
) {
    // Persistent shader + brush: never recreated across track or style switches.
    val shader = remember { RuntimeShader(COVER_BLOOM_AGSL) }
    val brush = remember(shader) { ShaderBrush(shader) }
    val darkFlag = if (darkTheme) 1f else 0f

    // 1/4-resolution persistent Offscreen RenderNode upscaled bilinearly by HWUI for silky blur.
    Layout(
        modifier = modifier
            .fillMaxSize()
            .clipToBounds(),
        content = {
            Box(
                modifier = Modifier
                    .graphicsLayer {
                        scaleX = BLOOM_DOWNSCALE.toFloat()
                        scaleY = BLOOM_DOWNSCALE.toFloat()
                        transformOrigin = TransformOrigin.Center
                        compositingStrategy = CompositingStrategy.Offscreen
                    }
                    .drawBehind {
                        val intensity = intensityState.value
                        val baseColor = baseState.value
                        if (intensity <= 0.004f) {
                            drawRect(color = baseColor)
                            return@drawBehind
                        }

                        val t = timeState.floatValue
                        val energy = energyState.floatValue
                        val mid = midState.floatValue
                        val high = highState.floatValue
                        val kick = kickState.floatValue
                        val pulse = 1f + energy * 0.22f + kick * 0.16f
                        val twoPi = (2.0 * PI).toFloat()

                        // Precompute 6 softly orbiting bokeh/convection lobes strictly on CPU (0 heap allocs).
                        val l0x = 0.14f * sin(t * 0.21f) - 0.08f
                        val l0y = -0.22f + 0.10f * cos(t * 0.17f)
                        val l0r = 0.34f * pulse

                        val l1x = -0.18f + 0.16f * cos(t * 0.19f + 1.4f)
                        val l1y = 0.02f + 0.13f * sin(t * 0.23f + 0.8f)
                        val l1r = 0.32f * (1f + mid * 0.18f + kick * 0.08f)

                        val l2x = 0.20f * cos(t * 0.16f + 2.6f)
                        val l2y = -0.06f + 0.16f * sin(t * 0.21f + 2.1f)
                        val l2r = 0.27f * (1f + high * 0.20f + energy * 0.10f)

                        val l3x = 0.04f + 0.18f * sin(t * 0.13f + 4.1f)
                        val l3y = 0.24f + 0.11f * cos(t * 0.15f + 1.2f)
                        val l3r = 0.36f * (1f + energy * 0.16f)

                        val l4x = -0.14f + 0.14f * sin(t * 0.25f + twoPi * 0.3f)
                        val l4y = -0.16f + 0.14f * cos(t * 0.20f + 3.7f)
                        val l4r = 0.23f * (1f + mid * 0.16f + high * 0.12f)

                        val l5x = 0.18f + 0.12f * cos(t * 0.18f + 5.0f)
                        val l5y = 0.18f + 0.12f * sin(t * 0.14f + 0.5f)
                        val l5r = 0.28f * (1f + energy * 0.14f)

                        shader.setFloatUniform("uResolution", size.width, size.height)
                        shader.setFloatUniform("uTime", t)
                        shader.setFloatUniform("uEnergy", energy)
                        shader.setFloatUniform("uMid", mid)
                        shader.setFloatUniform("uHigh", high)
                        shader.setFloatUniform("uKick", kick)
                        shader.setFloatUniform("uIntensity", intensity)
                        shader.setFloatUniform("uDark", darkFlag)
                        shader.setFloatUniform(
                            "uStyleWeights",
                            wBokehState.value,
                            wLavaState.value,
                            wRorschachState.value,
                        )
                        shader.setFloatUniform("uLobe0", l0x, l0y, l0r, l0r * 1.12f)
                        shader.setFloatUniform("uLobe1", l1x, l1y, l1r, l1r * 0.94f)
                        shader.setFloatUniform("uLobe2", l2x, l2y, l2r, l2r * 1.08f)
                        shader.setFloatUniform("uLobe3", l3x, l3y, l3r, l3r * 0.96f)
                        shader.setFloatUniform("uLobe4", l4x, l4y, l4r, l4r * 1.04f)
                        shader.setFloatUniform("uLobe5", l5x, l5y, l5r, l5r * 0.92f)

                        // Primitive ARGB Int uniforms: zero heap allocations per frame and wide-gamut safe.
                        shader.setColorUniform("uColor1", c1State.value.toArgb())
                        shader.setColorUniform("uColor2", c2State.value.toArgb())
                        shader.setColorUniform("uColor3", c3State.value.toArgb())
                        shader.setColorUniform("uAccent", accentState.value.toArgb())
                        shader.setColorUniform("uBase", baseColor.toArgb())
                        drawRect(brush = brush)
                    },
            )
        },
    ) { measurables, constraints ->
        val maxW = (if (constraints.hasBoundedWidth) constraints.maxWidth else 1080).coerceAtLeast(1)
        val maxH = (if (constraints.hasBoundedHeight) constraints.maxHeight else 2400).coerceAtLeast(1)
        val childW = ((maxW + BLOOM_DOWNSCALE - 1) / BLOOM_DOWNSCALE).coerceAtLeast(1)
        val childH = ((maxH + BLOOM_DOWNSCALE - 1) / BLOOM_DOWNSCALE).coerceAtLeast(1)
        val placeable = measurables[0].measure(Constraints.fixed(childW, childH))
        layout(maxW, maxH) {
            placeable.place((maxW - childW) / 2, (maxH - childH) / 2)
        }
    }
}

@Composable
private fun CoverBloomFallbackLayer(
    c1State: State<Color>,
    c2State: State<Color>,
    c3State: State<Color>,
    baseState: State<Color>,
    timeState: FloatState,
    energyState: FloatState,
    kickState: FloatState,
    intensityState: State<Float>,
    styleKey: String,
    modifier: Modifier,
) {
    Box(
        modifier = modifier
            .fillMaxSize()
            .drawBehind {
                val baseColor = baseState.value
                val intensity = intensityState.value
                drawRect(color = baseColor)
                if (intensity <= 0.004f) return@drawBehind

                val c1 = c1State.value
                val c2 = c2State.value
                val c3 = c3State.value
                val w = size.width
                val h = size.height
                val t = timeState.floatValue
                val pulse = 1f + energyState.floatValue * 0.18f + kickState.floatValue * 0.12f

                val drawBlob: (Float, Float, Float, Color, Float) -> Unit = { cx, cy, r, color, a ->
                    val brush = Brush.radialGradient(
                        colors = listOf(color.copy(alpha = a * intensity), Color.Transparent),
                        center = Offset(cx, cy),
                        radius = r,
                    )
                    drawCircle(brush = brush, radius = r, center = Offset(cx, cy))
                }

                when (styleKey) {
                    "rorschach" -> {
                        val ox1 = w * (0.14f + 0.06f * sin(t * 0.25f))
                        val oy1 = h * (0.30f + 0.08f * cos(t * 0.21f))
                        val r1 = w * 0.60f * pulse
                        drawBlob(w * 0.5f - ox1, oy1, r1, c1, 0.54f)
                        drawBlob(w * 0.5f + ox1, oy1, r1, c1, 0.54f)

                        val ox2 = w * (0.20f + 0.07f * cos(t * 0.20f + 1.2f))
                        val oy2 = h * (0.52f + 0.08f * sin(t * 0.22f))
                        val r2 = w * 0.52f * pulse
                        drawBlob(w * 0.5f - ox2, oy2, r2, c2, 0.44f)
                        drawBlob(w * 0.5f + ox2, oy2, r2, c2, 0.44f)
                    }

                    "lava" -> {
                        drawBlob(
                            w * (0.34f + 0.18f * sin(t * 0.28f)),
                            h * (0.32f + 0.14f * cos(t * 0.22f)),
                            w * 0.72f * pulse,
                            c1,
                            0.64f,
                        )
                        drawBlob(
                            w * (0.68f + 0.16f * cos(t * 0.24f + 1.1f)),
                            h * (0.54f + 0.14f * sin(t * 0.26f)),
                            w * 0.68f * pulse,
                            c2,
                            0.58f,
                        )
                        drawBlob(
                            w * (0.48f + 0.20f * sin(t * 0.19f + 2.4f)),
                            h * (0.70f + 0.10f * cos(t * 0.21f)),
                            w * 0.60f,
                            c3,
                            0.46f,
                        )
                    }

                    else -> {
                        drawBlob(
                            w * (0.42f + 0.14f * sin(t * 0.24f)),
                            h * (0.28f + 0.08f * cos(t * 0.18f)),
                            w * 0.86f * pulse,
                            c1,
                            0.58f,
                        )
                        drawBlob(
                            w * (0.64f + 0.12f * cos(t * 0.20f + 1.2f)),
                            h * (0.46f + 0.10f * sin(t * 0.22f)),
                            w * 0.78f * pulse,
                            c2,
                            0.46f,
                        )
                        drawBlob(
                            w * (0.30f + 0.12f * sin(t * 0.15f + 2.4f)),
                            h * (0.64f + 0.08f * cos(t * 0.17f)),
                            w * 0.72f,
                            c3,
                            0.36f,
                        )
                    }
                }
            },
    )
}

/**
 * Chromatic aura cast softly behind a hero album cover or mini-player thumbnail.
 * Colors interpolate smoothly across track changes (650 ms EaseInOut) so there is never a black flash.
 */
@Composable
fun CoverBloomGlow(
    palette: BloomPalette = CiaccoTheme.bloom,
    playing: Boolean = false,
    cornerRadius: Dp = 24.dp,
    spread: Dp = 28.dp,
    intensity: Float = 0.55f,
    modifier: Modifier = Modifier,
) {
    if (intensity <= 0f) return
    val reduced = CiaccoTheme.reducedMotion
    val alphaFactor = if (palette.isNeutral) intensity * 0.35f else intensity
    val targetAlpha = (if (playing) alphaFactor else alphaFactor * 0.62f).coerceIn(0f, 0.85f)
    val glowAlpha by animateFloatAsState(
        targetValue = targetAlpha,
        animationSpec = tween(420, easing = FastOutSlowInEasing),
        label = "glowAlpha",
    )
    val c1 by animateColorAsState(
        targetValue = palette.primary,
        animationSpec = tween(PALETTE_TRANSITION_MS, easing = PALETTE_EASE),
        label = "glowC1",
    )
    val c2 by animateColorAsState(
        targetValue = palette.secondary,
        animationSpec = tween(PALETTE_TRANSITION_MS, easing = PALETTE_EASE),
        label = "glowC2",
    )
    val c3 by animateColorAsState(
        targetValue = palette.tertiary,
        animationSpec = tween(PALETTE_TRANSITION_MS, easing = PALETTE_EASE),
        label = "glowC3",
    )

    val breathe = remember { mutableFloatStateOf(1f) }
    val animate = playing && !reduced
    val lifecycleOwner = LocalLifecycleOwner.current

    LaunchedEffect(animate, lifecycleOwner) {
        if (!animate) {
            breathe.floatValue = 1f
            return@LaunchedEffect
        }
        lifecycleOwner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            val start = withFrameNanos { it }
            var lastTickNanos = start
            while (isActive) {
                delay(14L)
                val now = withFrameNanos { it }
                if (now - lastTickNanos < GLOW_FRAME_INTERVAL_NANOS) continue
                lastTickNanos = now
                val elapsed = (now - start) / 1_000_000_000f
                breathe.floatValue = 0.96f + 0.06f * sin(elapsed * 1.15f)
            }
        }
    }

    val outerBrush = remember(c1, c2, c3, glowAlpha) {
        Brush.radialGradient(
            colorStops = arrayOf(
                0f to c1.copy(alpha = glowAlpha * 0.70f),
                0.36f to c2.copy(alpha = glowAlpha * 0.38f),
                0.68f to c3.copy(alpha = glowAlpha * 0.16f),
                1f to Color.Transparent,
            ),
            center = Offset.Zero,
            radius = 1f,
        )
    }
    val contactBrush = remember(c1, glowAlpha) {
        Brush.radialGradient(
            colorStops = arrayOf(
                0f to c1.copy(alpha = glowAlpha * 0.32f),
                0.55f to c1.copy(alpha = glowAlpha * 0.10f),
                1f to Color.Transparent,
            ),
            center = Offset.Zero,
            radius = 1f,
        )
    }

    Box(
        modifier = modifier
            .graphicsLayer {
                val s = breathe.floatValue
                scaleX = s
                scaleY = s
                transformOrigin = TransformOrigin.Center
            }
            .drawBehind {
                val spreadPx = spread.toPx()
                val baseDim = maxOf(size.width, size.height)

                val outerRadius = baseDim * 0.76f + spreadPx * 1.25f
                withTransform({
                    translate(left = size.width * 0.5f, top = size.height * 0.54f)
                    scale(outerRadius, outerRadius, Offset.Zero)
                }) {
                    drawCircle(brush = outerBrush, radius = 1f, center = Offset.Zero)
                }

                val contactRadius = baseDim * 0.60f + spreadPx * 0.48f
                withTransform({
                    translate(left = size.width * 0.5f, top = size.height * 0.62f)
                    scale(contactRadius, contactRadius, Offset.Zero)
                }) {
                    drawCircle(brush = contactBrush, radius = 1f, center = Offset.Zero)
                }
            },
    )
}
