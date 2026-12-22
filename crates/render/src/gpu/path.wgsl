// Smith-correlated GGX with a visible-normal sampler and a cosine
// diffuse mixture. All directions at the surface point outwards.
fn schlick(c:f32)->f32{
    let t=saturate(1.-c);
    return t*t*t*t*t;
}
fn transmit(c:f32)->f32{return .96*(1.-schlick(c));}
struct Brdf { f0:vec3f, diffuse:vec3f, nv:f32, alpha:f32, smith:f32, sheen:vec3f }
fn prepare(p:Point)->Brdf{
    var f0=mix(vec3f(.04),p.base,p.metal);
    if p.glass.w>0. {
        let v=(p.ior-1.)/(p.ior+1.);
        f0=vec3f(v*v);
    }
    let nv=clamp(dot(p.n,p.v),1e-8,1.);
    let kd=p.base*((1.-p.metal)*transmit(nv)*(1.-p.glass.w));
    let a=max(.0016,p.rough*p.rough);
    return Brdf(f0,kd,nv,a,sqrt(a*a+(1.-a*a)*nv*nv),p.sheen);
}
fn lobes(p:Point,b:Brdf,l:vec3f,nl:f32)->vec4f{
    let h=unit(p.v+l);
    let nh=saturate(dot(p.n,h));
    let a2=b.alpha*b.alpha;
    let d=(1.-nh*nh)+a2*nh*nh;
    let dist=a2/(PI*d*d);
    let smith=sqrt(a2+(1.-a2)*nl*nl);
    let vis=.5/(b.nv*smith+nl*b.smith);
    let spec=mix(b.f0,ONE,schlick(dot(p.v,h)))*(dist*vis);
    let diffuse=b.diffuse*(transmit(nl)/PI);
    var value=diffuse+spec;
    if any(b.sheen!=ZERO) {
        let charlie=(2./PI)*(1.-nh*nh);
        let v=.25/(nl+b.nv-nl*b.nv);
        value=value*(1.-peak(b.sheen))+b.sheen*(charlie*v);
    }
    return vec4f(value*nl,dist/(2.*(b.nv+b.smith)));
}
fn coat_share(p:Point,b:Brdf)->f32{
    return select(0.,p.coat.x*(.04+.96*schlick(b.nv)),dot(p.ng,p.v)>0.);
}
fn coat_brdf(p:Point,b:Brdf)->Brdf{
    let a=max(.0016,p.coat.y*p.coat.y);
    return Brdf(ONE,ZERO,b.nv,a,sqrt(a*a+(1.-a*a)*b.nv*b.nv),ZERO);
}
struct DirectLight { surface:vec3f, source:vec3f }
// One lamp with its shadow. `source` is the light that enters a cloudy solid.
fn lamp_light(i:u32,p:Point,b:Brdf,coat:Brdf,coating:f32,r:ptr<function,Rng>)->DirectLight{
    let lamp=illuminate(view.lights[i],p.p,r);
    let nl=min(1.,dot(p.n,lamp.d));
    if lamp.far==0. {return DirectLight();}
    var source=ZERO;
    var value=ZERO;
    var replace=0.;
    if view.focus_area_x.w>0. && i==u32(view.focus_area_y.w) && p.glass.w==0. {
        let beam=gather(p,view.lights[i].axis.xyz);
        replace=beam.replace;
        let cosine=min(1.,dot(p.n,beam.light));
        if cosine>0. && dot(p.ng,beam.light)>0. {
            var curve=lobes(p,b,beam.light,cosine).xyz;
            if coating>0. {curve=mix(curve,lobes(p,coat,beam.light,cosine).xyz,coating);}
            value=curve*lamp.rgb*beam.flux;
        }
    }
    if nl>0. && dot(p.ng,lamp.d)>0. {
        var reach=lamp.far;
        let open=view.lights[i].clipping.z;
        if open>0. {reach=max(reach-open/view.scale.x,1e-6);}
        let shadow=visibility(spawn(p,lamp.d),reach,replace);
        if any(shadow!=ZERO){
            if p.glass.w>0. && any(p.scatter_color!=ZERO) {
                source=lamp.rgb*shadow*(dot(p.ng,lamp.d)/PI);
            }
            var lobe=lobes(p,b,lamp.d,nl).xyz;
            if coating>0. {lobe=mix(lobe,lobes(p,coat,lamp.d,nl).xyz,coating);}
            value+=lobe*lamp.rgb*shadow;
        }
    }
    let limit=view.lens.z;
    if limit>0. && peak(value)>limit {value*=limit/peak(value);}
    return DirectLight(value,source);
}
// Expected light of a lamp without its shadow, as in lighting.rs. Zero only
// where no sample of the lamp can reach the front of the surface.
fn promise(l:Light,p:Point)->f32{
    let delta=l.axis.xyz-p.p;
    let dist=length(delta);
    if dist<1e-12 {return 0.;}
    let metres=dist*view.scale.x;
    let d2=metres*metres+l.falloff.x*l.falloff.x;
    var gain=1.;
    var facing=.5;
    if l.area_x.w==0. {
        if l.falloff.y>0. {
            let ratio=metres/l.falloff.y;
            if ratio>=1. {return 0.;}
            gain=1.-ratio*ratio*ratio*ratio;
        }
        let edge=-l.falloff.x*inverseSqrt(d2)-1e-4;
        let front=dot(p.n,delta)/dist;
        if front<=edge || dot(p.ng,delta)/dist<=edge {return 0.;}
        facing=.2+.8*max(0.,front);
        if l.gobo.x>0. {
            let z=-dot(delta,l.cone.xyz)/dist;
            if z<=l.cone.w {return 0.;}
            gain*=.05+.95*min(1.,(z-l.cone.w)*l.gobo.x);
        }
    }
    return l.flux.w*dot(l.flux.xyz,LUMA)*gain*facing/max(1e-6,d2);
}
fn direct(p:Point,b:Brdf,r:ptr<function,Rng>)->DirectLight{
    var source=ZERO;
    let coating=coat_share(p,b);
    let coat=coat_brdf(p,b);
    var radiance=p.emission*(1.-coating);
    if p.glass.w>0. && dot(p.ng,p.v)<=0. {return DirectLight(radiance,ZERO);}
    let count=view.options.z;
    if count<=PICKS {
        for(var i=0u;i<count;i++){
            let one=lamp_light(i,p,b,coat,coating,r);
            radiance+=one.surface;
            source+=one.source;
        }
        return DirectLight(radiance,source*p.scatter_color);
    }
    // Many lamps: suns always count, of the others at most PICKS cast a ray.
    var total=0.;
    var near=0u;
    for(var i=0u;i<count;i++){
        if view.lights[i].axis.w==0. {
            let one=lamp_light(i,p,b,coat,coating,r);
            radiance+=one.surface;
            source+=one.source;
            continue;
        }
        let w=promise(view.lights[i],p);
        total+=w;
        near+=u32(w>0.);
    }
    if near==0u {return DirectLight(radiance,source*p.scatter_color);}
    let every=near<=PICKS;
    var step=total/f32(PICKS);
    var next=step;
    if !every {next=step*random(r);}
    var sum=0.;
    for(var i=0u;i<count;i++){
        if view.lights[i].axis.w==0. {continue;}
        let w=promise(view.lights[i],p);
        if w<=0. {continue;}
        var share=1.;
        if !every {
            sum+=w;
            if next>=sum {continue;}
            let hits=floor((sum-next)/step)+1.;
            next+=hits*step;
            // Expected hits are w/step. A strong lamp needs a single ray.
            share=hits*step/w;
        }
        let one=lamp_light(i,p,b,coat,coating,r);
        radiance+=one.surface*share;
        source+=one.source*share;
    }
    return DirectLight(radiance,source*p.scatter_color);
}
fn panel(d:vec3f,n:vec3f,k:f32,blur:f32)->f32{
    let width=1.+k*blur*blur*.18;
    let w=width+(1.-clamp(dot(d,normalize(n)),-1.,1.))*k;
    return width/(w*w);
}
fn sky(d:vec3f,blur:f32)->vec3f{
    if view.transport.z>0. {
        let pole=select(view.nadir.xyz,view.zenith.xyz,d.z>=0.);
        return mix(view.horizon.xyz,pole,sqrt(saturate(abs(d.z))))*view.scale.y;
    }
    let up=saturate(d.z*.5+.5);
    let env=mix(vec3f(.13,.16,.22),vec3f(.76,.84,.96),up*up);
    let warm=panel(d,vec3f(-.88,.21,.43),14.,blur);
    let cold=panel(d,vec3f(.48,.81,.34),17.,blur);
    return (env+vec3f(3.2,2.85,2.5)*warm+vec3f(2.3,2.7,3.2)*cold)*view.scale.y;
}
fn preview(p:Point,b:Brdf,r:ptr<function,Rng>)->vec3f{
    if view.scale.y<=0. {return ZERO;}
    let v=p.n*(2.*b.nv)-p.v;
    let ambient=sky(p.n,1.)*b.diffuse*.88;
    let spec=sky(v,p.rough)*mix(b.f0,ONE,schlick(b.nv))*(1.-.5*p.rough*p.rough);
    var occlusion=0.;
    if view.scale.z>0. {
        let uv=pair(r);
        let ray=spawn(p,around(p.ng,sqrt(1.-uv.x),uv.y));
        let t=min(.16,min(floor_distance(ray),closest(ray,0.,.16).distance));
        let w=1.-t/.16;
        occlusion=view.scale.z*w*w;
    }
    var lit=ambient+spec;
    let c=coat_share(p,b);
    if c>0. {lit=mix(lit,sky(v,p.coat.y)*(1.-.5*p.coat.y*p.coat.y),c);}
    return lit*(1.-occlusion);
}
struct Scatter { dir:vec3f, weight:vec3f, crossing:bool }
fn stretch(d:vec3f,n:vec3f,alpha:f32)->vec3f{
    return unit(d*alpha+n*((1.-alpha)*dot(n,d)));
}
fn scatter(p:Point,b:Brdf,r:ptr<function,Rng>,coated:bool)->Scatter{
    let kd=max(peak(b.diffuse),.5*peak(b.sheen));
    let ks=peak(mix(b.f0,ONE,schlick(b.nv)));
    let prob=select(clamp(ks/(ks+kd),.09,.92),1.,kd<=0.);
    var choice=0.;
    if !coated {choice=random(r);}
    let uv=pair(r);
    var w=0.;
    var axis=ZERO;
    var limit=0.;
    if view.transport.x>0. && kd>0. && !coated {
        var best=0.;
        for(var i=0u;i<4u;i++){
            var gate=view.guide;
            var weight=view.transport.x;
            if i>0u {gate=view.apertures[i-1u];weight=view.indirect_extra[i-1u];}
            if weight<=0. {break;}
            let delta=gate.xyz-p.p;
            let dist=length(delta);
            if dist<=gate.w {continue;}
            let ratio=gate.w/dist;
            let candidate=delta/dist;
            let cosine=dot(candidate,p.n);
            if ratio<.02 || cosine<=-ratio {continue;}
            let edge=sqrt(max(0.,1.-ratio*ratio));
            let score=weight*(1.-edge)*(.06+max(0.,cosine));
            if score>best {axis=candidate;limit=edge;w=weight;best=score;}
        }
    }
    var l:vec3f;
    if choice<w{
        l=around(axis,1.-uv.x*(1.-limit),uv.y);
    }else if choice<w+(1.-w)*prob{
        let wo=stretch(p.v,p.n,b.alpha);
        let z=1.-uv.x*(1.+dot(wo,p.n));
        let micro=stretch(wo+around(p.n,z,uv.y),p.n,b.alpha);
        l=micro*(2.*dot(p.v,micro))-p.v;
    }else{
        l=around(p.n,sqrt(1.-uv.x),uv.y);
    }
    let nl=min(1.,dot(p.n,l));
    if nl<=0. || dot(p.ng,l)<=0. {return Scatter();}
    let lob=lobes(p,b,l,nl);
    var pdf=prob*lob.w+(1.-prob)*nl/PI;
    if w>0. {
        let aperture=select(0.,1./(2.*PI*(1.-limit)),dot(l,axis)>=limit);
        pdf=pdf*(1.-w)+w*aperture;
    }
    return Scatter(l,lob.xyz/pdf,false);
}
fn dielectric(p:Point,r:ptr<function,Rng>)->Scatter{
    let entering=dot(p.v,p.ng)>=0.;
    let normal=select(-p.ng,p.ng,entering);
    let front=select(normal,p.n,entering);
    let width=p.rough*p.rough*.43;
    let x=axis_x(front);
    let uv=pair(r)*2.-1.;
    var n=unit(front+width*(x*uv.x+cross(front,x)*uv.y));
    let eta=select(p.ior,1./p.ior,entering);
    var reflected=reflect(-p.v,n);
    var transmitted=refract(-p.v,n,eta);
    if dot(n,p.v)<=0. || dot(reflected,normal)<=0. ||
       (any(transmitted!=ZERO) && dot(transmitted,normal)>=0.){
        n=normal;
        reflected=reflect(-p.v,n);
        transmitted=refract(-p.v,n,eta);
    }
    let choice=random(r);
    let f=fresnel(saturate(dot(p.v,n)),eta);
    if choice>=f && any(transmitted!=ZERO){
        if entering && p.water {
            if choice>=f+(1.-f)*p.glass.w {
                let t=pair(r);
                let d=around(front,sqrt(1.-t.x),t.y);
                if dot(d,p.ng)<=0. {return Scatter();}
                return Scatter(d,p.base*(1.-fresnel(saturate(dot(d,front)),eta)),false);
            }
            return Scatter(unit(transmitted),p.base,true);
        }
        return Scatter(unit(transmitted),select(ONE,p.base*p.glass.w,entering),true);
    }
    return Scatter(unit(reflected),ONE,false);
}
fn trace_path(first:Point,initial:Brdf,r:ptr<function,Rng>,start:vec3f,entry:vec3f)->vec3f{
    var source=entry;
    var p=first;
    var b=initial;
    var radiance=start;
    var throughput=ONE;
    var medium=ZERO;
    var scatter_color=ZERO;
    for(var bounce=0u;bounce<view.options.y;bounce++){
        var event:Scatter;
        let c=coat_share(p,b);
        var coated=false;
        if c>0. {coated=random(r)<c;}
        if coated {
            event=scatter(p,coat_brdf(p,b),r,true);
        }else if p.glass.w>0. {
            event=dielectric(p,r);
            if event.crossing {
                medium=select(ZERO,p.glass.xyz,dot(event.dir,p.ng)<0.);
                scatter_color=source;
            }
        }else{
            event=scatter(p,b,r,false);
        }
        throughput*=event.weight;
        if all(throughput==ZERO){break;}
        let ray=spawn(p,event.dir);
        let hit=closest(ray,0.,FAR);
        let previous=p.p;
        if hit.distance==FAR{
            let d=floor_distance(ray);
            if d==FAR{
                radiance+=throughput*sky(event.dir,0.);
                break;
            }
            p=ground(ray,d);
        }else{
            p=surface(hit,ray);
        }
        var contribution=ZERO;
        if any(medium!=ZERO){
            let through=exp(-medium*(length(p.p-previous)*view.scale.x));
            contribution+=throughput*scatter_color*(ONE-through);
            throughput*=through;
        }
        b=prepare(p);
        let incoming=direct(p,b,r);
        source=incoming.source;
        contribution+=throughput*incoming.surface;
        if view.indirect_extra.w>0. && bounce+1u==view.options.y &&
           all(medium==ZERO) && p.glass.w==0. && coat_share(p,b)==0. {
            let last=scatter(p,b,r,false);
            if any(last.weight!=ZERO) {
                let exit_ray=spawn(p,last.dir);
                if floor_distance(exit_ray)==FAR && closest(exit_ray,0.,FAR).distance==FAR {
                    contribution+=throughput*last.weight*sky(last.dir,0.);
                }
            }
        }
        let limit=view.scale.w;
        let intensity=peak(contribution);
        if limit>0. && intensity>limit {contribution*=limit/intensity;}
        radiance+=contribution;
    }
    return radiance;
}
fn shade(first:Point,r:ptr<function,Rng>)->vec3f{
    let b=prepare(first);
    let illumination=direct(first,b,r);
    let primary=illumination.surface;
    if view.options.y==0u {return primary+preview(first,b,r);}
    let paths=u32(view.transport.y);
    var total=ZERO;
    var lane=*r;
    for(var i=0u;i<paths;i++){
        if i>0u {lane=Rng(hash32((*r).shift^(i*0x5bd1e995u)),(*r).base,0u);}
        total+=trace_path(first,b,&lane,select(ZERO,primary,paths==1u),illumination.source);
        if i==0u {*r=lane;}
    }
    if paths==1u {return total;}
    return primary+total/view.transport.y;
}
