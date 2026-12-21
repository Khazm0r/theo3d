"use strict";
// Live preview of crates/geom/src/sculpt.rs. Vertices remain in metres and
// edits are stored as v1 strokes. The Rust kernel decides solid validity.
const add=(a,b)=>a.map((x,i)=>x+b[i]);
const sub=(a,b)=>a.map((x,i)=>x-b[i]);
const mul=(a,s)=>a.map(x=>x*s);
const dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
const unit=a=>mul(a,1/(Math.sqrt(dot(a,a))||1));
const clamp=(a,b,c)=>Math.min(c,Math.max(b,a));
const point=(v,i)=>[v[3*i],v[3*i+1],v[3*i+2]];
function field(mesh, smooth=false) {
  const {p,f}=mesh, out=new Float64Array(p.length);
  for(let k=0;k<f.length;k+=3){
    const a=3*f[k], b=3*f[k+1], c=3*f[k+2];
    if(smooth){
      for(let j=0;j<3;j++){
        out[a+j]+=p[b+j];out[b+j]+=p[c+j];out[c+j]+=p[a+j];
      }
    } else {
      const x=p[b]-p[a],y=p[b+1]-p[a+1],z=p[b+2]-p[a+2];
      const u=p[c]-p[a],v=p[c+1]-p[a+1],w=p[c+2]-p[a+2];
      const nx=y*w-z*v,ny=z*u-x*w,nz=x*v-y*u;
      for(let j=0;j<3;j++){
        const s=3*f[k+j];out[s]+=nx;out[s+1]+=ny;out[s+2]+=nz;
      }
    }
  }
  for(let i=0;i<out.length;i+=3){
    const d=smooth?mesh.degree[i/3]:Math.hypot(out[i],out[i+1],out[i+2])||1;
    out[i]/=d;out[i+1]/=d;out[i+2]/=d;
  }
  return out;
}
function makeMesh(data){
  const p=Float64Array.from(data.vertices.flat()), f=Uint32Array.from(data.triangles.flat());
  const degree=new Uint32Array(p.length/3);
  for (const i of f) degree[i]++;
  const mesh={p,f,degree,mask:new Float64Array(degree.length)};
  mesh.n=field(mesh);
  return mesh;
}
function markCost(s){return 1+s.path.length*(s.mirror?2:1);}
function stroke(mesh,s){
  const {p,f,n,degree}=mesh, v=p.slice(),mask=mesh.mask.slice(), tool=s.brush;
  const dir=s.normal?unit(s.normal):[0,0,0], avg=tool==="smooth"?field(mesh,true):null;
  const r=s.radius,axis="xyz".indexOf(s.mirror||"~");
  let touched=0;
  const list=[];
  for(let side=0;side<=(axis>=0?1:0);side++){
    function flip(a){const b=a.slice(); if(side)b[axis]*=-1;return b;}
    const points=s.path.map(flip),normal=flip(dir),delta=s.delta?flip(s.delta):null;
    for(let k=0;k<Math.max(1,points.length-1);k++){
      const a=points[k],d=sub(points[k+1]||a,a);
      list.push({a,d,len:dot(d,d),normal,delta});
    }
  }
  const lo=[0,1,2].map(j=>Math.min(...s.path.map(a=>a[j]))-r);
  const hi=[0,1,2].map(j=>Math.max(...s.path.map(a=>a[j]))+r);
  if(axis>=0){hi[axis]=Math.max(hi[axis],-lo[axis]);lo[axis]=-hi[axis];}
  for(let i=0;i<p.length;i+=3){
    const x=p[i],y=p[i+1],z=p[i+2];
    if(x<lo[0]||x>hi[0]||y<lo[1]||y>hi[1]||z<lo[2]||z>hi[2])continue;
    let best=r*r,hit=null,qx=0,qy=0,qz=0;
    for (const segment of list){
      const {a,d,len}=segment,dx=x-a[0],dy=y-a[1],dz=z-a[2];
      const t=len?clamp((dx*d[0]+dy*d[1]+dz*d[2])/len,0,1):0;
      const bx=t*d[0]-dx,by=t*d[1]-dy,bz=t*d[2]-dz,sq=bx*bx+by*by+bz*bz;
      if(sq<best){best=sq;qx=bx;qy=by;qz=bz;hit=segment;}
    }
    if(!hit)continue;
    const {normal,delta}=hit;
    if(s.normal&&normal[0]*n[i]+normal[1]*n[i+1]+normal[2]*n[i+2]<=0)continue;
    touched++;
    const u=1-Math.sqrt(best)/r;
    const w=s.strength*(s.falloff==="linear"?u:s.falloff==="sharp"?u*u:u*u*(3-2*u));
    if(tool==="mask"){mask[i/3]=clamp(mask[i/3]+w,0,1);continue;}
    const q=[qx,qy,qz],proj=qx*n[i]+qy*n[i+1]+qz*n[i+2];
    for(let j=0;j<3;j++){
      if(j===axis&&p[i+j]===0)continue;
      const k=i+j;
      let h=0;
      switch(tool) {
        case "draw": h=normal[j]*r*w;break;
        case "inflate": h=n[k]*r*w;break;
        case "smooth": h=(avg[k]-p[k])*w;break;
        case "grab": h=delta[j]*w;break;
        case "flatten": h=normal[j]*dot(q,normal)*w;break;
        case "pinch": h=(q[j]-n[k]*proj)*w;break;
        case "crease": h=(q[j]-n[k]*proj)*0.65*Math.abs(w)-n[k]*r*w*0.6;break;
        default:throw Error("Unbekannter Pinsel");
      }
      v[k]+=h*(1-mask[i/3]);
    }
  }
  if(!touched)return null;
  const next={p:v,f,degree,mask};
  next.n=tool==="mask"?n:field(next);
  return next;
}
