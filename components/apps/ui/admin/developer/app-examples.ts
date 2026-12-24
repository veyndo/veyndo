/** Test situations of an app as pure manifest edits: new cases, currencies, typed values and adopting an observed result. */
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import type { ConfigurationContract } from "../../../../../frontend/src/shared/apps/configuration-types";
import { benchText } from "../../../../../frontend/src/shared/i18n/app-bench-i18n";
export type CommerceExample = NonNullable<
  Manifest["capability"]
>["examples"][number];
export type Decision = CommerceExample["expected"];
export type ConfigurationExample = NonNullable<
  NonNullable<ConfigurationContract["inputs"]>["examples"]
>[number];
type Observed<Kind extends string, Answer, Seen = Answer> = {
  kind: Kind;
  id: string;
  pointer: string;
  expected: Answer;
  observed: Seen;
  error: string | null;
  passed: boolean;
};
export type CommerceResult = Observed<"commerce", Decision, Decision | null>;
export type ConfigurationResult = Observed<"configuration", number | null>;
export type PriceRule = NonNullable<Manifest["priceRules"]>[number];
type PriceDecision = PriceRule["examples"][number]["expected"];
/** The id names the rule and the example. */
export type PriceResult = Observed<
  "price",
  PriceDecision,
  PriceDecision | null
>;
export type ExampleReport = {
  examples: (CommerceResult | ConfigurationResult | PriceResult)[];
  passed: boolean;
};
/** The server keeps at most this many situations of each kind. */
export const maxExamples = 12;
export const currencyScale = (currency: string) =>
  new Intl.NumberFormat("en", { style: "currency", currency }).resolvedOptions()
    .maximumFractionDigits ?? 2;
/** The next free technical name with a prefix; saved results refer to situations by it. */
export function freeName(prefix: string, taken: string[]) {
  let number = taken.length + 1;
  while (taken.includes(`${prefix}_${number}`)) number++;
  return `${prefix}_${number}`;
}
export function newCommerceExample(
  hook: CommerceExample["hook"],
  taken: string[],
): CommerceExample {
  const money = (minor: number) => ({ minor, currency: "EUR", scale: 2 });
  return {
    id: freeName("case", taken),
    label: benchText("situation"),
    hook,
    snapshot: { subtotal: money(10000) },
    context: {},
    expected: { adjustment: money(0), accepted: true, reasonCode: "" },
  };
}
/** Every amount of a situation shares one currency; prices of its items and products follow it. */
export function withCurrency(
  example: CommerceExample,
  currency: string,
): CommerceExample {
  const scale = currencyScale(currency);
  const money = <T extends { minor: number }>(amount: T) => ({
    ...amount,
    currency,
    scale,
  });
  const priced = (rows: unknown) =>
    Array.isArray(rows)
      ? rows.map((row) =>
          row?.price ? { ...row, price: money(row.price) } : row,
        )
      : rows;
  const { subtotal, items, products, ...rest } = example.snapshot;
  return {
    ...example,
    snapshot: {
      ...rest,
      subtotal: money(subtotal),
      ...(items === undefined ? {} : { items: priced(items) }),
      ...(products === undefined ? {} : { products: priced(products) }),
    },
    expected: {
      ...example.expected,
      adjustment: money(example.expected.adjustment),
    },
  };
}
export function newConfigurationExample(
  configuration: ConfigurationContract,
): ConfigurationExample {
  const inputs = configuration.inputs;
  const value = (field: NonNullable<typeof inputs>["fields"][number]) =>
    field.kind === "integer"
      ? (field.validation?.minimum ?? 1)
      : field.kind === "boolean"
        ? false
        : field.name === inputs?.recordField
          ? (configuration.record ?? "")
          : (field.choices?.[0]?.value ?? "");
  return {
    id: freeName(
      "case",
      (inputs?.examples ?? []).map((e) => e.id),
    ),
    label: benchText("situation"),
    fields: Object.fromEntries(
      (inputs?.fields ?? []).map((field) => [field.name, value(field)]),
    ),
    materialFeeMinor: 0,
    expectedFeeMinor: 0,
  };
}
/** What a value looks like in a text box: text of a number field keeps its quotes, so a wrong type stays visible. */
export const valueText = (value: unknown, kind: string) =>
  value === undefined
    ? ""
    : typeof value === "string" && kind === "string"
      ? value
      : JSON.stringify(value);
/** The value a text box means; empty leaves the member out, unreadable text stays text. */
export function valueOf(text: string, kind: string): unknown {
  if (text === "") return undefined;
  if (kind === "string") return text;
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}
