/**
 * Page builder: compiles generated pages and checkout rules for the verifier in a container that has no network at all.
 *
 * It listens on a socket file in a volume shared with the verifier, holds no key and takes one build at a time.
 * The sources are only type-checked and compiled, never executed. It refuses to start when it can see a network.
 */
import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { DEADLINE_MS as HOOK_MS } from "../hooks/container.mjs";
import { LOG_LIMIT, stage } from "../locked/container.mjs";
import { DEADLINE_MS as PAGE_MS, sha256 } from "./container.mjs";

const SOCKET = process.env.GLASS_BUILD_SOCKET;
const IMAGE = process.env.GLASS_BUILD_IMAGE || "unnamed image";
const WORK = "/w";
const LIMIT = 16 * 1024 * 1024;
/** What may run here, with the bounds of the local container (scripts/glass/container.mjs, scripts/hooks/container.mjs). */
const SCRIPTS = {
  "build.mjs": { deadlineMs: PAGE_MS, heapMb: 768, outputBytes: 64 * 1024 * 1024 },
  "compile.mjs": { deadlineMs: HOOK_MS, heapMb: 384, outputBytes: 1024 * 1024 },
};

const outside = Object.keys(os.networkInterfaces()).filter((name) => name !== "lo");
if (!SOCKET) throw new Error("GLASS_BUILD_SOCKET is not set");
if (outside.length) {
  console.error(`The page builder must run without network, but it sees ${outside.join(", ")}. Start it with network_mode: none.`);
  process.exit(1);
}
/** Identifies the toolchain by content: a container cannot read the identifier of its own image. */
const TOOLS = fs.readdirSync("/deps").filter((name) => /\.(mjs|ts|json)$/.test(name)).sort();
const toolchain = `content:${sha256([...TOOLS, "node_modules/typescript/lib/typescript.js"].map((name) => `${name} ${sha256(fs.readFileSync(path.join("/deps", name)))}`).join("\n"))}`;

function clear() {
  for (const name of fs.readdirSync(WORK)) fs.rmSync(path.join(WORK, name), { recursive: true, force: true });
}

function compile({ script = "", files }) {
  if (!Object.hasOwn(SCRIPTS, script)) throw new Error(`The page builder has no script ${script}`);
  const { deadlineMs, heapMb, outputBytes } = SCRIPTS[script];
  clear();
  stage(files, WORK);
  const started = Date.now();
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [`--max-old-space-size=${heapMb}`, `/deps/${script}`], { stdio: ["ignore", "pipe", "pipe"], detached: true });
    const output = { stdout: "", stderr: "" };
    let limitExceeded;
    const stop = (limit) => {
      limitExceeded ??= limit;
      try {
        // The whole group: a build starts the type checker as a program of its own.
        process.kill(-child.pid, "SIGKILL");
      } catch {
        // It ended on its own in the meantime.
      }
    };
    for (const name of ["stdout", "stderr"]) {
      child[name].setEncoding("utf8").on("data", (part) => {
        output[name] += part;
        if (output[name].length > outputBytes) stop("output");
      });
    }
    const timer = setTimeout(() => stop("time"), deadlineMs);
    child.on("close", (status) => {
      clearTimeout(timer);
      clear();
      let measured;
      try {
        measured = JSON.parse(output.stdout);
      } catch {
        measured = { log: `${output.stdout}${output.stderr}`.slice(0, LOG_LIMIT) };
      }
      resolve({ driver: "isolated-service", image: IMAGE, imageId: toolchain, containerExitCode: status ?? -1, durationMs: Date.now() - started, ...(limitExceeded ? { limitExceeded } : {}), ...measured });
    });
  });
}

let queue = Promise.resolve();
const answer = (response, status, body) => response.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(body));

const server = http.createServer((request, response) => {
  if (request.method === "GET" && request.url === "/health") return answer(response, 200, { status: "ok" });
  if (request.method !== "POST" || request.url !== "/build") return answer(response, 404, { error: "unknown request" });
  const parts = [];
  let size = 0;
  request.on("data", (part) => {
    size += part.length;
    if (size > LIMIT) request.destroy();
    else parts.push(part);
  });
  request.on("end", () => {
    queue = queue.then(async () => {
      try {
        answer(response, 200, await compile(JSON.parse(Buffer.concat(parts).toString("utf8"))));
      } catch (error) {
        answer(response, 400, { error: String(error.message ?? error) });
      }
    });
  });
});
fs.rmSync(SOCKET, { force: true });
server.listen(SOCKET, () => console.log(JSON.stringify({ event: "ready", image: IMAGE, toolchain })));
process.on("SIGTERM", () => process.exit(0));
