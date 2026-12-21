// Cross-check the browser brush kernel against validated native geometry.
// Only the local repository module is executed. Workspace HTML is read as data.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const vm = require('node:vm');

const exe = path.resolve(process.argv[2]);
const file = path.resolve(__dirname, '../../src/sculpt/brush.js');
const src = fs.readFileSync(file, 'utf8');
const { makeMesh, stroke } = vm.runInNewContext(src + '\n;({makeMesh, stroke})', {}, { filename:file });
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'theo-brush-'));
const run = args => execFileSync(exe, args, {cwd:temp, encoding:'utf8'});
const read = name => fs.readFileSync(path.join(temp, name), 'utf8');
const brush = (name, strength, opts={}) => ({
  brush:name, path:[[0.14,0.06,0.98],[0.26,0.12,0.94]],
  radius:0.36, normal:[0,0,1], strength, ...opts
});
const strokes = [
  brush('draw', 0.15, {mirror:'x'}),
  brush('mask', 0.8, {falloff:'sharp'}),
  brush('inflate', -0.07, {mirror:'y'}),
  brush('grab', 0.3, {delta:[0.02,0.03,0.02],falloff:'linear'}),
  brush('mask', -0.55),
  brush('smooth', 0.35),
  brush('flatten', 0.2, {mirror:'z'}),
  brush('pinch', -0.13),
  brush('crease', 0.09)
];
const model = {v:1,parts:[{id:'Stone',shape:{icosphere:{radius:1,level:3}},
  sculpt:{subdivide:1,relax:0.8,strokes}}]};
try {
  fs.writeFileSync(path.join(temp,'stone.json'), JSON.stringify(model));
  run(['sculpt','-f','stone.json','-o','studio.html']);
  const html = read('studio.html');
  assert(html.replaceAll('\r\n','\n').includes(src.trim().replaceAll('\r\n','\n')));
  const payload = JSON.parse(html.split('id="source">')[1].split('</script>')[0]);
  assert.deepEqual(payload.strokes, strokes);
  let live = makeMesh(payload.mesh);
  let error = 0;
  for (const [i,s] of strokes.entries()) {
    live = stroke(live,s);
    assert(live, s.brush);
    model.parts[0].sculpt.strokes = strokes.slice(0,i+1);
    fs.writeFileSync(path.join(temp,'edit.json'), JSON.stringify(model));
    run(['-f','edit.json','-o','step'+i+'.obj']);
    const xyz = read('step'+i+'.obj').split(/\r?\n/).filter(l=>l.startsWith('v '))
      .flatMap(l=>l.slice(2).trim().split(/\s+/).map(Number));
    assert.equal(xyz.length,live.p.length);
    for(let k=0;k<xyz.length;k++) error=Math.max(error, Math.abs(xyz[k]-live.p[k]));
    assert(error < 1e-10, s.brush + ' drifted by ' + error);
  }
  console.log(JSON.stringify({brushes:new Set(strokes.map(s=>s.brush)).size,
    strokes:strokes.length, vertices:live.p.length/3, peak_metres:error}));
} finally {
  for (const name of fs.readdirSync(temp)) fs.unlinkSync(path.join(temp,name));
  fs.rmdirSync(temp);
}
