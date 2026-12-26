shader_type spatial;
render_mode cull_back, diffuse_burley, specular_schlick_ggx;
//LITE

// Lava of a Theo scene: glowing rock below a dark skin that tears open and
// drifts along the stream. The map and the ripples are those of the water.
uniform sampler2D map : repeat_disable, filter_linear;
uniform sampler2D ripples : repeat_enable, filter_linear_mipmap_anisotropic;
uniform vec4 frame = vec4(0.0, 0.0, 1.0, 1.0);
uniform bool mapped = false;
uniform vec3 glow = vec3(1.5, 0.17, 0.006);
uniform vec3 skin : source_color = vec3(0.1);
uniform float grain = 1.0;
uniform float speed = 0.05;

varying vec3 place;

void vertex() {
    place = VERTEX;
}

void fragment() {
    vec4 m = mapped ? texture(map, (place.xz - frame.xy) / frame.zw) : vec4(1.0, 0.0, 0.5, 0.5);
    vec2 run = (m.ba * 2.0 - 1.0) * speed;
    // Two copies carried along, one fades while the other starts again.
    float t = TIME * 0.06;
    float a = fract(t);
    float b = fract(t + 0.5);
    vec2 q = place.xz * grain * 0.13;
    vec2 go = run * grain * 0.13 / 0.06;
    vec4 s = mix(texture(ripples, q - go * a), texture(ripples, q * 1.07 + 0.43 - go * b),
        abs(1.0 - 2.0 * a));
    vec4 fine = texture(ripples, mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8)) * q * 3.1 - go * 0.2);
    // Threads of the pattern are the cracks.
    float open = smoothstep(0.34, 0.8, 0.68 * s.b + 0.32 * fine.b);
    // It stays hot where it runs, not at its edges.
    open *= 0.35 + 0.65 * m.r;
    float heat = 0.05 + open * (0.9 + 0.1 * sin(TIME * 0.7 + place.x * 0.31 + place.z * 0.23));
    vec2 slope = (s.rg - 0.5) * 1.3 + (fine.rg - 0.5) * 1.2;
    vec3 up = normalize(vec3(-slope.x, 1.0, -slope.y));
    vec3 world = (MODEL_MATRIX * vec4(up, 0.0)).xyz;
    vec3 side = (INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz;
    if (side.y > 0.2) {
        NORMAL = normalize((VIEW_MATRIX * vec4(world, 0.0)).xyz);
    }
    ALBEDO = skin * (0.6 + 0.8 * fine.b);
    ROUGHNESS = mix(0.62, 0.9, open);
    SPECULAR = 0.35;
    // Hotter rock is more yellow.
    EMISSION = 2.2 * glow * heat * mix(vec3(1.0, 0.45, 0.2), vec3(1.0, 1.3, 1.6), heat);
}
