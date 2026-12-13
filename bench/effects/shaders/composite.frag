#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
};

layout(binding = 1) uniform sampler2D source;
layout(binding = 2) uniform sampler2D bloom;

void main() {
    // qsb/HLSL miscompiles the equivalent vec3/.rgb swizzle; keep direct vec4.
    fragColor = (texture(source, qt_TexCoord0) * 0.90
               + texture(bloom, qt_TexCoord0) * 0.35) * qt_Opacity;
}
