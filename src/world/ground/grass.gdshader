shader_type spatial;
// Blades stand on the collision heights and take the colour of their soil.
// Each blade has a rank. Fewer and wider blades remain with the distance. Where
// a blade gets as thin as a pixel, its colour and light turn into those of the
// meadow, or single blades would flicker while the camera moves.
render_mode cull_disabled, diffuse_burley, specular_disabled;

uniform sampler2DArray tiles : filter_linear, repeat_enable;
uniform sampler2D weights : filter_linear, repeat_disable;
uniform sampler2D dense : filter_linear, repeat_disable;
uniform sampler2D heights : filter_nearest, repeat_disable;
uniform vec4 area;
// Place of the scene in the world of the game.
uniform vec3 origin = vec3(0.0);
// Metres between two heights and their number along both sides.
uniform vec3 grid;
uniform int broad_layer = 3;
// Colours of the main soil and of its patches from root to tip.
uniform vec3 root_color[2];
uniform vec3 tip_color[2];
uniform vec3 drift[2];
uniform vec2 drifting;
uniform float height = 0.34;
// Lowest and highest place of the ground, for materials of your own.
uniform vec2 span = vec2(0.0);
uniform float flowers = 0.5;
uniform float amount = 1.0;
uniform float reach = 90.0;
// From this distance on the blades of the mesh are single triangles.
uniform float simple = 20.5;
// Mean colours of the soils, a is 0 without them.
uniform vec4 soil[2];
uniform vec2 wind = vec2(0.6, 0.25);
// Up to four places that press the grass down, w is the radius.
uniform vec4 benders[4];

const vec2 TURN = vec2(0.8, 0.6);
varying vec3 tint;
// Normal and light from behind.
varying vec4 soft;

// Share of the blades that is left at a distance.
float thinned(float d) {
    return pow(min(1.0, 9.0 / max(d, 0.1)), 1.3);
}
vec4 broad(vec2 p) {
    vec2 q = vec2(dot(p, TURN), dot(p, vec2(-TURN.y, TURN.x))) / 17.0;
    vec4 a = textureLod(tiles, vec3(p / 67.0, float(broad_layer)), 0.0);
    vec4 b = textureLod(tiles, vec3(q, float(broad_layer)), 0.0);
    return vec4(a.xy, b.zw);
}
float raw(ivec2 i) {
    return texelFetch(heights, i, 0).r;
}
// Height and slope on the same diagonal as the mesh and the collision.
vec3 stand(vec2 p) {
    vec2 q = clamp((p - area.xy) / grid.x, vec2(0.0), grid.yz - 1.001);
    ivec2 i = ivec2(q);
    vec2 f = q - vec2(i);
    float a = raw(i);
    float c = raw(i + ivec2(1, 1));
    vec2 d;
    if (f.x >= f.y) {
        float b = raw(i + ivec2(1, 0));
        d = vec2(b - a, c - b);
    } else {
        float b = raw(i + ivec2(0, 1));
        d = vec2(c - b, b - a);
    }
    return vec3(a + dot(d, f), d / grid.x);
}

