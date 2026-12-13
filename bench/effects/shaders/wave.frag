#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 uParams; // x: progress, y: phase, z: amplitude, w: aspect
};

void main() {
    float x = qt_TexCoord0.x;
    float y = qt_TexCoord0.y;
    float progress = uParams.x;
    float phase = uParams.y;
    float amp = uParams.z;

    float mid = 0.52;
    float envelope = sin(x * 3.14159265);
    float waveY = mid
                + sin(x * 18.0 + phase * 2.0) * amp * envelope
                + sin(x * 7.0 - phase) * 0.015;

    float d = abs(y - waveY);
    float line = smoothstep(0.018, 0.0, d);
    float glow = exp(-d * 38.0);

    vec3 baseColor = vec3(0.30, 0.55, 0.78);
    vec3 playedColor = vec3(1.0);
    vec3 color = mix(baseColor, playedColor, step(x, progress));

    float alpha = max(line * 0.85, glow * 0.25);
    alpha *= smoothstep(0.0, 0.08, y) * smoothstep(1.0, 0.92, y);

    float aspect = max(1.0, uParams.w);
    float thumbDist = length(vec2((x - progress) * aspect, (y - mid) * 1.5));
    float thumb = smoothstep(0.09, 0.0, thumbDist);
    color = mix(color, vec3(1.0), thumb);
    alpha = max(alpha, thumb);

    fragColor = vec4(color * alpha, alpha) * qt_Opacity;
}
