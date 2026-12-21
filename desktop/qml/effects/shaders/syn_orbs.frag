#version 440

layout(location = 0) in vec2 vUv;
layout(location = 0) out vec4 fragColor;

const int MAX_ORBS = 28;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float uTime;
    float uAspect;
    float uDuck;
    float uOrganic;
    float uTimbre;
    float uPower;
    float uOrbCount;
    vec4 uOrbPos[MAX_ORBS];   // x, y, radius, softness
    vec4 uOrbCol[MAX_ORBS];   // r, g, b, alpha
    vec4 uOrbMeta[MAX_ORBS];  // band (0=bass,1=mid,2=high,3=trail), ambient, seed, focusZ
    vec4 uInkBase;  // RGB, gain (zero for bokeh)
    vec4 uInkEdge;  // RGB, morph time
    vec4 uInkBands; // low, mid, high, air
    vec4 uInkView;  // lyric origin, stereo width, opening
    vec4 uInkPlate[7];
};

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash12(i), hash12(i + vec2(1.0, 0.0)), u.x),
        mix(hash12(i + vec2(0.0, 1.0)), hash12(i + vec2(1.0, 1.0)), u.x),
        u.y
    );
}

float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 3; i++) {
        v += a * vnoise(p);
        p = p * 2.03 + vec2(13.7, 29.1);
        a *= 0.5;
    }
    return v;
}

float quasiDist(vec2 d, float radius, float band, float seed, float orgAmt) {
    if (orgAmt <= 0.01) return length(d) / max(0.005, radius);
    float ang = atan(d.y, d.x);
    float spd = 0.42 + min(band, 2.0) * 0.28;
    float l2 = sin(ang * 2.0 + seed * 6.283 + uTime * spd);
    float l3 = cos(ang * 3.0 - seed * 4.13 + uTime * spd * 0.78);
    float shape = (0.095 * l2 + 0.065 * l3) * orgAmt;
    vec2 wn = vec2(
        vnoise(d * 3.6 + vec2(seed * 7.0, uTime * 0.38)) - 0.5,
        vnoise(d * 3.6 + vec2(seed * 3.0 + 11.0, -uTime * 0.34)) - 0.5
    );
    vec2 dw = d + wn * radius * 0.20 * orgAmt;
    return length(dw) / max(0.005, radius * (1.0 + shape));
}

// Ciacco Wallpaper Engine, wallpaper.js / evalRorschach. Rotate each octave
// to avoid a grid in the folded flow. Bokeh keeps its own noise coordinates.
float inkNoise(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 3; ++i) {
        v += a * vnoise(p);
        p = mat2(0.8, 0.6, -0.6, 0.8) * p * 2.03 + vec2(1.7, 9.2);
        a *= 0.5;
    }
    return v;
}

float stain(vec2 p, vec4 lobe, float width) {
    vec2 d = (p - lobe.xy) / max(vec2(0.001), lobe.zw * vec2(width, 0.84));
    return exp(-dot(d, d));
}

