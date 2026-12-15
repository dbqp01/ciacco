#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 uDir;
};

layout(binding = 1) uniform sampler2D source;

void main() {
    vec2 uv = qt_TexCoord0;
    vec3 c = texture(source, uv).rgb * 0.148;
    c += (texture(source, uv + uDir * 1.0).rgb + texture(source, uv - uDir * 1.0).rgb) * 0.136;
    c += (texture(source, uv + uDir * 2.1).rgb + texture(source, uv - uDir * 2.1).rgb) * 0.114;
    c += (texture(source, uv + uDir * 3.3).rgb + texture(source, uv - uDir * 3.3).rgb) * 0.086;
    c += (texture(source, uv + uDir * 4.6).rgb + texture(source, uv - uDir * 4.6).rgb) * 0.056;
    c += (texture(source, uv + uDir * 6.0).rgb + texture(source, uv - uDir * 6.0).rgb) * 0.032;
    c += (texture(source, uv + uDir * 7.5).rgb + texture(source, uv - uDir * 7.5).rgb) * 0.015;
    fragColor = vec4(c, 1.0) * qt_Opacity;
}
