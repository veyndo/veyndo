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

/** Whether the action runs with what it already carries. */
export const isComplete = (action: HeadlessActionEntry) =>
  required(action).every((field) => action.defaults[field] !== undefined);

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

/** A quote at the price the shop publishes for the offer; an offer without a price asks with what the model states. */
export function quoteArgs(
  action: HeadlessActionEntry,
  offer: OfferSummary,
): Json {
  if (!offer.total) return {};
  return {
    valuationInput: {
      ...(action.defaults.valuationInput as Json | undefined),
      unitMinor: offer.total.minor,
      currency: offer.total.unit,
      // The published price already contains the tax.
      taxBps: 0,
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
