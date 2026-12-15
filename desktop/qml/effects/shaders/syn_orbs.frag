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

void main() {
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
