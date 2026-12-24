/** Reads release units for people: which kind a key names, what the merchant calls the unit and which values a change sets. */
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import type {
  DocumentKind,
  Met,
} from "../../../../../frontend/src/shared/merge/merge";
import { isUnitKind, type UnitKind } from "./release-units-i18n";

/** Open agreements on the version of a model a change replaces, counted by the kernel. */
export type Replaced = { model: string; version: string; open: number };
export type Change = {
  key: string;
  before: unknown;
  after: unknown;
  digest: string;
  /** The live shop changed the unit since the sandbox last met it. */
  conflict: boolean;
  /** The content of the live shop this comparison was made with. */
  live?: string | null;
  /** What becomes of the unit when both shops changed it; missing where the person may not see both. */
  merge?: Met;
  /** The product number belongs to another product of the live shop. */
  taken?: { number: string; by: string };
  agreements?: Replaced[];
  /** Keys of the changes this one cannot be released without. */
  needs?: string[];
  /** For a new version: the unit that is sold now. */
  replaces?: { key: string; value: unknown };
};
export type ModelRef = { id: string; version: string };

const PAGES = "appdata:site_builder:pages:";

type Fields = Record<string, unknown>;
const fields = (value: unknown): Fields =>
  value && typeof value === "object" && !Array.isArray(value)
    ? (value as Fields)
    : {};

/** The kind a merchant sees; pages are app data of the site builder. */
export function unitKind(key: string): UnitKind | undefined {
  if (key.startsWith(PAGES)) return "page";
  const kind = key.split(":", 1)[0];
  return isUnitKind(kind) ? kind : undefined;
}

const DOCUMENTS: Record<string, DocumentKind> = {
  product: "product",
  category: "category",
  settings: "settings",
  "settings-channel": "settings",
  company: "company",
  "company-channel": "company",
  "b2b-company": "company",
  "b2b-unit": "company",
  promotion: "promotion",
  rule: "rule",
  flow: "flow",
  channel: "channel",
  app: "app",
};
/** The kind of document whose words name the fields of a unit. */
export const documentKind = (key: string): DocumentKind =>
  DOCUMENTS[key.split(":", 1)[0]!] ?? "whole";

/** The model and version a lock names. An order can add its own shape to the version after a plus sign. */
export function lockedModel(lock: string): ModelRef | undefined {
  const at = lock.lastIndexOf("@");
  return at > 0
    ? { id: lock.slice(0, at), version: lock.slice(at + 1).split("+", 1)[0] }
    : undefined;
}

/** The model a model or offer unit is about. */
export function unitModel(key: string, value: unknown): ModelRef | undefined {
  if (key.startsWith("model:")) return lockedModel(key.slice(6));
  if (!key.startsWith("offer:")) return undefined;
  const sold = fields(value).modelLockId;
  return lockedModel(typeof sold === "string" ? sold : key.slice(12));
}

/** The name the merchant gave the unit; empty when it has none of its own. */
export function unitName(
  key: string,
  value: unknown,
  language: string,
  mainLocale: string,
): string {
  const unit = fields(value);
  const app = fields(unit.manifest);
  const data = fields(unit.data);
  // A category has a name in every language, each beside its other texts.
  const translated = Object.entries(fields(data.translations)).map(
    ([locale, text]) => [locale, fields(text).name],
  );
  for (const name of [
    unit.name,
    unit.title,
    app.name,
    data.name,
    Object.fromEntries(translated),
    unit.filename,
  ]) {
    if (typeof name === "string" && name) return name;
    const texts = Object.entries(fields(name)).filter(
      (entry): entry is [string, string] => typeof entry[1] === "string",
    );
    const text = contentText(Object.fromEntries(texts), language, mainLocale);
    if (text) return text;
  }
  const parts = key.split(":");
  return parts.length > 1 ? (parts[parts.length - 1] ?? "") : "";
}

/** The models a settings document puts on sale. */
export function modelsOnSale(settings: unknown): ModelRef[] {
  const active = fields(settings).activeBusinessModels;
  return Array.isArray(active)
    ? active.filter(
        (model): model is ModelRef =>
          typeof fields(model).id === "string" &&
          typeof fields(model).version === "string",
      )
    : [];
}
