/** Runs scripts/glass/build.mjs without network, in a local container or in the page builder service, and returns what it measured. */
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
export const DRIVER = "local-docker";
const IMAGE = process.env.GLASS_BUILD_IMAGE || "node:24-bookworm-slim";
export const DEADLINE_MS = 180_000;
const LIBRARIES = ["react", "react-dom", "scheduler"];
const MODULES = ["typescript", ...LIBRARIES, "csstype", "@types/react", "@types/react-dom"];

export const sha256 = (value) => createHash("sha256").update(value).digest("hex");

/** Hash over the names and contents of the headless sources the build compiles in. */
function headlessSource() {
  const folder = path.join(ROOT, "sdks/headless");
  const names = fs.readdirSync(path.join(folder, "src")).filter((name) => name.endsWith(".ts")).sort();
  const { version, license } = JSON.parse(fs.readFileSync(path.join(folder, "package.json"), "utf8"));
  const lines = names.map((name) => `${name}:${sha256(fs.readFileSync(path.join(folder, "src", name)))}`);
  return { name: "@veyndo/headless", version, license, integrity: `sha256-${sha256(lines.join("\n"))}` };
}

/** Versions and integrity values of the libraries as frontend/package-lock.json pins them. */
export function lockedLibraries() {
  const { packages } = JSON.parse(fs.readFileSync(path.join(ROOT, "frontend/package-lock.json"), "utf8"));
  const entries = LIBRARIES.map((name) => {
    const { version, license, integrity } = packages[`node_modules/${name}`];
    const installed = JSON.parse(fs.readFileSync(path.join(ROOT, "frontend/node_modules", name, "package.json"), "utf8")).version;
    if (installed !== version) throw new Error(`${name} ${installed} is installed, the lockfile pins ${version}; run npm ci in frontend`);
    return [name, { name, version, license, integrity }];
  });
  return { "@veyndo/headless": headlessSource(), ...Object.fromEntries(entries) };
}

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

/** Hands the sources to the page builder (build_server.mjs), a service without network that is reached only through its socket. */
function buildInService(files, socketPath) {
  return new Promise((resolve, reject) => {
    const refused = (reason) => reject(new Error(`The page builder is not available (${reason}); no page can be measured until it runs`));
    const request = http.request({ socketPath, path: "/build", method: "POST", timeout: DEADLINE_MS + 10_000 }, (response) => {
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
    request.end(JSON.stringify({ files }));
  });
}

/** The isolated build this installation uses: the page builder service when GLASS_BUILD_SOCKET names it, a local container otherwise. */
export async function buildIsolated(files) {
  const socket = process.env.GLASS_BUILD_SOCKET;
  return socket ? buildInService(files, socket) : buildInContainer(files);
}

/** Whether a build could start now. A local container needs no service that has to run beforehand. */
export function builderAnswers() {
  const socketPath = process.env.GLASS_BUILD_SOCKET;
  if (!socketPath) return Promise.resolve(true);
  return new Promise((resolve) => {
    http.get({ socketPath, path: "/health", timeout: 2000 }, (response) => {
      response.resume();
      resolve(response.statusCode === 200);
    }).on("error", () => resolve(false)).on("timeout", () => resolve(false));
  });
}

/** Builds one set of experience sources. The container gets no network, no capabilities and a read-only file system. */
export function buildInContainer(files) {
  const image = imageId();
  const temporary = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "veyndo-glass-")));
  const name = `veyndo-glass-${path.basename(temporary).slice(-6).toLowerCase()}`;
  try {
    const work = path.join(temporary, "w");
    fs.mkdirSync(work);
    stage(files, work);
    const lock = path.join(temporary, "lock.json");
    fs.writeFileSync(lock, JSON.stringify(lockedLibraries()));
    const mount = (from, to) => ["-v", `${from}:${to}:ro`];
    const started = Date.now();
    const run = spawnSync("docker", [
      "run", "--rm", "--name", name, "--pull", "never", "--network", "none", "--read-only", "--tmpfs", "/tmp:rw,nosuid,nodev,size=64m",
      "--cap-drop", "ALL", "--security-opt", "no-new-privileges", "--pids-limit", "128", "--memory", "1g", "--user", "65534:65534",
      ...mount(work, "/w"),
      ...mount(path.join(ROOT, "scripts/glass/build.mjs"), "/deps/build.mjs"),
      ...mount(path.join(ROOT, "sdks/headless"), "/deps/headless"),
      ...mount(lock, "/deps/lock.json"),
      ...MODULES.flatMap((module) => mount(path.join(ROOT, "frontend/node_modules", module), `/deps/node_modules/${module}`)),
      IMAGE, "node", "/deps/build.mjs",
    ], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, timeout: DEADLINE_MS });
    if (run.error?.code === "ETIMEDOUT") spawnSync("docker", ["rm", "-f", name]);
    let measured = {};
    try {
      measured = JSON.parse(run.stdout);
    } catch {
      measured = { log: `${run.stdout}${run.stderr}${run.error ?? ""}`.slice(0, 16_000) };
    }
    return { driver: DRIVER, image: IMAGE, imageId: image, containerExitCode: run.status ?? -1, durationMs: Date.now() - started, ...measured };
  } finally {
    fs.rmSync(temporary, { recursive: true, force: true });
  }
}
