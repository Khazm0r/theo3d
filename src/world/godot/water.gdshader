shader_type spatial;
render_mode blend_mix, depth_draw_always, cull_back, specular_schlick_ggx;
//LITE

// Water of a Theo scene. world.gd adds "define LITE" above for the Mobile
// and Compatibility renderers, which then read neither screen nor depth.
// Positions are local to the model, so copies and turned models work too.
#ifndef LITE
uniform sampler2D screen : hint_screen_texture, repeat_disable, filter_linear;
uniform sampler2D below : hint_depth_texture, repeat_disable, filter_nearest;
#endif
// Red: root of the depth. Green: distance to the shore, or the level of a
// river. Blue and alpha: current.
uniform sampler2D map : repeat_disable, filter_linear;
// Red and green: slope. Blue: foam. Drawn by world.gd.
uniform sampler2D ripples : repeat_enable, filter_linear_mipmap_anisotropic;
uniform vec4 frame = vec4(0.0, 0.0, 1.0, 1.0);
uniform bool mapped = false;
uniform bool sea = false;
uniform bool falling = false;
uniform float deep = 1.0;
uniform vec3 absorb = vec3(0.5, 0.2, 0.2);
uniform vec3 scatter : source_color = vec3(0.1, 0.3, 0.3);
uniform vec3 tint : source_color = vec3(1.0);
uniform vec3 foam_color : source_color = vec3(1.0);
uniform vec3 current = vec3(0.0);
uniform float foam = 0.0;
uniform float shore = 0.0;
uniform float grain = 1.0;
uniform float relief = 0.05;
uniform float gloss = 0.05;
uniform float waves = 0.0;
// Set only in the inspection stage, which has no sky to reflect.
uniform vec4 mirror : source_color = vec4(0.0);

varying vec3 place;
varying float lift;

vec2 spot(vec3 p) {
    return (p.xz - frame.xy) / frame.zw;
}
float inside_at(vec3 p) {
    return textureLod(map, spot(p), 0.0).g * 64.0 - 4.0;
}
// The same sum of sines as Plan::wave in basin.rs.
float wave(vec2 p, float inside, float t) {
    if (!sea) {
        float edge = clamp(inside / 1.5, 0.0, 1.0);
        return waves * edge * (0.5 * sin(p.x * 0.9 + p.y * 0.5 + t * 1.1)
            + 0.3 * sin(p.y * 1.7 - p.x * 0.6 + t * 1.5)
            + 0.2 * sin(p.x * 2.9 + p.y * 1.1 - t * 2.1));
    }
    float bend = 0.9 * sin(p.x * 0.11) + 0.5 * sin(p.x * 0.27 + 1.3);
    float far = smoothstep(14.0, 44.0, inside);
    float near = smoothstep(0.0, 5.0, inside);
    float roll = 0.5 + 0.5 * sin(inside * 0.62 + bend + t * 1.05);
    float swell = 0.5 * sin(p.x * 0.21 + p.y * 0.33 + t * 0.9)
        + 0.3 * sin(p.x * 0.53 - p.y * 0.24 + t * 1.3)
        + 0.2 * sin(p.x * 0.17 + p.y * 0.81 + t * 1.6);
    return waves * (near * (1.0 - 0.72 * far) * (1.9 * roll * roll * roll - 0.45)
        + 0.55 * far * swell + 0.4 * (1.0 - near) * sin(bend + t * 1.05));
}

