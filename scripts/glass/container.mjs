/** Builds one set of Glass experience sources (scripts/glass/build.mjs) with the pinned compiler and libraries, without network, and returns what it measured. */
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { mounted, ROOT, runLocked, written } from "../locked/container.mjs";

export const DEADLINE_MS = 180_000;
const OUTPUT_BYTES = 64 * 1024 * 1024;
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

/** Builds one set of experience sources in the page builder of this installation or in a local container. */
export function buildExperience(files) {
  return runLocked({
    files,
    tools: {
      "build.mjs": mounted("scripts/glass/build.mjs"),
      "network.mjs": mounted("scripts/locked/network.mjs"),
      headless: mounted("sdks/headless"),
      "lock.json": written(JSON.stringify(lockedLibraries())),
      ...Object.fromEntries(MODULES.map((module) => [`node_modules/${module}`, mounted(`frontend/node_modules/${module}`)])),
    },
    script: "build.mjs",
    deadlineMs: DEADLINE_MS,
    memory: "1g",
    maxOutputBytes: OUTPUT_BYTES,
  });
}
