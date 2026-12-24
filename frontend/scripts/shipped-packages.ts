/** Records which npm packages a finished build really contains, read from the bundler's own module graph. */
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";

const target = fileURLToPath(new URL("../dist/licenses/", import.meta.url));
const marker = "/node_modules/";

/**
 * The lock file location (`node_modules/a/node_modules/b`) of a bundled module, or undefined for own source.
 * Virtual modules without a file (`\0vite/preload-helper.js`) are helper code that Vite adds to the build.
 */
export function packageLocation(id: string): string | undefined {
  const path = id.replace(/^\0+/, "").split("?")[0].replaceAll("\\", "/");
  const start = path.indexOf(marker);
  if (start < 0)
    return id.startsWith("\0") && !path.startsWith("/")
      ? "node_modules/vite"
      : undefined;
  const last = path.lastIndexOf(marker) + marker.length;
  const [scope, name] = path.slice(last).split("/");
  return (
    path.slice(start + 1, last) +
    (scope.startsWith("@") ? `${scope}/${name}` : scope)
  );
}

/** Vite plugin: writes `dist/licenses/<bundle>.json`, which the licence check and the image check compare with the notices. */
export function shippedPackages(bundle: string): Plugin {
  return {
    name: "veyndo-shipped-packages",
    apply: "build",
    writeBundle(_options, output) {
      const packages = new Set<string>();
      for (const item of Object.values(output)) {
        if (item.type !== "chunk") continue;
        for (const [id, module] of Object.entries(item.modules)) {
          const location = packageLocation(id);
          // Tree shaking can remove a module completely. A style sheet leaves no script code but is still shipped.
          if (location && (module.renderedLength > 0 || /\.css($|\?)/.test(id)))
            packages.add(location);
        }
      }
      mkdirSync(target, { recursive: true });
      writeFileSync(
        `${target}${bundle}.json`,
        `${JSON.stringify({ format: "veyndo.bundled-packages/1", bundle, packages: [...packages].sort() }, null, 2)}\n`,
      );
    },
  };
}
