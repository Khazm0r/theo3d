shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_back, diffuse_lambert_wrap, specular_disabled, shadows_disabled;

// Smoke of a Theo scene: the heaps of the model fade out towards their
// outlines, so many of them flow into one soft column. No particles, no
// screen texture, the same in all renderers.
uniform sampler2D ripples : repeat_enable, filter_linear_mipmap;
uniform vec3 tint : source_color = vec3(0.3);
// One over the height of the column.
uniform float grain = 0.01;

varying vec3 place;

void vertex() {
    place = VERTEX;
    float up = VERTEX.y * grain;
    float t = TIME * 0.13;
    // The heaps swell and the upper ones sway further.
    VERTEX += NORMAL * sin(t * 2.3 + up * 31.0 + VERTEX.x * grain * 17.0) * 0.012 / grain;
    VERTEX.xz += vec2(sin(t + up * 5.0), cos(t * 0.7 + up * 4.0)) * up * 0.03 / grain;
}

void fragment() {
    float up = clamp(place.y * grain, 0.0, 1.0);
    vec2 q = vec2(place.x + place.z * 0.6, place.y - place.z * 0.35) * grain;
    // It rises slowly, the fine part faster than the broad one.
    float broad = texture(ripples, q * 1.3 - vec2(0.0, TIME * 0.006)).b;
    float fine = texture(ripples, q * 3.7 - vec2(TIME * 0.004, TIME * 0.017)).r;
    float torn = 0.6 * broad + 0.4 * fine;
    float face = clamp(dot(NORMAL, VIEW), 0.0, 1.0);
    float thick = smoothstep(0.1, 1.0, face * (0.65 + 0.7 * torn));
    ALPHA = thick * mix(0.62, 0.3, up) * (1.0 - smoothstep(0.55, 1.05, up + 0.3 * (torn - 0.5)));
    ALBEDO = tint * (0.75 + 0.5 * torn);
    ROUGHNESS = 1.0;
    // Lava below lights the foot.
    EMISSION = vec3(0.5, 0.11, 0.02) * exp(-up * 14.0) * torn;
}
