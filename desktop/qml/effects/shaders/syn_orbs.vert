#version 440

layout(location = 0) in vec2 aPos;
layout(location = 1) in vec2 aUv;
layout(location = 0) out vec2 vUv;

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
    vec4 uOrbPos[28];
    vec4 uOrbCol[28];
    vec4 uOrbMeta[28];
    vec4 uInkBase;  // RGB, gain (zero for bokeh)
    vec4 uInkEdge;  // RGB, morph time
    vec4 uInkBands; // low, mid, high, air
    vec4 uInkView;  // lyric origin, stereo width, opening
    vec4 uInkPlate[7];
};

void main() {
    // Qt Quick y=0 is top; flip V so simulation y=0 is bottom (low) and y=1 is top (high).
    vUv = vec2(aUv.x, 1.0 - aUv.y);
    gl_Position = qt_Matrix * vec4(aPos, 0.0, 1.0);
}
