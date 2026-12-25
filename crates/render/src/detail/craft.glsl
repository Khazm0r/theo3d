// Patterns and ageing shared by the Vulkan renderer and the Godot shader.
// This is GLSL without ternaries, global variables or implicit conversions.
// gpu/translate.rs turns it into WGSL. detail/craft.rs is the same in f64.
// A vec4 is a scalar field, first its value, then its gradient per cell.
// `px` is the width of a pixel in cells. It fades what a pixel cannot hold,
// and is zero for a renderer that takes many samples.

float fade(float c) {
    return 1.0 - smoothstep(0.35, 0.95, c);
}
vec4 fld(vec3 p, vec3 s, uint seed, float px) {
    float w = fade(px * max(s.x, max(s.y, s.z)));
    if (w <= 0.0) {
        return vec4(0.0);
    }
    return lattice(p * s, seed) * vec4(1.0, s) * w;
}
// Turned against the axes, or level walls would show the cells as squares.
vec4 oct(vec3 p, float s, uint seed, float px) {
    float w = fade(px * s);
    if (w <= 0.0) {
        return vec4(0.0);
    }
    vec3 a = vec3(0.36, 0.48, -0.8);
    vec3 b = vec3(-0.8, 0.6, 0.0);
    vec3 c = vec3(0.48, 0.64, 0.6);
    vec4 v = lattice(vec3(dot(a, p), dot(b, p), dot(c, p)) * s, seed) * w;
    return vec4(v.x, (a * v.y + b * v.z + c * v.w) * s);
}
// The noise of a pattern: cells per unit along each direction, and whether
// it is turned. Zero for none. Kind 0 is for traces of use, 1 to 9 are the
// older patterns, which only Godot reads from here.
vec4 scale_of(int kind, int i) {
    if (kind == 0) {
        if (i == 0) {
            return vec4(1.7, 1.7, 1.7, 1.0);
        }
        if (i == 1) {
            return vec4(6.1, 6.1, 6.1, 1.0);
        }
        if (i == 2) {
            return vec4(23.0, 23.0, 23.0, 1.0);
        }
        if (i == 3) {
            return vec4(61.0, 61.0, 61.0, 1.0);
        }
        if (i == 4) {
            return vec4(10.3, 10.3, 0.14, 0.0);
        }
        if (i == 5) {
            return vec4(29.0, 29.0, 0.5, 0.0);
        }
    }
    if (kind == 1) {
        if (i == 0) {
            return vec4(1.0, 1.0, 1.0, 0.0);
        }
        if (i == 1) {
            return vec4(3.21, 3.21, 3.21, 0.0);
        }
        if (i == 2) {
            return vec4(10.41, 10.41, 10.41, 0.0);
        }
        if (i == 3) {
            return vec4(32.75, 32.75, 32.75, 0.0);
        }
        if (i == 4) {
            return vec4(101.0, 101.0, 101.0, 0.0);
        }
    }
    if (kind == 2) {
        if (i == 0) {
            return vec4(1.0, 1.0, 0.197, 0.0);
        }
        if (i == 1) {
            return vec4(2.6, 2.6, 0.5122, 0.0);
        }
        if (i == 2) {
            return vec4(6.11, 6.11, 1.20367, 0.0);
        }
        if (i == 3) {
            return vec4(12.0, 12.0, 2.364, 0.0);
        }
        if (i == 4) {
            return vec4(11.0, 11.0, 11.0, 0.0);
        }
        if (i == 5) {
            return vec4(21.0, 21.0, 4.137, 0.0);
        }
    }
    if (kind == 3) {
        if (i == 0) {
            return vec4(1.0, 1.0, 1.0, 0.0);
        }
        if (i == 1) {
            return vec4(3.0, 3.0, 3.0, 0.0);
        }
        if (i == 2) {
            return vec4(9.0, 9.0, 9.0, 0.0);
        }
        if (i == 3) {
            return vec4(28.0, 28.0, 28.0, 0.0);
        }
    }
    if (kind == 4) {
        if (i == 0) {
            return vec4(0.52, 0.52, 0.52, 0.0);
        }
        if (i == 1) {
            return vec4(1.63, 1.63, 1.63, 0.0);
        }
        if (i == 3) {
            return vec4(6.2, 6.2, 6.2, 0.0);
        }
    }
    if (kind == 5) {
        if (i == 0) {
            return vec4(0.34, 0.34, 0.34, 0.0);
        }
        if (i == 1) {
            return vec4(7.0, 7.0, 7.0, 0.0);
        }
    }
    if (kind == 7) {
        if (i == 0) {
            return vec4(0.4402, 0.5642, 0.2976, 0.0);
        }
        if (i == 1) {
            return vec4(1.12, 1.12, 0.17136, 0.0);
        }
        if (i == 2) {
            return vec4(3.43, 3.43, 0.52479, 0.0);
        }
        if (i == 3) {
            return vec4(8.13, 8.13, 1.24389, 0.0);
        }
        if (i == 4) {
            return vec4(17.2, 17.2, 2.6316, 0.0);
        }
        if (i == 5) {
            return vec4(23.8, 23.8, 23.8, 0.0);
        }
    }
    if (kind == 8) {
        if (i == 0) {
            return vec4(0.87, 0.87, 0.87, 0.0);
        }
        if (i == 1) {
            return vec4(3.38, 3.38, 3.38, 0.0);
        }
        if (i == 2) {
            return vec4(9.63, 9.63, 4.6224, 0.0);
        }
        if (i == 3) {
            return vec4(24.61, 24.61, 24.61, 0.0);
        }
    }
    if (kind == 9) {
        if (i == 0) {
            return vec4(0.72, 0.72, 0.72, 0.0);
        }
        if (i == 1) {
            return vec4(12.32, 12.32, 12.32, 0.0);
        }
    }
    if (kind == 10) {
        if (i == 0) {
            return vec4(0.9, 0.9, 0.2, 0.0);
        }
        if (i == 1) {
            return vec4(0.9, 0.9, 0.2, 0.0);
        }
        if (i == 2) {
            return vec4(2.3, 2.3, 0.33, 0.0);
        }
        if (i == 3) {
            return vec4(21.0, 21.0, 0.8, 0.0);
        }
        if (i == 4) {
            return vec4(68.0, 68.0, 1.9, 0.0);
        }
        if (i == 5) {
            return vec4(43.0, 43.0, 2.6, 0.0);
        }
    }
    if (kind == 11) {
        if (i == 0) {
            return vec4(0.9, 0.9, 0.2, 0.0);
        }
        if (i == 1) {
            return vec4(0.9, 0.9, 0.2, 0.0);
        }
        if (i == 2) {
            return vec4(2.3, 2.3, 0.33, 0.0);
        }
        if (i == 3) {
            return vec4(21.0, 21.0, 0.8, 0.0);
        }
        if (i == 4) {
            return vec4(68.0, 68.0, 1.9, 0.0);
        }
        if (i == 5) {
            return vec4(43.0, 43.0, 2.6, 0.0);
        }
    }
    if (kind == 12) {
        if (i == 0) {
            return vec4(1.9, 1.9, 1.9, 1.0);
        }
        if (i == 1) {
            return vec4(13.0, 13.0, 13.0, 1.0);
        }
    }
    if (kind == 13) {
        if (i == 0) {
            return vec4(0.83, 0.83, 0.83, 1.0);
        }
        if (i == 1) {
            return vec4(2.7, 2.7, 2.7, 1.0);
        }
        if (i == 2) {
            return vec4(7.9, 7.9, 7.9, 1.0);
        }
        if (i == 3) {
            return vec4(29.0, 29.0, 29.0, 1.0);
        }
        if (i == 4) {
            return vec4(1.31, 1.31, 1.31, 1.0);
        }
        if (i == 5) {
            return vec4(12.3, 12.3, 12.3, 1.0);
        }
        if (i == 6) {
            return vec4(0.61, 0.61, 0.61, 1.0);
        }
        if (i == 7) {
            return vec4(83.0, 83.0, 83.0, 1.0);
        }
        if (i == 8) {
            return vec4(190.0, 190.0, 190.0, 1.0);
        }
    }
    if (kind == 14) {
        if (i == 0) {
            return vec4(0.83, 0.83, 0.83, 1.0);
        }
        if (i == 1) {
            return vec4(2.7, 2.7, 2.7, 1.0);
        }
        if (i == 2) {
            return vec4(7.9, 7.9, 7.9, 1.0);
        }
        if (i == 3) {
            return vec4(29.0, 29.0, 29.0, 1.0);
        }
        if (i == 4) {
            return vec4(1.31, 1.31, 1.31, 1.0);
        }
        if (i == 5) {
            return vec4(12.3, 12.3, 12.3, 1.0);
        }
        if (i == 6) {
            return vec4(0.61, 0.61, 0.61, 1.0);
        }
        if (i == 7) {
            return vec4(83.0, 83.0, 83.0, 1.0);
        }
        if (i == 8) {
            return vec4(190.0, 190.0, 190.0, 1.0);
        }
    }
    if (kind == 15) {
        if (i == 0) {
            return vec4(1.3, 1.3, 1.3, 1.0);
        }
        if (i == 1) {
            return vec4(3.1, 3.1, 4.6, 0.0);
        }
        if (i == 2) {
            return vec4(17.0, 17.0, 17.0, 1.0);
        }
        if (i == 3) {
            return vec4(71.0, 71.0, 71.0, 1.0);
        }
        if (i == 4) {
            return vec4(0.47, 0.47, 0.47, 1.0);
        }
        if (i == 5) {
            return vec4(2.3, 2.3, 2.3, 1.0);
        }
    }
    if (kind == 16) {
        if (i == 0) {
            return vec4(0.71, 0.71, 0.71, 1.0);
        }
        if (i == 1) {
            return vec4(0.71, 0.71, 0.71, 1.0);
        }
        if (i == 2) {
            return vec4(1.93, 1.93, 1.93, 1.0);
        }
        if (i == 3) {
            return vec4(5.3, 5.3, 5.3, 1.0);
        }
        if (i == 6) {
            return vec4(31.0, 31.0, 31.0, 1.0);
        }
    }
    if (kind == 17) {
        if (i == 0) {
            return vec4(5.1, 5.1, 5.1, 1.0);
        }
        if (i == 1) {
            return vec4(9.3, 9.3, 9.3, 1.0);
        }
        if (i == 2) {
            return vec4(17.7, 17.7, 17.7, 1.0);
        }
        if (i == 3) {
            return vec4(0.6, 0.6, 0.6, 1.0);
        }
        if (i == 4) {
            return vec4(6.7, 6.7, 6.7, 1.0);
        }
    }
    if (kind == 18) {
        if (i == 0) {
            return vec4(0.67, 0.67, 0.67, 1.0);
        }
        if (i == 1) {
            return vec4(1.9, 1.9, 1.9, 1.0);
        }
        if (i == 2) {
            return vec4(6.3, 6.3, 6.3, 1.0);
        }
        if (i == 3) {
            return vec4(52.0, 52.0, 52.0, 1.0);
        }
        if (i == 4) {
            return vec4(27.0, 27.0, 27.0, 1.0);
        }
    }
    if (kind == 19) {
        if (i == 0) {
            return vec4(0.9, 0.9, 0.9, 1.0);
        }
        if (i == 1) {
            return vec4(2.6, 2.6, 2.6, 1.0);
        }
        if (i == 2) {
            return vec4(47.0, 47.0, 0.6, 0.0);
        }
        if (i == 3) {
            return vec4(118.0, 118.0, 1.7, 0.0);
        }
    }
    if (kind == 20) {
        if (i == 1) {
            return vec4(0.7, 0.05, 0.05, 0.0);
        }
        if (i == 2) {
            return vec4(0.05, 0.7, 0.05, 0.0);
        }
        if (i == 3) {
            return vec4(0.013, 0.013, 0.013, 1.0);
        }
        if (i == 4) {
            return vec4(0.031, 0.031, 0.031, 1.0);
        }
    }
    if (kind == 21) {
        if (i == 0) {
            return vec4(0.7, 0.7, 0.7, 1.0);
        }
        if (i == 1) {
            return vec4(5.7, 5.7, 5.7, 1.0);
        }
        if (i == 2) {
            return vec4(43.0, 43.0, 43.0, 1.0);
        }
    }
    return vec4(0.0);
}
// All noise of a pattern in one loop. A compiler copies `lattice` into every
// place that calls it, and with one call per layer that takes seconds.
Fields layers(int kind, vec3 p, uint seed, float px) {
    vec3 a = vec3(0.36, 0.48, -0.8);
    vec3 b = vec3(-0.8, 0.6, 0.0);
    vec3 c = vec3(0.48, 0.64, 0.6);
    vec3 tilted = vec3(dot(a, p), dot(b, p), dot(c, p));
    Fields o;
    for (int i = 0; i < 9; i++) {
        vec4 s = scale_of(kind, i);
        float w = fade(px * max(s.x, max(s.y, s.z)));
        o.f[i] = vec4(0.0);
        if (w * s.x > 0.0) {
            vec4 v = lattice(mix(p, tilted, s.w) * s.xyz, seed + uint(i) * 991u) * vec4(1.0, s.xyz) * w;
            o.f[i] = vec4(v.x, mix(v.yzw, a * v.y + b * v.z + c * v.w, s.w));
        }
    }
    return o;
}
vec4 wav(vec4 v, float px) {
    float w = exp(-0.14 * dot(v.yzw, v.yzw) * px * px);
    return vec4(sin(v.x), v.yzw * cos(v.x)) * w;
}
vec4 rdg(vec4 v, float k, float px) {
    float m = k / (1.0 + 0.2 * k * dot(v.yzw, v.yzw) * px * px);
    float r = 1.0 / (1.0 + m * v.x * v.x);
    return vec4(r, v.yzw * (-2.0 * m * v.x * r * r)) * sqrt(m / k);
}
vec4 mul(vec4 a, vec4 b) {
    return vec4(a.x * b.x, a.yzw * b.x + b.yzw * a.x);
}
vec4 soft(vec4 v, float a, float b, float px) {
    float w = 0.5 * px * length(v.yzw);
    float lo = a - w;
    float span = b - a + 2.0 * w;
    float t = clamp((v.x - lo) / span, 0.0, 1.0);
    return vec4(t * t * (3.0 - 2.0 * t), v.yzw * (6.0 * t * (1.0 - t) / span));
}
// One on a line, zero beside it. `v` is the distance to its middle.
vec4 line(vec4 v, float a, float b, float px) {
    float w = 0.7 * px * length(v.yzw);
    vec4 s = soft(v, a, b, 1.4 * px);
    return vec4(1.0 - s.x, -s.yzw) * ((a + b) / (a + b + 2.0 * w));
}
float dice(vec3 q, uint seed) {
    uint a = uint(int(q.x)) * 0x9e3779b1u;
    uint b = uint(int(q.y)) * 0x85ebca77u;
    uint c = uint(int(q.z)) * 0xc2b2ae3du;
    return float(hash32(a ^ b ^ c ^ seed)) * (1.0 / 4294967296.0);
}
// Which plane a face lies in. Rows of the result are its two directions.
int side(vec3 n) {
    vec3 a = abs(n);
    if (a.x >= a.y && a.x > a.z) {
        return 0;
    }
    if (a.y > a.z) {
        return 1;
    }
    return 2;
}
vec3 flat_on(vec3 p, int k) {
    if (k == 0) {
        return p.yzx;
    }
    if (k == 1) {
        return p.xzy;
    }
    return p;
}
vec3 back_on(vec3 g, int k) {
    if (k == 0) {
        return g.zxy;
    }
    if (k == 1) {
        return g.xzy;
    }
    return g;
}
// Distance to the nearest whole number, as a field along one direction.
vec4 seam(float x, vec3 along) {
    float f = x - floor(x);
    return vec4(0.5 - abs(f - 0.5), along * (1.0 - 2.0 * step(0.5, f)));
}

