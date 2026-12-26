shader_type spatial;
// The surface patterns of Theo, computed from the position on the model.
// No textures, no waiting. Details fade before they become smaller than a
// pixel. world.gd sets the values from its `details`. The definitions below
// name the parts this scene uses.
render_mode cull_back;
//PARTS

group_uniforms finish;
uniform vec4 albedo : source_color = vec4(1.0);
uniform sampler2D albedo_texture : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
// Stays 0.5 where a renderer keeps colours in sRGB, as Compatibility does.
uniform vec4 grey : source_color = vec4(0.5, 0.5, 0.5, 1.0);
uniform float metallic = 0.0;
uniform float roughness = 0.7;
uniform vec3 emission = vec3(0.0);
group_uniforms pattern;
// 1 stone, 2 bark, 3 oxide, 4 ripples, 5 fabric, 7 root, 8 moss, 9 foliage,
// 10 wood, 11 planks, 12 tiles, 13 blocks, 14 hewn, 15 plaster, 16 marble,
// 17 granite, 18 concrete, 19 metal, 20 weave, 21 plain.
uniform int look = 21;
uniform int number = 0;
// Zero follows the longest side of each body.
uniform vec3 axis = vec3(0.0, 0.0, 1.0);
// Cells per metre, bump, contrast, variation of the roughness.
uniform vec4 pattern = vec4(4.0, 0.4, 0.3, 0.1);
uniform float grain = 0.0;
// Linear colour, or a share of the first one below zero.
uniform vec3 tint = vec3(-1.0);
group_uniforms traces;
// Colour and scale, then coverage, roughness, slope, bump.
uniform vec4 deposit_color = vec4(0.0, 0.0, 0.0, 1.0);
uniform vec4 deposit = vec4(0.0);
// Water line, fade, wetness, rubbed slopes.
uniform vec4 weather = vec4(0.0);
// Edges, dirt, streaks, rust and dust, cracks.
uniform vec4 age = vec4(0.0);
uniform vec2 age_more = vec2(0.0);
// 0 no texture and no marks, 1 texture, 2 marks, 3 both.
uniform int channels = 0;
#ifdef SWAY
group_uniforms wind;
// 1 for plants that move, 0 for all that stands still.
uniform float sway = 0.0;
// Share of the light that shines through leaves.
uniform float through = 0.0;
// Direction and strength over the ground, as the grass has it.
uniform vec2 wind = vec2(0.6, -0.25);
#endif

// Theo's axes: Z up, in metres.
varying vec3 place; // on the model
varying vec3 apart; // the same, different for each copy
varying vec3 world; // where this copy was placed at the start
varying vec3 facing;
varying vec4 traces;
varying flat vec2 turned;
varying flat vec3 view_x;
varying flat vec3 view_y;
varying flat vec3 view_z;

struct Fields {
    vec4 f[9];
};
struct Craft {
    vec3 slope;
    float value;
    float tint;
    float gloss;
    float fill;
};
struct Aged {
    vec3 color;
    vec3 slope;
    vec3 under;
    float rough;
    float bare;
    float metal;
};

uint hash32(uint key) {
    uint x = key;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    return x ^ (x >> 16u);
}
uvec4 hash4(uvec4 key) {
    uvec4 x = key;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    return x ^ (x >> 16u);
}
// The noise of the renderer with the same numbers, all eight corners at once.
vec4 lattice(vec3 p, uint s) {
    vec3 q = floor(p);
    uvec3 x0 = uvec3(ivec3(q)) * uvec3(0x9e3779b1u, 0x85ebca77u, 0xc2b2ae3du);
    uvec3 x1 = x0 + uvec3(0x9e3779b1u, 0x85ebca77u, 0xc2b2ae3du);
    vec3 t = p - q;
    vec3 u = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    vec3 du = t * t * (t - 1.0) * (t - 1.0) * 30.0;
    uvec4 k = uvec4(x0.x, x1.x, x0.x, x1.x) ^ uvec4(x0.y, x0.y, x1.y, x1.y) ^ uvec4(s);
    uvec4 lo = k ^ uvec4(x0.z);
    uvec4 hi = k ^ uvec4(x1.z);
    vec4 l = vec4(hash4(lo)) * (2.0 / 4294967295.0) - 1.0;
    vec4 h = vec4(hash4(hi)) * (2.0 / 4294967295.0) - 1.0;
    vec4 m = mix(l, h, u.z);
    vec4 dz = (h - l) * du.z;
    vec2 a = mix(m.xz, m.yw, u.x);
    vec2 dx = (m.yw - m.xz) * du.x;
    vec2 z = mix(dz.xz, dz.yw, u.x);
    return vec4(mix(a.x, a.y, u.y), mix(dx.x, dx.y, u.y), (a.y - a.x) * du.y, mix(z.x, z.y, u.y));
}

