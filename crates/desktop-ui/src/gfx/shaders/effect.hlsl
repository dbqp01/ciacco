cbuffer SynCb : register(b0)
{
    float4 Params[16];
    float4 OrbPos[28];
    float4 OrbCol[28];
    float4 OrbMeta[28];
    float4 Lenses[7];
    float4 Colors[4];
    float4 Pad[8];
};

struct VSOut
{
    float4 pos : SV_POSITION;
    float2 uv : TEXCOORD0;
};

VSOut VSMain(uint id : SV_VertexID)
{
    float2 p = float2((id << 1) & 2, id & 2);
    VSOut output;
    output.pos = float4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    output.uv = p;
    return output;
}

float hash12(float2 p)
{
    float3 p3 = frac(float3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}

float vnoise(float2 p)
{
    float2 i = floor(p);
    float2 f = frac(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    return lerp(
        lerp(hash12(i), hash12(i + float2(1.0, 0.0)), u.x),
        lerp(hash12(i + float2(0.0, 1.0)), hash12(i + float2(1.0, 1.0)), u.x),
        u.y
    );
}

float fbm(float2 p)
{
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 3; ++i)
    {
        v += a * vnoise(p);
        p = p * 2.03 + float2(13.7, 29.1);
        a *= 0.5;
    }
    return v;
}

float quasiDist(float2 d, float radius, float band, float seed, float organic, float time)
{
    if (organic <= 0.01)
        return length(d) / max(0.005, radius);
    float angle = atan2(d.y, d.x);
    float speed = 0.42 + min(band, 2.0) * 0.28;
    float l2 = sin(angle * 2.0 + seed * 6.283 + time * speed);
    float l3 = cos(angle * 3.0 - seed * 4.13 + time * speed * 0.78);
    float shape = (0.095 * l2 + 0.065 * l3) * organic;
    float2 wn = float2(
        vnoise(d * 3.6 + float2(seed * 7.0, time * 0.38)) - 0.5,
        vnoise(d * 3.6 + float2(seed * 3.0 + 11.0, -time * 0.34)) - 0.5
    );
    float2 dw = d + wn * radius * 0.20 * organic;
    return length(dw) / max(0.005, radius * (1.0 + shape));
}

float4 PSBokeh(VSOut input, float4 fragCoord : SV_Position) : SV_Target
{
    float2 vUv = float2(input.uv.x, 1.0 - input.uv.y);
    float time = Params[0].x;
    float aspect = max(0.5, Params[0].y);
    float duck = Params[0].z;
    float organic = Params[0].w;
    float timbre = Params[1].x;
    float power = Params[1].y;
    int count = (int)(Params[1].z + 0.5);
    float opacityScale = Params[1].w;
    float ceiling = Params[2].x;
    float vibrance = Params[2].y;

    float3 bassAcc = 0.0;
    float3 midAcc = 0.0;
    float3 highAcc = 0.0;
    float3 ambAcc = 0.0;
    for (int i = 0; i < 28; ++i)
    {
        if (i >= count)
            break;
        float4 pos = OrbPos[i];
        float4 col = OrbCol[i];
        float4 meta = OrbMeta[i];
        if (col.a <= 0.002)
            continue;
        float2 d = vUv - pos.xy;
        d.x *= aspect;
        float radius = max(0.005, pos.z);
        if (dot(d, d) > radius * radius * 18.0)
            continue;
        float band = meta.x;
        float seed = meta.z;
        float focusZ = meta.w;
        float rn = quasiDist(d, radius, band, seed, organic * (band > 2.5 ? 0.55 : 0.42), time);
        float k = pos.w * lerp(0.76, 1.16, focusZ);
        float core = exp(-rn * rn * k);
        float halo = exp(-rn * rn * (k * 0.34)) * lerp(0.44, 0.32, focusZ);
        float modT = 1.0;
        float3 tint = col.rgb;
        if (timbre > 0.01 && meta.y < 0.5)
        {
            if (band < 0.5)
            {
                modT = lerp(1.0, 0.90 + 0.14 * sin(time * 1.4 + seed * 6.28), timbre * 0.7);
            }
            else if (band < 1.5)
            {
                float silk = fbm(d * 10.0 + float2(seed * 9.0, time * 0.55));
                modT = lerp(1.0, 0.84 + 0.34 * silk, timbre * 0.65);
                tint = lerp(tint, min(float3(1.0, 1.0, 1.0), tint * 1.16 + 0.10), core * timbre * 0.32);
            }
            else if (band < 2.5)
            {
                float shimmer = fbm(d * 18.0 - float2(time * 1.3, seed * 11.0));
                modT = lerp(1.0, 0.74 + 0.54 * shimmer, timbre * 0.70);
                tint = lerp(tint, float3(1.0, 1.0, 1.0), core * timbre * 0.25);
            }
        }
        float iris = 0.0;
        if (meta.y < 0.5 && band > 0.5 && band < 2.5)
        {
            float offset = rn - 0.86;
            iris = exp(-offset * offset * 82.0) * smoothstep(0.56, 0.94, focusZ);
            iris *= 0.36 + 0.24 * smoothstep(-0.6, 0.6, d.y / radius);
        }
        float3 contrib = tint * ((core * 0.80 + halo + iris) * modT * col.a);
        if (meta.y > 0.5)
            ambAcc += contrib;
        else if (band < 0.5)
            bassAcc += contrib;
        else if (band < 1.5 || band > 2.5)
            midAcc += contrib;
        else
            highAcc += contrib;
    }

    float dMid = lerp(1.0, 0.84, duck);
    float dHigh = lerp(1.0, 0.76, duck);
    float dAmb = lerp(1.0, 0.38, duck);
    float3 col = (bassAcc * (1.0 + duck * 0.42) + midAcc * dMid + highAcc * dHigh + ambAcc * dAmb) * power;

    float maxC = max(col.r, max(col.g, col.b));
    if (maxC < 0.0018)
        return float4(0.0, 0.0, 0.0, 0.0);
    float cMax = (maxC * ceiling) / (maxC + 0.56);
    float3 mapped = col * (cMax / max(maxC, 1e-5));
    float lum = dot(mapped, float3(0.2126, 0.7152, 0.0722));
    mapped = lerp(float3(lum, lum, lum), mapped, 1.18 * vibrance);
    mapped = clamp(mapped, 0.0, ceiling);
    mapped = pow(max(mapped, 0.0), float3(1.06, 1.06, 1.06));
    float n1 = hash12(fragCoord.xy + frac(time * 13.7));
    float n2 = hash12(fragCoord.xy + frac(time * 29.3) + 17.1);
    float dither = (n1 + n2 - 1.0) / 255.0;
    float2 readingOrigin = Params[4].xy;
    float reading = readingOrigin.x < 0.0 ? 0.0 :
        smoothstep(readingOrigin.x - 0.042, readingOrigin.x + 0.19, input.uv.x) *
        smoothstep(readingOrigin.y - 0.025, readingOrigin.y + 0.035, input.uv.y);
    mapped *= 1.0 - 0.74 * reading;
    float activeMask = smoothstep(0.002, 0.014, lum);
    mapped = max(0.0, mapped + dither * activeMask);
    mapped *= opacityScale;
    float glare = sqrt(dot(mapped * mapped, float3(0.2126, 0.7152, 0.0722)));
    mapped *= min(1.0, 0.405 / max(0.001, glare));
    float outAlpha = clamp(max(mapped.r, max(mapped.g, mapped.b)) * 1.18, 0.0, 1.0);
    return float4(mapped, outAlpha);
}

float lens(float2 uv, float4 l)
{
    float2 d = (uv - l.xy) / max(l.zw, float2(0.001, 0.001));
    float q = dot(d, d);
    return 1.0 / (1.0 + q * (1.0 + 0.36 * q));
}

float4 PSLava(VSOut input) : SV_Target
{
    float2 uv = input.uv;
    float phase = Params[2].w;
    float gain = Params[2].z;
    float pulse = Params[7].x;
    float lift = Params[7].y;
    float phrase = Params[7].z;
    float air = Params[3].w;
    float width = Params[6].z;
    float pan = Params[8].y;
    float tone = Params[7].w;
    float energy = Params[8].x;
    float2 readingOrigin = Params[4].xy;
    float4 sleeve = Params[5];

    float2 warped = uv;
    warped.x += 0.045 * sin(uv.y * 6.3 + phase * 0.8) + 0.021 * sin(uv.y * 14.0 - phase * 0.6);
    warped.y += 0.051 * sin(uv.x * 7.2 - phase * 0.73) + 0.016 * sin(uv.x * 14.0 + phase)
              + 0.019 * pulse * cos(uv.x * 19.0 - phase) * smoothstep(0.40, 1.0, uv.y);

    float root = lens(warped, Lenses[0]);
    float first = lens(warped, Lenses[1]);
    float second = lens(warped, Lenses[2]);
    float drop = lens(warped, Lenses[3]);
    float airLens = lens(warped, Lenses[4]);
    float flare = lens(warped, Lenses[5]);
    float density = root + first + second + drop + airLens + flare;
    float3 pigment = (Colors[0].rgb * (root + 0.58 * drop)
                    + Colors[1].rgb * (first + 0.42 * drop)
                    + Colors[2].rgb * (second + 0.5 * flare)
                    + Colors[3].rgb * (airLens + 0.5 * flare)) / max(0.001, density);

    float cut = 0.73;
    float edge = density - cut;
    float pool = smoothstep(-0.25, 0.145, edge);
    float rim = exp(-abs(edge) * 12.0);
    float glow = smoothstep(0.08, cut, density);
    float current = uv.x * 6.0 + uv.y * 9.0 - phase;
    float pearl = 0.5 + 0.5 * cos(current);
    float strata = pow(0.5 + 0.5 * cos(density * 25.0 + current * 0.45), 5.0);
    float veins = strata * 0.19 * pool * (0.45 + 0.55 * pearl);
    float reading = readingOrigin.x < 0.0 ? 0.0 :
        smoothstep(readingOrigin.x - 0.042, readingOrigin.x + 0.19, uv.x) *
        smoothstep(readingOrigin.y - 0.025, readingOrigin.y + 0.135, uv.y);
    float2 halfSleeve = sleeve.zw * 0.5;
    float2 outside = max(abs(uv - sleeve.xy - halfSleeve) - halfSleeve, float2(0.0, 0.0));
    float sleeveMask = sleeve.z <= 0.0 ? 0.0
        : 1.0 - smoothstep(0.008, 0.11, length(outside * float2(1.35, 1.0)));

    float drift = clamp(0.22 + 0.52 * uv.y + 0.17 * sin(uv.x * 4.2 - uv.y * 2.7 + phase * 0.23), 0.0, 1.0);
    float3 bath = lerp(lerp(Colors[1].rgb, Colors[3].rgb, 0.23), lerp(Colors[2].rgb, Colors[0].rgb, 0.52), drift);
    bath = lerp(bath, bath * (0.28 / max(0.14, max(bath.r, max(bath.g, bath.b)))), 0.42);
    bath = lerp(bath, pigment, 0.26 * glow);
    float veil = 0.18 + 0.065 * glow + 0.04 * sin(uv.x * 5.2 + uv.y * 2.6 + phase * 0.26);
    float3 bed = bath * veil * (1.0 - 0.30 * reading) * (1.0 - 0.27 * sleeveMask);

    float highlight = (rim * (0.16 + 0.37 * pearl) + veins * 0.76)
                    * (1.0 - 0.76 * reading) * (1.0 - 0.64 * sleeveMask);
    float3 hue = pigment * (0.19 * glow + (0.46 + 0.17 * pearl) * pool);
    hue += lerp(pigment, Colors[3].rgb, 0.17) * highlight;
    float lum = dot(hue, float3(0.2126, 0.7152, 0.0722));
    hue = max(0.0, lerp(float3(lum, lum, lum), hue, 1.17));
    hue *= (0.60 + energy * 0.28 + lift * 0.12) * (1.0 - 0.40 * sleeveMask);
    hue = gain * (hue + bed);
    float glare = sqrt(dot(hue * hue, float3(0.2126, 0.7152, 0.0722)));
    float ceiling = min(lerp(0.34, 0.17, reading), lerp(0.34, 0.19, sleeveMask));
    hue *= min(1.0, ceiling / max(0.001, glare));
    float alpha = min(1.0, max(hue.r, max(hue.g, hue.b)) * 1.18);
    return float4(min(hue, float3(alpha, alpha, alpha)), alpha);
}

float inkNoise(float2 p)
{
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 3; ++i)
    {
        v += a * vnoise(p);
        p = float2(0.8 * p.x + 0.6 * p.y, -0.6 * p.x + 0.8 * p.y) * 2.03 + float2(1.7, 9.2);
        a *= 0.5;
    }
    return v;
}

