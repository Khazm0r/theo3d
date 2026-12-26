shader_type spatial;
// Soils in world metres. The same tiles, weights and formulas as in the
// pictures of the preview.
render_mode diffuse_burley, specular_schlick_ggx;

uniform sampler2DArray tiles : filter_linear_mipmap_anisotropic, repeat_enable;
// Patches, steep places and two kinds of paths over the whole ground.
uniform sampler2D weights : filter_linear, repeat_disable;
uniform bool mapped = false;
// Corner with the smallest X and the largest Z, and the size in metres.
uniform vec4 area = vec4(0.0, 0.0, 1.0, 1.0);
// Place of the scene in the world of the game.
uniform vec3 origin = vec3(0.0);
uniform float patches = 0.3;
uniform int count = 3;
uniform int broad_layer = 3;
uniform int layer[5];
uniform vec3 low[5];
uniform vec3 high[5];
uniform vec3 accent[5];
uniform vec3 drift[5];
// Metres of a tile, relief, share of the drift, 1 for laid stones.
uniform vec4 form[5];
uniform vec2 rough[5];

const vec2 TURN = vec2(0.8, 0.6);
varying vec3 place;
varying vec3 up;

void vertex() {
    place = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz - origin;
    up = normalize(MODEL_NORMAL_MATRIX * NORMAL);
}

// The two broad fields once more in tiles of `size` metres, turned.
vec2 vast(vec2 p, vec2 dx, vec2 dy, vec2 turn, float size) {
    mat2 m = mat2(vec2(turn.x, -turn.y), vec2(turn.y, turn.x)) / size;
    return textureGrad(tiles, vec3(m * p + 0.37, float(broad_layer)), m * dx, m * dy).xy;
}

vec4 broad(vec2 p, vec2 dx, vec2 dy, float away) {
    vec2 q = vec2(dot(p, TURN), dot(p, vec2(-TURN.y, TURN.x))) / 17.0;
    vec4 a = textureGrad(tiles, vec3(p / 67.0, float(broad_layer)), dx / 67.0, dy / 67.0);
    vec4 b = textureGrad(tiles, vec3(q, float(broad_layer)), dx / 17.0, dy / 17.0);
    // From afar one sees many tiles in a row. Two larger ones, whose sizes and
    // directions have nothing in common, take over beyond the grass.
    float t = smoothstep(100.0, 380.0, away);
    if (t > 0.0) {
        vec2 c = vast(p, dx, dy, vec2(0.28, 0.96), 193.0);
        vec2 d = vast(p, dx, dy, vec2(0.936, -0.352), 547.0);
        a.xy = mix(a.xy, 0.5 + 0.72 * (c + d - 1.0), t);
    }
    return vec4(a.xy, b.zw);
}

// Colour and tone, then the slope and the roughness.
void soil(int i, vec2 p, vec2 dx, vec2 dy, vec4 far, out vec4 color, out vec3 shape) {
    vec4 f = form[i];
    float l = float(layer[i]);
    vec2 uv = p / f.x;
    float k = f.w > 0.5 ? 0.0 : smoothstep(0.42, 0.58, far.z);
    vec4 t = vec4(0.0);
    vec2 tilt = vec2(0.0);
    if (k < 1.0) {
        vec4 a = textureGrad(tiles, vec3(uv, l), dx / f.x, dy / f.x);
        t += a * (1.0 - k);
        tilt += (2.0 * a.zw - 1.0) * (1.0 - k);
    }
    if (k > 0.0) {
        vec2 q = vec2(dot(uv, TURN), dot(uv, vec2(-TURN.y, TURN.x))) * 0.83 + vec2(0.37, 0.61);
        vec4 b = textureGrad(tiles, vec3(q, l), dx / f.x * 0.83, dy / f.x * 0.83);
        t += b * k;
        vec2 s = 2.0 * b.zw - 1.0;
        tilt += vec2(s.x * TURN.x - s.y * TURN.y, s.y * TURN.x + s.x * TURN.y) * k;
    }
    float wide = f.z * smoothstep(0.35, 0.7, far.y);
    vec3 a = mix(low[i], drift[i] * 0.45, wide);
    vec3 b = mix(high[i], drift[i], wide);
    color = vec4(mix(mix(a, b, t.x), accent[i] * (0.55 + 0.75 * t.x), t.y), t.x);
    shape = vec3(tilt * f.y, mix(rough[i].x, rough[i].y, t.y));
}

// The compatibility renderer takes colours with the sRGB curve.
vec3 shown(vec3 c) {
    c = clamp(c, 0.0, 1.0);
    vec3 curve = mix(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, 12.92 * c, lessThan(c, vec3(0.0031308)));
    return OUTPUT_IS_SRGB ? curve : c;
}

void fragment() {
    vec3 n = normalize(up);
    vec3 axis = abs(n);
    // X, -Z and Y of the engine are X, Y and Z of the script.
    vec2 p;
    vec3 u = vec3(1.0, 0.0, 0.0);
    vec3 v = vec3(0.0, 1.0, 0.0);
    if (axis.y >= 0.5) {
        p = vec2(place.x, -place.z);
        v = vec3(0.0, 0.0, -1.0);
    } else if (axis.x >= axis.z) {
        p = vec2(-place.z, place.y);
        u = vec3(0.0, 0.0, -1.0);
    } else {
        p = place.xy;
    }
    vec2 dx = dFdx(p);
    vec2 dy = dFdy(p);
    vec4 far = broad(p, dx, dy, length(VERTEX));
    vec4 w;
    if (mapped) {
        w = textureLod(weights, (vec2(place.x, -place.z) - area.xy) / area.zw, 0.0);
    } else {
        float field = 0.4 * far.w + 0.36 * far.z + 0.24 * far.y;
        w = vec4(smoothstep(-0.2, 0.2, field - (0.86 - 0.8 * patches)), 0.0, 0.0, 0.0);
    }
    float path = (1.0 - w.z) * (1.0 - w.w);
    float rest = (1.0 - w.y) * path;
    float share[5] = {(1.0 - w.x) * rest, w.x * rest, w.y * path, w.z * (1.0 - w.w), w.w};
    int first = 0;
    for (int i = 1; i < count; i++) {
        if (share[i] > share[first]) {
            first = i;
        }
    }
    int second = first == 0 ? 1 : 0;
    for (int i = 0; i < count; i++) {
        if (i != first && share[i] > share[second]) {
            second = i;
        }
    }
    vec4 color;
    vec3 shape;
    soil(first, p, dx, dy, far, color, shape);
    float lead = share[second] - share[first];
    if (lead > -0.62) {
        vec4 other;
        vec3 form2;
        soil(second, p, dx, dy, far, other, form2);
        float t = smoothstep(-0.3, 0.3, lead + 0.62 * (other.w - color.w) * (1.0 + lead));
        color = mix(color, other, t);
        shape = mix(shape, form2, t);
    }
    ALBEDO = shown(color.rgb * (0.74 + 0.52 * far.x));
    ROUGHNESS = shape.z;
    SPECULAR = 0.5;
    NORMAL = normalize((VIEW_MATRIX * vec4(n + u * shape.x + v * shape.y, 0.0)).xyz);
}
