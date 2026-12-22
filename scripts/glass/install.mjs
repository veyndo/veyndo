/** Arranges the pinned compiler and libraries of the page verifier image under /deps, where build.mjs expects them. */
import fs from "node:fs";
import path from "node:path";
import { ROOT, lockedLibraries } from "./container.mjs";

const deps = "/deps";
fs.mkdirSync(deps);
for (const [name, target] of Object.entries({
  "build.mjs": "scripts/glass/build.mjs",
  headless: "sdks/headless",
  node_modules: "frontend/node_modules",
})) {
  fs.symlinkSync(path.join(ROOT, target), path.join(deps, name));
}
fs.writeFileSync(path.join(deps, "lock.json"), JSON.stringify(lockedLibraries()));