//CRAFT

// The older patterns, in metres of the world.
Craft older(vec3 p, uint s, float px) {
    Fields noise = layers(look, p, s, px);
    vec4 x = vec4(p.x, 1.0, 0.0, 0.0);
    vec4 y = vec4(p.y, 0.0, 1.0, 0.0);
    vec4 z = vec4(p.z, 0.0, 0.0, 1.0);
#ifdef LOOK_1
    if (look == 1) {
        vec4 body = noise.f[0];
        vec4 mid = noise.f[1];
        vec4 sand = noise.f[2];
        vec4 fine = noise.f[3];
        vec4 grit = noise.f[4];
        vec4 vein = rdg(body + mid * 0.36 + sand * 0.09, 340.0, px);
        vec4 h = body * 0.38 + mid * 0.22 + sand * 0.089 + fine * 0.026 + grit * 0.006 - vein * 0.066;
        float v = body.x * 0.54 + mid.x * 0.52 + sand.x * 0.83 + fine.x * 0.5 + grit.x * 0.36 - vein.x * 0.63;
        return Craft(h.yzw, v, clamp(0.32 - body.x * 0.72 + mid.x * 0.4, 0.0, 1.0), 0.0, 0.0);
    }
#endif
#ifdef LOOK_2
    if (look == 2) {
        vec4 fibres = noise.f[0] + noise.f[1] * 0.46 + noise.f[2] * 0.12;
        vec4 cuts = rdg(fibres + noise.f[3] * 0.035, 83.0, px);
        vec4 dust = noise.f[4];
        vec4 h = fibres * 0.55 - cuts * 0.215 + dust * 0.047 + noise.f[5] * 0.027;
        return Craft(h.yzw, 0.22 + fibres.x * 0.38 + dust.x * 0.6 - cuts.x * 1.32, clamp(cuts.x + 0.38 * dust.x, 0.0, 1.0), 0.0, 0.0);
    }
#endif
#ifdef LOOK_3
    if (look == 3) {
        vec4 metal_ = noise.f[0] + noise.f[1] * 0.54 + noise.f[2] * 0.34;
        vec4 speck = noise.f[3];
        vec4 edge = rdg(metal_ + speck * 0.14, 116.0, px);
        float area = clamp(0.44 + metal_.x * 1.46 + speck.x * 0.36, 0.0, 1.0);
        vec4 h = metal_ * 0.136 + edge * 0.045 + speck * 0.039;
        return Craft(h.yzw, metal_.x * 0.64 + speck.x * 0.88 - edge.x * 0.56, area * area * (3.0 - 2.0 * area), 0.0, 0.0);
    }
#endif
#ifdef LOOK_4
    if (look == 4) {
        vec4 drift = noise.f[0];
        vec4 eddy = noise.f[1];
        vec4 a = wav(x * 5.7 + y * 2.15 + z * 0.87 + drift * 4.1, px);
        vec4 b = wav(y * 11.77 - x * 2.6 + z * 3.1 + eddy * 2.7, px);
        vec4 c = wav(x * 17.42 - y * 8.17 + z * 1.83 + eddy * 4.2, px);
        vec4 h = a * 0.153 + b * 0.086 + c * 0.04 + noise.f[3] * 0.071;
        return Craft(h.yzw, 0.42 * a.x + 0.25 * b.x + 0.33 * eddy.x, clamp(0.5 + 0.53 * drift.x, 0.0, 1.0), 0.0, 0.0);
    }
#endif
#ifdef LOOK_7
    if (look == 7) {
        vec4 twist = noise.f[0];
        vec4 trunk = noise.f[1] + twist * 0.63;
        vec4 mid = noise.f[2] + noise.f[3] * 0.4;
        vec4 veins = rdg(trunk + mid * 0.23 + noise.f[4] * 0.043, 94.0, px);
        vec4 fibres = wav(x * 13.4 + y * 7.9 + twist * 8.6 + mid * 1.47 + z * 0.53, px);
        vec4 dust = noise.f[5];
        vec4 h = trunk * 0.56 + mid * 0.108 + fibres * 0.023 - veins * 0.216 + dust * 0.014;
        return Craft(h.yzw, 0.23 + mid.x * 0.35 + fibres.x * 0.21 + 0.39 * dust.x - veins.x * 1.31,
            clamp(0.32 + veins.x * 0.83 - trunk.x * 0.49, 0.0, 1.0), 0.0, 0.0);
    }
#endif
#ifdef LOOK_8
    if (look == 8) {
        vec4 bed = noise.f[0];
        vec4 lobes = noise.f[1];
        vec4 fluff = noise.f[2];
        vec4 tips = noise.f[3];
        vec4 pad = rdg(lobes + bed * 0.46 + fluff * 0.18, 12.0, px);
        vec4 h = bed * 0.43 + lobes * 0.19 + fluff * 0.087 + tips * 0.032 + pad * 0.109;
        return Craft(h.yzw, 0.51 * bed.x + 0.47 * lobes.x + fluff.x * 0.78 + tips.x * 0.61 - 0.35 * pad.x,
            clamp(0.5 + fluff.x * 0.64 + lobes.x * 0.43, 0.0, 1.0), 0.0, 0.0);
    }
#endif
#ifdef LOOK_9
    if (look == 9) {
        vec4 dye = noise.f[0];
        vec4 speck = noise.f[1];
        vec4 vein = wav(x * 3.13 + dye * 1.4 + z * 0.9, px);
        vec4 ribs = rdg(wav(y * 15.57 + vein * 5.64 + dye * 1.25, px), 18.0, px);
        vec4 mid = rdg(vein, 94.0, px);
        vec4 h = mid * 0.047 + ribs * 0.012 + speck * 0.012 + dye * 0.18;
        return Craft(h.yzw, 0.46 * dye.x + 0.59 * mid.x + 0.39 * ribs.x + 0.28 * speck.x,
            clamp(0.18 + 0.5 * dye.x + ribs.x * 0.39 + mid.x * 0.68, 0.0, 1.0), 0.0, 0.0);
    }
#endif
#ifdef LOOK_5
    vec4 dye = noise.f[0];
    vec4 a = wav(x * 16.0 + y * 4.0 + z * 7.0 + dye, px);
    vec4 b = wav(y * 16.0 - z * 6.0 + x * 3.0, px);
    vec4 h = a * 0.044 + b * 0.044 + noise.f[1] * 0.049;
    return Craft(h.yzw, 0.41 * a.x + 0.36 * b.x + dye.x * 0.7, clamp(0.5 + dye.x, 0.0, 1.0), 0.0, 0.0);
#else
    return Craft(vec3(0.0), 0.0, 0.0, 0.0, 0.0);
#endif
}
vec3 inward(vec3 v) {
    return vec3(turned.y * v.x + turned.x * v.y, turned.y * v.y - turned.x * v.x, v.z);
}
vec3 outward(vec3 v) {
    return vec3(turned.y * v.x - turned.x * v.y, turned.y * v.y + turned.x * v.x, v.z);
}

