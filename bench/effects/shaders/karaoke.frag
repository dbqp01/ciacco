#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 uParams; // x: progress, y: feather, z: rtl, w: unused
};

layout(binding = 1) uniform sampler2D dimTex;
layout(binding = 2) uniform sampler2D brightTex;

void main() {
    vec4 dim = texture(dimTex, qt_TexCoord0);
    vec4 bright = texture(brightTex, qt_TexCoord0);
    float x = mix(qt_TexCoord0.x, 1.0 - qt_TexCoord0.x, uParams.z);
    float mask = 1.0 - smoothstep(uParams.x - uParams.y, uParams.x + uParams.y, x);
    fragColor = (dim * (1.0 - mask) + bright * mask) * qt_Opacity;
}
