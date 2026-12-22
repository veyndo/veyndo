/** Arranges the pinned tools of the page verifier image under /deps, where the build scripts expect them. */
import fs from "node:fs";
import path from "node:path";
import { FILES as HOOK_FILES } from "../hooks/container.mjs";
import { ROOT } from "../locked/container.mjs";
import { lockedLibraries } from "./container.mjs";

const deps = "/deps";
fs.mkdirSync(deps);
// Copies: a script that is linked would look for its neighbours in its own folder.
for (const name of ["scripts/glass/build.mjs", ...HOOK_FILES]) fs.copyFileSync(path.join(ROOT, name), path.join(deps, path.basename(name)));
for (const [name, target] of Object.entries({ headless: "sdks/headless", node_modules: "frontend/node_modules" })) {
  fs.symlinkSync(path.join(ROOT, target), path.join(deps, name));
}
fs.writeFileSync(path.join(deps, "lock.json"), JSON.stringify(lockedLibraries()));
