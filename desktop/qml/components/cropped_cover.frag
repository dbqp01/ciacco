#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float radius;
    vec2 itemSize;
    vec4 cropRect;
    vec4 qt_SubRect_source;
};
layout(binding = 1) uniform sampler2D source;

void main()
{
    vec2 uv = cropRect.xy + qt_TexCoord0 * cropRect.zw;
    // Sample only our entry in the atlas, without extracting a separate texture.
    vec4 texel = texture(source, qt_SubRect_source.xy + uv * qt_SubRect_source.zw);
    float alpha = qt_Opacity;
    if (radius > 0.0) {
        float r = min(radius, 0.5 * min(itemSize.x, itemSize.y));
        vec2 corner = (abs(qt_TexCoord0 - 0.5) - 0.5) * itemSize + r;
        float d = length(max(corner, 0.0)) + min(max(corner.x, corner.y), 0.0) - r;
        float pixel = max(length(vec2(dFdx(d), dFdy(d))), 0.0001);
        alpha *= clamp(0.5 - d / pixel, 0.0, 1.0);
    }
    fragColor = texel * alpha;
}
