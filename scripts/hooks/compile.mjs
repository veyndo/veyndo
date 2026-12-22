/**
 * Compiles one TypeScript hook inside the locked container and prints the measured result as JSON.
 *
 * /w/hook.ts is the program, /deps holds the pinned compiler, the types of the host and this emitter, all read-only.
 */
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { emit, HookError } from "./emitter.mjs";
import { networkProbe } from "./network.mjs";

const HOOK = "/w/hook.ts";
const TYPES = "/deps/hook.d.ts";
const COMPILER = "/deps/node_modules/typescript";
const ts = createRequire(import.meta.url)(COMPILER);
const sha256 = (value) => createHash("sha256").update(value).digest("hex");
const OPTIONS = { target: "ES5", ignoreDeprecations: "5.0", noLib: true, strict: true, noImplicitReturns: true, noFallthroughCasesInSwitch: true, noEmit: true, types: [], module: "ESNext", moduleResolution: "Bundler" };

/** The host calls `evaluate` with exactly these types; a hook that declares others does not pass the type check. */
const CONTRACT = `import { evaluate } from "/w/hook";
/** evaluate has to accept a HookKind and a HookInput and to return a HookOutcome. */
export const hook: (kind: HookKind, input: HookInput) => HookOutcome = evaluate;
`;

/** Runs the type checker as its own process, so the exit code is measured and not assumed. */
function typecheck() {
  const config = path.join(os.tmpdir(), "tsconfig.json");
  const contract = path.join(os.tmpdir(), "evaluate-contract.ts");
  writeFileSync(contract, CONTRACT);
  writeFileSync(config, JSON.stringify({ compilerOptions: OPTIONS, files: [TYPES, HOOK, contract] }));
  const run = spawnSync(process.execPath, [`${COMPILER}/lib/tsc.js`, "-p", config, "--pretty", "false"], { encoding: "utf8", cwd: "/w" });
  return { exitCode: run.status ?? -1, log: `${run.stdout}${run.stderr}`.replaceAll("../tmp/", "") };
}

const check = typecheck();
const result = {
  typecheckExitCode: check.exitCode,
  log: check.log.slice(0, 16_000),
  logSha256: sha256(check.log),
  network: await networkProbe(),
  tools: { node: process.version, typescript: ts.version },
};
if (check.exitCode === 0) {
  const { options } = ts.convertCompilerOptionsFromJson(OPTIONS, "/");
  const program = ts.createProgram([TYPES, HOOK], options);
  try {
    result.component = emit(ts, program, program.getSourceFile(HOOK));
    result.componentSha256 = sha256(result.component);
  } catch (error) {
    if (!(error instanceof HookError)) throw error;
    result.refused = `hook.ts(${error.line}): ${error.message}`;
  }
}
process.stdout.write(JSON.stringify(result));
