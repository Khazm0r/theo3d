// Match caustics.rs. Light tracing is shared with the CPU and each path
// vertex gathers only from matching receivers at the current depth.
struct LightCell {
    flux:vec3f, depth:f32, incident:vec3f, part:u32,
    normal:vec3f, link:f32,
}
@group(0) @binding(9) var<storage, read> caustic_map: array<LightCell>;

struct Contribution { replace:f32, flux:vec3f, light:vec3f }
fn gather(p:Point,axis:vec3f)->Contribution {
    let n=view.focus_area_x.w;
    let q=(p.p-view.focus_area.xyz)*view.focus_area.w;
    let pos=vec3f(dot(view.focus_area_x.xyz,q),dot(view.focus_area_y.xyz,q),dot(axis,q));
    let ng=vec3f(dot(view.focus_area_x.xyz,p.ng),dot(view.focus_area_y.xyz,p.ng),dot(axis,p.ng));
    let margin=.5-peak(abs(pos))/n;
    let weight=saturate(8.*margin)*saturate((abs(ng.z)-.1)*5.);
    if weight<=0. {return Contribution();}
    let uv=pos.xy+vec2f(.5*(n-1.));
    let base=vec2i(floor(uv));
    var total=ZERO;
    var incident=ZERO;
    var blend=weight;
    for(var i=0i;i<4;i++){
        let at=base+vec2i(i&1,i>>1u);
        if any(at<vec2i(0)) || any(at>=vec2i(i32(n))) {continue;}
        var index=u32(at.y)*u32(n)+u32(at.x);
        let offset=uv-vec2f(at);
        let w=(1.-abs(offset.x))*(1.-abs(offset.y));
        if caustic_map[index].link<0. {
            blend-=w*weight;
            continue;
        }
        let z=pos.z+dot(ng.xy,offset)/ng.z;
        for(var j=0u;j<16u;j++){
            let rec=caustic_map[index];
            if rec.part==p.part && abs(z-rec.depth)<.75 && dot(rec.normal,ng)>.5 {
                total+=rec.flux*w;
                incident+=rec.incident*w;
                break;
            }
            if rec.link<=0. {break;}
            index=u32(rec.link);
        }
    }
    let light=unit(incident);
    let scale=weight*abs(ng.z)/max(dot(p.ng,light),1e-6);
    return Contribution(max(0.,blend),total*scale,light);
}