void vertex() {
    if (sea && NORMAL.y > 0.2) {
        // Beyond the reach of the map the distance grows with the map itself.
        float inside = max(inside_at(VERTEX), 0.0);
        inside = inside > 59.0 ? 60.0 : inside_at(VERTEX);
        vec2 p = vec2(VERTEX.x, -VERTEX.z);
        float now = wave(p, inside, TIME);
        // The mesh already has the waves of time 0.
        VERTEX.y += now - wave(p, inside, 0.0);
        // Two metres towards the sea and two along the coast.
        float ahead = wave(p + vec2(0.0, 0.5), inside + 0.5, TIME);
        float aside = wave(p + vec2(0.5, 0.0), inside, TIME);
        // Far waves are smaller than the triangles below them.
        float away = distance((MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz, CAMERA_POSITION_WORLD) / 45.0;
        float tilt = 2.0 / (1.0 + away * away);
        NORMAL = normalize(vec3((now - aside) * tilt, 1.0, (ahead - now) * tilt));
        lift = now;
    }
    place = VERTEX;
}

float cover(float pattern, float strength) {
    return smoothstep(0.0, 1.0, pattern * 2.1 - 0.95 + (strength - 0.64) * 3.2)
        * min(1.0, strength * 5.0);
}

void fragment() {
    vec4 m = mapped ? texture(map, spot(place)) : vec4(1.0, 0.0, 0.5, 0.5);
    float drop = mapped ? m.r * m.r * deep : deep;
    vec2 flow = mapped ? m.ba * 2.0 - 1.0 : current.xz;
    float speed = mapped ? length(current) : 1.0;
    vec2 p = place.xz;
    vec3 up = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
    if (!falling && up.y < 0.2) {
        // The closed sides of the volume only matter to a path tracer.
        discard;
    }
    float strength = foam;
    vec2 slope;
    float pattern;
    if (falling && up.y < 0.93) {
        // Long streaks that race down. The current gives the direction.
        vec2 ahead = normalize(flow + vec2(1e-4));
        float x = dot(p, vec2(-ahead.y, ahead.x));
        // Metres along the sheet, over the lip and down.
        float along = dot(p, ahead) - place.y;
        vec2 a = vec2(x * 0.9, TIME * 0.42 - along * 0.16);
        vec2 b = vec2(x * 2.3 + 0.37, TIME * 0.71 - along * 0.3);
        vec4 s = 0.55 * texture(ripples, a) + 0.45 * texture(ripples, b);
        slope = vec2(s.r - 0.5, 0.0) * 3.0;
        pattern = s.b;
        strength = foam + 0.03 * smoothstep(0.93, 0.5, up.y);
    } else {
        // Two copies carried along by the current, one fades while the other
        // starts again. Still water drifts slowly in two directions.
        vec2 run = falling ? normalize(flow + vec2(1e-4)) * 1.1 : flow * speed;
        float t = TIME * 0.35;
        float a = fract(t);
        float b = fract(t + 0.5);
        vec2 q = p * grain * 0.24;
        vec2 go = run * grain * 0.24 / 0.35;
        vec4 s = mix(texture(ripples, q - go * a), texture(ripples, q * 1.07 + 0.43 - go * b),
            abs(1.0 - 2.0 * a));
        vec2 still = vec2(0.017, 0.011) * TIME;
        vec4 fine = texture(ripples, mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8)) * q * 2.3 + still);
        slope = (s.rg - 0.5) * 2.0 + (fine.rg - 0.5) * 1.1;
        pattern = 0.7 * s.b + 0.3 * fine.b;
    }
    float calm = smoothstep(0.0, 0.25, drop) * 0.8 + 0.2;
    vec3 bend = vec3(slope.x, 0.0, slope.y) * relief * 4.0 * calm;
    vec3 world = normalize(up + (MODEL_MATRIX * vec4(bend, 0.0)).xyz);
    if (!falling) {
        // Steep ripples would mirror the dark ground below the horizon.
        float low = reflect(-(INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz, world).y;
        world = normalize(world + up * 0.6 * max(0.05 - low, 0.0));
    }
    vec3 n = normalize((VIEW_MATRIX * vec4(world, 0.0)).xyz);
    float facing = clamp(dot(n, VIEW), 0.02, 1.0);
    float slant = sqrt(1.0 - (1.0 - facing * facing) / 1.777);
    float path = falling ? 0.06 : drop / slant;
    float shade = falling ? 0.0 : drop;
#ifndef LITE
    // What lies behind the surface, slightly shifted by the ripples.
    vec2 uv = SCREEN_UV;
    vec4 eye = INV_PROJECTION_MATRIX * vec4(uv * 2.0 - 1.0, texture(below, uv).r, 1.0);
    vec3 bed = eye.xyz / eye.w;
    float gap = max(VERTEX.z - bed.z, 0.0);
    vec2 shift = (n - NORMAL).xy * vec2(1.0, -1.0) * 0.5 * min(gap, 1.5) / max(1.0, -VERTEX.z * 0.5);
    vec2 other = clamp(uv + shift, vec2(0.001), vec2(0.999));
    eye = INV_PROJECTION_MATRIX * vec4(other * 2.0 - 1.0, texture(below, other).r, 1.0);
    if (eye.z / eye.w < VERTEX.z) {
        // Nothing in front of the water may leak into it.
        uv = other;
        bed = eye.xyz / eye.w;
    }
    vec3 ray = VERTEX - bed;
    float height = max(abs((INV_VIEW_MATRIX * vec4(ray, 0.0)).y), 0.0);
    if (!falling) {
        path = min(height / slant, 60.0);
        shade = min(height, 60.0);
        if (shore > 0.0) {
            strength += max(0.8 - strength, 0.0) * clamp(1.0 - height / (shore * 1.4), 0.0, 1.0);
        }
    }
#else
    if (shore > 0.0 && mapped && !falling) {
        strength += max(0.8 - strength, 0.0) * clamp(1.0 - drop / (shore * 1.4), 0.0, 1.0);
    }
#endif
    if (sea) {
        strength = mix(strength, 1.0, clamp((lift - 0.62 * waves) / (1.3 * waves + 1e-4), 0.0, 1.0));
    }
    float white = cover(pattern, strength);
    vec3 through = exp(-absorb * path);
    // Light on its way down to the bed loses the same colours.
    vec3 lit = tint * through * exp(-absorb * shade);
    // Small waves keep a surface from turning into a perfect mirror.
    float fresnel = 0.02 + 0.66 * pow(1.0 - facing, 5.0);
    vec3 body = scatter * (1.0 - through);
    NORMAL = normalize(mix(n, NORMAL, 0.4 * white));
    ROUGHNESS = mix(gloss, 0.79, white);
    SPECULAR = mix(0.25, 0.5, white);
    METALLIC = 0.0;
    BACKLIGHT = foam_color * white * (falling ? 0.6 : 0.2);
    vec3 sky = mirror.rgb * mirror.a * fresnel * (1.0 - white);
#ifndef LITE
    ALBEDO = mix(body, foam_color, white);
    EMISSION = textureLod(screen, uv, 0.0).rgb * lit * (1.0 - white) * (1.0 - fresnel) + sky;
#else
    float solid = 1.0 - dot(lit, vec3(0.3, 0.5, 0.2));
    solid = mix(max(solid, fresnel), 1.0, white);
    // A soft edge where the water ends on the bank.
    solid *= falling ? 0.95 : mix(1.0, smoothstep(0.0, 0.05, drop), float(mapped));
    ALBEDO = mix(body / max(solid, 0.15), foam_color, white);
    EMISSION = sky;
    ALPHA = clamp(solid, 0.0, 1.0);
#endif
}
