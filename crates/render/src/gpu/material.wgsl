// The same metre-space scalar fields and derivatives as detail.rs. The
// first component is the field value. The next three carry its gradient.
fn noise_corner(bits:vec3u,seed:u32)->f32{
    let key=bits*vec3u(0x9e3779b1u,0x85ebca77u,0xc2b2ae3du);
    return f32(hash32(key.x^key.y^key.z^seed))*(2./4294967295.)-1.;
}
fn lattice(p:vec3f,seed:u32)->vec4f{
    let q=floor(p);
    let cell=bitcast<vec3u>(vec3i(q));
    let t=p-q;
    let u=t*t*t*(t*(t*6.-15.)+10.);
    let du=t*t*(t-1.)*(t-1.)*30.;
    let a=noise_corner(cell,seed);
    let b=noise_corner(cell+vec3u(1,0,0),seed)-a;
    let c=noise_corner(cell+vec3u(0,1,0),seed)-a;
    let d=noise_corner(cell+vec3u(0,0,1),seed)-a;
    let e=noise_corner(cell+vec3u(1,1,0),seed)-a-b-c;
    let f=noise_corner(cell+vec3u(1,0,1),seed)-a-b-d;
    let g=noise_corner(cell+vec3u(0,1,1),seed)-a-c-d;
    let h=noise_corner(cell+vec3u(1),seed)-a-b-c-d-e-f-g;
    let i=u.x;
    let j=u.y;
    let k=u.z;
    let value=a+b*i+c*j+d*k+e*i*j+f*i*k+g*j*k+h*i*j*k;
    return vec4f(value,du*vec3f(b+e*j+f*k+h*j*k,c+e*i+g*k+h*i*k,d+f*i+g*j+h*i*j));
}
fn field(p:vec3f,scale:vec3f,seed:u32,octave:u32)->vec4f{
    return lattice(p*scale,seed+octave*991u)*vec4f(1.,scale);
}
fn wave(v:vec4f)->vec4f{return vec4f(sin(v.x),v.yzw*cos(v.x));}
fn ridge(v:vec4f,k:f32)->vec4f{
    let r=1./(1.+k*v.x*v.x);
    return vec4f(r,v.yzw*(-2.*k*v.x*r*r));
}
struct Pattern { grad:vec3f, value:f32, tint:f32 }
fn pattern(p:vec3f,seed:u32,kind:u32,phase:vec3f)->Pattern{
    let x=vec4f(p.x,1.,0.,0.);
    let y=vec4f(p.y,0.,1.,0.);
    let z=vec4f(p.z,0.,0.,1.);
    switch kind{
        case 1u:{
            let body=field(p,ONE,seed,0u);
            let grain=field(p,vec3f(3.21),seed,1u);
            let sand=field(p,vec3f(10.41),seed,2u);
            let fine=field(p,vec3f(32.75),seed,3u);
            let grit=field(p,vec3f(101.),seed,4u);
            let vein=ridge(body+grain*.36+sand*.09,340.);
            let h=body*.38+grain*.22+sand*.089+fine*.026+grit*.006-vein*.066;
            let v=body.x*.54+grain.x*.52+sand.x*.83+fine.x*.5+grit.x*.36-vein.x*.63;
            return Pattern(h.yzw,v,saturate(.32-body.x*.72+grain.x*.4));
        }
        case 2u:{
            let stretch=vec3f(1.,1.,.197);
            let fibres=field(p,stretch,seed,0u)+field(p,stretch*2.6,seed,1u)*.46+field(p,stretch*6.11,seed,2u)*.12;
            let cuts=ridge(fibres+field(p,stretch*12.,seed,3u)*.035,83.);
            let dust=field(p,vec3f(11.),seed,4u);
            let h=fibres*.55-cuts*.215+dust*.047+field(p,stretch*21.,seed,5u)*.027;
            return Pattern(h.yzw,.22+fibres.x*.38+dust.x*.6-cuts.x*1.32,saturate(cuts.x+.38*dust.x));
        }
        case 3u:{
            let metal=field(p,ONE,seed,0u)+field(p,vec3f(3.),seed,1u)*.54+field(p,vec3f(9.),seed,2u)*.34;
            let speck=field(p,vec3f(28.),seed,3u);
            let edge=ridge(metal+speck*.14,116.);
            let area=saturate(.44+metal.x*1.46+speck.x*.36);
            let h=metal*.136+edge*.045+speck*.039;
            return Pattern(h.yzw,metal.x*.64+speck.x*.88-edge.x*.56,area*area*(3.-2.*area));
        }
        case 4u:{
            let drift=field(p,vec3f(.52),seed,0u);
            let eddy=field(p,vec3f(1.63),seed,1u);
            let a=wave(x*5.7+y*2.15+z*.87+drift*4.1);
            let b=wave(y*11.77-x*2.6+z*3.1+eddy*2.7);
            let c=wave(x*17.42-y*8.17+z*1.83+eddy*4.2);
            let h=a*.153+b*.086+c*.04+field(p,vec3f(6.2),seed,3u)*.071;
            return Pattern(h.yzw,.42*a.x+.25*b.x+.33*eddy.x,saturate(.5+.53*drift.x));
        }
        case 6u:{
            let drift=field(p,vec3f(.61),seed,0u);
            let eddy=field(p,vec3f(2.56,1.07,1.84),seed,1u);
            let fine=field(p,vec3f(7.7,3.6,4.78),seed,2u);
            let a=wave(x*1.72+y*5.37+drift*2.83+eddy*.46-vec4f(phase.x,ZERO));
            let b=wave(x*(-6.02)+y*11.26+drift*5.37+eddy*1.86-vec4f(phase.y,ZERO));
            let c=wave(x*18.76+y*15.74+eddy*4.3+fine*.72+vec4f(phase.z,ZERO));
            let h=a*.147+b*.059+c*.021+fine*.033;
            return Pattern(h.yzw,.42*a.x+.31*b.x+.16*c.x+.31*fine.x,saturate(.5+drift.x*.74+eddy.x*.2));
        }
        case 7u:{
            let along=vec3f(1.,1.,.153);
            let twist=field(p,vec3f(.71,.91,.48)*.62,seed,0u);
            let trunk=field(p,along*1.12,seed,1u)+twist*.63;
            let grain=field(p,along*3.43,seed,2u)+field(p,along*8.13,seed,3u)*.4;
            let veins=ridge(trunk+grain*.23+field(p,along*17.2,seed,4u)*.043,94.);
            let fibres=wave(x*13.4+y*7.9+twist*8.6+grain*1.47+z*.53);
            let dust=field(p,vec3f(23.8),seed,5u);
            let h=trunk*.56+grain*.108+fibres*.023-veins*.216+dust*.014;
            return Pattern(h.yzw,.23+grain.x*.35+fibres.x*.21+.39*dust.x-veins.x*1.31,
                saturate(.32+veins.x*.83-trunk.x*.49));
        }
        case 8u:{
            let bed=field(p,vec3f(.87),seed,0u);
            let lobes=field(p,vec3f(3.38),seed,1u);
            let fluff=field(p,vec3f(1.,1.,.48)*9.63,seed,2u);
            let tips=field(p,vec3f(24.61),seed,3u);
            let pad=ridge(lobes+bed*.46+fluff*.18,12.);
            let h=bed*.43+lobes*.19+fluff*.087+tips*.032+pad*.109;
            return Pattern(h.yzw,.51*bed.x+.47*lobes.x+fluff.x*.78+tips.x*.61-.35*pad.x,
                saturate(.5+fluff.x*.64+lobes.x*.43));
        }
        case 9u:{
            let dye=field(p,vec3f(.72),seed,0u);
            let speck=field(p,vec3f(12.32),seed,1u);
            let vein=wave(x*3.13+dye*1.4+z*.9);
            let ribs=ridge(wave(y*15.57+vein*5.64+dye*1.25),18.);
            let mid=ridge(vein,94.);
            let h=mid*.047+ribs*.012+speck*.012+dye*.18;
            return Pattern(h.yzw,.46*dye.x+.59*mid.x+.39*ribs.x+.28*speck.x,
                saturate(.18+.5*dye.x+ribs.x*.39+mid.x*.68));
        }
        default:{
            let dye=field(p,vec3f(.34),seed,0u);
            let a=wave(x*16.+y*4.+z*7.+dye);
            let b=wave(y*16.-z*6.+x*3.);
            let h=a*.044+b*.044+field(p,vec3f(7.),seed,1u)*.049;
            return Pattern(h.yzw,.41*a.x+.36*b.x+dye.x*.7,saturate(.5+dye.x));
        }
    }
}

