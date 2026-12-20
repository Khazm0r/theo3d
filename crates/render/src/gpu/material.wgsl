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
fn pattern(p:vec3f,seed:u32,kind:u32)->Pattern{
    let x=vec4f(p.x,1.,0.,0.);
    let y=vec4f(p.y,0.,1.,0.);
    let z=vec4f(p.z,0.,0.,1.);
    switch kind{
        case 1u:{
            let body=field(p,ONE,seed,0u);
            let grain=field(p,vec3f(3.21),seed,1u);
            let sand=field(p,vec3f(10.41),seed,2u);
            let fine=field(p,vec3f(32.75),seed,3u);
            let vein=ridge(body+grain*.36+sand*.09,340.);
            let h=body*.38+grain*.22+sand*.089+fine*.026-vein*.066;
            let v=body.x*.54+grain.x*.52+sand.x*.83+fine.x*.5-vein.x*.63;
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
        default:{
            let dye=field(p,vec3f(.34),seed,0u);
            let a=wave(x*16.+y*4.+z*7.+dye);
            let b=wave(y*16.-z*6.+x*3.);
            let h=a*.044+b*.044+field(p,vec3f(7.),seed,1u)*.049;
            return Pattern(h.yzw,.41*a.x+.36*b.x+dye.x*.7,saturate(.5+dye.x));
        }
    }
}

struct Layer { base:vec3f, n:vec3f, rough:f32 }
fn detail(m:Finish,point:vec3f,n:vec3f,ng:vec3f,v:vec3f,base:vec3f)->Layer{
    if m.tint.w==0. {return Layer(base,n,m.base.w);}
    let z=m.axis.xyz;
    let x=axis_x(z);
    let y=cross(z,x);
    let p=vec3f(dot(point,x),dot(point,y),dot(point,z))*m.axis.w;
    if peak(abs(p))>1.e7{return Layer(base,n,m.base.w);}
    let f=pattern(p,bitcast<u32>(m.detail.w),u32(m.tint.w));
    let g=x*f.grad.x+y*f.grad.y+z*f.grad.z;
    var slope=(g-n*dot(n,g))*m.detail.x;
    let k=clamp(f.value,-1.,1.);
    let base_tint=select(base,mix(base,m.tint.xyz,f.tint*m.detail.y),m.tint.x>=0.);
    var color=base_tint*(1.+k*m.detail.y);
    var rough=saturate(m.base.w-m.detail.z*k);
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
    let b=unit(n-slope*inverseSqrt(1.+dot(slope,slope)*.32));
    let bn=select(b,n,dot(b,ng)<.02 || dot(b,v)<=1e-8);
    return Layer(saturate(color),bn,rough);
}
fn texel(start:u32,n:u32,x:u32,y:u32)->vec3f{
    let t=texels[start+(x&(n-1u))+(y&(n-1u))*n];
    return vec3f(sequence[t&255u],sequence[(t>>8u)&255u],sequence[(t>>16u)&255u]);
}
fn base_color(m:Finish,f:Face,idx:u32,b:vec3f)->vec3f{
    if m.info.z==0. {return m.base.xyz;}
    let n=abs(m.info.z);
    let start=bitcast<u32>(m.info.y);
    let j=idx*3u;
    var uv=vec2f(dot(b,vec3f(positions[j].w,positions[j+1u].w,positions[j+2u].w)),dot(b,vec3f(f.a.w,f.b.w,f.c.w)));
    if m.info.z<0. { uv=clamp(uv,vec2f(.5/n),vec2f(1.-.5/n)); }
    let at=fract(uv)*n-.5;
    let ij=vec2u(vec2i(floor(at)));
    let t=fract(at);
    let s=u32(n);
    let a=mix(texel(start,s,ij.x,ij.y),texel(start,s,ij.x+1u,ij.y),t.x);
    let c=mix(texel(start,s,ij.x,ij.y+1u),texel(start,s,ij.x+1u,ij.y+1u),t.x);
    return mix(a,c,t.y);
}
