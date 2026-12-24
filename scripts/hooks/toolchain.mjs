/**
 * Compares or writes the pinned hook toolchain the server accepts builds from.
 *
 *     node scripts/hooks/toolchain.mjs            check components/apps/src/domain/hook_toolchain.json
 *     node scripts/hooks/toolchain.mjs --write    write it after a change of the compiler, its types or its runtime
 */
import fs from "node:fs";
import path from "node:path";
import { ROOT } from "../locked/container.mjs";
import { buildHook, toolchain } from "./container.mjs";

const target = path.join(ROOT, "components/apps/src/domain/hook_toolchain.json");
const built = await buildHook(fs.readFileSync(path.join(ROOT, "fixtures/app-hooks/language.ts"), "utf8"));
if (built.typecheckExitCode !== 0 || !built.component || !built.network?.denied) {
  console.error(`The hook toolchain does not build its own fixture:\n${built.log ?? ""}${built.refused ?? ""}\n${JSON.stringify(built.network)}`);
  process.exit(1);
}
const { digest, files } = toolchain();
// The server tells an author exactly what the compiler knows; it has no access to the scripts at run time.
const host = fs.readFileSync(path.join(ROOT, "scripts/hooks/hook.d.ts"), "utf8");
const content = `${JSON.stringify({ typescript: built.tools.typescript, digest, files, host }, null, 2)}\n`;
if (!fs.existsSync(target) || fs.readFileSync(target, "utf8") !== content) {
  if (!process.argv.includes("--write")) {
    console.error("Stale components/apps/src/domain/hook_toolchain.json; run node scripts/hooks/toolchain.mjs --write");
    process.exit(1);
  }
  fs.writeFileSync(target, content);
}
console.log(`PASS hook toolchain ${digest.slice(0, 12)} with TypeScript ${built.tools.typescript} in ${built.image} without network (${built.network.connectOutcome}), component of ${built.component.length} characters`);
