// Grounds of several soils, the same steps as ground.rs. The numbers of a
// ground, its tiles and its weights lie in the texture buffer, see soils.rs.
struct Earth { color:vec3f, tilt:vec2f, rough:f32, tone:f32 }
fn soil_f(i:u32)->f32{return bitcast<f32>(texels[i]);}
fn soil_v(i:u32)->vec3f{return tangent_at(i);}
fn soil_tile(start:u32,u:f32,v:f32)->vec4f{
    let at=vec2f(u,v)*512.-.5;
    let c=floor(at);
    let t=at-c;
    let i=bitcast<vec2u>(vec2i(c))&vec2u(511u);
    let j=(i+1u)&vec2u(511u);
    let a=mix(unpack4x8unorm(texels[start+i.y*512u+i.x]),unpack4x8unorm(texels[start+i.y*512u+j.x]),t.x);
    let b=mix(unpack4x8unorm(texels[start+j.y*512u+i.x]),unpack4x8unorm(texels[start+j.y*512u+j.x]),t.x);
    return mix(a,b,t.y);
}
fn soil_broad(g:u32,x:f32,y:f32)->vec4f{
    let tile=texels[g+11u];
    let a=soil_tile(tile,x/67.,y/67.);
    let b=soil_tile(tile,(x*.8+y*.6)/17.,(y*.8-x*.6)/17.);
    return vec4f(a.xy,b.zw);
}
struct Spot { at:vec4u, t:vec2f }
fn soil_spot(g:u32,p:vec3f)->Spot{
    let size=vec2u(texels[g+3u],texels[g+4u]);
    let q=(p.xy-vec2f(soil_f(g+5u),soil_f(g+6u)))/soil_f(g+7u)-.5;
    let at=clamp(q,vec2f(0.),vec2f(size-1u));
    let i=vec2u(at);
    let j=min(i+1u,size-1u);
    return Spot(vec4u(i.y*size.x+i.x,i.y*size.x+j.x,j.y*size.x+i.x,j.y*size.x+j.x),at-vec2f(i));
}
fn soil_height(g:u32,p:vec3f)->f32{
    let s=soil_spot(g,p);
    let h=texels[g+8u];
    return mix(mix(soil_f(h+s.at.x),soil_f(h+s.at.y),s.t.x),mix(soil_f(h+s.at.z),soil_f(h+s.at.w),s.t.x),s.t.y);
}
// Shares of the main soil, patches, steep places and two paths.
fn soil_shares(g:u32,p:vec3f,far:vec4f)->array<f32,5>{
    var w=vec4f(0.);
    if texels[g+1u]==1u {
        let s=soil_spot(g,p);
        let m=texels[g+2u];
        w=mix(mix(unpack4x8unorm(texels[m+s.at.x]),unpack4x8unorm(texels[m+s.at.y]),s.t.x),
            mix(unpack4x8unorm(texels[m+s.at.z]),unpack4x8unorm(texels[m+s.at.w]),s.t.x),s.t.y);
    } else {
        let field=.4*far.w+.36*far.z+.24*far.y;
        w.x=smoothstep(-.2,.2,field-(.86-.8*soil_f(g+10u)));
    }
    let path=(1.-w.z)*(1.-w.w);
    let rest=(1.-w.y)*path;
    return array<f32,5>((1.-w.x)*rest,w.x*rest,w.y*path,w.z*(1.-w.w),w.w);
}
fn soil_layer(g:u32,i:u32,x:f32,y:f32,far:vec4f)->Earth{
    let l=g+14u+i*25u;
    let u=x/soil_f(l+1u);
    let v=y/soil_f(l+1u);
    let a=soil_tile(texels[l],u,v);
    let b=soil_tile(texels[l],(u*.8+v*.6)*.83+.37,(v*.8-u*.6)*.83+.61);
    let k=select(smoothstep(.42,.58,far.z),0.,texels[l+6u]==1u);
    let m=mix(a.xy,b.xy,k);
    let p=2.*a.zw-1.;
    let q=2.*b.zw-1.;
    let tilt=mix(p,vec2f(q.x*.8-q.y*.6,q.y*.8+q.x*.6),k)*soil_f(l+2u);
    let wide=soil_f(l+5u)*smoothstep(.35,.7,far.y);
    let drift=soil_v(l+16u);
    let low=mix(soil_v(l+7u),drift*.45,wide);
    let high=mix(soil_v(l+10u),drift,wide);
    let color=mix(mix(low,high,m.x),soil_v(l+13u)*(.55+.75*m.x),m.y);
    return Earth(color,tilt,mix(soil_f(l+3u),soil_f(l+4u),m.y),m.x);
}
fn soil_blend(g:u32,x:f32,y:f32,p:vec3f)->Earth{
    let far=soil_broad(g,x,y);
    var w=soil_shares(g,p,far);
    let n=texels[g];
    var first=0u;
    for (var i=1u;i<n;i++) {if w[i]>w[first] {first=i;}}
    var second=select(0u,1u,first==0u);
    for (var i=0u;i<n;i++) {if i!=first && w[i]>w[second] {second=i;}}
    var a=soil_layer(g,first,x,y,far);
    let lead=w[second]-w[first];
    if lead>-.62 {
        let b=soil_layer(g,second,x,y,far);
        let t=smoothstep(-.3,.3,lead+.62*(b.tone-a.tone)*(1.+lead));
        a.color=mix(a.color,b.color,t);
        a.rough=mix(a.rough,b.rough,t);
        a.tilt=mix(a.tilt,b.tilt,t);
    }
    a.color*=.74+.52*far.x;
    return a;
}
fn soils(g:u32,p:vec3f,n:vec3f,ng:vec3f,v:vec3f)->Layer{
    var color=ZERO;
    var normal=n;
    var rough=.72;
    let tall=soil_f(g+9u);
    if tall>0. {
        // Blades take the colour of the ground below them.
        let far=soil_broad(g,p.x+soil_f(g+12u),p.y+soil_f(g+13u));
        var w=soil_shares(g,p,far);
        let up=clamp((p.z-soil_height(g,p))/tall,0.,1.2);
        for (var i=0u;i<2u;i++) {
            let l=g+14u+i*25u;
            let wide=soil_f(l+5u)*smoothstep(.35,.7,far.y);
            let blade=mix(soil_v(l+19u),soil_v(l+22u),.35+.5*far.w);
            color+=mix(blade,soil_v(l+16u),.8*wide)*w[i];
        }
        color*=(.74+.52*far.x)*(.84+.84*up)/max(w[0]+w[1],1e-6);
        normal=unit(n*.5+NORTH*.9);
    } else {
        let axis=abs(n);
        let q=p+vec3f(soil_f(g+12u),soil_f(g+13u),0.);
        var at=q.xy;
        var x=vec3f(1.,0.,0.);
        var y=vec3f(0.,1.,0.);
        if axis.z<.5 {
            y=NORTH;
            if axis.x>=axis.y {
                at=q.yz;
                x=vec3f(0.,1.,0.);
            } else {
                at=q.xz;
            }
        }
        let s=soil_blend(g,at.x,at.y,p);
        color=s.color;
        rough=s.rough;
        normal=normalize(n+x*s.tilt.x+y*s.tilt.y);
    }
    let hidden=dot(normal,ng)<.02 || dot(normal,v)<=1e-8;
    return Layer(saturate(color),select(normal,n,hidden),rough,0.,1.);
}