fn froth_strength(m:Finish,height:f32)->f32{
    if m.foam_color.w==0. {return m.flow.w;}
    return mix(m.flow.w,1.,saturate((height-m.phase.w)/m.foam_color.w));
}
fn froth_cover(pattern:f32,strength:f32)->f32{
    let t=saturate(pattern+(strength-.64)*3.2);
    return t*t*(3.-2.*t)*min(1.,strength*5.);
}
fn whitewater(m:Finish,p:vec3f,height:f32)->f32{
    if (m.flow.w==0. && m.foam_color.w==0.) || peak(abs(p))>1.e7 {return 0.;}
    return froth_cover(froth_pattern(m,p),froth_strength(m,height));
}
fn froth_pattern(m:Finish,p:vec3f)->f32{
    let seed=bitcast<u32>(m.detail.w);
    let a=lattice(p*vec3f(1.37,.87,1.08),seed^0xb3d1u).x;
    let b=lattice(p*vec3f(4.97,3.37,3.43),seed^0x946du).x;
    let c=lattice(p*14.75,seed^0x36cbu).x;
    let line=b+.32*a+.17*c;
    let filaments=1./(1.+70.*line*line);
    return a*.94+b*.32+c*.42+filaments*.96;
}
fn stretch_flow(m:Finish,v:vec3f)->vec3f{
    return v*(1.+1.66*m.current.w)-m.current.xyz*(dot(m.current.xyz,v)*2.44*m.current.w);
}
fn coords(m:Finish,point:vec3f)->vec3f{
    let z=m.axis.xyz;
    let x=axis_x(z);
    let q=stretch_flow(m,point-m.flow.xyz);
    return vec3f(dot(q,x),dot(q,cross(z,x)),dot(q,z))*m.axis.w;
}
struct Layer { base:vec3f, n:vec3f, rough:f32, foam:f32, bare:f32 }
// Where a sample lies on its own model, see Site in detail/age.rs.
struct Site { local:vec3f, apart:vec3f, rot:vec2f, mark:vec4f }
fn unrotate_z(x:vec3f,r:vec2f)->vec3f{
    return vec3f(x.x*r.x+x.y*r.y,x.y*r.x-x.x*r.y,x.z);
}
fn detail(finish:Finish,point:vec3f,n:vec3f,ng:vec3f,v:vec3f,base:vec3f,site:Site)->Layer{
    if finish.tint.w==200. {return soils(bitcast<u32>(finish.tint.x),point,n,ng,v);}
    var m=finish;
    if m.tint.w>=100. {
        m.tint.w-=100.;
        let side=clamp(i32(site.mark.w*3.),0,2);
        m.axis=vec4f(vec3f(f32(side==0),f32(side==1),f32(side==2)),m.axis.w);
    }
    return detail_on(m,point,n,ng,v,base,site);
}
fn detail_on(m:Finish,point:vec3f,n:vec3f,ng:vec3f,v:vec3f,base:vec3f,site:Site)->Layer{
    if m.tint.w==0. {return Layer(base,n,m.base.w,0.,1.);}
    let z=m.axis.xyz;
    let x=axis_x(z);
    let y=cross(z,x);
    let kind=i32(m.tint.w);
    let worked=kind>=10;
    let pieces=kind==10 || kind==14 || kind==16 || kind==17 || kind==19;
    let p=coords(m,select(point,select(site.local,site.apart,pieces),worked));
    if peak(abs(p))>1.e7{return Layer(base,n,m.base.w,0.,1.);}
    let nl=unrotate_z(n,site.rot);
    var f=Pattern(ZERO,0.,0.);
    var gloss=0.;
    var fill=0.;
    if worked {
        let c=craft(kind,p,vec3f(dot(nl,x),dot(nl,y),dot(nl,z)),bitcast<u32>(m.detail.w),site.mark.w,0.);
        f=Pattern(c.slope,c.value,c.tint);
        gloss=c.gloss;
        fill=c.fill;
    } else {
        f=pattern(p,bitcast<u32>(m.detail.w),u32(kind),m.phase.xyz);
    }
    var g=stretch_flow(m,x*f.grad.x+y*f.grad.y+z*f.grad.z);
    if worked {g=rotate_z(g,site.rot);}
    var slope=(g-n*dot(n,g))*m.detail.x;
    let k=clamp(f.value,-1.,1.);
    let other=select(m.tint.xyz,-m.tint.xyz*base,worked && m.tint.x<0.);
    let base_tint=select(base,mix(base,other,f.tint*m.detail.y),worked || m.tint.x>=0.);
    var color=base_tint*(1.+k*m.detail.y);
    var rough=saturate(m.base.w-m.detail.z*k+gloss);
    let params=m.deposit;
    if params.x>0. && peak(abs(point))*m.pigment.w<=1e7 {
        let pos=point*m.pigment.w;
        let seed=bitcast<u32>(m.detail.w);
        let a=lattice(pos,seed^0x74efu);
        let b=lattice(pos*3.71,seed^0xb2abu);
        let c=lattice(pos*13.9,seed^0x51d5u);
        let d=lattice(pos*46.3,seed^0x92ccu);
        let noise=a.x+.52*b.x+.31*c.x+.24*d.x;
        let bias=params.z*n.z-abs(params.z)*.5;
        let edge=.5+(params.x-.5)*6.+noise*1.76+bias*1.89;
        let t=select(saturate(edge),1.,params.x==1.);
        let weight=t*t*(3.-2.*t);
        let pigment=m.pigment.xyz*max(0.,1.+.26*b.x+.38*c.x+.54*d.x);
        let ridge=(b.yzw*.19+c.yzw*.48+d.yzw*.86)*params.w;
        color=mix(color,pigment,weight);
        rough=mix(rough,params.y,weight);
        slope+=(ridge-n*dot(n,ridge))*weight;
    }
    if m.sheen.w>0. {
        let seed=bitcast<u32>(m.detail.w);
        let grain_axis=select(ONE,vec3f(1.33,1.33,.42),m.tint.w==7. || m.tint.w==2.);
        let a=field(p,grain_axis*5.83,seed^0x732fu,0u);
        let b=field(p,grain_axis*16.79,seed^0xa345u,0u);
        let c=field(p,grain_axis*46.43,seed^0x3e03u,0u);
        let cuts=ridge(a+b*.52+c*.24,97.);
        let h=a*.083+b*.044+c*.017-cuts*.013;
        let shade=clamp(.12+.49*a.x+.59*b.x+.57*c.x-.64*cuts.x,-.95,1.);
        var dir=stretch_flow(m,x*h.y+y*h.z+z*h.w);
        if worked {dir=rotate_z(dir,site.rot);}
        slope+=(dir-n*dot(n,dir))*(m.sheen.w*m.detail.x);
        color*=1.+shade*m.sheen.w;
        rough=saturate(rough-.15*shade*m.sheen.w);
    }
    if m.weather.y>0. && peak(abs(point))<=1.e6 {
        let seed=bitcast<u32>(m.detail.w);
        let patch_noise=lattice(point*1.72,seed^0x5ca7u).x;
        let grain=lattice(point*8.7,seed^0xa56fu).x;
        let nz=min(1.,abs(n.z));
        let wear=m.weather.w*(4.*nz*(1.-nz))*saturate(.62+.65*patch_noise+.28*grain);
        let t=saturate(1.+(m.weather.x-point.z)/m.weather.y+.29*patch_noise+.16*grain);
        let wet=m.weather.z*t*t*(3.-2.*t);
        color=mix(color,base*1.18+vec3f(.026),wear)*(1.-.49*wet);
        rough=rough*(1.-.26*wear)*(1.-wet)+.16*wet;
        slope*=(1.-.55*wear)*(1.-.28*wet);
    }
    var bare=1.;
    if m.more.w>0. {
        let s=ageing(Aged(color,unrotate_z(slope,site.rot),base,rough,1.,m.emission.w),site.apart,site.local.z,nl,
            site.mark,m.age,m.more.xy,fill,bitcast<u32>(m.detail.w),0.);
        slope=rotate_z(s.slope,site.rot);
        slope-=n*dot(n,slope);
        color=s.color;
        rough=saturate(s.rough);
        bare=s.bare;
    }
    let foam=whitewater(m,p,point.z);
    if foam>0. {
        color=mix(color,m.foam_color.xyz,foam);
        rough+=(.79-rough)*foam;
        slope*=1.-.42*foam;
    }
    let b=unit(n-slope*inverseSqrt(1.+dot(slope,slope)*.32));
    let bn=select(b,n,dot(b,ng)<.02 || dot(b,v)<=1e-8);
    let share=mirrored(bn,v,rough);
    return Layer(saturate(saturate(color)/(1.-m.emission.w*bare*share)),bn,rough,foam,bare*(1.-share));
}
fn texel(start:u32,n:u32,x:u32,y:u32,raw:bool)->vec3f{
    let t=texels[start+(x&(n-1u))+(y&(n-1u))*n];
    if raw {return vec3f(vec3u(t,t>>8u,t>>16u)&vec3u(255u))*(2./255.)-1.;}
    return vec3f(sequence[t&255u],sequence[(t>>8u)&255u],sequence[(t>>16u)&255u]);
}
fn sample_tile(m:Finish,f:Face,idx:u32,b:vec3f,raw:bool)->vec3f{
    let n=abs(m.info.z);
    let start=select(bitcast<u32>(m.info.y),bitcast<u32>(m.coat.z),raw);
    let j=idx*3u;
    var uv=vec2f(dot(b,vec3f(positions[j].w,positions[j+1u].w,positions[j+2u].w)),dot(b,vec3f(f.a.w,f.b.w,f.c.w)));
    if m.info.z<0. { uv=clamp(uv,vec2f(.5/n),vec2f(1.-.5/n)); }
    let at=fract(uv)*n-.5;
    let ij=vec2u(vec2i(floor(at)));
    let t=fract(at);
    let s=u32(n);
    let a=mix(texel(start,s,ij.x,ij.y,raw),texel(start,s,ij.x+1u,ij.y,raw),t.x);
    let c=mix(texel(start,s,ij.x,ij.y+1u,raw),texel(start,s,ij.x+1u,ij.y+1u,raw),t.x);
    return mix(a,c,t.y);
}
fn base_color(m:Finish,f:Face,idx:u32,b:vec3f)->vec3f{
    if m.info.z==0. {return m.base.xyz;}
    return sample_tile(m,f,idx,b,false);
}
fn mark_at(i:u32)->vec4f{
    return bitcast<vec4f>(vec4u(texels[i],texels[i+1u],texels[i+2u],texels[i+3u]));
}
fn tangent_at(i:u32)->vec3f{
    return bitcast<vec3f>(vec3u(texels[i],texels[i+1u],texels[i+2u]));
}
