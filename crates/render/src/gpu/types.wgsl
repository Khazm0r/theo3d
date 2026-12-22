// The contiguous vec4 rows in pack.rs correspond to these shader structs.
// Internal positions are scene-relative. Texturing, light falloff and
// attenuation use the original distances in metres.
struct Light {
    axis: vec4f, // position or direction, point flag
    flux: vec4f, // linear light colour, power
    falloff: vec4f, // radius, range, sun spread, volume weight
    cone: vec4f, // axis, outer cosine
    gobo: vec4f, // reciprocal feather, stretch, breakup, seed
    area_x: vec4f,
    area_y: vec4f,
    projection: vec4f, // rotation and scaling of the angular mask
    clipping: vec4f,   // offset and slope, metres left clear around the lamp
}
struct Studio {
    size: vec4u,
    options: vec4u,
    work: vec4u,
    eye: vec4f,
    right: vec4f,
    up: vec4f,
    back: vec4f,
    center: vec4f,
    scale: vec4f,
    background: vec4f,
    floor_color: vec4f,
    fog: vec4f,
    air: vec4f,
    lens: vec4f,
    guide: vec4f,      // aperture target, radius
    transport: vec4f,  // proposal weight, secondary paths, sky flag, mist flag
    zenith: vec4f,
    horizon: vec4f,
    nadir: vec4f,
    mist: vec4f,       // base height, falloff, phase mixing, spatial frequency
    wisps: vec4f,      // modulation, bitcast seed
    drift: vec4f,
    lights: array<Light,256>,
    focus_area: vec4f,     // caustic centre and cells per scene unit
    focus_area_x: vec4f,   // tangent and resolution (zero disables)
    focus_area_y: vec4f,   // bitangent and light index
    apertures: array<vec4f,3>,
    indirect_extra: vec4f, // three extra guide probabilities, sky exit flag
}
struct Face {
    ng: vec4f,
    a: vec4f,
    b: vec4f,
    c: vec4f,
}
struct Finish {
    base: vec4f,
    emission: vec4f,
    glass: vec4f,
    info: vec4f,
    axis: vec4f,
    tint: vec4f,
    detail: vec4f,
    coat: vec4f,       // coat.xy, bitcast offsets for normal texels and tangent frames
    pigment: vec4f,
    deposit: vec4f,
    sheen: vec4f,      // RGB sheen, micro-grain amount
    scatter_color: vec4f, // RGB, reach of foam at the shore in metres
    flow: vec4f,       // offset in metres, foam strength
    phase: vec4f,      // three waves, height of white crests
    foam_color: vec4f, // RGB, fade of the crests (zero disables)
    current: vec4f,    // direction, elongation
    weather: vec4f,    // water line, fade (m), wetness, exposed bevels
    age: vec4f,        // edges, dirt, streaks, rust
    more: vec4f,       // dust, cracks, bitcast offset of the marks, ageing flag
}
struct Pixel {
    sum: vec4f,
    albedo: vec4f,
    point: vec4f,
    guide: vec4f,
}
@group(0) @binding(0) var<uniform> view: Studio;
@group(0) @binding(1) var scene: acceleration_structure;
@group(0) @binding(2) var<storage, read> positions: array<vec4f>;
@group(0) @binding(3) var<storage, read> faces: array<Face>;
@group(0) @binding(4) var<storage, read> instances: array<vec4f>;
@group(0) @binding(5) var<storage, read> materials: array<Finish>;
@group(0) @binding(6) var<storage, read> texels: array<u32>;
@group(0) @binding(7) var<storage, read> sequence: array<f32>;
@group(0) @binding(8) var<storage, read_write> film: array<Pixel>;

// Lamps with a shadow ray per surface point, see world.rs.
const PICKS=8u;
const FAR=1e24;
const ZERO=vec3f(0.);
const ONE=vec3f(1.);
const NORTH=vec3f(0.,0.,1.);
const PI=3.141592653589793;
const LUMA=vec3f(0.2126,0.7152,0.0722);

struct Ray { o:vec3f, d:vec3f }
struct Rng { shift:u32, base:u32, dimension:u32 }
fn hash32(key:u32)->u32 {
    var x=key;
    x=(x^(x>>16u))*0x7feb352du;
    x=(x^(x>>15u))*0x846ca68bu;
    return x^(x>>16u);
}
fn random(r:ptr<function,Rng>)->f32{
    let i=(*r).dimension;
    (*r).dimension=i+1u;
    let u=hash32((*r).shift+i*0x9e3779b9u);
    return fract(sequence[(*r).base+2u+(i&31u)]+(f32(u)+0.5)/4294967296.);
}
fn pair(r:ptr<function,Rng>)->vec2f{
    let u=random(r);
    return vec2f(u,random(r));
}
fn axis_x(n:vec3f)->vec3f{
    return normalize(cross(select(vec3f(0.,1.,0.),NORTH,abs(n.z)<0.95),n));
}
fn around(n:vec3f,z:f32,turn:f32)->vec3f{
    let x=axis_x(n);
    let r=sqrt(max(0.,1.-z*z));
    let phi=turn*2.*PI;
    return n*z+(x*cos(phi)+cross(n,x)*sin(phi))*r;
}
fn peak(v:vec3f)->f32{ return max(max(v.x,v.y),v.z); }
fn unit(v:vec3f)->vec3f{ return v*inverseSqrt(max(1e-30,dot(v,v))); }
fn camera_ray(pixel:vec2u,s:u32,r:ptr<function,Rng>)->Ray{
    let offset=vec2f(sequence[s],sequence[s+1u]);
    let xy=((vec2f(pixel)+offset)/vec2f(view.size.xy)-0.5)*vec2f(2.*view.right.w,-2.)*view.eye.w;
    let p=view.right.xyz*xy.x+view.up.xyz*xy.y;
    if view.up.w==1. {
        let d=p-view.back.xyz;
        if view.options.x==0u && view.lens.x>0. {
            let uv=pair(r);
            let angle=uv.y*2.*PI;
            let aperture=(view.right.xyz*cos(angle)+view.up.xyz*sin(angle))*(view.lens.x*sqrt(uv.x));
            return Ray(view.eye.xyz+aperture,normalize(d*view.lens.y-aperture));
        }
        return Ray(view.eye.xyz,normalize(d));
    }
    return Ray(view.eye.xyz+p,-view.back.xyz);
}
