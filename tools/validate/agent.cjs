// Recreate the locomotive from the published job, then check the three actual GLBs.
const {execFileSync} = require("node:child_process");
const {createHash} = require("node:crypto");
const {readFileSync, mkdirSync, writeFileSync} = require("node:fs");
const {join, resolve} = require("node:path");
const assert = require("node:assert/strict");
const validator = require("gltf-validator");

async function main() {
  const [binary, directory] = process.argv.slice(2);
  if (!binary || !directory) throw new Error("node agent.cjs THEO NEW_DIRECTORY");
  const root = resolve(__dirname, "../..");
  const src = join(root, "examples/agent");
  const dir = resolve(directory);
  mkdirSync(dir);
  const call = args => JSON.parse(execFileSync(resolve(binary), args, {cwd:root, encoding:"utf8"}));
  const result = call(["agent", join(src, "lok.json"), "-f", join(src, "werkstatt.theo"),
    "--trace", "--evidence", join(dir, "pruefung"), "-o", join(dir, "lok.theo")]);
  assert.equal(result.stop, "solved");
  const evidence = JSON.parse(readFileSync(join(dir, "pruefung/report.json")));
  for (const [k,v] of Object.entries(result)) {
    if (k !== "written") assert.deepEqual(evidence[k], v);
  }
  assert.deepEqual(readFileSync(join(dir, "pruefung/best.theo")), readFileSync(join(dir, "lok.theo")));
  const cases = [];
  for (const id of ["vorher", "roh", "lok"]) {
    const file = join(dir, id + ".glb");
    const model = id === "vorher" ? join(src, "werkstatt.theo") : join(dir, "lok.theo");
    const options = id === "roh" ? [] : ["--look", join(src, "lok.look.json")];
    const stats = call(["-f", model, ...options, "-s", "-o", file]);
    assert.equal(stats.parts.length, 239);
    assert.equal(stats.parts.reduce((n, p) => n + p.triangles, 0), 27464);
    writeFileSync(join(dir, id + ".json"), JSON.stringify(stats) + "\n");
    const bytes = readFileSync(file);
    const {issues, info} = await validator.validateBytes(new Uint8Array(bytes), {format:"glb"});
    assert.equal(issues.numErrors + issues.numWarnings, 0, JSON.stringify(issues.messages));
    assert.equal(info.totalTriangleCount, 27464);
    assert.equal(info.materialCount, id === "roh" ? 0 : 7);
    cases.push({id, sha256:createHash("sha256").update(bytes).digest("hex"), issues,
      triangles:info.totalTriangleCount, materials:info.materialCount});
  }
  console.log(JSON.stringify({version:validator.version(), cases}, null, 2));
}
main().catch(e => { console.error(e); process.exitCode = 1; });
