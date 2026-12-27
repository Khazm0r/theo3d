shader_type spatial;
// A pretended room behind the open windows of a distant building. The faces
// lie on the inner side of its walls and show what the view would meet in the
// room: walls, floor, ceiling, furniture and its lamp. No textures.
render_mode blend_mix, depth_draw_never, cull_back, shadows_disabled;

// Linear colours of the room.
uniform vec3 walls = vec3(0.3, 0.24, 0.17);
uniform vec3 ground = vec3(0.16, 0.11, 0.07);
uniform vec3 above = vec3(0.12, 0.08, 0.05);
// Brightness of the lamps, 0 where they are switched off.
uniform float lamps = 1.0;
// Share of the ambient light that reaches the room.
uniform float daylight = 0.9;
// Metres from the room between which it replaces the real contents.
uniform vec2 reach = vec2(48.0, 60.0);
// Its walls, the first one looks along x. More than four are equally wide.
uniform int sides = 4;
// Stays 0.5 where a renderer keeps colours in sRGB, as Compatibility does.
uniform vec4 grey : source_color = vec4(0.5, 0.5, 0.5, 1.0);

// Metres behind the inner side of a wall up to which a closed door hangs, which
// stays in front of the room.
const float LEAF = 0.3;

// Metres in the room, from the middle of its floor.
varying vec3 place;
varying vec3 ray;
varying flat vec3 size;
varying flat vec4 lamp;
varying flat vec4 glow;
varying flat float shown;

float hash(int k, int s) {
    uint n = (uint(k) * 1597334673u) ^ (uint(s) * 3812015801u);
    n = (n ^ (n >> 15u)) * 0x846ca68bu;
    n = (n ^ (n >> 13u)) * 0x7feb352du;
    return float(n ^ (n >> 16u)) * (1.0 / 4294967295.0);
}
vec3 to_srgb(vec3 c) {
    return mix(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, c * 12.92, lessThan(c, vec3(0.0031308)));
}

