// The studio stores directional radii as 1 - cos(angle) and point
// radii in metres. A disk samples the subtended solid angle.
fn cone_gain(l:Light,d:vec3f)->f32{
    if l.gobo.x==0. {return 1.;}
    let z=dot(d,l.cone.xyz);
    if z<=l.cone.w{return 0.;}
    let t=min(1.,(z-l.cone.w)*l.gobo.x);
    var gain=t*t*(3.-2.*t);
    if l.gobo.z>0. {
        let x=axis_x(l.cone.xyz);
        let y=cross(l.cone.xyz,x);
        let uv=vec3f(dot(d,x),dot(d,y),.17)*(l.gobo.y/z);
        let seed=bitcast<u32>(l.gobo.w);
        let f=lattice(uv*5.,seed).x+.48*lattice(uv*13.,seed^0x7261u).x+.27*lattice(uv*28.,seed^0xfabcu).x;
        let k=saturate(.44+f*1.53);
        gain*=1.-l.gobo.z*(1.-k*k*(3.-2.*k));
    }
    return gain;
}
struct Beam { d:vec3f, rgb:vec3f, far:f32 }
fn illuminate(l:Light,p:vec3f,r:ptr<function,Rng>)->Beam{
    if l.axis.w==0.{
        let spread=l.falloff.z;
        var d=l.axis.xyz;
        if spread>0. {
            let uv=pair(r);
            d=around(d,1.-spread*uv.x,uv.y);
        }
        return Beam(d,l.flux.xyz*(l.flux.w/(1.-.5*spread)),FAR);
    }
    var delta=l.axis.xyz-p;
    var projection=1.;
    if l.area_x.w>0. {
        let normal=normalize(cross(l.area_x.xyz,l.area_y.xyz));
        if dot(delta,normal)>=0. {return Beam();}
        let uv=pair(r)-vec2f(.5);
        delta+=uv.x*l.area_x.xyz+uv.y*l.area_y.xyz;
        projection=max(0.,dot(-unit(delta),normal));
    }
    let dist=length(delta);
    let metres=dist*view.scale.x;
    if dist<1e-12 || (l.falloff.y>0. && metres>=l.falloff.y) {return Beam();}
    let axis=delta/dist;
    var gain=cone_gain(l,-axis)*projection;
    if l.falloff.y>0.{
        let ratio=metres/l.falloff.y;
        gain*=1.-ratio*ratio*ratio*ratio;
    }
    if gain<=0. {return Beam();}
    let radius=l.falloff.x;
    if radius>0. {
        let d2=metres*metres+radius*radius;
        let edge=metres*inverseSqrt(d2);
        let uv=pair(r);
        let z=1.-(1.-edge)*uv.x;
        let d=around(axis,z,uv.y);
        return Beam(d,l.flux.xyz*(l.flux.w*gain/max(d2*(.5+.5*edge),1e-30)),dist/max(z,1e-12));
    }
    return Beam(axis,l.flux.xyz*(l.flux.w*gain/max(1e-30,metres*metres)),dist);
}
// Clip to the front half of a cone, then to the spotlight and range.
// The intersection with the positive nappe is a single convex interval.
fn clipped(l:Light,ray:Ray,near:f32,far:f32)->vec2f{
    if l.axis.w==0. {return vec2f(near,far);}
    let o=ray.o-l.axis.xyz;
    let d=ray.d;
    var lo=near;
    var hi=far;
    if l.falloff.y>0. {
        let r=l.falloff.y/view.scale.x+.5*length(l.area_x.xyz+l.area_y.xyz);
        let mid=-dot(o,d);
        let side=o+mid*d;
        let radius=r*r-dot(side,side);
        if radius<=0. {return vec2f(0.);}
        let half_width=sqrt(radius);
        lo=max(lo,mid-half_width);
        hi=min(hi,mid+half_width);
    }
    if l.gobo.x==0. {return vec2f(lo,hi);}
    let a=dot(o,l.cone.xyz);
    let b=dot(d,l.cone.xyz);
    if b>0. {lo=max(lo,-a/b);}
    else if b<0. {hi=min(hi,-a/b);}
    else if a<=0. {return vec2f(0.);}
    if hi<=lo {return vec2f(0.);}
    let k=l.cone.w*l.cone.w;
    let qa=b*b-k*dot(d,d);
    let qb=a*b-k*dot(o,d);
    let qc=a*a-k*dot(o,o);
    var root_a=hi;
    var root_b=hi;
    if qa==0. {
        if qb!=0. {root_a=clamp(-qc/(2.*qb),lo,hi);}
    }else{
        let disc=qb*qb-qa*qc;
        if disc>=0. {
            let q=-qb-select(-1.,1.,qb>=0.)*sqrt(disc);
            if q!=0. {
                root_a=clamp(q/qa,lo,hi);
                root_b=clamp(qc/q,lo,hi);
            }else{root_a=clamp(-qb/qa,lo,hi);}
        }
    }
    let cut_a=min(root_a,root_b);
    let cut_b=max(root_a,root_b);
    let ts=vec3f(lo+cut_a,cut_a+cut_b,cut_b+hi)*.5;
    let value=(ts*qa+2.*qb)*ts+qc;
    if lo<cut_a && value.x>0. {return vec2f(lo,cut_a);}
    if cut_a<cut_b && value.y>0. {return vec2f(cut_a,cut_b);}
    if cut_b<hi && value.z>0. {return vec2f(cut_b,hi);}
    return vec2f(0.);
}
fn atmosphere(ray:Ray,depth:f32,rgb:vec3f,r:ptr<function,Rng>)->vec3f{
    let density=view.fog.w;
    let scale=view.scale.x;
    let metres=min(depth*scale,view.air.y);
    if density==0. || metres<=view.air.x {return rgb;}
    let through=exp(-density*(metres-view.air.x));
    var total=mix(view.fog.xyz,rgb,through);
    let g=view.air.z;
    for(var i=0u;i<view.options.z;i++){
        let lamp=view.lights[i];
        if lamp.falloff.w==0. || lamp.flux.w==0. {continue;}
        let span=clipped(lamp,ray,view.air.x/scale,metres/scale);
        if span.y<=span.x {continue;}
        let delta=(span.y-span.x)/view.air.w;
        let jitter=random(r);
        for(var j=0u;j<u32(view.air.w);j++){
            let t=span.x+delta*(f32(j)+jitter);
            let p=ray.o+ray.d*t;
            let light=illuminate(lamp,p,r);
            if light.far==0. {continue;}
            let shadow=visibility(Ray(p,light.d),light.far);
            if all(shadow==ZERO){continue;}
            let dist=light.far*scale;
            let path=t*scale-view.air.x+select(dist,0.,light.far==FAR);
            let cap=min(1.,dist*20.);
            let d=1.+g*g-2.*g*clamp(dot(ray.d,light.d),-1.,1.);
            let phase=(1.-g*g)/(4.*PI*d*sqrt(d));
            let w=lamp.falloff.w*phase*density*delta*scale*exp(-density*path)*cap*cap;
            total+=light.rgb*shadow*w;
        }
    }
    return total;
}
