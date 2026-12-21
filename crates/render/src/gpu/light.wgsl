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
        let st=vec3f(dot(d,x),dot(d,y),.17)*(l.gobo.y/z);
        let uv=vec3f(dot(l.projection.xy,st.xy),dot(l.projection.zw,st.xy),st.z);
        let seed=bitcast<u32>(l.gobo.w);
        let f=lattice(uv*5.,seed).x+.48*lattice(uv*13.,seed^0x7261u).x+.27*lattice(uv*28.,seed^0xfabcu).x;
        let k=saturate(l.clipping.x+f*l.clipping.y);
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
fn mist_average(a:f32,b:f32)->f32{
    let lo=min(a,b)-view.mist.x;
    let hi=max(a,b)-view.mist.x;
    if hi<=0. || view.mist.y==0. {return 1.;}
    var flat=0.;
    if lo<0. {flat=-lo/(hi-lo);}
    let bottom=max(0.,lo);
    let x=(hi-bottom)*view.mist.y;
    var ratio=1.-x*(.5-x/6.);
    if x>=.001 {ratio=(1.-exp(-x))/x;}
    return flat+(1.-flat)*exp(-bottom*view.mist.y)*ratio;
}
fn mist_local(point:vec3f)->f32{
    let profile=exp(-view.mist.y*max(0.,point.z-view.mist.x));
    let p=(point-view.drift.xyz)*view.mist.w;
    if view.wisps.x==0. || peak(abs(p))>1.e7 {return profile;}
    let seed=bitcast<u32>(view.wisps.y);
    let a=lattice(p,seed).x;
    let b=lattice(p*2.7+vec3f(a*.57),seed^0xbce7u).x;
    let c=lattice(p*7.9,seed^0x7351u).x;
    let u=saturate(.53+.69*a+.33*b+.18*c);
    return profile*(1.-view.wisps.x*(1.-u*u*(3.-2.*u)));
}
fn atmosphere(ray:Ray,depth:f32,rgb:vec3f,r:ptr<function,Rng>)->vec3f{
    let density=view.fog.w;
    let scale=view.scale.x;
    let metres=min(depth*scale,view.air.y);
    if density==0. || metres<=view.air.x {return rgb;}
    let origin_z=ray.o.z*scale+view.center.z;
    let start_z=origin_z+ray.d.z*view.air.x;
    var fog=1.;
    if view.transport.w>0. {fog=mist_average(start_z,origin_z+ray.d.z*metres);}
    let through=exp(-density*(metres-view.air.x)*fog);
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
            let shadow=visibility(Ray(p,light.d),light.far,0.);
            if all(shadow==ZERO){continue;}
            let dist=light.far*scale;
            let lamp_dist=select(dist,0.,light.far==FAR);
            let cam_dist=t*scale-view.air.x;
            var path=cam_dist+lamp_dist;
            var local=1.;
            if view.transport.w>0. {
                let world=p*scale+view.center.xyz;
                path=cam_dist*mist_average(start_z,world.z)+lamp_dist*mist_average(world.z,world.z+lamp_dist*light.d.z);
                local=mist_local(world);
            }
            let cap=min(1.,dist*20.);
            let d=1.+g*g-2.*g*clamp(dot(ray.d,light.d),-1.,1.);
            let hg=(1.-g*g)/(4.*PI*d*sqrt(d));
            let phase=hg+view.mist.z*(.25/PI-hg);
            let w=lamp.falloff.w*phase*density*delta*scale*exp(-density*path)*cap*cap*local;
            total+=light.rgb*shadow*w;
        }
    }
    return total;
}