vec4 rorschach(vec2 uv) {
    float t = uInkEdge.w;
    float low = uInkBands.x;
    float mid = uInkBands.y;
    float high = uInkBands.z;
    vec2 p = 1.15 * (uv - 0.5) * vec2(uAspect, 1.0);
    // A smooth fold before both warps keeps the seam continuous.
    vec2 sp = vec2(sqrt(p.x * p.x + 0.0006), p.y);
    vec2 flow = sp * 1.22;
    vec2 q = vec2(inkNoise(flow * 1.45 + t * vec2(-0.11, 0.18)),
                  inkNoise(flow * 1.45 + vec2(4.3, 1.9) + t * vec2(-0.08, 0.14)));
    vec2 r = vec2(inkNoise(flow * 1.85 + q * 1.65 + t * vec2(-0.14, 0.22)),
                  inkNoise(flow * 1.85 + vec2(q.y, -q.x) * 1.65 + vec2(6.7, 3.1 + t * 0.16)));
    vec2 wp = sp + (r - 0.44) * (0.30 + mid * 0.18);
    // Fine capillaries travel with the low-frequency flow, never screen noise.
    vec2 fibres = sp * vec2(10.5, 8.2) + 4.2 * r + vec2(-0.17, 0.24) * t;
    float grain = inkNoise(fibres);
    float fleck = vnoise(fibres * 2.4 + q * 4.2);
    wp += vec2(grain - 0.44, fleck - 0.5) * vec2(0.068, 0.022);
    vec2 paper = vec2(abs(wp.x) / uAspect, wp.y + 0.5);
    float pressure = 0.48 + 0.26 * low + 0.14 * uInkView.w;
    float plate = 0.0;
    for (int i = 0; i < 6; ++i)
        plate += stain(paper, uInkPlate[i], i < 3 ? pressure : 0.50);
    float cut = stain(paper, uInkPlate[6], 1.3);
    wp.x /= 1.0 + 0.08 * uInkView.z;
    float density = 0.53 * plate;
    vec3 tint = uInkBase.rgb * 0.35;
    float total = 0.25;
    float sparks = 0.0;
    for (int i = 0; i < MAX_ORBS; ++i) {
        if (i >= int(uOrbCount)) break;
        vec4 pos = uOrbPos[i];
        vec4 col = uOrbCol[i];
        float band = uOrbMeta[i].x;
        bool ambient = uOrbMeta[i].y > 0.5;
        // The v5 simulation places high notes at y=1, Qt at y=0.
        vec2 center = vec2(abs(pos.x - 0.5) * uAspect * 0.92 + 0.05, 0.5 - pos.y);
        vec2 d = wp - center;
        float radius = max(0.025, pos.z * (band < 0.5 ? 0.78 : band < 1.5 ? 0.72 : 0.62));
        float v = col.a * exp(-dot(d, d) / (radius * radius * 0.72));
        if (band > 1.5 && !ambient) {
            sparks += v * 1.15;
        } else {
            float weight = (ambient ? 0.55 : band < 0.5 ? 1.05 : 0.78) * v;
            density += weight * 0.55;
            tint += col.rgb * weight;
            total += weight;
        }
    }
    tint /= total;
    float n = 0.5 * (r.x + r.y);
    float falloff = 1.0 - smoothstep(0.22, 0.98, length(sp * vec2(0.74, 1.08)) / uAspect);
    density *= (0.76 + 0.58 * n) * (1.0 - smoothstep(0.18, 0.82, cut));
    float fringe = smoothstep(0.004, 0.12, density);
    float dry = (grain - 0.44) * 0.42 + (fleck - 0.5) * 0.065;
    density += ((n - 0.46) * 0.26 + dry) * falloff * fringe;
    // Thin paper breaks survive the fold even when two bass clouds overlap.
    float vein = abs(grain + 0.32 * n - 0.57);
    density *= mix(0.42 + 0.30 * low, 1.0, smoothstep(0.015, 0.085, vein));
    float contour = pow(0.5 + 0.5 * sin(length(r) * 14.0 + density * 7.0 - t * 1.4), 2.4);
    vec3 body = mix(uInkBase.rgb * 0.15, tint * (0.72 + mid * 0.35), 0.39 + 0.61 * contour);
    body = mix(body, uInkBase.rgb * 0.06, smoothstep(0.44, 0.92, density) * 0.42);
    float wet = smoothstep(0.20, 0.30, density) * (1.0 - smoothstep(0.30, 0.41, density));
    float dots = smoothstep(0.84, 0.98, fleck) * fringe * (1.0 - smoothstep(0.22, 0.36, density));
    vec3 light = mix(tint, uInkEdge.rgb, 0.24) * wet * (0.48 + high * 0.20);
    light += uInkEdge.rgb * (0.20 * dots + sparks * smoothstep(0.06, 0.32, density) * (0.75 + 0.15 * uInkBands.w));

    // Composite over the existing album wash and protect the actual lyric pane.
    float reading = uInkView.x < 0.0 ? 0.0 :
        smoothstep(uInkView.x - 0.042, uInkView.x + 0.19, uv.x) *
        smoothstep(uInkView.y - 0.025, uInkView.y + 0.135, uv.y);
    vec3 rgb = body * smoothstep(0.21, 0.39, density) + light * (1.0 - 0.75 * reading);
    float peak = max(rgb.r, max(rgb.g, rgb.b));
    rgb *= 1.12 / (peak + 0.50);
    rgb = mix(vec3(dot(rgb, vec3(0.2126, 0.7152, 0.0722))), rgb, 1.38);
    rgb = pow(clamp(rgb, 0.0, 0.90), vec3(1.04)) * uInkBase.w;
    float glare = sqrt(dot(rgb * rgb, vec3(0.2126, 0.7152, 0.0722)));
    rgb *= min(1.0, mix(0.39, 0.19, reading) / max(0.001, glare));
    return vec4(rgb, min(1.0, max(rgb.r, max(rgb.g, rgb.b)) * 1.18));
}