float stain(float2 p, float4 lobe, float width)
{
    float2 d = (p - lobe.xy) / max(float2(0.001, 0.001), lobe.zw * float2(width, 0.84));
    return exp(-dot(d, d));
}

float4 PSRorschach(VSOut input) : SV_Target
{
    float2 uv = input.uv;
    float aspect = max(0.5, Params[0].y);
    float low = Params[3].x;
    float mid = Params[3].y;
    float high = Params[3].z;
    float grainBand = Params[6].y;
    float t = Params[6].x;
    float3 inkBase = Colors[0].rgb;
    float3 inkEdge = Colors[3].rgb;
    float gain = Params[2].z;
    float2 readingOrigin = Params[4].xy;
    float viewWidth = Params[6].z;
    float breadth = Params[6].w;

    float2 p = 1.15 * (uv - 0.5) * float2(aspect, 1.0);
    float2 sp = float2(sqrt(p.x * p.x + 0.0006), p.y);
    float2 flow = sp * 1.22;
    float2 q = float2(
        inkNoise(flow * 1.45 + t * float2(-0.11, 0.18)),
        inkNoise(flow * 1.45 + float2(4.3, 1.9) + t * float2(-0.08, 0.14))
    );
    float2 r = float2(
        inkNoise(flow * 1.85 + q * 1.65 + t * float2(-0.14, 0.22)),
        inkNoise(flow * 1.85 + float2(q.y, -q.x) * 1.65 + float2(6.7, 3.1 + t * 0.16))
    );
    float2 wp = sp + (r - 0.44) * (0.30 + mid * 0.18);
    float2 fibres = sp * float2(10.5, 8.2) + 4.2 * r + float2(-0.17, 0.24) * t;
    float grain = inkNoise(fibres);
    float fleck = vnoise(fibres * 2.4 + q * 4.2);
    wp += float2(grain - 0.44, fleck - 0.5) * float2(0.068, 0.022);
    float2 paper = float2(abs(wp.x) / aspect, wp.y + 0.5);
    float pressure = 0.48 + 0.26 * low + 0.14 * breadth;
    float plate = 0.0;
    for (int i = 0; i < 6; ++i)
        plate += stain(paper, Lenses[i], i < 3 ? pressure : 0.50);
    float cut = stain(paper, Lenses[6], 1.3);
    wp.x /= 1.0 + 0.08 * viewWidth;
    float density = 0.53 * plate;
    float3 tint = inkBase * 0.35;
    float total = 0.25;
    float sparks = 0.0;
    int count = (int)(Params[1].z + 0.5);
    for (int oi = 0; oi < 28; ++oi)
    {
        if (oi >= count)
            break;
        float4 pos = OrbPos[oi];
        float4 col = OrbCol[oi];
        float band = OrbMeta[oi].x;
        bool ambient = OrbMeta[oi].y > 0.5;
        float2 center = float2(abs(pos.x - 0.5) * aspect * 0.92 + 0.05, 0.5 - pos.y);
        float2 d = wp - center;
        float radius = max(0.025, pos.z * (band < 0.5 ? 0.78 : band < 1.5 ? 0.72 : 0.62));
        float v = col.a * exp(-dot(d, d) / (radius * radius * 0.72));
        if (band > 1.5 && !ambient)
        {
            sparks += v * 1.15;
        }
        else
        {
            float weight = (ambient ? 0.55 : band < 0.5 ? 1.05 : 0.78) * v;
            density += weight * 0.55;
            tint += col.rgb * weight;
            total += weight;
        }
    }
    tint /= total;
    float n = 0.5 * (r.x + r.y);
    float falloff = 1.0 - smoothstep(0.22, 0.98, length(sp * float2(0.74, 1.08)) / aspect);
    density *= (0.76 + 0.58 * n) * (1.0 - smoothstep(0.18, 0.82, cut));
    float fringe = smoothstep(0.004, 0.12, density);
    float dry = (grain - 0.44) * 0.42 + (fleck - 0.5) * 0.065;
    density += ((n - 0.46) * 0.26 + dry) * falloff * fringe;
    float vein = abs(grain + 0.32 * n - 0.57);
    density *= lerp(0.42 + 0.30 * low, 1.0, smoothstep(0.015, 0.085, vein));
    float contour = pow(0.5 + 0.5 * sin(length(r) * 14.0 + density * 7.0 - t * 1.4), 2.4);
    float3 body = lerp(inkBase * 0.15, tint * (0.72 + mid * 0.35), 0.39 + 0.61 * contour);
    body = lerp(body, inkBase * 0.06, smoothstep(0.44, 0.92, density) * 0.42);
    float wet = smoothstep(0.20, 0.30, density) * (1.0 - smoothstep(0.30, 0.41, density));
    float dots = smoothstep(0.84, 0.98, fleck) * fringe * (1.0 - smoothstep(0.22, 0.36, density));
    float3 light = lerp(tint, inkEdge, 0.24) * wet * (0.48 + high * 0.20);
    light += inkEdge * (0.20 * dots + sparks * smoothstep(0.06, 0.32, density) * (0.75 + 0.15 * grainBand));

    float reading = readingOrigin.x < 0.0 ? 0.0 :
        smoothstep(readingOrigin.x - 0.042, readingOrigin.x + 0.19, uv.x) *
        smoothstep(readingOrigin.y - 0.025, readingOrigin.y + 0.135, uv.y);
    float3 rgb = body * smoothstep(0.21, 0.39, density) + light * (1.0 - 0.75 * reading);
    float peak = max(rgb.r, max(rgb.g, rgb.b));
    rgb *= 1.12 / (peak + 0.50);
    float lum = dot(rgb, float3(0.2126, 0.7152, 0.0722));
    rgb = lerp(float3(lum, lum, lum), rgb, 1.38);
    rgb = pow(clamp(rgb, 0.0, 0.90), float3(1.04, 1.04, 1.04)) * gain;
    float glare = sqrt(dot(rgb * rgb, float3(0.2126, 0.7152, 0.0722)));
    rgb *= min(1.0, lerp(0.39, 0.19, reading) / max(0.001, glare));
    return float4(rgb, min(1.0, max(rgb.r, max(rgb.g, rgb.b)) * 1.18));
}
