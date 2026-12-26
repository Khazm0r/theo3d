shader_type spatial;
// Simple forms in the distance. Each corner has its own colour in the two
// texture coordinates: red and green, then blue and roughness, all linear.
render_mode cull_disabled;

varying vec4 look;

void vertex() {
    look = vec4(UV, UV2);
}

void fragment() {
    ALBEDO = look.rgb;
    ROUGHNESS = look.a;
}
