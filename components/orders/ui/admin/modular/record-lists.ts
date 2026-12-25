/** The records of the business models as the server lists them: their pages, the steps it offers for each and the values a step still needs. */
import {
  minorUnitDigits,
  type ApiRoutePath,
} from "../../../../../frontend/src/kit/api";
import {
  localTime,
  minorAmount,
  typedAmount,
} from "../../../../../frontend/src/shared/money/typed-values";

export type RecordKind =
  | "rentals"
  | "entitlements"
  | "reservations"
  | "pools"
  | "usage"
  | "splits"
  | "agreements";

/** The states a list can be narrowed to. */
export const recordStates: Record<RecordKind, string[]> = {
  rentals: ["reserved", "handed_over", "returned", "damaged", "closed"],
  entitlements: ["pending", "active", "suspended", "expired", "revoked"],
  reservations: ["tentative", "committed", "consumed", "released"],
  pools: [],
  usage: ["open", "rated"],
  splits: ["open", "released", "to_recover", "refunded"],
  agreements: ["open", "settled", "cancelled"],
};

/** Why a rental can need attention, as the server names it. */
export const rentalRisks = ["overdue", "needed", "not_collected"];

/** The records a promise of an offer line leads to; a promise without records of its own is kept in its agreement. */
export const kindOfCommitment = (commitment: string): RecordKind =>
  (
    ({
      loan_and_return: "rentals",
      reserve_window: "reservations",
      grant_access: "entitlements",
      meter_usage: "usage",
      split_settlement: "splits",
    }) as Record<string, RecordKind>
  )[commitment] ?? "agreements";

/** A value the member enters for a step. A dot in `name` leads into the arguments. */
export type OfferField = {
  name: string;
  entry: "count" | "flag" | "moment" | "money" | "shares" | "text";
  required: boolean;
  min?: number;
  max?: number;
  currency?: string;
  value?: string | number | boolean | null;
};
/** A step the server lets this member take, with the arguments the record fixes. */
export type Offer = {
  id: string;
  subject?: string;
  operation: string;
  arguments: Record<string, unknown>;
  fields: OfferField[];
};

