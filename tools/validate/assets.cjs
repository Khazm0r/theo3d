// Validate GLBs on disk, including every level and collision file.
const { readFileSync, readdirSync, lstatSync } = require("node:fs");
const { join, relative, resolve } = require("node:path");
const validator = require("gltf-validator");

function* files(p) {
  const stat = lstatSync(p);
  if (stat.isSymbolicLink()) return;
  if (stat.isDirectory()) {
    for (const f of readdirSync(p).sort()) yield* files(join(p,f));
  } else if (p.toLowerCase().endsWith(".glb")) yield p;
}

async function main() {
  const roots = process.argv.slice(2).map(p=>resolve(p));
  const results = [];
  for (const [i,root] of roots.entries()) {
    for (const file of files(root)) {
      const bytes=readFileSync(file);
      const report=await validator.validateBytes(new Uint8Array(bytes), {maxIssues:0});
      const {numErrors, numWarnings, numInfos, messages} = report.issues;
      if (report.issues.truncated) throw Error("Incomplete validation for " + relative(root,file));
      const infoCodes = {};
      for (const msg of messages.filter(m => m.severity === 2)) {
        infoCodes[msg.code] = (infoCodes[msg.code] || 0) + 1;
      }
      results.push({index:i,file:relative(root,file).replaceAll("\\","/"),bytes:bytes.length,
        errors:numErrors,warnings:numWarnings,infos:numInfos,infoCodes,issues:messages.filter(m=>m.severity<2).slice(0,5)});
    }
  }
  if (!results.length) throw Error("supply a GLB or folder");
  const sum=k=>results.reduce((n,r)=>n+r[k],0);
  const summary={v:1,validator:validator.version(),files:results.length,errors:sum("errors"),warnings:sum("warnings"),results};
  console.log(JSON.stringify(summary,null,2));
  if(summary.errors || summary.warnings) process.exitCode=1;
}
main().catch(e=>{console.error(e);process.exitCode=1;});
