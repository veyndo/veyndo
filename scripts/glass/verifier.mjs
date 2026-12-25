/**
 * Start of the page verifier image.
 *
 *     node scripts/glass/verifier.mjs           measure queued pages and views until the container stops
 *     node scripts/glass/verifier.mjs --build   run the page builder (needs a container without network)
 *     node scripts/glass/verifier.mjs --both    run both in this container, the builder in an empty network of its own
 *     node scripts/glass/verifier.mjs --health  exit 0 only when this container does its work
 */
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { builderAnswers, ROOT } from "../locked/container.mjs";

const HEARTBEAT = "/tmp/page-verifier-alive";
/** One measurement with its build ends within the claim lease of ten minutes; an idle verifier asks every few seconds. */
const SILENT_MS = 10 * 60_000;

function refuse(reason) {
  console.error(`The page verifier does not start: ${reason}`);
  process.exit(1);
}

/**
 * For a host whose services cannot share a volume. The builder still sees no network, because the kernel gives it an empty
 * one, and does not inherit the key. It shares files, memory and user with the verifier, which two containers do not.
 * Nothing runs without this: when the kernel refuses, or the builder ends, the whole container ends and says why.
 */
async function startBuilder() {
  const { GLASS_QA_SIGNING_KEY: _key, ...environment } = process.env;
  const alone = ["--user", "--map-current-user", "--net", "--", process.execPath, fileURLToPath(import.meta.url), "--build"];
  const builder = spawn("unshare", alone, { env: environment, stdio: "inherit" });
  builder.on("error", (error) => refuse(`unshare cannot be started (${error.code}); run the page builder in a container of its own`));
  builder.on("exit", (code, signal) => refuse(`the page builder ended (${signal ?? code}). If unshare was refused, this host lets no program give up its network; run the page builder in a container of its own`));
  process.on("SIGTERM", () => {
    builder.removeAllListeners("exit");
    builder.kill();
    process.exit(0);
  });
  while (!(await builderAnswers())) await new Promise((resolve) => setTimeout(resolve, 200));
}

if (process.argv.includes("--health")) {
  const alive = process.env.GLASS_QA_SIGNING_KEY === undefined
    ? await builderAnswers()
    : fs.existsSync(HEARTBEAT) && Date.now() - fs.statSync(HEARTBEAT).mtimeMs < SILENT_MS && await builderAnswers();
  process.exit(alive ? 0 : 1);
}
if (process.argv.includes("--build")) {
  await import("./build_server.mjs");
} else {
  if ((process.env.GLASS_QA_SIGNING_KEY ?? "").length < 32) refuse("GLASS_QA_SIGNING_KEY is missing or shorter than 32 characters; the shop server needs the same value");
  if (!process.env.GLASS_QA_BASE) refuse("GLASS_QA_BASE does not name the shop server");
  if (!process.env.GLASS_BUILD_SOCKET) refuse("GLASS_BUILD_SOCKET does not name the page builder");
  process.env.BROWSER_MODULE = path.join(ROOT, "frontend/node_modules/playwright-core/index.mjs");
  process.env.GLASS_QA_HEARTBEAT = HEARTBEAT;
  process.env.GLASS_QA_WATCH_SECONDS ||= "3";
  if (process.argv.includes("--both")) await startBuilder();
  fs.rmSync(HEARTBEAT, { force: true });
  await import("./qa_runner.mjs");
}