vec3 to_linear(vec3 c) {
    return mix(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, lessThan(c, vec3(0.04045)));
}
vec3 to_srgb(vec3 c) {
    return mix(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, c * 12.92, lessThan(c, vec3(0.0031308)));
}

#ifdef SWAY
// Metres that a point at this height moves. The root stands still.
vec3 bent(vec3 root, vec3 p, float high) {
    float h = max(high, 0.0);
    float reach = 0.055 * h * h / (0.35 + h) / (1.0 + 0.12 * h);
    float t = TIME * 1.15 - dot(root.xz, wind) * 0.35;
    float gust = 0.55 + 0.45 * sin(t * 0.37 + root.x * 0.13);
    vec3 way = vec3(wind.x, 0.0, wind.y);
    vec3 move = way * (0.4 + 0.6 * sin(t + h * 0.4)) * gust * reach;
    // Leaves tremble in small groups.
    vec3 q = p * 5.3 + root;
    move += vec3(sin(q.y + t * 3.1), 0.45 * sin(q.x + t * 3.7), sin(q.z + t * 2.6))
        * length(wind) * gust * min(reach, 0.03) * 0.3;
    return move;
}
#endif
void vertex() {
    float size = length(MODEL_MATRIX[1].xyz);
    place = vec3(VERTEX.x, -VERTEX.z, VERTEX.y) * size;
    facing = vec3(NORMAL.x, -NORMAL.z, NORMAL.y);
    // The first place of a copy, set once. A pattern stays when it moves.
    vec4 start = INSTANCE_CUSTOM;
    turned = vec2(sin(start.w), cos(start.w));
    apart = place + start.xyz * vec3(7.31, 5.17, 3.77);
    world = outward(place) + start.xyz;
    view_x = normalize(MODELVIEW_NORMAL_MATRIX * vec3(1.0, 0.0, 0.0));
    view_y = normalize(MODELVIEW_NORMAL_MATRIX * vec3(0.0, 0.0, -1.0));
    view_z = normalize(MODELVIEW_NORMAL_MATRIX * vec3(0.0, 1.0, 0.0));
    traces = vec4(9.0, 9.0, 9.0, 0.87);
    if (channels == 2) {
        traces = vec4(UV, UV2);
    }
    if (channels == 3) {
        traces = vec4(UV2, CUSTOM0.xy);
    }
    traces.xyz *= size;
#ifdef SWAY
    if (sway > 0.0) {
        vec3 move = bent(MODEL_MATRIX[3].xyz, VERTEX * size, VERTEX.y * size) * sway;
        VERTEX += (move * mat3(MODEL_MATRIX)) / (size * size);
    }
#endif
}