void main() {
    if (uInkBase.w > 0.0) {
        fragColor = rorschach(vec2(vUv.x, 1.0 - vUv.y)) * qt_Opacity;
        return;
    }
    vec3 bassAcc = vec3(0.0);
    vec3 midAcc = vec3(0.0);
    vec3 highAcc = vec3(0.0);
    vec3 ambAcc = vec3(0.0);
    int count = int(uOrbCount + 0.5);

    for (int i = 0; i < MAX_ORBS; i++) {
        if (i >= count) break;
        vec4 pos = uOrbPos[i];
        vec4 col = uOrbCol[i];
        vec4 meta = uOrbMeta[i];
        if (col.a <= 0.002) continue;

        vec2 d = vUv - pos.xy;
        d.x *= uAspect;
        float radius = max(0.005, pos.z);
        if (dot(d, d) > radius * radius * 18.0) continue;

        float band = meta.x;
        float seed = meta.z;
        float focusZ = meta.w;
        float rn = quasiDist(d, radius, band, seed, uOrganic * (band > 2.5 ? 0.55 : 0.42));

        float k = pos.w * mix(0.76, 1.16, focusZ);
        float core = exp(-rn * rn * k);
        float halo = exp(-rn * rn * (k * 0.34)) * mix(0.44, 0.32, focusZ);

        float modT = 1.0;
        vec3 tint = col.rgb;
        if (uTimbre > 0.01 && meta.y < 0.5) {
            if (band < 0.5) {
                modT = mix(1.0, 0.90 + 0.14 * sin(uTime * 1.4 + seed * 6.28), uTimbre * 0.7);
            } else if (band < 1.5) {
                float silk = fbm(d * 10.0 + vec2(seed * 9.0, uTime * 0.55));
                modT = mix(1.0, 0.84 + 0.34 * silk, uTimbre * 0.65);
                tint = mix(tint, min(vec3(1.0), tint * 1.16 + 0.10), core * uTimbre * 0.32);
            } else if (band < 2.5) {
                float shimmer = fbm(d * 18.0 - vec2(uTime * 1.3, seed * 11.0));
                modT = mix(1.0, 0.74 + 0.54 * shimmer, uTimbre * 0.70);
                tint = mix(tint, vec3(1.0), core * uTimbre * 0.25);
            }
        }

        // A sustained phrase comes into optical focus. Its fine rim follows
        // the same centroid-driven lens as the softer inner body.
        float iris = 0.0;
        if (meta.y < 0.5 && band > 0.5 && band < 2.5) {
            float offset = rn - 0.86;
            iris = exp(-offset * offset * 82.0) * smoothstep(0.56, 0.94, focusZ);
            iris *= 0.36 + 0.24 * smoothstep(-0.6, 0.6, d.y / radius);
        }
        vec3 contrib = tint * ((core * 0.80 + halo + iris) * modT * col.a);
        if (meta.y > 0.5) ambAcc += contrib;
        else if (band < 0.5) bassAcc += contrib;
        else if (band < 1.5 || band > 2.5) midAcc += contrib;
        else highAcc += contrib;
    }

    float dMid = mix(1.0, 0.84, uDuck);
    float dHigh = mix(1.0, 0.76, uDuck);
    float dAmb = mix(1.0, 0.38, uDuck);
    vec3 sum = (bassAcc * (1.0 + uDuck * 0.42) + midAcc * dMid + highAcc * dHigh + ambAcc * dAmb) * uPower;
    fragColor = vec4(sum, 1.0) * qt_Opacity;
}
