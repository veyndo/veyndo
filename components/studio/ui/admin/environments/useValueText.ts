/** Puts a changed value of a release into words: the field by its name, amounts in their currency, countries and languages by name. */
import {
  formatMinorUnits,
  minorUnitDigits,
} from "../../../../../frontend/src/kit/api";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useMeasures } from "../../../../../frontend/src/shared/i18n/measures";
import {
  isLineTerm,
  usePromiseText,
} from "../../../../orders/ui/admin/modular/promise-i18n";
import { useModularText } from "../../../../orders/ui/admin/modular/modular-i18n";
import { useMergeText } from "../../../../../frontend/src/shared/i18n/merge-i18n";
import { documentKind } from "./release-units";
import { useReleaseText } from "./release-units-i18n";
import { fieldWords, valueWords } from "./release-values-i18n";
import type { Step, ValueChange } from "./release-values";

type Line = { lineId: string; commitment: string };
type Fields = Record<string, unknown>;
const fields = (value: unknown): Fields => (value ?? {}) as Fields;

/** Fields that only group others; the names inside them say what they hold. */
const GROUPS = new Set(["values", "parameters", "commitments", "tariff"]);
/** Amounts settings keep in the major unit. */
const PRICES = new Set([
  "price",
  "list_price",
  "regulation_price",
  "amount",
  "freeAbove",
]);
const PERCENT = new Set(["rate", "defaultRate", "tax_rate"]);

/** The usage and purchase lines of a model or an offer, which name the positions of its other terms. */
function linesOf(unit: unknown): Line[] {
  const { parameters, definition } = fields(unit);
  const { commitments } = fields(parameters ?? fields(definition).values);
  return Array.isArray(commitments)
    ? commitments.filter(
        (line): line is Line =>
          typeof line?.lineId === "string" &&
          typeof line?.commitment === "string",
      )
    : [];
}

/** What a shop calls its languages and writes its prices in, as the server states it beside its units. */
export type ShopTerms = {
  mainLocale?: string | null;
  currency?: string;
  /** The locales by the ids texts are stored under. */
  languages?: Record<string, string>;
};

/** The words for the changes between two states of one unit. */
export function useValueText(
  key: string,
  before: unknown,
  after: unknown,
  shop: ShopTerms,
) {
  const mainLocale = shop.mainLocale ?? "";
  const { locale, number } = useReleaseText();
  const { modelName } = useModularText();
  const { promise, lineName, term } = usePromiseText();
  const { member } = useMergeText();
  const { rate } = useMeasures();
  const at = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 }[locale];
  const word = (
    list: Record<string, readonly [string, string, string, string]>,
    key: string,
  ) => (Object.hasOwn(list, key) ? list[key][at] : undefined);
  /** The name of a country or language, or its code where the browser has none. */
  const named = (type: "region" | "language", code: string) => {
    try {
      return new Intl.DisplayNames([locale], { type }).of(code) ?? code;
    } catch {
      return code;
    }
  };
  const [old, next] = [before, after].map(linesOf);
  const line = (id: string) => {
    const lines = next.some((one) => one.lineId === id) ? next : old;
    const found = lines.find((one) => one.lineId === id);
    return found ? lineName(found, lines) : id;
  };
  /** What the merchant calls an entry of a list, such as a shipping method. */
  const ownName = (entry: unknown) => {
    const { name, title, translations } = fields(entry);
    for (const own of [name, title])
      if (typeof own === "string" && own) return own;
    const texts = Object.entries(fields(translations)).flatMap(
      ([language, text]): [string, string][] => {
        const own = fields(text).name;
        return typeof own === "string" ? [[language, own]] : [];
      },
    );
    return contentText(Object.fromEntries(texts), locale, mainLocale);
  };
  const step = ({ name, entry }: Step, parent = "") => {
    if (parent === "commitments" || parent === "priceProducts")
      return line(name);
    if (parent === "activeBusinessModels" || parent === "composedOf")
      return modelName(name);
    if (parent === "rates") return named("region", name);
    if (parent === "translations")
      return named("language", shop.languages?.[name] ?? name);
    return (
      word(fieldWords, name) ??
      member(documentKind(key), name) ??
      (ownName(entry) || (/^\d+$/.test(name) ? number(+name + 1) : name))
    );
  };

  /** The way to a value in words, from the outside in. */
  const field = ({ path }: ValueChange) =>
    path
      .map((one, n) =>
        GROUPS.has(one.name) ? "" : step(one, path[n - 1]?.name),
      )
      .filter(Boolean)
      .join(" · ");

  /** One of the two values. */
  const value = (change: ValueChange, side: "before" | "after") => {
    const beside = change.beside[side === "before" ? 0 : 1];
    const names = change.path.map((one) => one.name);
    const name = names.at(-1) ?? "";
    const parent = names.at(-2) ?? "";
    const { currencies } = fields(side === "before" ? before : after);
    const currency = [
      beside.currency,
      fields(currencies).pricingCurrency,
      fields(fields(side === "before" ? before : after).extra).priceCurrency,
      shop.currency,
    ].find((code): code is string => typeof code === "string");
    const share = name === "amount" && beside.kind === "percentage";
    const text = (one: unknown): string => {
      if (one === undefined || one === null) return valueWords.none[at];
      if (typeof one === "boolean") return valueWords[one ? "yes" : "no"][at];
      if (Array.isArray(one))
        return one.length ? one.map(text).join(", ") : valueWords.none[at];
      if (typeof one === "number") {
        if (currency && /Minor$|^minorPer/.test(name))
          return formatMinorUnits(one, currency, locale);
        if (currency && PRICES.has(name) && !share)
          return formatMinorUnits(
            Math.round(one * 10 ** minorUnitDigits(currency)),
            currency,
            locale,
          );
        if (/Bps$/.test(name)) return rate(one / 100);
        if (share || parent === "rates" || PERCENT.has(name)) return rate(one);
        return number(one);
      }
      if (typeof one !== "string") return JSON.stringify(one);
      if (name === "commitment") return promise(one);
      if (isLineTerm(name)) return term(name, one);
      if (name === "activeBusinessModels") return modelName(one);
      if (name === "countries") return named("region", one);
      if (name === "locales" || name === "mainLocale")
        return named("language", one);
      return word(valueWords, `${name}.${one}`) ?? one;
    };
    return text(change[side]);
  };
  return { field, value };
}
