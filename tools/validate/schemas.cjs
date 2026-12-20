// Optional developer check. Uses Ajv 8, never needed to run Theo.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const Ajv = require('ajv/dist/2020');

const root = path.resolve(__dirname, '../..');
const schemaDir = path.join(root, 'docs/schema');
const examples = path.join(root, 'examples');
const read = file => JSON.parse(fs.readFileSync(file, 'utf8'));
const ajv = new Ajv({ strict: true, strictRequired: false, allErrors: true });
const count = { valid: 0, rejected: 0 };
for (const name of fs.readdirSync(schemaDir).filter(x => x.endsWith('.schema.json'))) {
  ajv.addSchema(read(path.join(schemaDir, name)), name);
}
function check(kind, input, label, expected = true) {
  const validate = ajv.getSchema(kind === 'plan' ? 'model-v3.schema.json' : kind + '-v1.schema.json');
  assert.ok(validate, kind);
  const ok = validate(input);
  assert.equal(ok, expected, label + ' (' + kind + ') ' + ajv.errorsText(validate.errors));
  count[ok ? 'valid' : 'rejected']++;
}
function example(kind, name) {
  const data = read(path.join(examples, name + '.json'));
  check(kind, data, name);
  return data;
}
for (const kind of ['recipe', 'model', 'look', 'world', 'agent', 'plan']) {
  check(kind, [], 'array as object', false);
  check(kind, { unknown: 0 }, 'unknown field', false);
}
example('plan', 'lochplatte');
const lantern = example('model', 'tide-lantern');
const light = example('look', 'looks/tide-lantern');
example('look', 'looks/tide-lantern-dusk');
check('look', {device:'unknown'}, 'device', false);
check('look', {film:{toe:0.22}}, 'film toe', false);
check('look', {camera:{lens:{focus:3}}}, 'missing aperture', false);
check('look', {lights:[{at:[0,0,1],area:{target:[0,0,0],size:[1,0]}}]}, 'flat area', false);
check('look', {materials:[{coat:{weight:1.3,roughness:0.1}}]}, 'coat weight', false);
check('look', {materials:[{detail:{deposit:{color:'974f21',coverage:0.2}}}]}, 'incomplete deposit', false);
const one = shape => ({v: 1, parts: [{id: 'object', shape}]});
check('model', one({sweep: {path: [[0,0,0,1],[0,0,1,0]]}}), 'zero radius', false);
check('model', one({loft: {rings: [[]]}}), 'empty section', false);
check('model', one({lathe: {section: [[0,0],[1,1],[2,1]]}}), 'lathe touches axis', false);
check('look', {atmosphere: {steps: 25}}, 'volume work', false);
check('look', {lights: [{at:[0,0,1], spot: {inner:1, outer:20}}]}, 'missing target', false);
check('look', {materials: [{detail: {pattern:'ston'}}]}, 'misspelt finish', false);
check('look', {materials: [{transmission: {ior:0.99}}]}, 'ior range', false);
check('world', {v:1,seed:1,chunk:8,view:[0,-3,1],far:8,
  prototypes:[{id:'beacon',model:lantern,look:light}],place:[{id:'beacon',at:[0,0,0]}]}, 'inline lantern');
for (const name of ['balken', 'kammer', 'reparatur', 'tetraeder']) example('model', name);
for (const name of fs.readdirSync(path.join(examples, 'generate')).filter(x => x.endsWith('.json'))) {
  example('recipe', 'generate/' + name.slice(0, -5));
}
for (const name of ['looks/getriebe', 'looks/handwagen', 'looks/himmelsuhr',
                    'game/stone', 'world/morning', 'agent/lok.look']) example('look', name);
for (const name of ['abstand', 'grenze', 'lok']) example('agent', 'agent/' + name);
for (const name of ['forest', 'hamlet', 'scale']) example('world', 'world/' + name);
const bad = [
  ['plan', 'lochplatte', p => { p.nodes[0].push(1); }],
  ['plan', 'lochplatte', p => { p.nodes[2][0] = 'not-a-node'; }],
  ['world', 'world/forest', w => { w.prototypes[0].recipe.make.pine.extra = true; }],
  ['world', 'world/forest', w => { w.prototypes[0].program = 'b'; }],
  ['recipe', 'generate/pine', r => { r.make.pine = [5.8, 6]; }],
  ['recipe', 'generate/pine', r => { r.make.pine.tiers = -1; }],
  ['agent', 'agent/lok', a => { a.goals[0].typo = true; }],
  ['agent', 'agent/lok', a => { a.views.front.size[1] = 513; }],
  ['look', 'looks/getriebe', l => { l.camera.from = [0]; }],
  ['model', 'balken', m => { m.parts[0].shape.box = [1, 0, 1]; }],
];
for (const [kind, name, mutate] of bad) {
  const input = read(path.join(examples, name + '.json'));
  mutate(input);
  check(kind, input, name + ' (mutated)', false);
}
// Optionally verify the model and look emitted by each generated example.
for (const folder of process.argv.slice(2)) {
  for (const dir of fs.readdirSync(folder, { withFileTypes: true })) {
    if (!dir.isDirectory()) continue;
    for (const kind of ['model', 'look']) {
      const file = path.join(folder, dir.name, kind + '.json');
      if (fs.existsSync(file)) check(kind, read(file), file);
    }
  }
}
console.log(JSON.stringify(count));
