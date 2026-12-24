/** The one place that builds code somebody else wrote: without network, capabilities or a key, read-only and bounded in time, memory and output. A complete installation runs it as the page builder service, a development machine as a local container. */
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const DRIVER = "local-docker";
const IMAGE = process.env.GLASS_BUILD_IMAGE || "node:24-bookworm-slim";
const SOCKET = process.env.GLASS_BUILD_SOCKET;
export const LOG_LIMIT = 16_000;

function imageId() {
  try {
    return execFileSync("docker", ["image", "inspect", "--format", "{{.Id}}", IMAGE], { encoding: "utf8" }).trim();
  } catch {
    throw new Error(`The build image ${IMAGE} is not present locally. Load it first, for example with: docker pull ${IMAGE}`);
  }
}

export function stage(files, folder) {
  for (const [name, content] of Object.entries(files)) {
    const target = path.resolve(folder, name);
    if (!target.startsWith(folder + path.sep)) throw new Error(`Invalid source path ${name}`);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, content);
  }
}

/** A container path that already exists on this machine, for example a pinned library. */
export const mounted = (file) => ({ file: path.join(ROOT, file) });
/** A container file with exactly this text. */
export const written = (text) => ({ text });

/** Hands the work to the page builder (scripts/glass/build_server.mjs), a service without network that is reached only through its socket. It brings its own pinned tools. */
function runInService({ files, script, deadlineMs }) {
  return new Promise((resolve, reject) => {
    const refused = (reason) => reject(new Error(`The page builder is not available (${reason}); nothing can be built until it runs`));
    // The builder takes one build at a time, so an answer may have to wait for the longest build before it.
    const request = http.request({ socketPath: SOCKET, path: "/build", method: "POST", timeout: deadlineMs + 190_000 }, (response) => {
      const parts = [];
      response.on("data", (part) => parts.push(part));
      response.on("end", () => {
        const text = Buffer.concat(parts).toString("utf8");
        if (response.statusCode !== 200) return refused(`it answered ${response.statusCode}: ${text.slice(0, 200)}`);
        resolve(JSON.parse(text));
      });
      response.on("error", (error) => refused(error.message));
    });
    request.on("timeout", () => request.destroy(new Error("no answer in time")));
    request.on("error", (error) => refused(error.code ?? error.message));
    request.end(JSON.stringify({ script, files }));
  });
}

/** Whether a build could start now. A local container needs no service that has to run beforehand. */
export function builderAnswers() {
  if (!SOCKET) return Promise.resolve(true);
  return new Promise((resolve) => {
    http.get({ socketPath: SOCKET, path: "/health", timeout: 2000 }, (response) => {
      response.resume();
      resolve(response.statusCode === 200);
    }).on("error", () => resolve(false)).on("timeout", () => resolve(false));
  });
}

/**
 * Runs one node script over `files`, which it finds below /w. `tools` maps paths below /deps to `mounted` or
 * `written` entries. The answer is the JSON the script printed plus how the build ended.
 */
export async function runLocked(work) {
  return SOCKET ? runInService(work) : runInContainer(work);
}

function runInContainer({ files, tools, script, deadlineMs, memory, maxOutputBytes }) {
  const image = imageId();
  const temporary = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "veyndo-locked-")));
  const name = `veyndo-locked-${path.basename(temporary).slice(-6).toLowerCase()}`;
  try {
    const work = path.join(temporary, "w");
    fs.mkdirSync(work);
    stage(files, work);
    const mount = (from, to) => ["-v", `${from}:${to}:ro`];
    const provided = Object.entries(tools).flatMap(([to, tool], index) => {
      if (tool.file) return mount(tool.file, `/deps/${to}`);
      const from = path.join(temporary, `tool-${index}`);
      fs.writeFileSync(from, tool.text);
      return mount(from, `/deps/${to}`);
    });
    const started = Date.now();
    const run = spawnSync("docker", [
      "run", "--rm", "--name", name, "--pull", "never", "--network", "none", "--read-only", "--tmpfs", "/tmp:rw,nosuid,nodev,size=64m",
      "--cap-drop", "ALL", "--security-opt", "no-new-privileges", "--pids-limit", "128", "--memory", memory, "--user", "65534:65534",
      ...mount(work, "/w"), ...provided, IMAGE, "node", `/deps/${script}`,
    ], { encoding: "utf8", maxBuffer: maxOutputBytes, timeout: deadlineMs });
    if (run.error) spawnSync("docker", ["rm", "-f", name]);
    let measured;
    try {
      measured = JSON.parse(run.stdout);
    } catch {
      measured = { log: `${run.stdout}${run.stderr}${run.error ?? ""}`.slice(0, LOG_LIMIT) };
    }
    const stopped = { ETIMEDOUT: "time", ENOBUFS: "output" }[run.error?.code];
    return {
      driver: DRIVER, image: IMAGE, imageId: image, containerExitCode: run.status ?? -1, durationMs: Date.now() - started,
      ...(stopped ? { limitExceeded: stopped } : {}), ...measured,
    };
  } finally {
    fs.rmSync(temporary, { recursive: true, force: true });
  }
}
