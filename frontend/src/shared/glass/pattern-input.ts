/** What a person enters in the interface patterns, as arguments the chosen action accepts: a value without a place in its schema is not sent and not asked for. */
import type { HeadlessActionEntry } from "../../kit/api";
import type { Period } from "../commerce/capacity";
import type { OfferSummary } from "../commerce/offer-summary";

type Json = Record<string, unknown>;

const properties = (action: HeadlessActionEntry): Record<string, Json> =>
  (action.inputSchema?.properties as Record<string, Json> | undefined) ?? {};
const required = (action: HeadlessActionEntry): string[] =>
  (action.inputSchema?.required as string[] | undefined) ?? [];

/** Whether the action accepts an argument of this name. */
export const accepts = (action: HeadlessActionEntry, field: string) =>
  Object.hasOwn(properties(action), field);

/** Where an action takes its quantity: as an argument of its own or inside the input of the price rule. */
const quantityPlace = (
  action: HeadlessActionEntry,
): "argument" | "valuation" | undefined => {
  if (accepts(action, "quantity")) return "argument";
  const valuation = properties(action).valuationInput?.properties as
    Json | undefined;
  return valuation && Object.hasOwn(valuation, "quantity")
    ? "valuation"
    : undefined;
};
export const takesQuantity = (action: HeadlessActionEntry) =>
  !!quantityPlace(action);

/** One setting of an action: a yes or no, or one of the values its schema names. */
export type ActionOption = {
  field: string;
  values: readonly string[] | "boolean";
  current: string | boolean;
};

/** The settings an action needs a decision on. Optional fields without a value stay out: leaving them out is valid. */
export function optionsOf(action: HeadlessActionEntry): ActionOption[] {
  return Object.entries(properties(action)).flatMap(
    ([field, schema]): ActionOption[] => {
      const preset = action.defaults[field];
      if (preset === undefined && !required(action).includes(field)) return [];
      if (schema.type === "boolean")
        return [{ field, values: "boolean", current: preset === true }];
      const values = Array.isArray(schema.enum)
        ? schema.enum.filter((value) => typeof value === "string")
        : [];
      return values.length > 1
        ? [{ field, values, current: String(preset ?? values[0]) }]
        : [];
    },
  );
}

/** Whether a value has every field its schema requires, also inside nested objects. */
const carries = (schema: Json | undefined, value: unknown): boolean => {
  const fields = (schema?.required as string[] | undefined) ?? [];
  if (fields.length === 0) return true;
  const inner = (schema?.properties as Record<string, Json> | undefined) ?? {};
  const given = (value ?? {}) as Json;
  return fields.every(
    (field) =>
      given[field] !== undefined && carries(inner[field], given[field]),
  );
};

/** Whether the action runs with what it already carries; a quote without a published price does not. */
export const isComplete = (action: HeadlessActionEntry) =>
  carries(action.inputSchema, action.defaults);

/** Reading the shop's records changes nothing, so such an action is not offered as a step. */
export const changesSomething = (action: HeadlessActionEntry) =>
  action.riskLevel !== "read";

/** The action that requests a quote for exactly this offer. */
export const quoteAction = (
  actions: readonly HeadlessActionEntry[],
  offer: OfferSummary,
) =>
  actions.find(
    (action) =>
      action.executable &&
      action.actionId.startsWith("request_quote:") &&
      action.modelLockId === `${offer.id}@${offer.version}`,
  );

/** The host's rule for amounts that contain their tax, and its rule for amounts without. */
const GROSS_RULE = "veyndo.order.valuation@";
const NET_RULE = "eval.linear@";

/** Why an offer cannot be quoted at its published price. */
export type QuoteProblem =
  "noPrice" | "quoteChoice" | "quoteTaxRates" | "quoteOwnRule";

/** A quote at the price the shop publishes for the offer, with the tax that price contains, or why there is none. */
export function quoteArgs(
  action: HeadlessActionEntry,
  offer: OfferSummary,
): { args: Json } | { problem: QuoteProblem } {
  // The shop sells an offer with a choice through an order only; a quote would not say which part it means.
  if (offer.choice) return { problem: "quoteChoice" };
  if (!offer.total) return { problem: "noPrice" };
  const [taxRate, ...others] = offer.taxRates;
  // One quote states one rate; the agreement would name a wrong tax for the other lines.
  if (taxRate === undefined || others.length)
    return { problem: "quoteTaxRates" };
  const rules = properties(action).valuationPortId?.enum as
    string[] | undefined;
  const gross = rules?.find((rule) => rule.startsWith(GROSS_RULE));
  const stated = String(action.defaults.valuationPortId ?? NET_RULE);
  if (!gross || !(stated.startsWith(NET_RULE) || stated.startsWith(GROSS_RULE)))
    return { problem: "quoteOwnRule" };
  return {
    args: {
      valuationPortId: gross,
      valuationInput: {
        ...(action.defaults.valuationInput as Json | undefined),
        unitMinor: offer.total.minor,
        currency: offer.total.unit,
        taxBps: Math.round(taxRate * 100),
      },
    },
  };
}

/** The action that holds units of exactly this pool. */
export const reserveAction = (
  actions: readonly HeadlessActionEntry[],
  resourceKey: string,
) =>
  actions.find(
    (action) =>
      action.executable &&
      action.verb === "reserve_allocation" &&
      (properties(action).poolId?.enum as string[] | undefined)?.includes(
        `pool:${resourceKey}`,
      ),
  );

export const reserveArgs = (resourceKey: string, period: Period): Json => ({
  poolId: `pool:${resourceKey}`,
  slotStartSecs: period.startsAt,
  slotEndSecs: period.endsAt,
});

/** `args` with the chosen quantity in the place the action has for it. */
export function withQuantity(
  action: HeadlessActionEntry,
  args: Json,
  quantity: number,
): Json {
  switch (quantityPlace(action)) {
    case "argument":
      return { ...args, quantity };
    case "valuation":
      return {
        ...args,
        valuationInput: {
          ...(action.defaults.valuationInput as Json | undefined),
          ...(args.valuationInput as Json | undefined),
          quantity,
        },
      };
    default:
      return args;
  }
}

const sorted = (value: unknown): unknown =>
  Array.isArray(value)
    ? value.map(sorted)
    : value && typeof value === "object"
      ? Object.fromEntries(
          Object.entries(value)
            .sort(([a], [b]) => (a < b ? -1 : 1))
            .map(([key, one]) => [key, sorted(one)]),
        )
      : value;

/** The confirmation of an obligation: what was checked, and its digest by the rule the server uses for JSON. */
export async function attestationArgs(
  action: HeadlessActionEntry,
  note: string,
): Promise<Json> {
  const evidence = {
    obligationId: action.defaults.obligationId,
    source: "studio",
    ...(note.trim() ? { note: note.trim() } : {}),
  };
  const bytes = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(JSON.stringify(sorted(evidence))),
  );
  return {
    evidence,
    proofDigest: Array.from(new Uint8Array(bytes), (byte) =>
      byte.toString(16).padStart(2, "0"),
    ).join(""),
  };
}
