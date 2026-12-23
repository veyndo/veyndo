/** Finds the single values a change of a release sets, each with the way that leads to it, so that a person can read them in words. */

type Fields = Record<string, unknown>;

/** One step on the way to a value: a field, or an entry of a list or directory with its content. */
export type Step = { name: string; entry?: unknown };
export type ValueChange = {
  path: Step[];
  before?: unknown;
  after?: unknown;
  /** The fields next to the value before and after, which state for example its currency. */
  beside: [Fields, Fields];
};

const isObject = (value: unknown): value is object =>
  !!value && typeof value === "object";
const fields = (value: unknown): Fields =>
  isObject(value) && !Array.isArray(value) ? (value as Fields) : {};

/** The fields that name an entry of a list. */
const NAMES = [
  "lineId",
  "capability",
  "id",
  "code",
  "productId",
  "language_id",
] as const;

/** Lists whose entries all have a name of their own, by that name. Entries keep it when others are added or removed. */
function named(before: unknown, after: unknown) {
  const lists = [before ?? [], after ?? []];
  if (!lists.every(Array.isArray)) return undefined;
  for (const field of NAMES) {
    const [old, next] = lists.map((list) => {
      const names = (list as unknown[]).map((entry) => fields(entry)[field]);
      return names.every((name) => typeof name === "string") &&
        new Set(names).size === names.length
        ? new Map(names.map((name, at) => [name as string, list[at]]))
        : undefined;
    });
    if (old && next && old.size + next.size > 0) return { field, old, next };
  }
  return undefined;
}

/** A list of plain values is read as one value. */
const plain = (value: unknown) =>
  Array.isArray(value) && value.every((entry) => !isObject(entry));

/** What a product repeats: exact prices beside their numbers and when it was made. */
const REPEATED = /_decimal$|^created_at$/;
const TEXTS = ["name", "description"];

/** The texts of a product in other languages; a language without any inherits all of them and says nothing. */
const textsOf = (product: unknown) => {
  const { translations } = fields(product);
  return Array.isArray(translations)
    ? translations.filter((row) =>
        TEXTS.some((name) => fields(row)[name] != null),
      )
    : [];
};
/** Whether a product states the texts of its main language a second time, as one of its translations. One from signed files states them once. */
const statesTwice = (product: unknown) =>
  textsOf(product).some((row) =>
    TEXTS.every(
      (name) => (fields(row)[name] ?? "") === (fields(product)[name] ?? ""),
    ),
  );

/** The part of a unit a person reads. The name states id and version; lock, digests and the declaration of the values follow from the rest. */
function readable(key: string, value: unknown, twice: boolean): unknown {
  if (key.startsWith("product:") && isObject(value))
    return {
      ...Object.fromEntries(
        Object.entries(fields(value)).filter(
          ([name]) => !REPEATED.test(name) && !(twice && TEXTS.includes(name)),
        ),
      ),
      translations: textsOf(value),
    };
  if (key.startsWith("offer:")) {
    const { parameters, active } = fields(value);
    return { parameters, active };
  }
  if (!key.startsWith("model:")) return value;
  const { definition, lock } = fields(value);
  const {
    id: _,
    version: __,
    parameters: ___,
    ...content
  } = fields(definition ?? lock);
  return content;
}

/** Every single value that differs, by the names that lead to it. */
export function changedValues(key: string, before: unknown, after: unknown) {
  const found: ValueChange[] = [];
  const compare = (
    path: Step[],
    old: unknown,
    next: unknown,
    beside: ValueChange["beside"],
  ) => {
    // An entry keeps its content on the way, so that it can be called by its name.
    const inside = (name: string, a: unknown, b: unknown, own: unknown) =>
      compare(
        [...path, { name, entry: isObject(own) ? own : undefined }],
        a,
        b,
        [fields(old), fields(next)],
      );
    const lists = [old, next].some(Array.isArray);
    const entries = lists ? named(old, next) : undefined;
    if (entries) {
      const { field } = entries;
      const [a, b] = [entries.old, entries.next];
      const start = found.length;
      for (const name of new Set([...a.keys(), ...b.keys()])) {
        const without = (entry: unknown) =>
          entry === undefined ? undefined : { ...fields(entry), [field]: null };
        const at = found.length;
        inside(
          name,
          without(a.get(name)),
          without(b.get(name)),
          b.get(name) ?? a.get(name),
        );
        if (found.length === at && a.has(name) !== b.has(name))
          found.push({
            path,
            before: a.has(name) ? name : undefined,
            after: b.has(name) ? name : undefined,
            beside,
          });
      }
      if (
        found.length === start &&
        [...a.keys()].join() !== [...b.keys()].join()
      )
        found.push({
          path,
          before: [...a.keys()],
          after: [...b.keys()],
          beside,
        });
      return;
    }
    const nested = [old, next].filter(isObject);
    if (
      nested.length &&
      nested.every((value) => !plain(value) && Object.keys(value).length) &&
      [old, next].every((value) => isObject(value) || value == null)
    ) {
      const [a, b] = [old, next].map((value) => (value ?? {}) as Fields);
      for (const name of new Set([...Object.keys(a), ...Object.keys(b)]))
        inside(name, a[name], b[name], b[name] ?? a[name]);
    } else if (JSON.stringify(old ?? null) !== JSON.stringify(next ?? null))
      found.push({
        path,
        before: old ?? undefined,
        after: next ?? undefined,
        beside,
      });
  };
  // The main texts are left out only where both states repeat them, or a change of them would go unread.
  const twice = [before, after].every(statesTwice);
  const [old, next] = [before, after].map((one) => readable(key, one, twice));
  compare([], old, next, [{}, {}]);
  return found;
}
