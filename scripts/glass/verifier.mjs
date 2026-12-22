/**
 * Start of the page verifier image.
 *
 *     node scripts/glass/verifier.mjs           measure queued pages until the container stops
 *     node scripts/glass/verifier.mjs --build   run the page builder (needs a container without network)
 *     node scripts/glass/verifier.mjs --health  exit 0 only when this container does its work
 */
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { ROOT } from "./container.mjs";

const HEARTBEAT = "/tmp/page-verifier-alive";
/** One measurement with its build ends within the claim lease of ten minutes; an idle verifier asks every few seconds. */
const SILENT_MS = 10 * 60_000;

function refuse(reason) {
  console.error(`The page verifier does not start: ${reason}`);
  process.exit(1);
}

function builderAnswers() {
  return new Promise((resolve) => {
    http.get({ socketPath: process.env.GLASS_BUILD_SOCKET, path: "/health", timeout: 2000 }, (response) => {
      response.resume();
      resolve(response.statusCode === 200);
    }).on("error", () => resolve(false)).on("timeout", () => resolve(false));
  });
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
  fs.rmSync(HEARTBEAT, { force: true });
  await import("./qa_runner.mjs");
}
