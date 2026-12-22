// Primary samples accumulate in a fixed order even when the device
// splits the frame into multiple strips and sample batches.
fn add_sample(state:ptr<function,Pixel>,p:Point,rgb:vec3f){
    if (*state).albedo.w==0. {
        (*state).point=vec4f(p.p,bitcast<f32>(p.part));
        (*state).guide=vec4f(p.guide,(*state).guide.w);
    }else if bitcast<u32>((*state).point.w)!=p.part || dot((*state).guide.xyz,p.guide)<.975 {
        (*state).guide.w=2.;
    }
    let y=dot(rgb,LUMA);
    (*state).sum+=vec4f(rgb,min(y*y,1e30));
    (*state).albedo+=vec4f(p.base,1.);
}
fn sample_ray(ray:Ray,r:ptr<function,Rng>,pixel:ptr<function,Pixel>){
    let h=closest(ray,0.,FAR);
    let kind=view.options.x;
    if kind!=0u{
        if h.distance==FAR{return;}
        var value=ONE;
        switch kind {
            case 5u:{
                let obj=instances[h.inst].w;
                let id=select(materials[u32(faces[h.idx].ng.w)].info.w+1.,obj,obj>0.);
                value=vec3f(id);
            }
            case 3u:{
                let z=dot(view.eye.xyz-(ray.o+h.distance*ray.d),view.back.xyz)*view.scale.x;
                value=vec3f((view.center.w-z)/(view.center.w-view.back.w));
            }
            case 1u,4u:{
                let p=shore_foam(surface(h,ray),h);
                value=select(p.n,p.base,kind==1u);
            }
            default:{}
        }
        (*pixel).sum+=vec4f(value,0.);
        (*pixel).albedo.w+=1.;
        return;
    }
    var p:Point;
    var depth=h.distance;
    if depth<FAR{
        p=shore_foam(surface(h,ray),h);
    }else{
        depth=floor_distance(ray);
        if (view.options.w&2u)==0u { (*pixel).guide.w=2.; return; }
        if depth==FAR{
            if view.fog.w==0. { (*pixel).guide.w=2.; return; }
            depth=min(view.air.y/view.scale.x,1e15);
            p=ground(ray,depth);
            p.part=0xfffffffdu;
            p.guide=-ray.d;
            p.base=view.background.xyz;
            add_sample(pixel,p,atmosphere(ray,depth,p.base,r));
            return;
        }
        p=ground(ray,depth);
    }
    let lit=shade(p,r);
    add_sample(pixel,p,atmosphere(ray,depth,lit,r));
}
@compute @workgroup_size(8,8,1)
fn integrate(@builtin(global_invocation_id) id:vec3u) {
    if id.x >= view.size.x || id.y >= view.work.y { return; }
    let xy=id.xy+vec2u(0,view.work.x);
    let i=id.x+id.y*view.size.x;
    var pixel=Pixel();
    pixel.guide.w=1.;
    if view.work.z!=0u {pixel=film[i];}
    let shift=hash32((xy.y*view.size.x+xy.x)^hash32(view.size.w));
    for(var j=view.work.z;j<view.work.w;j++){
        var rng=Rng(shift,256u+j*34u,0u);
        let ray=camera_ray(xy,rng.base,&rng);
        sample_ray(ray,&rng,&pixel);
    }
    film[i]=pixel;
}
