#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 uClock;
    vec4 uAudio;
    vec2 uSize;
};

layout(binding = 1) uniform sampler2D cover;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
}

vec3 palette(float t) {
    vec3 a = vec3(0.50, 0.45, 0.55);
    vec3 b = vec3(0.50, 0.50, 0.50);
    vec3 c = vec3(1.00, 1.00, 1.00);
    vec3 d = vec3(0.00, 0.20, 0.45);
    return a + b * cos(6.28318 * (c * t + d));
}

void main() {
    float uTime = uClock.x * 100.0;
    float uKick = uAudio.x;
    float uLow = uAudio.y;
    float uMid = uAudio.z;
    float uHigh = uAudio.w;

    vec2 uv = qt_TexCoord0;
    vec2 p = (uv - 0.5) * vec2(uSize.x / uSize.y, 1.0);

    vec3 col = vec3(0.015, 0.020, 0.035);
    col += palette(uv.x * 0.7 + uTime * 0.015) * 0.075
         * smoothstep(0.95, 0.0, length(p));

    for (int i = 0; i < 28; i++) {
        float fi = float(i);
        vec2 seed = vec2(hash(vec2(fi, 1.0)), hash(vec2(fi, 2.0)));
        float speed = 0.035 + 0.055 * hash(vec2(fi, 3.0));
        vec2 c = vec2(
            sin(uTime * speed + seed.x * 6.28318) * 0.78,
            cos(uTime * speed * 0.83 + seed.y * 6.28318) * 0.52
        );
        c += (seed - 0.5) * 0.34;

        float radius = 0.040 + 0.115 * hash(vec2(fi, 4.0));
        float dist = length(p - c);
        float glow = smoothstep(radius * 2.4, 0.0, dist);
        float pulse = 0.5 + 0.5 * sin(uTime * (1.1 + fi * 0.045) + fi);

        vec3 orbColor = palette(seed.x + fi * 0.031 + uTime * 0.008);
        float energy = 0.25 + 0.75 * pulse;
        energy *= 0.55 + uLow * 0.75 + uKick * 0.35;
        col += orbColor * glow * energy;
    }

    vec3 cov = texture(cover, uv).rgb;
    col = mix(col, cov * 0.55, 0.16 + 0.12 * uMid);

    float vig = 1.0 - 0.38 * smoothstep(0.35, 1.25, length(p));
    col *= vig;
    col += vec3(0.10, 0.16, 0.26) * uHigh * 0.18;

    fragColor = vec4(col, 1.0) * qt_Opacity;
}
