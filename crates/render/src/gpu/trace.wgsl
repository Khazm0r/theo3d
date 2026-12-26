// BLAS triangles are opaque to traversal. Material optics are evaluated
// explicitly after the nearest intersection, including back faces.
struct Hit { distance:f32, inst:u32, idx:u32, bary:vec3f }
fn closest(ray:Ray,near:f32,far:f32)->Hit{
    var q:ray_query;
    rayQueryInitialize(&q,scene,RayDesc(0u,255u,near,far,ray.o,ray.d));
    rayQueryProceed(&q);
    let h=rayQueryGetCommittedIntersection(&q);
    if h.kind==0u {return Hit(FAR,0u,0u,ZERO);}
    let i=h.instance_custom_data;
    let j=u32(instances[i].z)+h.primitive_index;
    let uv=h.barycentrics;
    return Hit(h.t,i,j,vec3f(1.-uv.x-uv.y,uv));
}
fn blocked(ray:Ray,far:f32)->bool{
    var q:ray_query;
    rayQueryInitialize(&q,scene,RayDesc(4u,255u,0.,far,ray.o,ray.d));
    rayQueryProceed(&q);
    return rayQueryGetCommittedIntersection(&q).kind!=0u;
}
fn rotate_z(x:vec3f,r:vec2f)->vec3f{
    return vec3f(x.x*r.x-x.y*r.y,x.x*r.y+x.y*r.x,x.z);
}
fn floor_distance(ray:Ray)->f32{
    if (view.options.w&4u)!=0u && ray.d.z < -1e-10 && ray.o.z>view.floor_color.w {
        return (view.floor_color.w-ray.o.z)/ray.d.z;
    }
    return FAR;
}
struct Point {
    p:vec3f, ng:vec3f, n:vec3f, guide:vec3f, base:vec3f, v:vec3f,
    rough:f32, metal:f32, part:u32, emission:vec3f, glass:vec4f, ior:f32, coat:vec2f,
    sheen:vec3f, scatter_color:vec3f, water:bool,
}
fn surface(hit:Hit,ray:Ray)->Point{
    let f=faces[hit.idx];
    let m=materials[u32(f.ng.w)];
    let rot=instances[hit.inst].xy;
    let ng=rotate_z(f.ng.xyz,rot);
    let b=hit.bary;
    var n=unit(rotate_z(f.a.xyz*b.x+f.b.xyz*b.y+f.c.xyz*b.z,rot));
    // A standalone albedo transmittance does not request smooth normals.
    if dot(n,-ray.d)<=1e-8 { n=ng; }
    let base=base_color(m,f,hit.idx,b);
    let p=ray.o+ray.d*hit.distance;
    let at=p*view.scale.x+view.center.xyz;
    var site=Site(at,at,rot,vec4f(9.,9.,9.,.37));
    if m.tint.w>=10. || m.more.w>0. {
        let origin=instances[arrayLength(&instances)/2u+hit.inst];
        site.local=unrotate_z(at-origin.xyz,rot);
        site.apart=site.local+origin.xyz*vec3f(7.31,5.17,3.77);
        let marks=bitcast<u32>(m.more.z);
        if marks!=0u {
            let i=marks+12u*(hit.idx-u32(instances[hit.inst].z));
            site.mark=mark_at(i)*b.x+mark_at(i+4u)*b.y+mark_at(i+8u)*b.z;
            site.mark=vec4f(site.mark.xyz*origin.w,site.mark.w);
        }
    }
    let layer=detail(m,at,n,ng,-ray.d,base,site);
    var shading=layer.n;
    let frames=bitcast<u32>(m.coat.w);
    if frames!=0u {
        let i=frames+12u*(hit.idx-u32(instances[hit.inst].z));
        let axis=rotate_z(tangent_at(i)*b.x+tangent_at(i+4u)*b.y+tangent_at(i+8u)*b.z,rot);
        let t=unit(axis-n*dot(axis,n));
        let v=sample_tile(m,f,hit.idx,b,true);
        let mapped=unit(t*v.x+cross(n,t)*(v.y*bitcast<f32>(texels[i+3u]))+n*v.z);
        shading=select(n,mapped,dot(mapped,ng)>=.02 && dot(mapped,-ray.d)>1e-8);
    }
    let key=(hit.inst<<10u)|u32(m.info.w);
    var glass=m.glass;
    glass.w*=1.-layer.foam;
    return Point(p,ng,shading,n,layer.base,-ray.d,layer.rough,m.emission.w*layer.bare,key,m.emission.xyz*(1.-layer.foam),glass,m.info.x,m.coat.xy,m.sheen.xyz,m.scatter_color.xyz,m.tint.w==6.);
}
// White water where a visible surface comes close to its bed or a stone.
fn shore_foam(p:Point,hit:Hit)->Point{
    let m=materials[u32(faces[hit.idx].ng.w)];
    let reach=m.scatter_color.w/view.scale.x;
    if !p.water || reach<=0. || p.ng.z<=.5 {return p;}
    let world=p.p*view.scale.x+view.center.xyz;
    let q=coords(m,world);
    if peak(abs(q))>1.e7 {return p;}
    var near=reach;
    var dirs=array<vec3f,4>(vec3f(0.,0.,-1.),vec3f(.8,0.,-.6),vec3f(-.4,.69282,-.6),vec3f(-.4,-.69282,-.6));
    for(var i=0u;i<4u;i++){
        let h=closest(spawn(p,dirs[i]),0.,reach);
        // Another piece of the same water is no shore.
        if h.distance<near && materials[u32(faces[h.idx].ng.w)].glass.w==0. {near=h.distance;}
    }
    let pattern=froth_pattern(m,q);
    let strength=froth_strength(m,world.z);
    let old=froth_cover(pattern,strength);
    let now=froth_cover(pattern,strength+max(.8-strength,0.)*saturate(1.-near/reach));
    let foam=saturate((now-old)/max(1.-old,1e-6));
    var r=p;
    r.base=mix(p.base,m.foam_color.xyz,foam);
    r.rough+=(.79-r.rough)*foam;
    r.glass.w*=1.-foam;
    return r;
}
fn ground(ray:Ray,t:f32)->Point{
    return Point(ray.o+t*ray.d,NORTH,NORTH,NORTH,view.floor_color.xyz,-ray.d,.9,0.,0xfffffffeu,ZERO,vec4f(0.),0.,vec2f(0.),ZERO,ZERO,false);
}
fn spawn(p:Point,d:vec3f)->Ray{
    // Geometry is normalised. Use an outward offset scaled to f32 resolution.
    let eps=(1.+peak(abs(p.p)))*2.4e-7;
    return Ray(p.p+p.ng*select(-eps,eps,dot(d,p.ng)>=0.),d);
}
fn fresnel(c:f32,eta:f32)->f32{
    if eta==1. {return 0.;}
    let disc=1.-eta*eta*(1.-c*c);
    if disc<=0. {return 1.;}
    let r=sqrt(disc);
    let s=(eta*c-r)/(eta*c+r);
    let p=(c-eta*r)/(c+eta*r);
    return .5*(s*s+p*p);
}
fn visibility(ray:Ray,far:f32,replace:f32)->vec3f{
    if floor_distance(ray)<far {return ZERO;}
    if (view.options.w&1u)==0u {return select(ONE,ZERO,blocked(ray,far));}
    var near=0.;
    var transmittance=ONE;
    var absorb=ZERO;
    var sigma=ZERO;
    var last=0.;
    var balance=0i;
    var remaining=replace;
    for(var i=0u;i<=16u;i++){
        let hit=closest(ray,near,far);
        if hit.distance==FAR{
            if balance>0i {
                if far==FAR {return ZERO;}
                absorb+=max(ZERO,sigma)*(far-last);
            }
            return transmittance*exp(-absorb*view.scale.x);
        }
        let f=faces[hit.idx];
        let m=materials[u32(f.ng.w)];
        var amount=m.glass.w;
        if amount==0. || i==16u {return ZERO;}
        if remaining>0. && m.info.x!=1. {
            if remaining>=1. {return ZERO;}
            transmittance*=1.-remaining;
            remaining=0.;
        }
        if m.flow.w>0. || m.foam_color.w>0. {
            let world=(ray.o+hit.distance*ray.d)*view.scale.x+view.center.xyz;
            amount*=1.-whitewater(m,coords(m,world),world.z);
            if amount==0. {return ZERO;}
        }
        let cosine=dot(ray.d,rotate_z(f.ng.xyz,instances[hit.inst].xy));
        transmittance*=1.-fresnel(min(1.,abs(cosine)),1./m.info.x);
        absorb+=max(ZERO,sigma)*(hit.distance-last);
        if cosine<0. {
            transmittance*=base_color(m,f,hit.idx,hit.bary)*amount;
            sigma+=m.glass.xyz;
            balance++;
        }else if balance>0i{
            sigma-=m.glass.xyz;
            balance--;
            if balance==0i {sigma=ZERO;}
        }else{
            // The light connection started inside this dielectric.
            absorb+=m.glass.xyz*hit.distance;
        }
        last=hit.distance;
        near=last+(1.+last)*1.5e-7;
        if near>=far {return transmittance*exp(-absorb*view.scale.x);}
    }
    return ZERO;
}
