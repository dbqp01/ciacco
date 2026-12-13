#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 uClock;
    vec4 uAudio;
    vec4 uLow;
    vec4 uMid;
    vec4 uHigh;
    vec4 uTuning;
    vec2 uSize;
};

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
}

void main() {
    float uTime = uClock.x * 100.0;
    float K = uAudio.x;
    float L = uAudio.y;
    float M = uAudio.z;
    float H = uAudio.w;

    vec2 uv = qt_TexCoord0;
    vec2 p = (uv - 0.5) * vec2(uSize.x / uSize.y, 1.0);

    // Ambient bed, always present so pausing leaves a quiet field.
    float r = length(p);
    vec3 col = uLow.rgb * 0.045 * smoothstep(0.95, 0.0, r);
    col += uMid.rgb * 0.020 * smoothstep(1.05, 0.25, r);

    for (int i = 0; i < 28; i++) {
        float fi = float(i);
        vec2 seed = vec2(hash(vec2(fi, 1.0)), hash(vec2(fi, 2.0)));
        float speed = 0.035 + 0.055 * hash(vec2(fi, 3.0));
        vec2 c = vec2(
            sin(uTime * speed + seed.x * 6.28318) * 0.78,
            cos(uTime * speed * 0.83 + seed.y * 6.28318) * 0.52
        );
        c += (seed - 0.5) * 0.34;

        float band = hash(vec2(fi, 5.0));
        vec3 orbColor;
        float energy;
        if (band < 0.50) {
            orbColor = uLow.rgb;
            energy = 0.35 + 0.65 * L + 0.55 * K;
        } else if (band < 0.82) {
            orbColor = uMid.rgb;
            energy = (0.25 + 0.75 * M) * (1.0 - 0.25 * K);
        } else {
            orbColor = uHigh.rgb;
            energy = (0.22 + 0.78 * H) * (1.0 - 0.35 * K);
        }

        float radius = 0.040 + 0.115 * hash(vec2(fi, 4.0));
        radius *= band < 0.50 ? 1.30 : (band < 0.82 ? 1.0 : 0.65);
        float glow = smoothstep(radius * 2.4, 0.0, length(p - c));
        float pulse = 0.5 + 0.5 * sin(uTime * (1.1 + fi * 0.045) + fi);

        col += orbColor * glow * energy * (0.45 + 0.55 * pulse);
    }

    float vig = 1.0 - 0.45 * smoothstep(0.35, 1.25, r);
    col *= vig * 0.55 * uTuning.x * qt_Opacity;

    // Additive overlay over the window background and the Now Playing backdrop.
    fragColor = vec4(col, 0.0);
}
