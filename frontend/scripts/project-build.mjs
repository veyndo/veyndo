// Build the selected Studio views and storefront in a new bundle, never in the shared development dist.
import { build, normalizePath } from "vite";
import { readFile, mkdir, writeFile } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import { resolve, relative, join } from "node:path";
import assert from "node:assert/strict";

const root = resolve(import.meta.dirname, "../..");
const bundle = resolve(process.argv[2]);
const binary = join(bundle, "veyndo");
const lockPath = join(bundle, "project.lock.json");
const { lock, lockSha256 } = JSON.parse(await readFile(lockPath, "utf8"));
const inspect = (...args) =>
  JSON.parse(
    execFileSync(binary, args, {
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
    }),
  );
const check = inspect("--project-check", lockPath, "--runtime");
assert(
  check.matches && check.supportedByBuild && check.lockSha256 === lockSha256,
);
const native = inspect("--module-contracts");
const modules = new Set(Object.keys(native));
const define = Object.fromEntries(
  process.argv
    .slice(3)
    .map((name) => [
      "import.meta.env.VEYNDO_WITHOUT_" +
        name.toUpperCase().replaceAll("-", "_"),
      JSON.stringify(!modules.has(name)),
    ]),
);
const studio = Object.values(native)
  .flatMap((m) => m.studio)
  .sort();
assert.deepEqual(studio, lock.selected.studio);
const dist = join(bundle, "frontend/dist");
await mkdir(join(bundle, "frontend"));
const entry = normalizePath(
  resolve(import.meta.dirname, "../src/admin/shell/registry/installed.ts"),
);
const imports = studio.map((file, i) => {
  assert(
    /^components\/[\w-]+\/ui\/[\w-]+\/[\w-]+\/studio-extension\.ts$/.test(file),
    file,
  );
  return (
    "import view" +
    i +
    " from " +
    JSON.stringify(normalizePath(join(root, file))) +
    ";"
  );
});
const code =
  imports.join("\n") +
  "\nexport default [" +
  studio.map((_, i) => "view" + i).join(",") +
  "];";
const rendered = new Set();
const selection = {
  name: "veyndo-project",
  enforce: "pre",
  load(id) {
    if (id === entry) return code;
  },
  generateBundle(_, output) {
    for (const chunk of Object.values(output)) {
      if (chunk.type !== "chunk") continue;
      for (const [id, info] of Object.entries(chunk.modules)) {
        const path = normalizePath(relative(root, id.split("?")[0]));
        const owner = /^components\/([^/]+)\/ui\//.exec(path)?.[1];
        if (owner && !modules.has(owner))
          this.error("Unselected component in output: " + path);
        if (info.renderedLength > 0) rendered.add(path);
      }
    }
  },
};
for (const [config, folder] of [
  ["vite.config.ts", ""],
  ["vite.mcp.config.ts", "mcp"],
  ["vite.gallery.config.ts", "gallery"],
]) {
  await build({
    root: join(root, "frontend"),
    configFile: join(root, "frontend", config),
    plugins: [selection],
    logLevel: "error",
    define,
    build: { outDir: join(dist, folder), emptyOutDir: false },
  });
}
assert.deepEqual(
  [...rendered].filter((path) => path.endsWith("/studio-extension.ts")).sort(),
  studio,
);
for (const [name, files] of Object.entries({
  b2b: [
    "components/b2b/ui/admin/b2b/B2BRoute.tsx",
    "components/shop/ui/admin/settings/B2BSettings.tsx",
    "components/customers/ui/storefront/account/CompanyPurchasing.tsx",
    "components/checkout/ui/storefront/checkout/CheckoutApproval.tsx",
  ],
  pos: ["components/pos/ui/admin/pos/POSRoute.tsx"],
})) {
  for (const file of files)
    assert.equal(rendered.has(file), modules.has(name), file);
}
await writeFile(
  join(bundle, "ui.json"),
  JSON.stringify({ lockSha256, studio }, null, 2) + "\n",
);
console.log("PASS project UI", studio.length, "Studio extensions", lockSha256);