// Growth rings around the third axis, with knots, fibres and end grain.
Craft wood(vec3 p, float end, uint seed, float body, float px, Fields noise) {
    vec4 bend = noise.f[0] * 0.24;
    vec4 lean = noise.f[1] * 0.24;
    vec4 x = vec4(p.x + fract(body * 7.13) * 1.7 - 0.85, 1.0, 0.0, 0.0) + bend;
    vec4 y = vec4(p.y + fract(body * 13.71) * 1.7 - 0.85, 0.0, 1.0, 0.0) + lean;
    float r = sqrt(x.x * x.x + y.x * y.x + 0.0004);
    vec4 radius = vec4(r, (x.yzw * x.x + y.yzw * y.x) / r);
    // A branch grows straight out of the middle. Boards cut across it.
    float shift = p.z + 41.0 * body;
    float k = floor(shift / 3.1);
    float a = dice(vec3(k, 1.0, 5.0), seed);
    float turn = 6.2831853 * dice(vec3(k, 2.0, 5.0), seed);
    float has = step(dice(vec3(k, 3.0, 5.0), seed), 0.6);
    float c = cos(turn);
    float s = sin(turn);
    vec4 up = vec4(shift - (k + 0.3 + 0.4 * a) * 3.1, 0.0, 0.0, 1.0);
    vec4 off = x * s - y * c;
    vec4 out_ = x * c + y * s;
    vec4 d2 = mul(off, off) + mul(up, up) * 0.7;
    vec4 gate = soft(out_, 0.0, 0.2, px) * has;
    vec4 swell = mul(vec4(1.0, -14.0 * d2.yzw) * exp(-14.0 * d2.x), gate);
    vec4 knot = mul(vec4(1.0, -95.0 * d2.yzw) * exp(-95.0 * d2.x), gate);
    vec4 warp = noise.f[2];
    vec4 ring = wav((radius * 17.0 + warp * 0.85 + swell * 2.6) * 6.2831853, px);
    vec4 late = soft(ring, -0.35, 1.0, 0.0);
    vec4 strand = noise.f[3];
    vec4 fine = noise.f[4];
    vec4 pore = soft(noise.f[5], 0.3, 0.75, px);
    float e = end * end * end * end;
    vec4 h = strand * 0.011 + fine * 0.0045 + swell * 0.05 - late * 0.008 - pore * 0.009;
    float v = 0.26 - 0.44 * late.x * (0.7 + 0.5 * warp.x) + 0.4 * strand.x + 0.36 * fine.x
        - 0.55 * pore.x - 1.1 * knot.x + 0.34 * bend.x + 0.5 * (fract(body * 29.3) - 0.5) - 0.3 * e;
    float t = clamp(0.62 * late.x + 1.3 * knot.x + 0.22 * strand.x + 0.25 * e, 0.0, 1.0);
    return Craft(h.yzw, v, t, 0.1 * e, 0.0);
}
// Which board a point lies in, each from another tree.
float board(vec3 q, int k, uint seed) {
    float row = floor(q.x);
    float at = q.y / 13.0 + dice(vec3(row, float(k), 7.0), seed);
    return dice(vec3(row, floor(at), float(k)), seed ^ 0x51a3u);
}
// Boards one cell wide along the third axis, on level faces along the second.
Craft planks(vec3 p, vec3 n, uint seed, float px, Craft w) {
    int k = side(n);
    vec3 q = flat_on(p, k);
    float row = floor(q.x);
    float reach = 13.0;
    float at = q.y / reach + dice(vec3(row, float(k), 7.0), seed);
    float id = board(q, k, seed);
    vec4 across = seam(q.x, vec3(1.0, 0.0, 0.0));
    vec4 ends = seam(at, vec3(0.0, 1.0 / reach, 0.0)) * reach;
    vec4 a = line(across, 0.012, 0.05, px);
    vec4 b = line(ends, 0.01, 0.04, px);
    vec4 gap = a + b - mul(a, b);
    // Two nails hold each end.
    float f = q.x - row;
    float u = abs(abs(f - 0.5) - 0.27);
    float dist = sqrt(u * u + (ends.x - 0.2) * (ends.x - 0.2) + 0.000001);
    float nail = line(vec4(dist, 1.0, 0.0, 0.0), 0.024, 0.04, px).x;
    vec3 g = vec3(w.slope.x, w.slope.z, w.slope.y);
    g.x += (id - 0.5) * 0.09;
    g -= gap.yzw * 0.03;
    float v = w.value + 0.55 * (fract(id * 57.7) - 0.5) - 1.3 * gap.x - 0.9 * nail;
    return Craft(back_on(g, k), v, max(w.tint, gap.x), 0.25 * gap.x, gap.x);
}
Craft tiles(vec3 p, vec3 n, uint seed, float px, Fields noise) {
    int k = side(n);
    vec3 q = flat_on(p, k);
    vec3 id = vec3(floor(q.x), floor(q.y), float(k));
    vec4 a = line(seam(q.x, vec3(1.0, 0.0, 0.0)), 0.009, 0.026, px);
    vec4 b = line(seam(q.y, vec3(0.0, 1.0, 0.0)), 0.009, 0.026, px);
    vec4 gap = a + b - mul(a, b);
    vec4 glaze = noise.f[0];
    vec4 fine = noise.f[1];
    float tone = dice(id, seed ^ 0x51a3u) - 0.5;
    // Hardly any tile lies perfectly level, so each has its own reflection.
    vec3 g = vec3(dice(id, seed ^ 0x77a1u) - 0.5, dice(id, seed ^ 0x1c0du) - 0.5, 0.0) * 0.11;
    g -= gap.yzw * 0.02;
    vec3 slope = back_on(g, k) + glaze.yzw * 0.018 + fine.yzw * 0.0022;
    float v = (0.75 * tone + 0.28 * glaze.x + 0.2 * fine.x) * (1.0 - gap.x) + 0.2 * fine.x * gap.x;
    return Craft(slope, v, gap.x, 0.4 * gap.x, gap.x);
}
// Stone worked with a chisel. Each body, or block, is its own piece.
Craft hewn(vec3 p, uint seed, float body, float px, Fields noise) {
    vec4 broad = noise.f[0];
    vec4 mid = noise.f[1];
    vec4 small = noise.f[2];
    vec4 sand = noise.f[3];
    vec4 ramp = vec4(p.x * 9.7 + p.y * 6.1 + p.z * 11.3, 9.7, 6.1, 11.3);
    vec4 cut = wav(ramp + mid * 3.4 + broad * 4.0, px);
    vec4 area = soft(noise.f[4], -0.05, 0.45, px);
    vec4 grit = noise.f[7];
    vec4 dust = noise.f[8];
    // Ragged hollows in patches, flakes with a sharp rim, pores and grains.
    vec4 pit = soft(noise.f[5] * 0.8 + sand * 0.42 + grit * 0.24 + noise.f[4] * 0.3, 0.46, 0.82, px);
    vec4 chip = soft(small + sand * 0.3 + grit * 0.12, 0.56, 0.66, px);
    vec4 pore = soft(grit * -1.0 + dust * 0.4 + sand * 0.25, 0.5, 0.78, px);
    float spark = soft(grit + dust * 0.6, 0.42, 0.8, px).x;
    vec4 h = broad * 0.1 + mid * 0.05 + small * 0.026 + sand * 0.011 + grit * 0.003 + dust * 0.0009 - pore * 0.004
        + mul(cut, area) * 0.026 - pit * 0.012 - chip * 0.0016;
    float v = 0.3 * broad.x + 0.3 * mid.x + 0.38 * small.x + 0.56 * sand.x - 0.6 * pit.x
        + 0.52 * grit.x + 0.46 * dust.x + 0.5 * spark - 0.36 * pore.x + 0.2 * chip.x + 0.16 * cut.x * area.x + 0.8 * (fract(body * 29.3) - 0.5);
    float t = clamp(0.4 + 0.9 * noise.f[6].x + 0.4 * mid.x, 0.0, 1.0);
    return Craft(h.yzw, v, t, 0.1 * pit.x - 0.16 * spark, 0.7 * pit.x);
}
// Courses half a cell high, every second one shifted. First the uneven
// joints, then where a point lies in them and the number of its block.
vec4 uneven(vec3 p, uint seed, float px) {
    return oct(p, 4.7, seed + 6937u, px) * 0.016;
}
vec3 course(vec3 q, float shake, int k, uint seed) {
    float row = floor((q.y + shake) * 2.0);
    float shove = 0.5 * (row - 2.0 * floor(row * 0.5)) + 0.24 * dice(vec3(row, 3.0, float(k)), seed);
    float u = q.x + shake + shove;
    return vec3(u, row, dice(vec3(floor(u), row, float(k)), seed ^ 0x51a3u));
}
Craft blocks(vec3 p, vec3 n, uint seed, float px, vec4 shake, Craft w) {
    int k = side(n);
    vec3 q = flat_on(p, k);
    vec3 dq = flat_on(shake.yzw, k);
    vec3 c = course(q, shake.x, k, seed);
    vec4 da = seam(c.x, vec3(1.0, 0.0, 0.0) + dq);
    vec4 db = seam((q.y + shake.x) * 2.0, vec3(0.0, 1.0, 0.0) + dq) * vec4(0.5, vec3(1.0));
    vec4 a = line(da, 0.007, 0.028, px);
    vec4 b = line(db, 0.007, 0.028, px);
    vec4 gap = a + b - mul(a, b);
    vec4 pillow = mul(soft(da, 0.0, 0.11, px), soft(db, 0.0, 0.11, px));
    vec3 g = back_on(pillow.yzw * 0.035 - gap.yzw * 0.02, k) + w.slope * (1.0 - 0.7 * gap.x);
    float v = w.value * (1.0 - gap.x) + 0.3 * shake.x * 60.0 * gap.x - 0.25 * (1.0 - pillow.x);
    return Craft(g, v, mix(0.3 * w.tint, 1.0, gap.x), mix(w.gloss, 0.15, gap.x), max(gap.x, w.fill));
}
Craft plaster(vec3 p, uint seed, float px, Fields noise) {
    vec4 broad = noise.f[0];
    vec4 hand = noise.f[1];
    vec4 trowel = rdg(broad + hand * 0.45, 55.0, px);
    vec4 grit = noise.f[2];
    vec4 sand = noise.f[3];
    vec4 h = broad * 0.026 + hand * 0.011 + trowel * 0.008 + grit * 0.003 + sand * 0.0012;
    float cloud = noise.f[4].x;
    float spot = noise.f[5].x;
    float v = 0.34 * cloud + 0.24 * broad.x + 0.22 * hand.x + 0.2 * grit.x + 0.3 * sand.x + 0.2 * trowel.x;
    float t = soft(vec4(cloud + 0.5 * spot + 0.2 * hand.x, vec3(0.0)), 0.1, 0.75, px).x;
    return Craft(h.yzw, v, t, 0.0, 0.0);
}
Craft marble(vec3 p, uint seed, float body, float px, Fields noise) {
    vec4 a = noise.f[0];
    vec4 b = noise.f[1];
    vec4 c = noise.f[2];
    vec4 d = noise.f[3];
    vec3 q = p + vec3(a.x, b.x, a.x - b.x) * 0.95 + vec3(c.x, -c.x, 0.6 * c.x) * 0.3 + vec3(d.x) * 0.05;
    vec4 e = oct(q, 0.93, seed + 3964u, px);
    vec4 f = oct(q, 2.37, seed + 4955u, px);
    float strong = rdg(e, 170.0 + 1500.0 * clamp(0.5 + b.x, 0.0, 1.0), px).x * clamp(0.62 + 0.8 * a.x, 0.0, 1.0);
    float thin = rdg(f, 700.0, px).x * clamp(0.55 + 0.9 * b.x, 0.0, 1.0);
    float haze = rdg(e, 5.0, px).x;
    float v = 0.2 * a.x + 0.16 * c.x + 0.1 * d.x + 0.12 * noise.f[6].x + 0.3 * (fract(body * 29.3) - 0.5);
    float t = clamp(0.95 * strong + 0.55 * thin + 0.2 * haze - 0.08, 0.0, 1.0);
    return Craft(a.yzw * 0.012 + c.yzw * 0.004, v, t, 0.0, 0.0);
}
// Share of its surroundings that a metal shows, by the direction it mirrors:
// lit walls and sky above, a dark floor below. It takes the light that falls
// on the metal itself, as no engine knows a room without pictures of it.
float mirrored(vec3 n, vec3 v, float rough) {
    vec3 r = n * (2.0 * dot(n, v)) - v;
    float w = 0.12 + 0.5 * rough;
    float t = clamp(0.5 + 0.5 * (r.z + 0.1) / w, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t) * (0.4 + 0.24 * r.x * r.y);
}
Craft granite(vec3 p, uint seed, float body, float px, Fields noise) {
    vec4 a = noise.f[0];
    vec4 b = noise.f[1];
    vec4 c = noise.f[2];
    float cloud = noise.f[3].x;
    float pale = soft(a + c * 0.35, 0.06, 0.24, px).x;
    float dark = soft(b + c * 0.3, 0.24, 0.4, px).x;
    float rose = soft(noise.f[4] - c * 0.25, 0.1, 0.26, px).x;
    float v = 0.42 * pale - 0.95 * dark + 0.3 * c.x + 0.22 * cloud - 0.02 + 0.3 * (fract(body * 29.3) - 0.5);
    return Craft(a.yzw * 0.0016 + c.yzw * 0.0007, v, 0.8 * rose * (1.0 - dark), 0.12 * dark, 0.0);
}
Craft concrete(vec3 p, uint seed, float px, Fields noise) {
    vec4 a = noise.f[0];
    vec4 b = noise.f[1];
    vec4 c = noise.f[2];
    vec4 sand = noise.f[3];
    vec4 hole = soft(noise.f[4] + c * 0.3 + b * 0.15, 0.66, 0.86, px);
    vec4 h = a * 0.02 + b * 0.012 + c * 0.004 + sand * 0.0014 - hole * 0.015;
    float v = 0.4 * a.x + 0.34 * b.x + 0.26 * c.x + 0.34 * sand.x - 0.9 * hole.x;
    float t = soft(a + b * 0.55 + c * 0.2, -0.05, 0.65, px).x;
    return Craft(h.yzw, v, t, -0.12 * a.x, hole.x);
}
// Rolled or brushed along the third axis, crossed by single scratches.
Craft metal(vec3 p, vec3 n, uint seed, float body, float px, Fields noise) {
    vec4 dent = noise.f[0];
    vec4 haze = noise.f[1];
    vec4 hair = noise.f[2];
    vec4 fine = noise.f[3];
    int k = side(n);
    vec3 q = flat_on(p, k);
    float mark = 0.0;
    vec3 g = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        float turn = 0.5 + 1.9 * float(i);
        vec2 u = vec2(cos(turn), sin(turn));
        float size = 0.9 + 0.55 * float(i);
        float x = dot(q.xy, u) * size;
        float y = (q.y * u.x - q.x * u.y) * size * 2.0;
        vec3 id = vec3(floor(x), floor(y), float(i + 3 * k));
        float r = dice(id, seed ^ 0x33c5u);
        float s = dice(id, seed ^ 0x6b1du);
        float fx = x - id.x;
        float bow = (s - 0.5) * 0.9 * (fx - 0.5) + (r - 0.5) * 0.45;
        float d = y - id.y - 0.5 - bow;
        float len = clamp(1.0 - abs(fx - 0.5) * (2.4 + 4.0 * r), 0.0, 1.0) * step(s, 0.7);
        vec4 l = line(vec4(abs(d), 2.0 * size, 0.0, 0.0), 0.003, 0.011, px) * len;
        mark += l.x * (0.4 + 0.6 * r);
        g += vec3(-u.y, u.x, 0.0) * (l.y * sign(d) * 0.004);
    }
    vec3 slope = dent.yzw * 0.018 + haze.yzw * 0.0016 + hair.yzw * 0.0007 + fine.yzw * 0.0003 - back_on(g, k);
    float v = 0.24 * dent.x + 0.32 * haze.x + 0.3 * hair.x + 0.26 * fine.x + 0.75 * mark;
    float t = clamp(0.35 + 0.8 * haze.x - 0.5 * dent.x, 0.0, 1.0) * (1.0 - min(mark, 1.0));
    return Craft(slope, v, t, 0.0, 0.0);
}
// Threads one cell wide, over and under. The tint colours every weft.
Craft weave(vec3 p, vec3 n, uint seed, float px, Fields noise) {
    int k = side(n);
    vec3 q = flat_on(p, k);
    float i = floor(q.x);
    float j = floor(q.y);
    float over = (i + j) - 2.0 * floor((i + j) * 0.5);
    float x = 3.1415927 * (q.x - i);
    float y = 3.1415927 * (q.y - j);
    float w = fade(1.5 * px);
    vec2 a = vec2(sin(x) * (0.7 + 0.3 * sin(y)), sin(y) * (0.7 + 0.3 * sin(x)));
    vec2 ga = vec2(cos(x) * (0.7 + 0.3 * sin(y)), 0.3 * sin(x) * cos(y));
    vec2 gb = vec2(0.3 * sin(y) * cos(x), cos(y) * (0.7 + 0.3 * sin(x)));
    float h = mix(a.y, a.x, over);
    vec2 g = mix(gb, ga, over) * (0.3 * 3.1415927 * w);
    float warp = dice(vec3(i, 1.0, float(k)), seed) - 0.5;
    float weft = dice(vec3(j, 2.0, float(k)), seed) - 0.5;
    float tone = mix(weft, warp, over) * fade(1.5 * px);
    float slub = noise.f[1].x + noise.f[2].x;
    vec4 fold = noise.f[3];
    float dye = noise.f[4].x;
    float v = 0.6 * tone + 0.8 * (h - 0.55) * w + 0.2 * slub + 0.3 * dye + 0.2 * fold.x;
    vec3 slope = back_on(vec3(g, 0.0) + fold.yzw * 4.0, k);
    return Craft(slope, v, mix(0.5, 1.0 - over, w), 0.0, 0.0);
}
Craft plain(vec3 p, uint seed, float px, Fields noise) {
    vec4 a = noise.f[0];
    vec4 b = noise.f[1];
    vec4 c = noise.f[2];
    float v = 0.4 * a.x + 0.3 * b.x + 0.35 * c.x;
    return Craft(a.yzw * 0.014 + b.yzw * 0.003 + c.yzw * 0.0009, v, clamp(0.5 + a.x, 0.0, 1.0), 0.0, 0.0);
}
Craft craft(int kind, vec3 at, vec3 n, uint seed, float piece, float px) {
    int k = side(n);
    vec3 q = flat_on(at, k);
    vec3 p = at;
    float body = piece;
    float fine = px;
    vec4 shake = vec4(0.0);
    if (kind == 14 || kind == 16 || kind == 17 || kind == 19) {
        p = at + vec3(37.0, 53.0, 29.0) * body;
    }
    if (kind == 11) {
        p = vec3(q.x, q.z, q.y) * 0.57;
        body = board(q, k, seed);
        fine = px * 0.57;
    }
    if (kind == 13) {
        shake = uneven(at, seed, px);
        body = course(q, shake.x, k, seed).z;
        p = at * 1.6 + vec3(37.0, 53.0, 29.0) * body;
        fine = px * 1.6;
    }
    if (kind == 20) {
        p = q;
    }
    Fields noise = layers(kind, p, seed, fine);
    Craft w = Craft(vec3(0.0), 0.0, 0.0, 0.0, 0.0);
    if (kind == 10 || kind == 11) {
        w = wood(p, abs(n.z) * step(float(kind), 10.0), seed, body, fine, noise);
    }
    if (kind == 13 || kind == 14) {
        w = hewn(p, seed, body, fine, noise);
    }
    if (kind == 10 || kind == 14) {
        return w;
    }
    if (kind == 11) {
        return planks(at, n, seed, px, w);
    }
    if (kind == 12) {
        return tiles(p, n, seed, px, noise);
    }
    if (kind == 13) {
        return blocks(at, n, seed, px, shake, w);
    }
    if (kind == 15) {
        return plaster(p, seed, px, noise);
    }
    if (kind == 16) {
        return marble(p, seed, body, px, noise);
    }
    if (kind == 17) {
        return granite(p, seed, body, px, noise);
    }
    if (kind == 18) {
        return concrete(p, seed, px, noise);
    }
    if (kind == 19) {
        return metal(p, n, seed, body, px, noise);
    }
    if (kind == 20) {
        return weave(at, n, seed, px, noise);
    }
    return plain(p, seed, px, noise);
}

