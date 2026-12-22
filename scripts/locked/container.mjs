/** The one local container that builds code somebody else wrote: no network, no capabilities, read-only, bounded in time, memory and output. */
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
export const DRIVER = "local-docker";
export const IMAGE = process.env.GLASS_BUILD_IMAGE || "node:24-bookworm-slim";
const LOG_LIMIT = 16_000;

function imageId() {
  try {
    return execFileSync("docker", ["image", "inspect", "--format", "{{.Id}}", IMAGE], { encoding: "utf8" }).trim();
  } catch {
    throw new Error(`The build image ${IMAGE} is not present locally. Load it first, for example with: docker pull ${IMAGE}`);
  }
}

function stage(files, folder) {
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

/**
 * Runs one node script over `files`, which the container sees read-only below /w. `tools` maps paths below
 * /deps to `mounted` or `written` entries. The answer is the JSON the script printed plus how the container ended.
 */
export function runLocked({ files, tools, script, deadlineMs, memory, maxOutputBytes }) {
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
