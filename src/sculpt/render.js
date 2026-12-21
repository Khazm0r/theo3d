// Orthographic studio light. A fixed camera-space key makes small slopes
// legible when the artist turns the mesh under the light.
function setup(){
  const gl=view.getContext("webgl2",{antialias:true,alpha:true,preserveDrawingBuffer:true});
  if(!gl)return cpu;
  function compile(stage,code){
    const sh=gl.createShader(stage);
    gl.shaderSource(sh,code);gl.compileShader(sh);
    if(!gl.getShaderParameter(sh,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(sh));
    return sh;
  }
  const prog=gl.createProgram();
  gl.attachShader(prog,compile(gl.VERTEX_SHADER,`#version 300 es
    precision highp float;
    layout(location=0) in vec3 p;
    layout(location=1) in vec3 n;
    layout(location=2) in float mask;
    layout(location=3) in float cavity;
    uniform mat3 basis;
    uniform vec4 projection;
    out vec3 N;
    out float M;
    out float A;
    out float z;
    void main(){
      vec3 v=basis*p;
      gl_Position=vec4(v.xy*projection.xy+projection.zw,-v.z*0.1,1.0);
      N=basis*n; M=mask; A=cavity;z=v.y;
    }`));
  gl.attachShader(prog,compile(gl.FRAGMENT_SHADER,`#version 300 es
    precision highp float;
    in vec3 N;
    in float M;
    in float A;
    in float z;
    uniform bool outline;
    out vec4 pixel;
    void main(){
      vec3 n=normalize(N);
      vec3 eye=vec3(0,0,1);
      vec3 key=normalize(vec3(-0.74,0.93,0.52));
      vec3 fill=normalize(vec3(0.9,0.3,0.4));
      float fres=pow(max(0.,1.-max(0.,n.z)),3.);
      float hemi=0.56+0.38*n.y+0.17*z;
      float sun=smoothstep(-0.16,0.12,dot(n,key))*max(0.,dot(n,key)+0.085);
      vec3 clay=vec3(0.59,0.365,0.223);
      vec3 light=vec3(.195,.22,.262)*hemi + sun*vec3(1.13,1.07,1.0);
      light+=vec3(.25,.33,.41)*max(0.,dot(n,fill));
      float highlight=pow(max(0.,dot(n,normalize(key+eye))),21.);
      vec3 result=clay*light+vec3(.095,.083,.073)*highlight;
      result+=fres*vec3(.25,.36,.41)*(.27+.67*hemi);
      result+=vec3(.32,.23,.17)*pow(max(0.,dot(n,normalize(vec3(.8,1.,-.24)))),4.);
      result*=clamp(1.0-A*1.6,.38,1.18);
      result=mix(result,result*vec3(0.23,1.4,1.38)+vec3(.015,.095,.075),M);
      if(outline)result=mix(result,vec3(.01,.026,.034),.7);
      pixel=vec4(pow(max(result,vec3(0)),vec3(.4545)),1.);
    }`));
  gl.linkProgram(prog);
  if(!gl.getProgramParameter(prog,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(prog));
  gl.useProgram(prog);
  gl.enable(gl.DEPTH_TEST);
  const buffers=[0,1,2,3].map(i=>{
    const b=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,b);
    gl.enableVertexAttribArray(i);
    gl.vertexAttribPointer(i,i<2?3:1,gl.FLOAT,false,0,0);return b;
  });
  const facets=gl.createBuffer(),lines=gl.createBuffer();
  const data=origin.f, edges=new Uint32Array(data.length*2);
  for(let i=0;i<data.length;i+=3)edges.set([data[i],data[i+1],data[i+1],data[i+2],data[i+2],data[i]],2*i);
  for (const [b,d] of [[facets,data],[lines,edges]]){
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,b);gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,d,gl.STATIC_DRAW);
  }
  const key=name=>gl.getUniformLocation(prog,name);
  const frame=key("basis"),ortho=key("projection"),mode=key("outline");
  return function(mesh,update){
    const {p,n,f,mask}=mesh;
    if(update){
      const rel=new Float32Array(p.length),smooth=field(mesh,true),cavity=new Float32Array(mask.length);
      const step=Math.sqrt(f.length/3)/3;
      for(let i=0;i<p.length;i++){
        rel[i]=(p[i]-center[i%3])/span;
        cavity[Math.floor(i/3)]+=(smooth[i]-p[i])*n[i]*step/span;
      }
      [rel,Float32Array.from(n),Float32Array.from(mask),cavity].forEach((a,i)=>{
        gl.bindBuffer(gl.ARRAY_BUFFER,buffers[i]);gl.bufferData(gl.ARRAY_BUFFER,a,gl.DYNAMIC_DRAW);
      });
    }
    const [u,v,w]=axes;
    gl.uniformMatrix3fv(frame,false,[u[0],v[0],w[0],u[1],v[1],w[1],u[2],v[2],w[2]]);
    gl.uniform4f(ortho,2*scale*span/width,2*scale*span/height,2*pan[0]/width,-2*pan[1]/height);
    gl.viewport(0,0,view.width,view.height);gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,facets);gl.uniform1i(mode,0);
    if(wire){gl.enable(gl.POLYGON_OFFSET_FILL);gl.polygonOffset(1,1);}
    gl.drawElements(gl.TRIANGLES,f.length,gl.UNSIGNED_INT,0);
    if(wire){
      gl.disable(gl.POLYGON_OFFSET_FILL);
      gl.uniform1i(mode,1);gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,lines);
      gl.drawElements(gl.LINES,edges.length,gl.UNSIGNED_INT,0);
    }
  };
}
// Conservative fallback for machines where WebGL is disabled.
function cpu(mesh){
  const ctx=view.getContext("2d");
  const {p,f,mask}=mesh,[u,v,w]=axes, pts=[], faces=[];
  ctx.setTransform(view.width/width,0,0,view.height/height,0,0);
  ctx.clearRect(0,0,width,height);
  for(let i=0;i<p.length;i+=3){
    const a=sub(point(p,i/3),center);
    pts.push([width/2+pan[0]+scale*dot(u,a),height/2+pan[1]-scale*dot(v,a),dot(w,a)]);
  }
  for(let i=0;i<f.length;i+=3){
    const a=pts[f[i]],b=pts[f[i+1]],c=pts[f[i+2]];
    if((b[0]-a[0])*(c[1]-a[1])>=(b[1]-a[1])*(c[0]-a[0]))continue;
    faces.push([a[2]+b[2]+c[2],i]);
  }
  faces.sort((a,b)=>a[0]-b[0]);
  const light=unit(add(mul(u,-.76),add(v,mul(w,.55))));
  for(const [,i] of faces){
    const a=f[i],b=f[i+1],c=f[i+2];
    const n=unit(add(add(point(mesh.n,a),point(mesh.n,b)),point(mesh.n,c)));
    const k=clamp(.47+.56*dot(n,light)+.12*dot(n,v),.24,1.15), t=(mask[a]+mask[b]+mask[c])/3;
    ctx.fillStyle="rgb("+[222*k*(1-.5*t),(173+35*t)*k,(134+55*t)*k].join(",")+")";
    ctx.strokeStyle=wire?"#223139":ctx.fillStyle;ctx.lineWidth=wire?.6:1;
    ctx.beginPath();ctx.moveTo(pts[a][0],pts[a][1]);ctx.lineTo(pts[b][0],pts[b][1]);ctx.lineTo(pts[c][0],pts[c][1]);ctx.closePath();
    ctx.fill();ctx.stroke();
  }
}
let renderer;
try{
  renderer=setup(); startHistory();settings();ui();
  new ResizeObserver(requestView).observe(view);
  if(renderer===cpu)notify("3D-Vorschau ohne WebGL · vereinfachte Schattierung",5000);
}catch(e){notify("Die Ansicht konnte nicht geladen werden. "+e.message,0);throw e;}
