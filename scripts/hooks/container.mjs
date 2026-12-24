/** Builds one TypeScript hook with the pinned compiler, without network, and returns the component and what was measured. */
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { mounted, ROOT, runLocked } from "../locked/container.mjs";

export const DEADLINE_MS = 60_000;
const OUTPUT_BYTES = 1024 * 1024;
/** Everything of ours the component depends on; the compiler itself is pinned by its version. */
export const FILES = ["scripts/hooks/compile.mjs", "scripts/hooks/emitter.mjs", "scripts/hooks/hook.d.ts", "scripts/hooks/runtime.mjs", "scripts/locked/network.mjs"];

const sha256 = (value) => createHash("sha256").update(value).digest("hex");

/** Name and hash of every tool file, and one digest over them that identifies the toolchain. */
export function toolchain() {
  const files = Object.fromEntries(FILES.map((name) => [name, sha256(fs.readFileSync(path.join(ROOT, name)))]));
  return { files, digest: sha256(FILES.map((name) => `${name} ${files[name]}\n`).join("")) };
}

export async function buildHook(source) {
  const { digest } = toolchain();
  const built = await runLocked({
    files: { "hook.ts": source },
    tools: {
      ...Object.fromEntries(FILES.map((name) => [path.basename(name), mounted(name)])),
      "node_modules/typescript": mounted("frontend/node_modules/typescript"),
    },
    script: "compile.mjs",
    deadlineMs: DEADLINE_MS,
    memory: "512m",
    maxOutputBytes: OUTPUT_BYTES,
  });
  return { ...built, toolchain: digest };
}
