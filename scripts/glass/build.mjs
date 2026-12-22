/**
 * Compiles one Glass experience inside a container without network and prints the measured result as JSON.
 *
 * /w holds the sources of the experience, /deps the pinned compiler and libraries, both read-only. The type
 * check is a real `tsc` process; the linker only orders the compiled modules and never contacts anything.
 */
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import net from "node:net";
import os from "node:os";
import path from "node:path";

const WORK = "/w";
const MODULES = "/deps/node_modules";
const require = createRequire(import.meta.url);
const ts = require(`${MODULES}/typescript`);
const sha256 = (value) => createHash("sha256").update(value).digest("hex");
const read = (file) => readFileSync(file, "utf8");
const source = (name) => read(path.join(WORK, name));

/** The production file each allowed library specifier stands for. */
const LIBRARIES = {
  "@veyndo/headless": "/deps/headless/src/index.ts",
  react: `${MODULES}/react/cjs/react.production.js`,
  "react/jsx-runtime": `${MODULES}/react/cjs/react-jsx-runtime.production.js`,
  "react-dom": `${MODULES}/react-dom/cjs/react-dom.production.js`,
  "react-dom/client": `${MODULES}/react-dom/cjs/react-dom-client.production.js`,
  scheduler: `${MODULES}/scheduler/cjs/scheduler.production.js`,
};
const COMPILER = {
  target: "ES2022",
  module: "ESNext",
  moduleResolution: "Bundler",
  lib: ["ES2023", "DOM", "DOM.Iterable"],
  jsx: "react-jsx",
  strict: true,
  noEmit: true,
  allowImportingTsExtensions: true,
  esModuleInterop: true,
  skipLibCheck: true,
  types: [],
  typeRoots: [`${MODULES}/@types`],
};

/** Runs the type checker as its own process, so the exit code is measured and not assumed. */
function typecheck() {
  const config = path.join(os.tmpdir(), "tsconfig.json");
  const paths = {
    "@veyndo/headless": [LIBRARIES["@veyndo/headless"]],
    react: [`${MODULES}/@types/react/index.d.ts`],
    "react/*": [`${MODULES}/@types/react/*`],
    "react-dom/*": [`${MODULES}/@types/react-dom/*`],
    "react-dom": [`${MODULES}/@types/react-dom/index.d.ts`],
  };
  writeFileSync(config, JSON.stringify({
    compilerOptions: { ...COMPILER, paths },
    include: [`${WORK}/src/**/*.ts`, `${WORK}/src/**/*.tsx`],
  }));
  const run = spawnSync(process.execPath, [`${MODULES}/typescript/lib/tsc.js`, "-p", config, "--pretty", "false"], { encoding: "utf8" });
  return { exitCode: run.status ?? -1, log: `${run.stdout}${run.stderr}` };
}

