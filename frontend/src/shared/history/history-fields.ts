/** Turns the structural changes between two versions into lines a person can read: words for fields, one line per value, nothing internal. */
import { changes, readable, type Key } from "./history-model";

/** The words and formats of one interface language. */
export type HistoryNames = {
  field: (key: string) => string | undefined;
  item: (key: string) => string | undefined;
  state: (id: string) => string | undefined;
  language: (code: string) => string;
  region: (code: string) => string;
  number: (value: number) => string;
  date: (value: string) => string;
  entry: string;
  yes: string;
  no: string;
};
export type FieldChange = { label: string; before: string; after: string };

/** Clocks, cache keys and identifiers the system keeps for itself. */
const internal = new Set([
  "id",
  "contentRevision",
  "cacheVersion",
  "createdAt",
  "updatedAt",
  "revision",
  "tenant",
  "builtin",
  // An order keeps the cart it came from; its own fields say the same.
  "cart",
  "money",
  "currencyContext",
  "currencyFactor",
  "currencyScale",
  "totalMinor",
  "referencedId",
]);
/** Levels of the stored document that carry no meaning of their own. */
const structure = new Set([
  "record",
  "data",
  "extra",
  "commerce",
  "profile",
  "pipeline",
  "translations",
]);
/** Below these a merchant chose the names, so they are shown as they were written. */
const chosen = new Set([
  "properties",
  "specifications",
  "options",
  "optionValues",
  "custom",
]);
const languageCode = /^[a-z]{2}(-[A-Z]{2})?$/;
const camel = (key: string) =>
  key.replace(/_([a-z0-9])/g, (_, letter: string) => letter.toUpperCase());
const spoken = (key: string) => {
  const words = camel(key)
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/[-_.]/g, " ")
    .toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
};

type Line = FieldChange & { language: string };

function value(input: unknown, keys: Key[], names: HistoryNames): string {
  if (input == null || input === "") return "—";
  if (typeof input === "boolean") return input ? names.yes : names.no;
  if (typeof input === "number") return names.number(input);
  if (typeof input !== "string") {
    const text = JSON.stringify(input);
    return text === "{}" || text === "[]" ? "—" : text;
  }
  if (/^\d{4}-\d\d-\d\dT\d\d:/.test(input) && !Number.isNaN(Date.parse(input)))
    return names.date(input);
  if (keys.at(-1) === "state") return names.state(input) ?? spoken(input);
  return input;
}

/** Fields that hold one text per language. */
const translated = new Set([
  "translations",
  "name",
  "description",
  "title",
  "alt",
  "caption",
  "instruction",
  "receiptMessage",
]);
/** Whether an object holds one text per language. The code of Indonesian is also the name of an identifier: alone it is a language only below a translated field. */
const perLanguage = (value: unknown, field: string) => {
  const keys = value && typeof value === "object" ? Object.keys(value) : [];
  return (
    keys.length > 0 &&
    keys.every((key) => languageCode.test(key)) &&
    (keys.some((key) => key !== "id") || translated.has(field))
  );
};

/** What two versions hold under some keys. */
type Held = (keys: Key[]) => [unknown, unknown];

/** The words of one path, or nothing when the value is internal. */
function words(
  keys: Key[],
  held: Held,
  names: HistoryNames,
): { label: string; language: string } | undefined {
  const parts: string[] = [];
  let language = "",
    inside = "",
    verbatim = false;
  for (let i = 0; i < keys.length; i++) {
    const key = keys[i],
      previous = keys[i - 1],
      next = keys[i + 1];
    if (typeof key === "number") {
      if (!i) parts.push(`${names.entry} ${key + 1}`);
      continue;
    }
    // An amount with exact digits says the same as the amount.
    const name = camel(key).replace(/Decimal$/, "");
    const among = `${inside}.${name}`;
    if (
      typeof previous === "string" &&
      languageCode.test(key) &&
      held(keys.slice(0, i)).some((value) =>
        perLanguage(value, camel(previous)),
      )
    ) {
      language = names.language(key);
      continue;
    }
    inside = name;
    if (!verbatim && internal.has(name)) return;
    if (previous === "rates" && /^[A-Z]{2}$/.test(key)) {
      parts.push(names.region(key));
      continue;
    }
    if (typeof next === "number") {
      const word =
        names.item(among) ?? names.item(name) ?? (verbatim ? key : spoken(key));
      const several = held(keys.slice(0, i + 1)).some(
        (list) => Array.isArray(list) && list.length > 1,
      );
      parts.push(several ? `${word} ${next + 1}` : word);
      continue;
    }
    // The fields of an entry follow it directly.
    if (
      next !== undefined &&
      (structure.has(name) ||
        (name === "address" && typeof previous === "number"))
    )
      continue;
    parts.push(
      names.field(among) ?? names.field(name) ?? (verbatim ? key : spoken(key)),
    );
    if (chosen.has(name)) verbatim = true;
  }
  return parts.length ? { label: parts.join(" · "), language } : undefined;
}

const at = (root: unknown, keys: Key[]) =>
  keys.reduce<any>((value, key) => readable(value?.[key]), root);

/** One line per changed value. A text and its copy in the main language, or an amount and its exact twin, count once. */
export function fieldChanges(
  before: unknown,
  after: unknown,
  names: HistoryNames,
): FieldChange[] {
  const lines: Line[] = [];
  for (const change of changes(before, after)) {
    const { keys } = change;
    const named = words(
      keys,
      (some) => [at(before, some), at(after, some)],
      names,
    );
    if (!named) continue;
    const line = {
      ...named,
      before: value(change.before, keys, names),
      after: value(change.after, keys, names),
    };
    if (line.before === line.after) continue;
    const twin = lines.findIndex(
      (other) =>
        other.label === line.label &&
        other.before === line.before &&
        other.after === line.after &&
        (other.language === line.language || !other.language || !line.language),
    );
    if (twin < 0) lines.push(line);
    else if (!lines[twin].language) lines[twin] = line;
  }
  return lines.map(({ label, language, before, after }) => ({
    label: language ? `${label} · ${language}` : label,
    before,
    after,
  }));
}
