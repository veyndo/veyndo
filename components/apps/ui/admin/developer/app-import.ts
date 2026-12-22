/** Reads a pasted or downloaded app definition. Packages without a visual interface, such as Wasm rules, are complete apps too. */
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import { compile } from "./app-model";
const runtimes = ["declarative", "service"];
/** The definition inside `value` or its `manifest` member; undefined when it is no app. The server validates the rest. */
export function importedManifest(value: unknown): Manifest | undefined {
  if (!value || typeof value !== "object") return;
  const { manifest } = value as { manifest?: unknown };
  const m = (manifest ?? value) as Manifest;
  const list = (rows: unknown) => rows == null || Array.isArray(rows);
  if (
    typeof m !== "object" ||
    typeof m.id !== "string" ||
    !runtimes.includes(m.runtime) ||
    ![m.entities, m.views, m.surfaces, m.slots, m.permissions].every(list)
  )
    return;
  return compile({
    ...m,
    entities: m.entities ?? [],
    views: m.views ?? [],
    surfaces: m.surfaces ?? [],
    slots: m.slots ?? [],
    permissions: m.permissions ?? [],
  });
}