void fragment() {
    vec3 n = normalize(facing);
    vec3 z = axis;
    if (dot(z, z) == 0.0) {
        int longest = clamp(int(traces.w * 3.0), 0, 2);
        z = vec3(float(longest == 0), float(longest == 1), float(longest == 2));
    }
    vec3 x = normalize(cross(mix(vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0), step(abs(z.z), 0.949999)), z));
    vec3 y = cross(z, x);
    vec2 foot = vec2(length(dFdx(place)), length(dFdy(place)));
    // Between both sides of a pixel, so floors keep their pattern at low angles.
    float metre = max(min(foot.x, foot.y), 0.6 * max(foot.x, foot.y));
    float px = metre * pattern.x;
    uint s = uint(number);
    vec3 base = albedo.rgb;
    if (channels == 1 || channels == 3) {
        base *= texture(albedo_texture, UV).rgb;
    }
    bool encoded = grey.r > 0.4;
    if (encoded) {
        base = to_linear(base);
    }
    bool worked = look >= 10;
    bool pieces = look == 10 || look == 14 || look == 16 || look == 17 || look == 19;
    // Older patterns lie in the world, all others on the model.
    vec3 m = n;
    vec3 at = place;
    if (pieces) {
        at = apart;
    }
    if (!worked) {
        at = world;
        m = outward(n);
    }
    vec3 p = vec3(dot(at, x), dot(at, y), dot(at, z)) * pattern.x;
    Craft c;
#ifdef WORKED
    if (worked) {
        c = craft(look, p, vec3(dot(n, x), dot(n, y), dot(n, z)), s, traces.w, px);
    } else {
        c = older(p, s, px);
    }
#else
    c = older(p, s, px);
#endif
    vec3 g = x * c.slope.x + y * c.slope.y + z * c.slope.z;
    vec3 slope = (g - m * dot(m, g)) * pattern.y;
    float k = clamp(c.value, -1.0, 1.0);
    vec3 color = base;
    if (tint.x >= 0.0) {
        color = mix(base, tint, c.tint * pattern.z);
    } else if (worked) {
        color = mix(base, -tint * base, c.tint * pattern.z);
    }
    color *= 1.0 + k * pattern.z;
    float rough = clamp(roughness - pattern.w * k + c.gloss, 0.0, 1.0);
#ifdef DEPOSIT
    if (deposit.x > 0.0) {
        vec3 q = world * deposit_color.w;
        float w = metre * deposit_color.w;
        const float cells[4] = float[4](1.0, 3.71, 13.9, 46.3);
        const uint seeds[4] = uint[4](0x74efu, 0xb2abu, 0x51d5u, 0x92ccu);
        vec4 v[4];
        for (int i = 0; i < 4; i++) {
            v[i] = fld(q, vec3(cells[i]), s ^ seeds[i], w);
        }
        vec4 a = v[0];
        vec4 b = v[1];
        vec4 e = v[2];
        vec4 f = v[3];
        float t = clamp(0.5 + (deposit.x - 0.5) * 6.0 + (a.x + 0.52 * b.x + 0.31 * e.x + 0.24 * f.x) * 1.76
            + (deposit.z * n.z - abs(deposit.z) * 0.5) * 1.89, 0.0, 1.0);
        t = max(t * t * (3.0 - 2.0 * t), step(1.0, deposit.x));
        color = mix(color, deposit_color.rgb * max(0.0, 1.0 + 0.26 * b.x + 0.38 * e.x + 0.54 * f.x), t);
        rough = mix(rough, deposit.y, t);
        // The gradients of a field are per unit of its own argument here.
        vec3 r = (b.yzw * (0.19 / 3.71) + e.yzw * (0.48 / 13.9) + f.yzw * (0.86 / 46.3)) * deposit.w;
        slope += (r - m * dot(m, r)) * t;
    }