/** Compiles and orders every reachable module into one script. */
function link(entry) {
  const ids = new Map();
  const bodies = [];
  const used = new Set();
  const resolve = (specifier, from) => {
    if (LIBRARIES[specifier]) return LIBRARIES[specifier];
    if (!specifier.startsWith(".")) throw new Error(`Import '${specifier}' in ${from} is not available to Glass experiences`);
    const base = path.resolve(path.dirname(from), specifier);
    const found = [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`].find((file) => /\.[cm]?[jt]sx?$/.test(file) && existsSync(file));
    if (!found) throw new Error(`Import '${specifier}' in ${from} was not found`);
    return found;
  };
  const add = (file) => {
    if (ids.has(file)) return ids.get(file);
    const id = ids.size;
    ids.set(file, id);
    const library = file.startsWith(MODULES) && file.slice(MODULES.length + 1).split("/")[0];
    if (library) used.add(library);
    if (file.startsWith("/deps/headless/")) used.add("@veyndo/headless");
    // Style sheets are collected into the page; importing one binds nothing.
    const code = library ? read(file) : ts.transpileModule(read(file).replace(/^import\s+["'][^"']+\.css["'];?$/gm, ""), {
      fileName: file,
      compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX, esModuleInterop: true, removeComments: true },
    }).outputText;
    const linked = code
      .replaceAll("process.env.NODE_ENV", '"production"')
      .replace(/\brequire\("([^"]+)"\)/g, (_, specifier) => `require(${add(resolve(specifier, file))})`);
    bodies[id] = `${id}:function(require,exports,module){${library ? "" : "\n"}${linked.trim()}\n}`;
    return id;
  };
  const start = add(entry);
  const code = `"use strict";\n(()=>{const modules={\n${bodies.join(",\n")}\n};const loaded={};const load=(id)=>{if(!loaded[id]){loaded[id]={exports:{}};modules[id](load,loaded[id].exports,loaded[id]);}return loaded[id].exports;};load(${start});})();\n`;
  return { code, used };
}

const inlineScript = (code) => code.replace(/<\/(script)/gi, "<\\/$1").replaceAll("<!--", "<\\!--");
const inlineData = (json) => json.trim().replaceAll("<", "\\u003c");
const escapeHtml = (raw) => raw.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

/** Fills the slots exactly as crates/host/src/glass_render.rs does; the server compares the bytes. */
function fill(page, slots) {
  let html = page;
  for (const [name, value] of slots) {
    const slot = `<!--vy:${name}-->`;
    const at = name === "styles" ? html.indexOf(slot) : html.lastIndexOf(slot);
    if (at < 0) throw new Error(`The page has no slot for ${name}`);
    html = html.slice(0, at) + value + html.slice(at + slot.length);
  }
  return html;
}

function customPage() {
  const page = JSON.parse(source("src/page.json"));
  return `<!doctype html>
<html lang="${escapeHtml(page.locale)}">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>${escapeHtml(page.brandName)}</title>
<style>
<!--vy:styles-->
</style>
</head>
<body>
<div id="root"></div>
<script type="application/json" id="vy-actions"><!--vy:actions--></script>
<script type="application/json" id="vy-operations"><!--vy:operations--></script>
<script type="application/json" id="vy-text"><!--vy:text--></script>
<script>
<!--vy:script-->
</script>
</body>
</html>
`;
}

/** The module that starts the page. A custom App only exports a component, so the build mounts it. */
function entryModule(custom) {
  if (!custom) return `${WORK}/src/experience.ts`;
  const own = `${WORK}/src/index.tsx`;
  if (existsSync(own)) return own;
  const entry = path.join(os.tmpdir(), "entry.tsx");
  writeFileSync(entry, `import { createRoot } from "react-dom/client";
import * as experience from "${path.relative(os.tmpdir(), WORK)}/src/App.tsx";
const App = (experience as Record<string, any>).default ?? (experience as Record<string, any>).App;
createRoot(document.getElementById("root")!).render(<App />);
`);
  return entry;
}

function assemble(code, custom) {
  const styles = custom
    ? JSON.parse(source("src/page.json")).styles.map(source).join("\n")
    : `${source("src/themes.css")}\n${source("src/experience.css")}`;
  return fill(custom ? customPage() : source("src/index.html"), [
    ["styles", styles.replace(/<\/(style)/gi, "<\\/$1")],
    ["script", inlineScript(code)],
    ["text", inlineData(source("src/text.json"))],
    ["operations", inlineData(source("src/operations.json"))],
    ["actions", inlineData(source("src/actions.json"))],
  ]);
}

/** Proves the isolation from inside: no interface but loopback, and a connection attempt is refused by the kernel. */
async function networkProbe() {
  const interfaces = Object.keys(os.networkInterfaces()).filter((name) => name !== "lo");
  const outcome = await new Promise((resolve) => {
    // 192.0.2.1 is reserved for documentation and belongs to nobody.
    const socket = net.connect({ host: "192.0.2.1", port: 80, timeout: 3000 });
    socket.once("connect", () => resolve("connected"));
    socket.once("timeout", () => resolve("timeout"));
    socket.once("error", (error) => resolve(error.code ?? "error"));
  });
  return { externalInterfaces: interfaces, connectOutcome: outcome, denied: interfaces.length === 0 && outcome === "ENETUNREACH" };
}

function components(used) {
  const lock = JSON.parse(read("/deps/lock.json"));
  return [...used].sort().map((name) => lock[name]);
}

async function main() {
  const custom = !existsSync(path.join(WORK, "src/experience.ts"));
  const check = typecheck();
  const result = {
    kind: custom ? "custom" : "standard",
    typecheckExitCode: check.exitCode,
    log: check.log.replace(/(?:\.\.)?\/?w\/(?=src\/)/g, "").slice(0, 16_000),
    logSha256: sha256(check.log),
    network: await networkProbe(),
    tools: { node: process.version, typescript: ts.version },
    linked: false,
  };
  try {
    const { code, used } = link(entryModule(custom));
    const html = assemble(code, custom);
    Object.assign(result, { linked: true, script: code, html, htmlSha256: sha256(html), components: components(used) });
  } catch (error) {
    result.linkError = error instanceof Error ? error.message : String(error);
  }
  process.stdout.write(JSON.stringify(result));
}

await main();
