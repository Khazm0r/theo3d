// Smith-correlated GGX with a visible-normal sampler and a cosine
// diffuse mixture. All directions at the surface point outwards.
fn schlick(c:f32)->f32{
    let t=saturate(1.-c);
    return t*t*t*t*t;
}
fn transmit(c:f32)->f32{return .96*(1.-schlick(c));}
struct Brdf { f0:vec3f, diffuse:vec3f, nv:f32, alpha:f32, smith:f32 }
fn prepare(p:Point)->Brdf{
    var f0=mix(vec3f(.04),p.base,p.metal);
    if p.glass.w>0. {
        let v=(p.ior-1.)/(p.ior+1.);
        f0=vec3f(v*v);
    }
    let nv=clamp(dot(p.n,p.v),1e-8,1.);
    let kd=p.base*((1.-p.metal)*transmit(nv)*(1.-p.glass.w));
    let a=max(.0016,p.rough*p.rough);
    return Brdf(f0,kd,nv,a,sqrt(a*a+(1.-a*a)*nv*nv));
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
    return vec4f((diffuse+spec)*nl,dist/(2.*(b.nv+b.smith)));
}
fn coat_share(p:Point,b:Brdf)->f32{
    return select(0.,p.coat.x*(.04+.96*schlick(b.nv)),dot(p.ng,p.v)>0.);
}
fn coat_brdf(p:Point,b:Brdf)->Brdf{
    let a=max(.0016,p.coat.y*p.coat.y);
    return Brdf(ONE,ZERO,b.nv,a,sqrt(a*a+(1.-a*a)*b.nv*b.nv));
}
fn direct(p:Point,b:Brdf,r:ptr<function,Rng>)->vec3f{
    let coating=coat_share(p,b);
    let coat=coat_brdf(p,b);
    var radiance=p.emission*(1.-coating);
    if p.glass.w>0. && dot(p.ng,p.v)<=0. {return radiance;}
    for(var i=0u;i<view.options.z;i++){
        let lamp=illuminate(view.lights[i],p.p,r);
        let nl=min(1.,dot(p.n,lamp.d));
        if lamp.far==0. || nl<=0. || dot(p.ng,lamp.d)<=0. {continue;}
        let shadow=visibility(spawn(p,lamp.d),lamp.far);
        if any(shadow!=ZERO){
            var lobe=lobes(p,b,lamp.d,nl).xyz;
            if coating>0. {lobe=mix(lobe,lobes(p,coat,lamp.d,nl).xyz,coating);}
            var value=lobe*lamp.rgb*shadow;
            let limit=view.lens.z;
            if limit>0. && peak(value)>limit {value*=limit/peak(value);}
            radiance+=value;
        }
    }
    return radiance;
}
fn panel(d:vec3f,n:vec3f,k:f32,blur:f32)->f32{
    let width=1.+k*blur*blur*.18;
    let w=width+(1.-clamp(dot(d,normalize(n)),-1.,1.))*k;
    return width/(w*w);
}
fn sky(d:vec3f,blur:f32)->vec3f{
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
    let kd=peak(b.diffuse);
    let ks=peak(mix(b.f0,ONE,schlick(b.nv)));
    let prob=select(clamp(ks/(ks+kd),.09,.92),1.,kd<=0.);
    var choice=0.;
    if !coated {choice=random(r);}
    let uv=pair(r);
    var l:vec3f;
    if choice<prob{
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
    return Scatter(l,lob.xyz/(prob*lob.w+(1.-prob)*nl/PI),false);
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
        return Scatter(unit(transmitted),select(ONE,p.base*p.glass.w,entering),true);
    }
    return Scatter(unit(reflected),ONE,false);
}
fn shade(first:Point,r:ptr<function,Rng>)->vec3f{
    var p=first;
    var b=prepare(p);
    var radiance=direct(p,b,r);
    if view.options.y==0u {return radiance+preview(p,b,r);}
    var throughput=ONE;
    var medium=ZERO;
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
        if any(medium!=ZERO){
            throughput*=exp(-medium*(length(p.p-previous)*view.scale.x));
        }
        b=prepare(p);
        var contribution=throughput*direct(p,b,r);
        let limit=view.scale.w;
        let intensity=peak(contribution);
        if limit>0. && intensity>limit {contribution*=limit/intensity;}
        radiance+=contribution;
    }
    return radiance;
}
