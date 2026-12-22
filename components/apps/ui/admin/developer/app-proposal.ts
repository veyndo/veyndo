/** Complete comparison of two app definitions: every member of the Manifest, named by the same identities as the server merge, with the old and the new value. */
import contract from "../../../../../fixtures/app-manifest-identity.json";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
type Declared<T> = keyof {
  [K in keyof T as string extends K ? never : K]: T[K];
};
export type ManifestMember = Declared<Manifest>;
export const differenceGroups = [
  "details",
  "models",
  "surfaces",
  "workflows",
  "code",
  "access",
] as const;
export type DifferenceGroup = (typeof differenceGroups)[number];
/** Every member has a place in the review; a new member of the type does not compile without one. */
export const memberGroups: Record<ManifestMember, DifferenceGroup> = {
  id: "details",
  version: "details",
  coreApi: "details",
  runtime: "details",
  name: "details",
  category: "details",
  license: "details",
  origin: "details",
  presentation: "details",
  distribution: "details",
  settings: "details",
  capability: "details",
  entities: "models",
  schemaMigrations: "models",
  views: "surfaces",
  surfaces: "surfaces",
  slots: "surfaces",
  lifecycles: "workflows",
  events: "workflows",
  eventFilters: "workflows",
  eventDelivery: "workflows",
  schedules: "workflows",
  webhooks: "workflows",
  commerceHooks: "code",
  configuration: "code",
  permissions: "access",
  actions: "access",
  apiRoutes: "access",
  intelligence: "access",
  paymentProvider: "access",
};
export type Difference = {
  group: DifferenceGroup;
  kind: "added" | "changed" | "removed" | "moved";
  pointer: string;
  before?: unknown;
  after?: unknown;
};
const identity = contract.identity as Record<string, string[]>;
const whole = new Set(contract.whole);
const ordered = new Set(contract.ordered);
/** On unless a definition says otherwise, so `false` is a statement there and not an omission. */
const defaultOn = new Set(["enabled", "visible"]);
type Fields = Record<string, unknown>;
const fields = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);
/** Members the server leaves out or fills with their default compare as absent. */
function absent(name: string, value: unknown): boolean {
  return (
    value == null ||
    (value === false && !defaultOn.has(name)) ||
    (Array.isArray(value) && !value.length) ||
    (fields(value) && !Object.keys(value).length)
  );
}
export function same(a: unknown, b: unknown, name = ""): boolean {
  if (absent(name, a) || absent(name, b))
    return absent(name, a) === absent(name, b);
  if (Array.isArray(a) && Array.isArray(b))
    return a.length === b.length && a.every((value, i) => same(value, b[i]));
  if (fields(a) && fields(b))
    return [...new Set([...Object.keys(a), ...Object.keys(b)])].every((key) =>
      same(a[key], b[key], key),
    );
  return a === b;
}
/** A list whose members have unique identities: plain strings, or objects with a declared one. */
function rows(name: string, value: unknown): Map<string, unknown> | undefined {
  if (value != null && !Array.isArray(value)) return;
  const found = new Map<string, unknown>();
  for (const item of (value as unknown[] | null | undefined) ?? []) {
    const key =
      typeof item === "string"
        ? item
        : fields(item) &&
            identity[name]?.every((k) => typeof item[k] === "string")
          ? identity[name].map((k) => item[k]).join(" ")
          : undefined;
    if (key === undefined || found.has(key)) return;
    found.set(key, item);
  }
  return found;
}
const escape = (part: string) =>
  part.replaceAll("~", "~0").replaceAll("/", "~1");
export const pointerParts = (pointer: string) =>
  pointer
    .split("/")
    .slice(1)
    .map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~"));
/** Which parts of a pointer name a member of the definition and which an element of a list. */
export function describePointer(pointer: string) {
  let list = false;
  return pointerParts(pointer).map((text) => {
    const element = list;
    list = !element && text in identity;
    return { text, element };
  });
}
/** Who may use what is an access question wherever it is declared. */
const exposure =
  /\/(publicRead|public|mcp|flowAllowed|permission|requiredPermissions)$/;