#endif
#ifdef GRAIN
    if (grain > 0.0) {
        vec3 l = vec3(1.0);
        if (look == 2 || look == 7) {
            l = vec3(1.33, 1.33, 0.42);
        }
        const float cells[3] = float[3](5.83, 16.79, 46.43);
        const uint seeds[3] = uint[3](0x732fu, 0xa345u, 0x3e03u);
        vec4 v[3];
        for (int i = 0; i < 3; i++) {
            v[i] = fld(p, l * cells[i], s ^ seeds[i], px);
        }
        vec4 a = v[0];
        vec4 b = v[1];
        vec4 e = v[2];
        vec4 cuts = rdg(a + b * 0.52 + e * 0.24, 97.0, px);
        vec4 h = a * 0.083 + b * 0.044 + e * 0.017 - cuts * 0.013;
        float shade = clamp(0.12 + 0.49 * a.x + 0.59 * b.x + 0.57 * e.x - 0.64 * cuts.x, -0.95, 1.0);
        vec3 r = x * h.y + y * h.z + z * h.w;
        slope += (r - m * dot(m, r)) * (grain * pattern.y);
        color *= 1.0 + shade * grain;
        rough = clamp(rough - 0.15 * shade * grain, 0.0, 1.0);
    }
#endif
#ifdef WEATHER
    if (weather.y > 0.0) {
        float a = fld(world, vec3(1.72), s ^ 0x5ca7u, metre).x;
        float b = fld(world, vec3(8.7), s ^ 0xa56fu, metre).x;
        float up = min(1.0, abs(n.z));
        float worn = weather.w * (4.0 * up * (1.0 - up)) * clamp(0.62 + 0.65 * a + 0.28 * b, 0.0, 1.0);
        float t = clamp(1.0 + (weather.x - world.z) / weather.y + 0.29 * a + 0.16 * b, 0.0, 1.0);
        float wet = weather.z * t * t * (3.0 - 2.0 * t);
        color = mix(color, base * 1.18 + vec3(0.026), worn) * (1.0 - 0.49 * wet);
        rough = rough * (1.0 - 0.26 * worn) * (1.0 - wet) + 0.16 * wet;
        slope *= (1.0 - 0.55 * worn) * (1.0 - 0.28 * wet);
    }
#endif
    if (!worked) {
        slope = inward(slope);
    }
    float bare = 1.0;
#ifdef AGE
    if (max(max(age.x, age.y), max(max(age.z, age.w), max(age_more.x, age_more.y))) > 0.0) {
        Aged o = ageing(Aged(color, slope, base, rough, 1.0, metallic), apart, place.z, n, traces, age, age_more, c.fill, s, metre);
        color = o.color;
        slope = o.slope - n * dot(n, o.slope);
        rough = clamp(o.rough, 0.0, 1.0);
        bare = o.bare;
    }
#endif
    // From afar a pixel averages the steep sides of a pit. Right in front of
    // the eye they stand alone, and a lamp along the wall turns them black.
    slope *= mix(0.4, 1.0, smoothstep(0.3, 2.5, length(VERTEX)));
    n = normalize(n - slope * inversesqrt(1.0 + dot(slope, slope) * 0.32));
    vec3 eye = vec3(dot(VIEW, view_x), dot(VIEW, view_y), dot(VIEW, view_z));
    float metal = metallic * bare;
    float room = metal * mirrored(outward(n), outward(eye), rough);
    metal -= room;
    // The rest keeps its highlights, so the colour makes up for it.
    color = clamp(clamp(color, vec3(0.0), vec3(1.0)) / (1.0 - room), vec3(0.0), vec3(1.0));
    ALBEDO = encoded ? to_srgb(color) : color;
    METALLIC = metal;
    ROUGHNESS = rough;
    EMISSION = encoded ? to_srgb(emission) : emission;
#ifdef SWAY
    BACKLIGHT = ALBEDO * through;
#endif
    NORMAL = normalize(view_x * n.x + view_y * n.y + view_z * n.z);
}
