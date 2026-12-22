/** Reads a pasted or downloaded app definition. Packages without a visual interface, such as Wasm rules, are complete apps too. */
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import { compile } from "./app-model";
const runtimes = ["declarative", "service"];
/**
 * The definition inside `value` or its `manifest` member; undefined when it is no app. The server validates the rest.
 * The generated actions of a declarative app are completed. A package with its own service stays exactly as it was
 * written, because the operator approves this content and no other.
 */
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
  const complete = {
    ...m,
    entities: m.entities ?? [],
    views: m.views ?? [],
    surfaces: m.surfaces ?? [],
    slots: m.slots ?? [],
    permissions: m.permissions ?? [],
  };
  return m.runtime === "service" ? complete : compile(complete);
}
