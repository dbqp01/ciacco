#version 440

// One bounded, low-resolution pass. uLensN = centre.xy, radius.xy, shared with
// Canvas. All flow comes from the conductor's musical phase, not wall time.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float uInk;
    float uPhase;
    float uGain;
    vec4 uBody;     // pulse, lift, phrase, air
    vec4 uSpace;    // width, pan, brightness, energy
    vec4 uLow;
    vec4 uMid;
    vec4 uHigh;
    vec4 uPearl;
    vec4 uLens0;
    vec4 uLens1;
    vec4 uLens2;
    vec4 uLens3;
    vec4 uLens4;
    vec4 uLens5;
    vec4 uSlit;
    float uInkGrain;
    vec2 uInkReading;
};

float lens(vec2 uv, vec4 l) {
    vec2 d = (uv - l.xy) / max(l.zw, vec2(0.001));
    float q = dot(d, d);
    return 1.0 / (1.0 + q * (1.0 + 0.36 * q));
}

void main() {
    vec2 uv = qt_TexCoord0;
    float t = uPhase;
    bool ink = uInk > 0.5;
    // Readable strip starts at the real lyric pane; a feathered transition
    // changes only the optical detail, never the body of the folded shape.
    float reading = uInkReading.x < 0.0 ? 0.0 :
                    smoothstep(uInkReading.x - 0.042, uInkReading.x + 0.19, uv.x) *
                    smoothstep(uInkReading.y - 0.025, uInkReading.y + 0.135, uv.y);
    if (ink) {
        // Fold BEFORE the distortion so even moving filaments stay mirrored.
        uv.x = abs(uv.x - 0.5);
        float s = uv.y + 0.06 * sin(t * 0.8);
        uv.x += 0.030 * sin(s * 18.0 + 3.0 * cos(uv.x * 13.0) + uBody.z)
              + 0.013 * sin(s * 41.0 - t + 6.0 * uv.x);
        uv.y += 0.036 * cos(uv.x * 20.0 + 9.0 * s + t * 0.7)
              + 0.013 * sin(uv.x * 54.0 - 8.0 * s);
        uv += (0.003 + uInkGrain * 0.008) * (1.0 - 0.69 * reading)
            * sin(uv.yx * 134.0 + cos(uv * 55.0) * 3.0);
    } else {
        // Convection is slow. Heat (uBody.y) carries the larger bulbs up
        // while a short pressure front (uBody.x) ripples across the surface.
        uv.x += 0.045 * sin(uv.y * 6.3 + t * 0.8) + 0.021 * sin(uv.y * 14.0 - t * 0.6);
        uv.y += 0.051 * sin(uv.x * 7.2 - t * 0.73) + 0.016 * sin(uv.x * 14.0 + t)
              + 0.019 * uBody.x * cos(uv.x * 19.0 - t) * smoothstep(0.40, 1.0, uv.y);
    }

    float root = lens(uv, uLens0);
    float first = lens(uv, uLens1);
    float second = lens(uv, uLens2);
    float drop = lens(uv, uLens3);
    float air = lens(uv, uLens4);
    float flare = lens(uv, uLens5);
    float density = root + first + second + drop + air + flare;
    vec3 pigment = (uLow.rgb * (root + 0.58 * drop)
                  + uMid.rgb * (first + 0.42 * drop)
                  + uHigh.rgb * (second + 0.5 * flare)
                  + uPearl.rgb * (air + 0.5 * flare)) / max(0.001, density);

    if (ink) {
        vec4 slit = uSlit;
        density *= 1.0 - 0.83 * smoothstep(0.31, 0.95, lens(uv, slit));
    }
    float cut = ink ? 0.76 : 0.86;
    float edge = density - cut;
    float pool = smoothstep(-0.155, 0.13, edge);
    float rim = exp(-abs(edge) * (ink ? 18.0 : 15.0));
    float glow = smoothstep(0.0, cut, density);
    float current = ink ? uv.x * 19.0 + uv.y * 9.0 + t * 0.57 : uv.x * 6.0 + uv.y * 9.0 - t;
    float pearl = 0.5 + 0.5 * cos(current);
    float strata = pow(0.5 + 0.5 * cos(density * (ink ? 42.0 : 25.0) + current * 0.45), 5.0);
    float veins = strata * (ink ? 0.32 : 0.19) * pool * (0.45 + 0.55 * pearl);
    if (ink) {
        float side = 2.0 * smoothstep(0.41, 0.59, qt_TexCoord0.x) - 1.0;
        float lean = 1.0 - 0.30 * (abs(uSpace.y) - side * uSpace.y);
        vec3 body = pigment * (0.23 * glow + (0.35 + 0.17 * pearl) * pool + 0.11 * density);
        vec3 light = mix(pigment, uPearl.rgb, 0.34) * (rim * (0.22 + 0.52 * pearl) + veins);
        float gain = uGain * (0.49 + uSpace.w * 0.37);
        body *= lean * gain;
        light *= lean * gain;
        float sheen = dot((body + light),vec3(0.2126,0.7152,0.0722));
        float rivalry = smoothstep(0.075,0.23,sheen);
        light *= 1.0 - reading * (0.56 + 0.30 * rivalry);
        body *= 1.0 - 0.32 * reading * rivalry;
        vec3 hue = body + light;
        float glare = sqrt(dot(hue*hue,vec3(0.2126,0.7152,0.0722)));
        hue *= min(1.0, mix(0.265, 0.207, reading * rivalry) / max(0.001,glare));
        float alpha = min(1.0, max(hue.r,max(hue.g,hue.b))*1.18);
        fragColor = qt_Opacity * vec4(min(hue,vec3(alpha)),alpha);
        return;
    }
    float highlight = rim * (0.22 + 0.52 * pearl) + veins;
    vec3 hue = pigment * (0.23 * glow + (0.35 + 0.17 * pearl) * pool + 0.11 * density);
    hue += mix(pigment, uPearl.rgb, 0.34) * highlight;

    // Premultiplied coverage; no white additive clipping or opaque rectangle.
    // A sparse full-height convection wash behind the physical bulbs.
    // Ink instead retains dark negative space around the silhouette.
    if (!ink) {
        float column = 0.5 + 0.5 * cos(uv.x * 5.2 + uv.y * 4.0 - t * 0.44);
        hue += mix(uLow.rgb, uHigh.rgb, uv.y * uv.y) * (0.034 + 0.073 * column);
    }
    hue *= uGain * (ink ? (0.49 + uSpace.w * 0.37)
                        : (0.43 + uSpace.w * 0.37 + uBody.y * 0.15));
    float glare = sqrt(dot(hue * hue, vec3(0.2126, 0.7152, 0.0722)));
    hue *= min(1.0, (ink ? 0.265 : 0.40) / max(0.001, glare));
    if (ink) {
        // The shape stays perfectly folded. Only the light leans across it.
        float side = 2.0 * smoothstep(0.41, 0.59, qt_TexCoord0.x) - 1.0;
        hue *= 1.0 - 0.3 * (abs(uSpace.y) - side * uSpace.y);
    }
    float alpha = min(1.0, max(hue.r, max(hue.g, hue.b)) * 1.18);
    fragColor = qt_Opacity * vec4(min(hue, vec3(alpha)), alpha);
}
