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
    vec4 c = texture(source, qt_TexCoord0) * 0.227027;
    c += (texture(source, qt_TexCoord0 + uDir * 1.0)
        + texture(source, qt_TexCoord0 - uDir * 1.0)) * 0.1945946;
    c += (texture(source, qt_TexCoord0 + uDir * 2.0)
        + texture(source, qt_TexCoord0 - uDir * 2.0)) * 0.1216216;
    c += (texture(source, qt_TexCoord0 + uDir * 3.0)
        + texture(source, qt_TexCoord0 - uDir * 3.0)) * 0.054054;
    c += (texture(source, qt_TexCoord0 + uDir * 4.0)
        + texture(source, qt_TexCoord0 - uDir * 4.0)) * 0.016216;
    fragColor = c * qt_Opacity;
}
