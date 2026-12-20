#version 440

// Lava convection in a single low-resolution pass.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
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
    vec2 uReading;
    vec4 uSleeve;  // normalized origin and size, or zero for previews and shell
};

float lens(vec2 uv, vec4 l) {
    vec2 d = (uv - l.xy) / max(l.zw, vec2(0.001));
    float q = dot(d, d);
    return 1.0 / (1.0 + q * (1.0 + 0.36 * q));
}

void main() {
    vec2 uv = qt_TexCoord0;
    float t = uPhase;
    // Convection is slow. Heat (uBody.y) carries the larger bulbs up
    // while a short pressure front (uBody.x) ripples across the surface.
    uv.x += 0.045 * sin(uv.y * 6.3 + t * 0.8) + 0.021 * sin(uv.y * 14.0 - t * 0.6);
    uv.y += 0.051 * sin(uv.x * 7.2 - t * 0.73) + 0.016 * sin(uv.x * 14.0 + t)
          + 0.019 * uBody.x * cos(uv.x * 19.0 - t) * smoothstep(0.40, 1.0, uv.y);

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

    float cut = 0.73;
    float edge = density - cut;
    float pool = smoothstep(-0.25, 0.145, edge);
    float rim = exp(-abs(edge) * 12.0);
    float glow = smoothstep(0.08, cut, density);
    float current = uv.x * 6.0 + uv.y * 9.0 - t;
    float pearl = 0.5 + 0.5 * cos(current);
    float strata = pow(0.5 + 0.5 * cos(density * 25.0 + current * 0.45), 5.0);
    float veins = strata * 0.19 * pool * (0.45 + 0.55 * pearl);
    float reading = uReading.x < 0.0 ? 0.0 :
        smoothstep(uReading.x - 0.042, uReading.x + 0.19, qt_TexCoord0.x) *
        smoothstep(uReading.y - 0.025, uReading.y + 0.135, qt_TexCoord0.y);
    // Leave a quiet border around the actual sleeve instead of letting a
    // passing bright rim erase its silhouette. The sleeve itself is unchanged.
    vec2 halfSleeve = uSleeve.zw * 0.5;
    vec2 outside = max(abs(qt_TexCoord0 - uSleeve.xy - halfSleeve) - halfSleeve, vec2(0.0));
    float sleeve = uSleeve.z <= 0.0 ? 0.0
        : 1.0 - smoothstep(0.008, 0.11, length(outside * vec2(1.35, 1.0)));

    // A low-frequency bath joins the bulbs in the negative space. It carries
    // palette color, not a stretched cover; the gap still reads as a valley.
    float drift = clamp(0.22 + 0.52 * uv.y + 0.17 * sin(uv.x * 4.2 - uv.y * 2.7 + t * 0.23), 0.0, 1.0);
    vec3 bath = mix(mix(uMid.rgb, uPearl.rgb, 0.23), mix(uHigh.rgb, uLow.rgb, 0.52), drift);
    bath = mix(bath, bath * (0.28 / max(0.14, max(bath.r,max(bath.g,bath.b)))), 0.42);
    bath = mix(bath, pigment, 0.26 * glow);
    float veil = 0.18 + 0.065 * glow + 0.04 * sin(uv.x * 5.2 + uv.y * 2.6 + t * 0.26);
    vec3 bed = bath * veil * (1.0 - 0.30 * reading) * (1.0 - 0.27 * sleeve);

    float highlight = (rim * (0.16 + 0.37 * pearl) + veins * 0.76)
                      * (1.0 - 0.76 * reading) * (1.0 - 0.64 * sleeve);
    vec3 hue = pigment * (0.19 * glow + (0.46 + 0.17 * pearl) * pool);
    hue += mix(pigment, uPearl.rgb, 0.17) * highlight;
    hue = max(vec3(0.0), mix(vec3(dot(hue, vec3(0.2126, 0.7152, 0.0722))), hue, 1.17));
    hue *= (0.60 + uSpace.w * 0.28 + uBody.y * 0.12) * (1.0 - 0.40 * sleeve);
    hue = uGain * (hue + bed);
    float glare = sqrt(dot(hue * hue, vec3(0.2126, 0.7152, 0.0722)));
    float ceiling = min(mix(0.34, 0.17, reading), mix(0.34, 0.19, sleeve));
    hue *= min(1.0, ceiling / max(0.001, glare));
    float alpha = min(1.0, max(hue.r, max(hue.g, hue.b)) * 1.18);
    fragColor = qt_Opacity * vec4(min(hue, vec3(alpha)), alpha);
}
