/** Bounded structural changes for database snapshots; no HTML from historical content is executed. */
export type Key = string | number;
export type Change = { keys: Key[]; before: unknown; after: unknown };
/** The most values one comparison lists. */
const LIMIT = 300;
type Fields = Record<string, unknown>;
const object = (v: unknown): v is Fields =>
  !!v && typeof v === "object" && !Array.isArray(v);

/** A rich text document as the text it contains. */
function plainText(node: unknown): string {
  if (Array.isArray(node))
    return node.map(plainText).filter(Boolean).join("\n");
  if (!object(node)) return "";
  if (typeof node.text === "string") return node.text;
  const parts = [node.doc, node.content].map(plainText).filter(Boolean);
  return parts.join("\n");
}
/** What a channel sets for itself is stored as paths with values; a comparison reads it as the document they describe. */
function overrides(entries: { path: Key[]; value: unknown }[]) {
  const root: Fields = {};
  for (const { path, value } of entries) {
    let at = root;
    for (const key of path.slice(0, -1))
      at = (at[key] = object(at[key])
        ? { ...(at[key] as Fields) }
        : {}) as Fields;
    at[path.at(-1)!] = value;
  }
  return root;
}
/** A stored value as the comparison reads it. */
export function readable(value: unknown): unknown {
  if (!Array.isArray(value) || !value.length) return value;
  if (value.every((v) => object(v) && Array.isArray(v.path) && v.path.length))
    return overrides(value as { path: Key[]; value: unknown }[]);
  if (value.every((v) => object(v) && object(v.doc))) return plainText(value);
  return value;
}

/** Every value that differs, with the keys that lead to it. What a version added or removed is listed value by value. */
export function changes(
  left: unknown,
  right: unknown,
  keys: Key[] = [],
  out: Change[] = [],
): Change[] {
  if (out.length >= LIMIT || JSON.stringify(left) === JSON.stringify(right))
    return out;
  const before = readable(left),
    after = readable(right);
  const lists =
    (Array.isArray(before) || before == null) &&
    (Array.isArray(after) || after == null);
  const objects =
    (object(before) || before == null) && (object(after) || after == null);
  if (lists) {
    const a = (before ?? []) as unknown[],
      b = (after ?? []) as unknown[];
    for (let i = 0; i < Math.max(a.length, b.length); i++)
      changes(a[i], b[i], [...keys, i], out);
  } else if (objects) {
    const a = (before ?? {}) as Fields,
      b = (after ?? {}) as Fields;
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)]))
      if (!["updated_at", "created_at", "revision"].includes(key))
        changes(a[key], b[key], [...keys, key], out);
  } else out.push({ keys, before, after });
  return out;
}

/** The task ID of an audit history reason written by an applied agent proposal, whose explanation the run keeps. */
export function proposalReason(reason: string | null | undefined) {
  return reason?.startsWith("agent-proposal:")
    ? reason.slice("agent-proposal:".length)
    : null;
}