export function proposalChanges(
  before: Manifest,
  after: Manifest,
): Difference[] {
  const changes: Difference[] = [];
  const report = (
    kind: Difference["kind"],
    path: string[],
    a: unknown,
    b: unknown,
  ) => {
    const pointer = path.map((part) => `/${escape(part)}`).join("");
    changes.push({
      group: exposure.test(pointer)
        ? "access"
        : ((memberGroups as Record<string, DifferenceGroup>)[path[0]] ??
          "details"),
      kind,
      pointer,
      before: a,
      after: b,
    });
  };
  const compare = (
    name: string,
    a: unknown,
    b: unknown,
    path: string[],
    leaf: boolean,
  ) => {
    if (same(a, b, name)) return;
    const none = [absent(name, a), absent(name, b)];
    if (!leaf && fields(a) && fields(b)) {
      for (const key of new Set([...Object.keys(a), ...Object.keys(b)]))
        compare(
          key,
          a[key],
          b[key],
          [...path, key],
          whole.has(key) && !(key in identity),
        );
      return;
    }
    const left = leaf ? undefined : rows(name, a),
      right = leaf ? undefined : rows(name, b);
    // A list is read element by element, also when one side has none.
    if (left && right && (Array.isArray(a) || Array.isArray(b))) {
      for (const key of new Set([...left.keys(), ...right.keys()]))
        if (!left.has(key))
          report("added", [...path, key], undefined, right.get(key));
        else if (!right.has(key))
          report("removed", [...path, key], left.get(key), undefined);
        else
          compare(
            "",
            left.get(key),
            right.get(key),
            [...path, key],
            whole.has(name),
          );
      const order = (from: Map<string, unknown>, other: Map<string, unknown>) =>
        [...from.keys()].filter((key) => other.has(key));
      const was = order(left, right),
        now = order(right, left);
      if (ordered.has(name) && was.some((key, i) => key !== now[i]))
        report("moved", path, was, now);
      return;
    }
    report(none[0] ? "added" : none[1] ? "removed" : "changed", path, a, b);
  };
  const members = new Set([...Object.keys(before), ...Object.keys(after)]);
  for (const name of members)
    compare(
      name,
      before[name],
      after[name],
      [name],
      whole.has(name) && !(name in identity),
    );
  return changes;
}
export type SourceLine = { kind: "same" | "added" | "removed"; text: string };
/** Longest common subsequence over the lines between the common start and end; very long middles are replaced as a block. */
export function sourceDiff(before: string, after: string): SourceLine[] {
  const a = before.split("\n"),
    b = after.split("\n");
  let start = 0,
    end = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  while (
    end < a.length - start &&
    end < b.length - start &&
    a[a.length - 1 - end] === b[b.length - 1 - end]
  )
    end++;
  const x = a.slice(start, a.length - end),
    y = b.slice(start, b.length - end);
  const lines = (kind: SourceLine["kind"], texts: string[]) =>
    texts.map((text) => ({ kind, text }));
  let middle: SourceLine[];
  if (x.length * y.length > 250_000)
    middle = [...lines("removed", x), ...lines("added", y)];
  else {
    const length = Array.from(
      { length: x.length + 1 },
      () => new Uint32Array(y.length + 1),
    );
    for (let i = x.length - 1; i >= 0; i--)
      for (let j = y.length - 1; j >= 0; j--)
        length[i][j] =
          x[i] === y[j]
            ? length[i + 1][j + 1] + 1
            : Math.max(length[i + 1][j], length[i][j + 1]);
    middle = [];
    let i = 0,
      j = 0;
    while (i < x.length || j < y.length)
      if (i < x.length && j < y.length && x[i] === y[j]) {
        middle.push({ kind: "same", text: x[i++] });
        j++;
      } else if (
        j === y.length ||
        (i < x.length && length[i + 1][j] >= length[i][j + 1])
      )
        middle.push({ kind: "removed", text: x[i++] });
      else middle.push({ kind: "added", text: y[j++] });
  }
  return [
    ...lines("same", a.slice(0, start)),
    ...middle,
    ...lines("same", a.slice(a.length - end)),
  ];
}
