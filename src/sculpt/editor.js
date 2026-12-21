const $=id=>document.getElementById(id);
const input=JSON.parse($("source").textContent), id=input.base.parts[input.part].id;
const origin=makeMesh(input.mesh), historyList=input.strokes.slice(), redoList=[];
let active=origin, current=origin, drag=null, hover=null;
const view=$("view"), ring=$("ring");
let noticeTimer;
function notify(text,timeout=3600){
  clearTimeout(noticeTimer);
  $("status").textContent=text;$("status").hidden=false;
  if(timeout)noticeTimer=setTimeout(()=>$("status").hidden=true,timeout);
}
const brushes={
  draw:["Auftragen","Formt eine Spur in Richtung der zuerst berührten Fläche.","M3 17q4 0 6-5t6 0q2 5 6 5M12 9V2m-3 3 3-3 3 3"],
  inflate:["Wölben","Hebt die Fläche entlang ihrer eigenen Krümmung an. Umkehren drückt sie ein.","M2 17c4-1 3-8 10-8s6 7 10 8M12 6V2M6 8 3 5m15 3 3-3"],
  grab:["Ziehen","Versetzt einen Bereich in der Bildebene. Für seitliche Ausläufer und Silhouetten.","M3 18q3-11 13-9l4-5M14 4h6v6M4 20h15"],
  smooth:["Glätten","Gleicht kleine Unebenheiten an die Nachbarpunkte an. Auch mit Umschalt.","M2 15q5-6 10-2t10-2M3 8h18M6 5h12"],
  flatten:["Abflachen","Drückt Erhebungen zur Ebene des Pinselstrichs. Die erste Berührung bestimmt die Richtung.","M2 16q5 0 6-5h8q1 5 6 5M5 8h14M12 2v3"],
  pinch:["Bündeln","Zieht die Oberfläche zur Mitte des Strichs. Die Gegenrichtung verbreitert die Form.","M2 10h7L6 7m3 3-3 3m16-3h-7l3-3m-3 3 3 3M12 5v14"],
  crease:["Kerben","Schneidet eine Furche mit zusammengezogenen Rändern. Umkehren hebt einen Grat an.","M2 10h4q3 0 6 9 3-9 6-9h4M12 2v9m-3-3 3 3 3-3"],
  mask:["Maskieren","Schützt Bereiche vor weiteren Strichen. Mit Umkehren kannst du den Schutz wieder entfernen.","m12 3 8 3v6q0 5-8 9-8-4-8-9V6ZM8 12l3 3 5-6"]
};
const dims=[0,1,2].map(j=>{
  let min=Infinity,max=-Infinity;
  for(let i=j;i<origin.p.length;i+=3){min=Math.min(min,origin.p[i]);max=Math.max(max,origin.p[i]);}
  return [min,max];
});
const center=dims.map(([a,b])=>(a+b)/2);
const span=Math.max(...dims.map(([a,b])=>b-a));
let brush="draw",mirror="",invert=false,orbit=false,wire=false,compare=false;
let yaw=0.25, pitch=0.87, zoom=1, pan=[0,0], axes, width, height, scale, framePending=false,dirty=true;
const press=(el,on)=>el.setAttribute("aria-pressed",String(on));
const format=x=>x.toLocaleString("de-DE");
const cost=items=>origin.f.length/3*items.reduce((s,x)=>s+markCost(x),0);
const canInvert=b=>!["smooth","grab","flatten"].includes(b);
const radius=()=>span*Number($("radius").value)/100;
function settings(){
  const r=radius();
  $("size").textContent=r<0.01?format(r*1000)+" mm":r<1?format(r*100)+" cm":format(r)+" m";
  $("power").textContent=$("strength").value+" %";
  $("invert").disabled=!canInvert(brush);
  press($("invert"),canInvert(brush)&&invert);
  $("hint").textContent=brushes[brush][1];
  for(const button of $("brushes").children)press(button,button.dataset.brush===brush);
  for(const button of $("mirror").children)press(button,button.dataset.axis===mirror);
  ring.style.borderColor=canInvert(brush)&&invert?"#ffc58c":"var(--teal)";
  if(hover)cursor(hover);
}
function ui(){
  $("undo").disabled=!historyList.length;$("redo").disabled=!redoList.length;
  $("count").textContent=historyList.length+" / 256";
  $("compare").disabled=!historyList.length;
  press($("compare"),compare); press($("orbit"),orbit);press($("edit"),!orbit);press($("wire"),wire);
  $("zoom").textContent=Math.round(zoom*100)+" %";
  view.style.cursor=orbit?"grab":"crosshair";
  ring.hidden=true;
}
function startHistory(){
  current=origin;
  for(const s of historyList){
    current=stroke(current,s);
    if(!current) throw Error("Strich verfehlt die Oberfläche.");
  }
  show(current);
}
function show(next){
  active=next;dirty=true;requestView();
}
function requestView(){
  if(!framePending){framePending=true;requestAnimationFrame(draw);}
}
function basis(){
  const c=Math.cos(yaw),s=Math.sin(yaw),z=Math.sin(pitch),r=Math.cos(pitch);
  const x=[c,s,0],n=[s*r,-c*r,z];
  return [x,cross(n,x),n];
}
function viewport(){
  axes=basis();width=view.clientWidth;height=view.clientHeight;
  scale=Math.min(width*0.78,height*0.78)/span*zoom;
}
function locate(ev){
  const bounds=view.getBoundingClientRect();
  return [ev.clientX-bounds.left,ev.clientY-bounds.top];
}
function pick(x,y,mesh=current){
  const [u,v,w]=axes, {p,f,n}=mesh;
  const px=(x-width/2-pan[0])/scale, py=(height/2+pan[1]-y)/scale;
  const ray=add(center,add(mul(u,px),mul(v,py)));
  let best=-Infinity, normal=null;
  for(let i=0;i<f.length;i+=3){
    const a=3*f[i],b=3*f[i+1],c=3*f[i+2];
    const ax=p[a]-ray[0],ay=p[a+1]-ray[1],az=p[a+2]-ray[2];
    const bx=p[b]-ray[0],by=p[b+1]-ray[1],bz=p[b+2]-ray[2];
    const cx=p[c]-ray[0],cy=p[c+1]-ray[1],cz=p[c+2]-ray[2];
    const x0=ax*u[0]+ay*u[1]+az*u[2], x1=bx*u[0]+by*u[1]+bz*u[2], x2=cx*u[0]+cy*u[1]+cz*u[2];
    if(Math.min(x0,x1,x2)>0||Math.max(x0,x1,x2)<0)continue;
    const y0=ax*v[0]+ay*v[1]+az*v[2], y1=bx*v[0]+by*v[1]+bz*v[2],y2=cx*v[0]+cy*v[1]+cz*v[2];
    const aa=x1*y2-y1*x2,bb=x2*y0-y2*x0,cc=x0*y1-y0*x1;
    if(aa<0||bb<0||cc<0)continue;
    const det=aa+bb+cc;
    if(!(det>0))continue;
    const z=((ax*aa+bx*bb+cx*cc)*w[0]+(ay*aa+by*bb+cy*cc)*w[1]+(az*aa+bz*bb+cz*cc)*w[2])/det;
    if(z>best){
      best=z;
      normal=unit([0,1,2].map(j=>(n[a+j]*aa+n[b+j]*bb+n[c+j]*cc)/det));
    }
  }
  return normal?{pos:add(ray,mul(w,best)),normal}:null;
}
function cursor(xy){
  const [x,y]=xy;
  ring.hidden=orbit||compare||drag&&drag.action!=="sculpt";
  ring.style.left=x+"px";ring.style.top=y+"px";
  ring.style.width=ring.style.height=2*radius()*scale+"px";
}
function draw(){
  framePending=false;
  viewport();
  const dpr=Math.min(window.devicePixelRatio||1,2);
  const a=Math.max(1,Math.round(width*dpr)),b=Math.max(1,Math.round(height*dpr));
  if(view.width!==a||view.height!==b){view.width=a;view.height=b;}
  renderer(active,dirty);
  dirty=false;
  if(hover)cursor(hover);
}
function changeZoom(factor){
  zoom=clamp(zoom*factor,0.28,8);ui();requestView();
}
function toggleCompare(){
  if(drag||!historyList.length)return;
  compare=!compare;show(compare?origin:current);ui();
}
function undo(again){
  if(drag)return;
  const [from,to]=again?[redoList,historyList]:[historyList,redoList];
  if(!from.length)return;
  to.push(from.pop());compare=false;startHistory();ui();
}
function begin(ev){
  if(drag)return;
  const xy=locate(ev);
  const action=ev.button===1?"pan":orbit||ev.button===2||ev.altKey?"orbit":"sculpt";
  const d={pointer:ev.pointerId,start:xy,pan,yaw,pitch,action};
  if(action==="sculpt"){
    if(compare){notify("Schalte „Vorher“ aus, um weiterzuformen.");return;}
    const pick0=pick(...xy);
    if(!pick0)return;
    const b=ev.shiftKey?"smooth":brush;
    let strength=Number($("strength").value)/100;
    if(canInvert(b)&&invert!==ev.ctrlKey) strength*=-1;
    d.stroke={brush:b,path:[pick0.pos],normal:pick0.normal,radius:radius(),strength,falloff:$("falloff").value};
    if(mirror)d.stroke.mirror=mirror;
    d.view=axes;
  }
  drag=d;
  view.setPointerCapture(ev.pointerId);
  if(action==="sculpt")paint(xy);
  else ring.hidden=true;
}
function paint(xy){
  const d=drag,s=d.stroke;
  if(s.brush==="grab"){
    s.delta=add(mul(d.view[0],(xy[0]-d.start[0])/scale),mul(d.view[1],(d.start[1]-xy[1])/scale));
    if(dot(s.delta,s.delta)===0){d.result=null;show(current);return;}
  }else if(d.previous){
    const hit=pick(...xy);
    if(!hit)return;
    const delta=sub(hit.pos,s.path.at(-1));
    if(dot(delta,delta)<(s.radius*0.13)**2)return;
    if(s.path.length>=256){notify("Strich ist voll. Setze neu an.");return;}
    s.path.push(hit.pos);
  }
  d.previous=xy;
  if(historyList.length>=256||cost([...historyList,s])>input.maxWork){
    d.result=null;d.limit=true;show(current);return;
  }
  d.limit=false;
  d.result=stroke(current,s);
  show(d.result||current);
}
function move(ev){
  const xy=locate(ev);
  hover=xy;cursor(xy);
  const d=drag;
  if(!d||d.pointer!==ev.pointerId)return;
  const dx=xy[0]-d.start[0],dy=xy[1]-d.start[1];
  if(d.action==="orbit"){
    yaw=d.yaw-dx*0.009;pitch=clamp(d.pitch+dy*0.009,-1.57,1.57);requestView();
  } else if(d.action==="pan"){
    pan=[d.pan[0]+dx,d.pan[1]+dy];requestView();
  } else {
    d.next=xy;
    if(!d.frame)d.frame=requestAnimationFrame(()=>{
      d.frame=0;if(drag===d)paint(d.next);
    });
  }
}
function end(ev){
  const d=drag;
  if(!d||d.pointer!==ev.pointerId)return;
  if(d.frame)cancelAnimationFrame(d.frame);
  if(d.action==="sculpt"&&ev.type==="pointerup"){
    paint(locate(ev));
    if(d.result){
      current=d.result;historyList.push(d.stroke);redoList.length=0;
    }else if(d.limit){notify("Arbeitsgrenze erreicht. Speichere das Modell oder gehe einen Strich zurück.");}
    else if(d.stroke.brush!=="grab"){notify("Kein erreichbarer Punkt. Vergrößere den Radius.");}
  }
  drag=null;hover=null;show(compare?origin:current);ui();
}
function save(high){
  if(drag)return;
  const doc=JSON.parse(JSON.stringify(input.base));
  if(high&&(input.level||historyList.length)){
    doc.parts[input.part].sculpt={subdivide:input.level,relax:input.relax,strokes:historyList};
  }
  const blob=new Blob([JSON.stringify(doc)+"\n"],{type:"application/json"});
  if(blob.size>input.maxBytes){notify("Datei ist größer als 8 MiB. Weniger Striche oder kleinere Basis wählen.");return;}
  const a=document.createElement("a");
  a.download=id+(high?"-hoch":"-basis")+".json";a.href=URL.createObjectURL(blob);
  a.click();setTimeout(()=>URL.revokeObjectURL(a.href),15000);
  notify("Download angefordert · "+a.download);
}
for (const [key,[title,hint,svg]] of Object.entries(brushes)){
  const button=document.createElement("button");
  button.dataset.brush=key;button.title=hint;
  button.innerHTML='<svg viewBox="0 0 24 24"><path d="'+svg+'"/></svg>'+title;
  button.onclick=()=>{brush=key;orbit=false;if(compare)toggleCompare();settings();ui();};
  $("brushes").append(button);
}
for (const b of $("mirror").children)b.onclick=()=>{mirror=b.dataset.axis;settings();};
$("invert").onclick=()=>{invert=!invert;settings();};
$("strength").oninput=$("radius").oninput=settings;
$("base").onclick=()=>save(false);$("save").onclick=()=>save(true);
$("undo").onclick=()=>undo(false);$("redo").onclick=()=>undo(true);
$("compare").onclick=toggleCompare;
$("home").onclick=()=>{pan=[0,0];zoom=1;yaw=.25;pitch=.87;ui();requestView();};
$("plus").onclick=()=>changeZoom(1.2);$("minus").onclick=()=>changeZoom(1/1.2);$("zoom").onclick=()=>changeZoom(1/zoom);
$("wire").onclick=()=>{wire=!wire;ui();requestView();};
$("edit").onclick=()=>{orbit=false;if(compare)toggleCompare();ui();};$("orbit").onclick=()=>{orbit=true;ui();};
$("help").onclick=()=>$("guide").showModal();$("close").onclick=()=>$("guide").close();
view.onpointerdown=begin;view.onpointermove=move;
view.onpointerup=view.onpointercancel=view.onlostpointercapture=end;
view.onpointerleave=()=>{hover=null;ring.hidden=true;};
view.oncontextmenu=e=>e.preventDefault();
view.addEventListener("wheel",e=>{e.preventDefault();if(!drag)changeZoom(Math.exp(-e.deltaY*.0012));},{passive:false});
window.addEventListener("keydown",ev=>{
  if($("guide").open)return;
  if((ev.ctrlKey||ev.metaKey)&&["z","y"].includes(ev.key.toLowerCase())){
    ev.preventDefault();undo(ev.shiftKey||ev.key.toLowerCase()==="y");
  } else if(ev.key==="Escape"&&drag){end({type:"cancel",pointerId:drag.pointer});}
});
$("name").textContent=id;
$("measure").textContent=format(origin.f.length/3)+" Dreiecke";
$("command").textContent="theo sculpt -f "+id+"-hoch.json --part "+id+" -o weiter.html\n\ntheo game -f "+id+"-basis.json --high "+id+"-hoch.json --bake-normals --atlas 1024 --godot -o Spielmodell";
if(input.base.parts.length>1)$("note").textContent="In der Ansicht ist nur "+id+" ausgewählt. Beim Speichern bleiben alle übrigen Teile im Modell erhalten.";
