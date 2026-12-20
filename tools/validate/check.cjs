// Optional external conformance check. Only the Rust executable generates assets.
const {execFileSync} = require("node:child_process");
const {createHash} = require("node:crypto");
const {existsSync, readFileSync, mkdtempSync, rmSync, readdirSync} = require("node:fs");
const {tmpdir} = require("node:os");
const {join, resolve} = require("node:path");
const validator = require("gltf-validator");

const root = resolve(__dirname, "../..");
const stress = process.argv.includes("--million");
const styled = process.argv.includes("--styled");
const binary = resolve(process.argv.slice(2).find(arg => !arg.startsWith("--")) || "target/release/theo");
const visual = styled ? ["--styled"] : [];
const fixtures = [
  ...require("../measure/cases.json"),
  ...require("../measure/variants.json"),
  // V=65,794. The maximum valid index exceeds the u16 primitive restart limit.
  {id: "sphere-u32", theo: "s1 256 258"}
].map(c => [c.id, [c.theo]]);
const examples = join(root, "examples");
for (const name of readdirSync(examples).sort()) {
  if (/\.(theo|json)$/.test(name)) {
    fixtures.push([name, ["-f", join(examples, name)]]);
  }
}
if (styled) {
  for (const item of fixtures) item[1].push("--styled");
  const looks = join(examples, "looks");
  for (const file of readdirSync(looks).sort().filter(f => f.endsWith(".json"))) {
    const name = file.slice(0, -5);
    const source = name === "tide-lantern-dusk" ? "tide-lantern" : name;
    const files = [".theo", ".json"].map(ext => join(examples, source + ext)).filter(p => existsSync(p));
    if (files.length !== 1) throw new Error(name + " needs exactly one matching example");
    fixtures.push([name + "-look", ["-f", files[0], "--look", join(looks, file)]]);
  }
  fixtures.push(["two-colors", ["a:b@x-1;b:b@x1", "--view", "top", "--paint", "a=aa4455", "--paint", "b=66dd99"]]);
}

async function check(dir) {
  if (styled) {
    const file = join(dir, "point.json");
    require("node:fs").writeFileSync(file, JSON.stringify({
      lights:[{at:[1, 2, 3], power:8}], camera:{fov:48},
      materials:[{texture:{size:64,pattern:"checker"}}]
    }));
    fixtures.push(["point", ["b", "--look", file]]);
  }
  const cases = [];
  for (const [id, args] of fixtures) {
    for (const format of ["glb", "gltf"]) {
      const file = join(dir, "model." + format);
      const response = execFileSync(binary, [...args, "-o", file], {encoding: "utf8"});
      if (!JSON.parse(response).ok) throw new Error(id + " build failed");
      const bytes = readFileSync(file);
      const result = await validator.validateBytes(new Uint8Array(bytes), {format});
      const {numErrors, numWarnings, numInfos, numHints, messages} = result.issues;
      cases.push({id, format, bytes: bytes.length, numErrors, numWarnings, numInfos, numHints});
      if (numErrors || numWarnings) {
        process.exitCode = 1;
        console.error(id, format, messages);
      }
    }
  }
  console.log(JSON.stringify({version: validator.version(), styled, files: cases.length, cases}, null, 2));
}

async function million(dir) {
  const file = join(dir, "million.glb");
  const source = "s1 1000 501";
  const rejected_request = "s1 1000 502";
  const model = JSON.parse(execFileSync(binary, [source, ...visual, "-s", "-o", file], {encoding:"utf8"}));
  const bytes = readFileSync(file);
  let rejection;
  try {
    execFileSync(binary, [rejected_request, ...visual, "-o",file], {encoding:"utf8"});
  } catch (e) {
    if (e.status !== 2) throw e;
    rejection = JSON.parse(e.stdout);
  }
  if (!model.ok || rejection?.err !== "limit" || rejection.resource !== "triangles" ||
      !bytes.equals(readFileSync(file))) {
    throw new Error("limit check did not preserve the previous model");
  }
  const {issues,info} = await validator.validateBytes(new Uint8Array(bytes), {format:"glb"});
  if (issues.numWarnings || issues.numErrors ||
      (styled ? info.totalVertexCount < 500002 : info.totalVertexCount !== 500002) ||
      info.totalTriangleCount !== 1000000) throw new Error("million triangle model invalid");
  const sha256 = createHash("sha256").update(bytes).digest("hex");
  const result = {source, styled, model, rejected_request, rejection, glb_bytes:bytes.length,
    preserved:true, sha256, validator:validator.version(), issues, info};
  console.log(JSON.stringify(result,null,2));
}

const dir = mkdtempSync(join(tmpdir(), "theo-check-"));
(stress ? million : check)(dir).finally(() => rmSync(dir, {recursive:true, force:true})).catch(e => {
  console.error(e);
  process.exitCode = 1;
});
