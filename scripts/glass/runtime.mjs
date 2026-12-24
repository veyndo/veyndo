/**
 * Compiles the standard Glass runtime in the isolated container and compares or writes the checked-in result.
 *
 *     node scripts/glass/runtime.mjs            check experience.js and build.json
 *     node scripts/glass/runtime.mjs --write    write them after a change of experience.ts or @veyndo/headless
 */
import fs from "node:fs";
import path from "node:path";
import { ROOT } from "../locked/container.mjs";
import { buildExperience, lockedLibraries, sha256 } from "./container.mjs";

const assets = path.join(ROOT, "crates/host/assets/glass");
const read = (name) => fs.readFileSync(path.join(assets, name), "utf8");
const built = await buildExperience({
  "src/experience.ts": read("experience.ts"),
  "src/index.html": read("index.html"),
  "src/themes.css": read("themes.css"),
  "src/experience.css": read("experience.css"),
  "src/actions.json": "[]",
  "src/operations.json": "[]",
  "src/text.json": "{}",
});
if (built.typecheckExitCode !== 0 || !built.linked || !built.network?.denied) {
  console.error(`The Glass runtime does not build:\n${built.log ?? ""}${built.linkError ?? ""}\n${JSON.stringify(built.network)}`);
  process.exit(1);
}
const record = {
  typescript: built.tools.typescript,
  // The unit test of the host crate compares these with the files, so a forgotten rebuild fails without Docker too.
  sources: { "experience.ts": sha256(read("experience.ts")), "experience.js": sha256(built.script) },
  libraries: Object.values(lockedLibraries()),
};
const results = { "experience.js": built.script, "build.json": `${JSON.stringify(record, null, 2)}\n` };
let stale = false;
for (const [name, content] of Object.entries(results)) {
  const target = path.join(assets, name);
  if (fs.existsSync(target) && fs.readFileSync(target, "utf8") === content) continue;
  if (process.argv.includes("--write")) fs.writeFileSync(target, content);
  else {
    console.error(`Stale crates/host/assets/glass/${name}; run node scripts/glass/runtime.mjs --write`);
    stale = true;
  }
}
if (stale) process.exit(1);
console.log(`PASS Glass runtime compiled with TypeScript ${built.tools.typescript} in ${built.image} without network (${built.network.connectOutcome}), ${built.script.length} characters`);
