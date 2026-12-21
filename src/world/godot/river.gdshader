shader_type spatial;
render_mode cull_back, depth_prepass_alpha;

// Inspection-stage material for the catalog river. Use world coordinates
// so cut tiles and the vertical cascades share the same moving ripples.
varying vec3 river_position;

void vertex() {
    river_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
    vec2 p = vec2(river_position.x, river_position.z - river_position.y);
    float run = dot(p, vec2(2.4, 9.5)) - TIME * 3.9;
    float cross_wave = dot(p, vec2(-8.1, 4.7)) - TIME * 1.8;
    float wave = sin(run + 0.72 * sin(cross_wave)) + 0.36 * sin(cross_wave * 1.94);
    vec3 n = (VIEW_MATRIX * vec4(0.07 * cos(cross_wave), 0.015 * wave, 0.11 * cos(run), 0.0)).xyz;
    NORMAL = normalize(NORMAL + n);
    float fresnel = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 3.5);
    ALBEDO = mix(vec3(0.035, 0.145, 0.159), vec3(0.32, 0.54, 0.59), fresnel + 0.08 * wave);
    ROUGHNESS = 0.15 + 0.05 * wave;
    SPECULAR = 0.58;
    ALPHA = 0.82 + 0.14 * fresnel;
}