type Listed = {
  /** The title is the name the offer had when the record was sold. */
  model: { id: string; version: string; title?: string } | null;
  actions: Offer[];
};
export type RentalRow = Listed & {
  id: string;
  orderId: string;
  resourceKey: string;
  state: string;
  depositMinor: number;
  depositCapturedMinor: number;
  currency: string | null;
  startsAt: number | null;
  dueAt: number | null;
  /** Why the rental needs attention now; nothing while it runs as agreed. */
  risk: string | null;
  /** When the next booking needs the thing that is still out. */
  neededAt: number | null;
};
export type EntitlementRow = Listed & {
  id: string;
  orderId: string;
  subjectId: string;
  /** What it was bought with; none for one somebody gave by hand. */
  title?: string;
  holderId: string;
  /** Who holds it; none where the member may not read it or the reference is no account. */
  holderName?: string;
  state: string;
  usedCount: number;
  maxUses: number | null;
  validUntil: number | null;
};
export type ReservationRow = Listed & {
  id: string;
  orderId: string | null;
  resourceKey: string;
  startsAt: number;
  endsAt: number;
  quantity: number;
  state: string;
  /** Until when a cart holds the time; nobody ordered it yet. */
  heldUntil?: number;
};
export type PoolRow = Listed & {
  resourceKey: string;
  totalCapacity: number;
  unit: string;
};
export type RatedPosition = {
  key: string;
  unit: string | null;
  units: number;
  totalMinor: number;
};
export type UsageRow = Listed & {
  subscriptionId: string;
  periodKey: string;
  state: string;
  totalUnits: number;
  /** The unit of the readings; none when the period counts several. */
  meterUnit: string | null;
  meters: { source: string; unit: string; units: number }[];
  /** What each tariff line charged; none before the period is billed. */
  positions: RatedPosition[] | null;
  /** Whether the agreement states a tariff; without one the period cannot be billed. */
  priced: boolean;
  /** Who closed the period: the shop itself when it was over, or a member. */
  closedBy: "shop" | "member" | null;
  totalMinor: number | null;
  /** What the buyer has paid of the bill; none while there is no bill of an agreement. */
  paidMinor: number | null;
  currency: string | null;
};
/** An amount that came back from a partner. */
export type Repayment = {
  amountMinor: number;
  /** Seconds since 1970, by the time of the shop. */
  recordedAt: number;
  reference?: string;
  /** The split whose payout it was deducted from, and the number of its order; missing where the partner paid it back. */
  setOffAgainst?: string;
  setOffNumber?: string;
  recordedBy: string;
  recordedByName?: string;
};
/** What a partner gets, owes and paid back for one split. */
export type PartnerAccount = {
  /** What a payout pays the partner now. */
  waitsMinor?: number;
  /** What the partner owes back; missing where the shop has not written it down. */
  owedBackMinor?: number;
  /** Everything that came back for this split. */
  repaidMinor?: number;
  /** What this payout was less because the partner owed it from other orders. */
  setOffMinor?: number;
  /** The latest amounts that came back, newest first. */
  repayments?: Repayment[];
};
export type SplitShare = PartnerAccount & {
  partyId: string;
  role: string;
  shareMinor: number;
  /** What refunds took back from this share; a payout is what is left. */
  refundedMinor: number;
  released: boolean;
  /** `own` stays with the shop; `to_recover` was paid out before a refund took from it. */
  state: "own" | "open" | "released" | "refunded" | "to_recover";
  actions: Offer[];
};
export type SplitRow = Listed & {
  /** The name of the split: its order, or the billed period of one. */
  reference: string;
  orderId: string;
  /** The billed period whose payment it divides; none for the price of the order. */
  periodKey?: string;
  currency: string;
  currencyScale: number;
  grossMinor: number;
  refundedMinor: number;
  state: string;
  shares: SplitShare[];
};
export type AgreementRow = Listed & {
  agreementId: string;
  modelId: string;
  modelVersion: string;
  orderId: string | null;
  openObligations: number;
  status: string;
};
export type RecordRows = {
  rentals: RentalRow;
  entitlements: EntitlementRow;
  reservations: ReservationRow;
  pools: PoolRow;
  usage: UsageRow;
  splits: SplitRow;
  agreements: AgreementRow;
};
export type RecordPage<Row = Listed> = {
  kind: RecordKind;
  total: number;
  elements: Row[];
  nextCursor: string | null;
  /** The number of each order of the shop the page names. */
  orderNumbers: Record<string, string | null>;
  /** The time of the shop in seconds. */
  now: number;
  create: Offer[];
  withheld: string[];
  payoutProvider?: boolean;
};

/** The route of each operation a record can offer. An offer of another operation cannot be taken here. */
const routes: Record<string, ApiRoutePath> = {
  "commerce.rentals.create": "/api/merchant/commerce/rentals",
  "commerce.rentals.transition": "/api/merchant/commerce/rentals/transition",
  "commerce.entitlements.grant": "/api/merchant/commerce/entitlements",
  "commerce.entitlements.transition":
    "/api/merchant/commerce/entitlements/transition",
  "commerce.capacity.pool.save": "/api/merchant/commerce/capacity/pools",
  "commerce.capacity.reserve": "/api/merchant/commerce/capacity/reserve",
  "commerce.capacity.release": "/api/merchant/commerce/capacity/release",
  "commerce.metering.record": "/api/merchant/commerce/metering/record",
  "commerce.metering.rate": "/api/merchant/commerce/metering/rate",
  "commerce.splits.record": "/api/merchant/commerce/splits",
  "commerce.splits.release": "/api/merchant/commerce/splits/release",
  "commerce.splits.recover": "/api/merchant/commerce/splits/recover",
  "commerce.splits.refund": "/api/merchant/commerce/splits/refund",
  "commerce.agreements.settle": "/api/merchant/commerce/agreements/settle",
  "commerce.parts.end": "/api/merchant/commerce/agreements/end-part",
  "commerce.usage.payment.record": "/api/merchant/commerce/usage/payments",
};
export const offerRoute = (offer: Offer): ApiRoutePath | undefined =>
  routes[offer.operation];