void vertex() {
    // VERTEX is the root and the share of the height, UV the side and rank,
    // UV2 the angle and size, COLOR the lean, its angle, a shade and a kind.
    // Shadows too keep to the camera of the player.
    vec3 eye = MAIN_CAM_INV_VIEW_MATRIX[3].xyz - origin;
    vec3 root = (MODEL_MATRIX * vec4(VERTEX.x, 0.0, VERTEX.z, 1.0)).xyz - origin;
    vec2 p = vec2(root.x, -root.z);
    vec2 uv = (p - area.xy) / area.zw;
    float beside = distance(eye.xz, root.xz);
    float bloom = step(0.1, COLOR.a);
    float most = textureLod(dense, uv, 0.0).r * amount;
    if (bloom > 0.5) {
        most *= flowers * smoothstep(0.45, 0.75, broad(0.7 * p + vec2(31.0, 0.0)).w);
    }
    bool inside = all(greaterThan(uv, vec2(0.0))) && all(lessThan(uv, vec2(1.0)));
    float far_away = beside;
    float thin = 0.0;
    float grown = 0.0;
    vec3 ground = vec3(0.0);
    // Most blades are out of the question before their height is read.
    if (inside && beside < reach && UV.y < most * thinned(beside)) {
        ground = stand(p);
        far_away = length(vec2(beside, eye.y - ground.x));
        thin = thinned(far_away);
        float share = most * thin;
        grown = clamp((share - UV.y) / (0.18 * share + 0.0001), 0.0, 1.0);
        grown *= 1.0 - smoothstep(0.8 * reach, reach, far_away);
    }
    if (grown <= 0.0) {
        VERTEX = vec3(0.0, -1000.0, 0.0);
        tint = vec3(0.0);
        soft = vec4(0.0, 1.0, 0.0, 0.0);
    } else {
        // Metres that one pixel covers here.
        bool flat_view = PROJECTION_MATRIX[3][3] > 0.5;
        float pixel = 2.0 * (flat_view ? 1.0 : far_away) / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
        pixel = IN_SHADOW_PASS ? 0.0 : pixel;
        float calm = smoothstep(0.2, 2.2, pixel / 0.017);
        vec4 far = broad(p);
        float t = min(VERTEX.y, 1.0);
        float tall = height * UV2.y * grown;
        float turn = UV2.x;
        float ahead = COLOR.g * TAU;
        vec2 bend = vec2(cos(ahead), sin(ahead)) * COLOR.r * tall;
        // Gusts roll over the meadow, every blade trembles a little.
        vec2 way = normalize(wind + vec2(0.0001));
        float gust = textureLod(tiles, vec3((p - wind * TIME * 4.0) / 31.0, float(broad_layer)), 0.0).z;
        float tremble = sin(TIME * (3.0 + 2.0 * COLOR.b) + ahead + dot(p, vec2(0.7, 0.4)));
        bend += way * length(wind) * tall * (0.75 * gust - 0.15 + 0.09 * tremble * (1.0 - calm));
        float press = 0.0;
        for (int i = 0; i < 4; i++) {
            if (benders[i].w > 0.0) {
                vec3 b = benders[i].xyz - origin;
                vec3 off = vec3(p.x - b.x, ground.x - b.y, p.y + b.z);
                float hit = 1.0 - smoothstep(0.3 * benders[i].w, benders[i].w, length(off));
                bend += normalize(off.xz + vec2(0.001)) * hit * tall;
                press = max(press, hit);
            }
        }
        tall *= 1.0 - 0.65 * press;
        // The middle of a near blade moves onto the edge of the far one.
        bool middle = t > 0.1 && t < 0.9;
        float plain = middle ? smoothstep(0.6 * simple, 0.95 * simple, beside) : 0.0;
        vec2 at = p + bend * t * mix(t, 1.0, plain);
        float z = ground.x + (tall - 0.35 * dot(bend, bend) / max(tall, 0.05)) * t;
        // Roots reach into the ground.
        z -= t <= 0.0 ? 0.03 : 0.03 * (1.0 - t) * plain;
        vec2 side = vec2(cos(turn), sin(turn));
        vec3 petal = vec3(0.0);
        bool head = VERTEX.y > 1.5;
        if (head) {
            float ring = (VERTEX.y - 2.0) * TAU;
            petal = vec3(cos(ring), sin(ring), 0.25) * UV.x * max(0.017, 0.7 * pixel) * grown;
        } else {
            float wide = 0.5 * abs(UV.x) * pow(thin, -0.85) * (bloom > 0.5 ? 0.4 : 1.0);
            wide = max(wide * mix(1.0, 0.625, plain), 0.65 * pixel * (1.0 - t));
            at += side * sign(UV.x) * wide;
        }
        at += petal.xy;
        z += petal.z;
        VERTEX = vec3(at.x, z, -at.y) + origin - MODEL_MATRIX[3].xyz;
        vec3 up = normalize(vec3(-ground.y, 1.0, ground.z));
        vec3 face = vec3(-side.y, 0.0, -side.x);
        // Without a jump when the camera passes the plane of the blade.
        face *= clamp(3.0 * dot(face, normalize(eye - root)), -1.0, 1.0);
        float patch = textureLod(weights, uv, 0.0).x;
        vec3 color = vec3(0.0);
        vec3 below = vec3(0.0);
        for (int i = 0; i < 2; i++) {
            vec3 c = mix(root_color[i], tip_color[i], 0.35 + 0.5 * far.w);
            c = mix(c, drift[i], 0.8 * drifting[i] * smoothstep(0.35, 0.7, far.y));
            color += c * (i == 0 ? 1.0 - patch : patch);
            c = mix(soil[i].rgb, 0.73 * drift[i], drifting[i] * smoothstep(0.35, 0.7, far.y));
            below += c * (i == 0 ? 1.0 - patch : patch);
        }
        float shade = (0.62 + 0.62 * t) * (0.88 + 0.24 * COLOR.b);
        color *= (0.74 + 0.52 * far.x) * mix(shade, 0.9 + 0.12 * t, calm);
        // Gaps between far blades are seen less, and at the end of its reach the
        // meadow has the colour of the ground.
        float last = soil[0].a * mix(0.4 * calm, 1.0, smoothstep(0.4 * reach, 0.95 * reach, far_away));
        color = mix(color, below * (0.74 + 0.52 * far.x), last);
        soft.xyz = normalize(up * 0.9 + 0.45 * (1.0 - 0.85 * calm) * face);
        soft.w = 0.35 * (1.0 - last);
        if (head) {
            vec3 petals = COLOR.a < 0.45 ? vec3(0.8, 0.78, 0.7)
                : (COLOR.a < 0.75 ? vec3(0.76, 0.49, 0.042) : vec3(0.32, 0.2, 0.53));
            color = mix(petals, color, 0.9 * smoothstep(0.4, 1.6, pixel / 0.017));
        }
        tint = color;
    }
}

// The compatibility renderer takes colours with the sRGB curve.
vec3 shown(vec3 c) {
    c = clamp(c, 0.0, 1.0);
    vec3 curve = mix(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, 12.92 * c, lessThan(c, vec3(0.0031308)));
    return OUTPUT_IS_SRGB ? curve : c;
}

void fragment() {
    ALBEDO = shown(tint);
    ROUGHNESS = 0.8;
    NORMAL = normalize((VIEW_MATRIX * vec4(soft.xyz, 0.0)).xyz);
    BACKLIGHT = shown(soft.w * tint);
}