// Traces of use in metres of the model. `mesh` holds the distances to two
// sharp edges (negative in a crease), the way to the top of the body and
// the number of the body. `px` is in metres here.
Aged ageing(Aged s, vec3 p, float height, vec3 n, vec4 mesh, vec4 use_, vec2 more, float fill, uint seed, float px) {
    vec3 color = s.color;
    vec3 slope = s.slope;
    float rough = s.rough;
    float bare = s.bare;
    Fields noise = layers(0, p, seed ^ 0x2f51u, px);
    float a = noise.f[0].x;
    float b = noise.f[1].x;
    float c = noise.f[2].x;
    float rim = min(mix(9.0, mesh.x, step(0.0, mesh.x)), mix(9.0, mesh.y, step(0.0, mesh.y)));
    float fold = min(mix(9.0, -mesh.x, step(mesh.x, 0.0)), mix(9.0, -mesh.y, step(mesh.y, 0.0)));
    float wall = 1.0 - n.z * n.z;
    float low = exp(-max(height, 0.0) * 4.6);
    float crease = clamp(1.0 - fold * 16.0, 0.0, 1.0);
    if (more.y > 0.0) {
        int k = side(n);
        vec3 q = flat_on(p, k) * 2.3 + vec3(b, a, 0.0) * 0.16 + vec3(c, -c, 0.0) * 0.03;
        vec3 cell = floor(q);
        float near = 9.0;
        float next = 9.0;
        vec2 to = vec2(0.0);
        vec2 to2 = vec2(0.0);
        for (int i = -1; i < 2; i++) {
            for (int j = -1; j < 2; j++) {
                vec3 id = vec3(cell.x + float(i), cell.y + float(j), float(k));
                vec2 v = q.xy - id.xy - vec2(dice(id, seed ^ 0x19d3u), dice(id, seed ^ 0x7e21u));
                float d = length(v) + 0.00001;
                if (d < near) {
                    next = near;
                    to2 = to;
                    near = d;
                    to = v / d;
                } else if (d < next) {
                    next = d;
                    to2 = v / d;
                }
            }
        }
        float open = clamp((0.75 * a + 0.35 * b + 1.7 * more.y - 0.75) * 2.0, 0.0, 1.0);
        vec4 l = line(vec4(next - near, back_on(vec3(to2 - to, 0.0), k)), 0.002, 0.004 + 0.014 * open, px * 2.3) * open;
        color *= 1.0 - 0.72 * l.x;
        slope -= l.yzw * 0.014;
        rough = mix(rough, 0.95, 0.6 * l.x);
    }
    if (use_.x > 0.0) {
        float width = 0.004 + 0.02 * use_.x * clamp(0.5 + 0.8 * a + 0.7 * b, 0.0, 1.5);
        float w = 1.0 - smoothstep(0.35 * width, width + 0.7 * px, rim + 0.004 * c);
        w *= min(1.0, 1.6 * use_.x) * width / (width + 0.7 * px);
        color = mix(color, s.under * 1.42 + vec3(0.035), 0.75 * w);
        rough = mix(rough, mix(rough, 0.26, bare * s.metal), 0.8 * w);
        slope *= 1.0 - 0.5 * w;
    }
    if (use_.w > 0.0) {
        float seat = 0.62 * a + 0.5 * b + 0.34 * c + 0.45 * crease + 0.32 * low * wall + 0.3 * clamp(1.0 - rim * 30.0, 0.0, 1.0);
        float w = smoothstep(0.0, 0.42, seat + 1.9 * use_.w - 1.25);
        float deep = clamp(0.5 + 0.8 * b + 0.7 * c, 0.0, 1.0);
        color = mix(color, mix(vec3(0.36, 0.13, 0.045), vec3(0.12, 0.05, 0.028), deep), w);
        rough = mix(rough, 0.92, w);
        bare *= 1.0 - w;
        slope += (noise.f[2].yzw * 0.004 + noise.f[3].yzw * 0.0016) * w;
    }
    if (use_.z > 0.0) {
        float run = noise.f[4].x;
        float thin = noise.f[5].x;
        float reach = 0.35 + 1.5 * clamp(0.5 + run + 0.5 * a, 0.0, 1.4);
        float w = smoothstep(0.02, 0.6, run + 0.5 * thin - 0.02) * smoothstep(0.0, 0.03, mesh.z) * exp(-mesh.z / reach);
        w *= use_.z * wall * wall;
        color = mix(color, color * vec3(0.36, 0.33, 0.28), min(1.0, 1.15 * w));
        rough = mix(rough, 0.62 + 0.3 * rough, 0.5 * w);
        bare *= 1.0 - 0.3 * w;
    }
    if (use_.y > 0.0) {
        float seat = wall * low * (0.95 + 0.7 * a + 0.55 * b) + 0.9 * crease * (0.8 + 0.6 * b) + 0.75 * fill;
        seat += 0.26 * clamp(a + 0.6 * b + 0.3 * c, 0.0, 1.0);
        float w = clamp(seat * use_.y * (1.0 + 0.3 * c), 0.0, 0.9);
        color = mix(color, vec3(0.052, 0.041, 0.03), w * 0.82);
        rough = mix(rough, 0.94, w);
        bare *= 1.0 - 0.8 * w;
    }
    if (more.x > 0.0) {
        float w = smoothstep(0.55, 0.98, n.z) * clamp(more.x * (0.85 + 0.55 * a + 0.4 * b + 0.25 * c), 0.0, 0.95);
        w *= 1.0 - 0.7 * clamp(1.0 - rim * 22.0, 0.0, 1.0);
        color = mix(color, vec3(0.36, 0.325, 0.27), w * 0.8);
        rough = mix(rough, 0.97, w);
        bare *= 1.0 - w;
        slope *= 1.0 - 0.6 * w;
    }
    return Aged(color, slope, s.under, rough, bare, s.metal);
}