/** What the member typed for one share of a split. */
export type EnteredShare = { partyId: string; role: string; amount: string };
export type Entered = Record<string, string | boolean | EnteredShare[]>;

/** The currency of a money field: its own, or the one entered next to it. */
export const currencyOf = (field: OfferField, entered: Entered) =>
  field.currency ??
  String(entered.currency ?? "")
    .trim()
    .toUpperCase();

/** The form as the server presets it. */
export function presets(offer: Offer): Entered {
  const currency = offer.fields.find((field) => field.name === "currency");
  return Object.fromEntries(
    offer.fields.map((field) => {
      const value = field.value;
      if (field.entry === "flag") return [field.name, value === true];
      if (field.entry === "shares")
        return [
          field.name,
          [{ partyId: "", role: "executor", amount: "" }] as EnteredShare[],
        ];
      if (value === undefined || value === null) return [field.name, ""];
      if (field.entry === "money")
        return [
          field.name,
          typedAmount(
            Number(value),
            minorUnitDigits(field.currency ?? String(currency?.value ?? "")),
          ),
        ];
      if (field.entry === "moment")
        return [field.name, localTime(Number(value))];
      return [field.name, String(value)];
    }),
  );
}

/** Why a value cannot be sent. */
export type EntryProblem = "required" | "invalid" | "range" | "sharesSum";

function read(
  field: OfferField,
  entered: Entered,
): { value?: unknown; problem?: EntryProblem } {
  const raw = entered[field.name];
  if (field.entry === "flag") return { value: raw === true };
  const digits = minorUnitDigits(currencyOf(field, entered));
  if (field.entry === "shares") {
    const shares = (raw as EnteredShare[]).filter(
      (share) => share.partyId.trim() || share.amount.trim(),
    );
    if (!shares.length) return { problem: "required" };
    const value = shares.map((share) => ({
      partyId: share.partyId.trim(),
      role: share.role,
      obligationId: share.partyId.trim(),
      shareMinor: minorAmount(share.amount, digits),
    }));
    if (value.some((share) => !share.partyId || share.shareMinor === undefined))
      return { problem: "invalid" };
    if (new Set(value.map((share) => share.partyId)).size < value.length)
      return { problem: "invalid" };
    const sum = value.reduce((all, share) => all + (share.shareMinor ?? 0), 0);
    return field.max !== undefined && sum !== field.max
      ? { problem: "sharesSum" }
      : { value };
  }
  const text = String(raw ?? "").trim();
  if (!text) return field.required ? { problem: "required" } : {};
  if (field.entry === "text")
    return {
      value: field.name === "currency" ? text.toUpperCase() : text,
    };
  const value =
    field.entry === "money"
      ? minorAmount(text, digits)
      : field.entry === "moment"
        ? Math.floor(new Date(text).getTime() / 1000)
        : /^\d{1,15}$/.test(text)
          ? Number(text)
          : undefined;
  if (value === undefined || !Number.isFinite(value))
    return { problem: "invalid" };
  if (value < (field.min ?? value) || value > (field.max ?? value))
    return { problem: "range" };
  return { value };
}

/** The arguments of a step with the entered values in their places, or what is wrong with them. */
export function stepArguments(
  offer: Offer,
  entered: Entered,
):
  | { body: Record<string, unknown>; problems?: undefined }
  | { body?: undefined; problems: Record<string, EntryProblem> } {
  const body = structuredClone(offer.arguments);
  const problems: Record<string, EntryProblem> = {};
  for (const field of offer.fields) {
    const { value, problem } = read(field, entered);
    if (problem) problems[field.name] = problem;
    if (value === undefined) continue;
    const path = field.name.split(".");
    const last = path.pop()!;
    let place = body;
    for (const part of path)
      place = (place[part] ??= {}) as Record<string, unknown>;
    place[last] = value;
  }
  return Object.keys(problems).length ? { problems } : { body };
}
