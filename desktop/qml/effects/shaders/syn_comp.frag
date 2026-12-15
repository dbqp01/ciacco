#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 uDir;
    float uTime;
    float uCeiling;
    float uVibrance;
    float uOpacityScale;
};

layout(binding = 1) uniform sampler2D source;

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec3 col = texture(source, uv).rgb * 0.148;
    col += (texture(source, uv + uDir * 1.0).rgb + texture(source, uv - uDir * 1.0).rgb) * 0.136;
    col += (texture(source, uv + uDir * 2.1).rgb + texture(source, uv - uDir * 2.1).rgb) * 0.114;
    col += (texture(source, uv + uDir * 3.3).rgb + texture(source, uv - uDir * 3.3).rgb) * 0.086;
    col += (texture(source, uv + uDir * 4.6).rgb + texture(source, uv - uDir * 4.6).rgb) * 0.056;
    col += (texture(source, uv + uDir * 6.0).rgb + texture(source, uv - uDir * 6.0).rgb) * 0.032;
    col += (texture(source, uv + uDir * 7.5).rgb + texture(source, uv - uDir * 7.5).rgb) * 0.015;

    float maxC = max(col.r, max(col.g, col.b));
    if (maxC < 0.0018) {
        fragColor = vec4(0.0);
        return;
    }

    float cMax = (maxC * uCeiling) / (maxC + 0.56);
    vec3 mapped = col * (cMax / max(maxC, 1e-5));

    float lum = dot(mapped, vec3(0.2126, 0.7152, 0.0722));
    mapped = mix(vec3(lum), mapped, 1.18 * uVibrance);
    mapped = clamp(mapped, 0.0, uCeiling);
    mapped = pow(mapped, vec3(1.06));

    float n1 = hash12(gl_FragCoord.xy + fract(uTime * 13.7));
    float n2 = hash12(gl_FragCoord.xy + fract(uTime * 29.3) + 17.1);
    float dither = (n1 + n2 - 1.0) / 255.0;
    float activeMask = smoothstep(0.002, 0.014, lum);
    mapped = max(vec3(0.0), mapped + dither * activeMask) * uOpacityScale;
    // Keep lyric whites readable over saturated yellow/green highlights.
    float glare = sqrt(dot(mapped * mapped, vec3(0.2126, 0.7152, 0.0722)));
    mapped *= min(1.0, 0.405 / max(0.001, glare));

    float outAlpha = clamp(max(mapped.r, max(mapped.g, mapped.b)) * 1.18, 0.0, 1.0);
    // Premultiplied alpha blends cleanly over AMOLED #000, dark themes, and light themes.
    fragColor = vec4(mapped, outAlpha) * qt_Opacity;
}