void vertex() {
    size = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
    place = VERTEX * size;
    vec3 eye = (inverse(MODEL_MATRIX) * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz * size;
    ray = place - eye;
    // Place and range of the lamp, its light, a number and the other lamps.
    lamp = COLOR;
    glow = INSTANCE_CUSTOM;
    vec3 out_ = max(abs(eye - vec3(0.0, 0.5 * size.y, 0.0)) - 0.5 * size, vec3(0.0));
    shown = smoothstep(reach.x, reach.y, length(out_));
    // Seen from the eye every point stays where it is, only its depth is that
    // of a face further in.
    float away = max(dot(eye - place, normalize(NORMAL / size)), 0.1);
    VERTEX = (eye + ray * (1.0 + LEAF / away)) / size;
}

void fragment() {
    vec3 d = normalize(ray);
    d = mix(d, vec3(1e-5), lessThan(abs(d), vec3(1e-5)));
    // Metres in the room below one pixel. Edges are as soft as that.
    float px = max(length(dFdx(place)), length(dFdy(place)));
    vec3 wall = (vec3(sign(d.x) * 0.5 * size.x, d.y > 0.0 ? size.y : 0.0, sign(d.z) * 0.5 * size.z) - place) / d;
    vec2 out_ = vec2(0.0);
    int number = 0;
    if (sides > 4) {
        // The nearest wall of a round room before the view.
        wall.x = 1e6;
        wall.z = 1e6;
        for (int k = 0; k < sides; k++) {
            float turn = TAU * float(k) / float(sides);
            vec2 to = vec2(cos(turn), sin(turn));
            float fast = dot(d.xz, to);
            float far = (0.5 * size.x - dot(place.xz, to)) / max(fast, 1e-5);
            if (fast > 1e-5 && far < wall.x) {
                wall.x = far;
                out_ = to;
                number = k;
            }
        }
    }
    float t = min(wall.x, min(wall.y, wall.z));
    vec3 p = place + d * t;
    int seed = int(glow.a);
    vec3 n;
    vec3 c;
    if (t == wall.y) {
        n = vec3(0.0, -sign(d.y), 0.0);
        c = d.y > 0.0 ? above : ground;
        if (d.y > 0.0) {
            // Beams.
            float beam = abs(fract(p.z / 1.1) - 0.5) * 1.1;
            c *= mix(0.8, mix(0.6, 1.0, smoothstep(0.1 - px, 0.1 + px, beam)), clamp(0.5 / px - 1.0, 0.0, 1.0));
        }
    } else {
        // Cupboards, shelves and benches along the walls.
        bool side = t == wall.x;
        n = side ? vec3(-sign(d.x), 0.0, 0.0) : vec3(0.0, 0.0, -sign(d.z));
        c = walls;
        float u = (side ? p.z : p.x) / 1.1;
        if (sides > 4) {
            n = vec3(-out_.x, 0.0, -out_.y);
            u = dot(p.xz, vec2(-out_.y, out_.x)) / 1.1;
        }
        int k = int(floor(u)) + 100;
        int row = seed * 4 + (side ? 0 : 2) + (d.x * float(side) + d.z * float(!side) > 0.0 ? 1 : 0);
        if (sides > 4) {
            row = seed * 4 + number;
        }
        float r = hash(k, row);
        float other = fract(r * 17.0);
        float high = r < 0.4 ? 0.0 : (r < 0.7 ? 0.6 + r * 0.5 : 1.2 + 0.8 * r);
        high = min(high, 0.7 * size.y);
        float edge = (0.5 - abs(fract(u) - 0.5)) * 1.1 - 0.06;
        float beside = clamp(edge / px + 0.5, 0.0, 1.0);
        // Posts and a rail between them, their mean from far away.
        float post = max(1.0 - beside, clamp(0.5 - (abs(p.y - 0.62 * size.y) - 0.06) / px, 0.0, 1.0));
        c *= 1.0 - 0.45 * mix(0.17, post, clamp(0.6 / px - 1.0, 0.0, 1.0));
        float cover = clamp((high - p.y) / px + 0.5, 0.0, 1.0) * beside * step(0.1, high);
        // Open shelves are lighter in rows.
        float boards = mix(0.7, clamp(0.5 + (0.147 - abs(fract(p.y / 0.42) - 0.5) * 0.42) / px, 0.0, 1.0), clamp(0.21 / px - 0.5, 0.0, 1.0));
        c = mix(c, ground * (0.35 + 0.5 * other + (r > 0.85 ? 0.7 * boards : 0.0)), cover);
        // Some cloth hangs on a free wall.
        if (r < 0.14) {
            float cloth = clamp(0.5 - (abs(p.y - 0.55 * size.y) - 0.24 * size.y) / px, 0.0, 1.0) * clamp((edge - 0.1) / px + 0.5, 0.0, 1.0);
            vec3 dye = other < 0.35 ? vec3(0.42, 0.37, 0.29) : (other < 0.7 ? vec3(0.28, 0.06, 0.045) : vec3(0.08, 0.13, 0.1));
            c = mix(c, dye * (0.85 + 0.15 * sin(p.x * 25.0 + p.z * 25.0) * clamp(0.1 / px - 0.5, 0.0, 1.0)), cloth);
        }
    }
    // A table in the middle.
    float top = (0.78 - place.y) / d.y;
    if (top > 0.0 && top < t) {
        vec3 q = place + d * top;
        vec2 e = abs(q.xz) - 0.16 * size.xz;
        float cover = clamp(0.5 - max(e.x, e.y) / px, 0.0, 1.0);
        p = mix(p, q, cover);
        n = normalize(mix(n, vec3(0.0, 1.0, 0.0), cover));
        c = mix(c, 1.4 * ground, cover);
        t = mix(t, top, cover);
    }
    vec3 way = lamp.xyz - p;
    float far = length(way);
    // Like a lamp of the engine with an attenuation of 2.
    float left = max(1.0 - pow(far / max(lamp.w, 0.01), 4.0), 0.0);
    float light = left * left / max(far * far, 0.04) * max(dot(n, way / max(far, 0.01)), 0.0);
    // The other lamps stand low in the room.
    light += fract(glow.a) * exp(-0.5 * abs(p.y - 1.0));
    vec3 shine = c * glow.rgb * light;
    // The flame. A small one keeps its light when it is smaller than a pixel.
    vec3 m = lamp.xyz - place;
    float along = dot(m, d);
    float wide = max(0.09, 0.8 * px);
    float spot = smoothstep(wide, 0.4 * wide, length(m - d * along)) * step(0.0, along) * step(along, t + 0.3) * step(0.01, lamp.w);
    shine += glow.rgb * 0.25 * (0.0081 / (wide * wide)) * spot;
    shine *= lamps;
    bool encoded = grey.r > 0.4;
    ALBEDO = encoded ? to_srgb(c * daylight) : c * daylight;
    EMISSION = encoded ? to_srgb(shine) : shine;
    ROUGHNESS = 1.0;
    SPECULAR = 0.0;
    ALPHA = shown;
}

// The sun and lamps outside do not light the glass as if it were a wall.
void light() {
}
