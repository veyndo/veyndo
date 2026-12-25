/** Typed records behind the interface patterns and the figures derived from them; a source that is loading, withheld, failed or not chosen says so. */
import type { HeadlessApproval } from "../../kit/api";
import type { Allocation } from "../commerce/capacity";
import type { UsageTariff } from "../commerce/offer-model";
import type { Amount, OfferSummary } from "../commerce/offer-summary";
import type { OrderEvent, OrderStates } from "../i18n/order-event-text";

/** What is known about one source of records. Only `ready` has a value; nothing is shown in place of the others. */
export type Source<T> =
  | { state: "ready"; value: T }
  | { state: "loading" }
  | { state: "failed"; reason: string }
  /** The member's rights leave these records out. */
  | { state: "withheld" }
  /** The records belong to an agreement and none is chosen. */
  | { state: "unchosen" };

export const ready = <T>(value: T): Source<T> => ({ state: "ready", value });

/** One pool with every period somebody holds. */
export type PoolWindows = {
  resourceKey: string;
  total: number;
  unit: string;
  windows: Allocation[];
};

export const RECORD_KINDS = [
  "agreements",
  "rentals",
  "reservations",
  "entitlements",
  "splits",
] as const;
export type RecordKind = (typeof RECORD_KINDS)[number];
/** The kinds a shop's figures count. */
export type CountedKind = RecordKind | "pools" | "usage";

/** One record of any kind in the columns all kinds share. */
export type RecordRow = {
  id: string;
  name: string;
  state: string;
  order?: string;
  period?: { startsAt?: number; endsAt?: number };
  amount?: Amount;
  count?: { value: number; of?: number };
  /** Set for agreements, whose details can be opened. */
  agreement?: string;
  /** Steps of an agreement that can be done now. */
  ready?: number;
};
export type RecordList = { rows: RecordRow[]; total: number };

export type UsageRow = {
  subscriptionId: string;
  periodKey: string;
  unit: string;
  consumed: number;
  included?: number;
  /** The period is closed and has a charge, whether or not the reader may see it. */
  billed: boolean;
  charge?: Amount;
};
/** Metered periods, newest first. */
export type UsageList = {
  rows: UsageRow[];
  total: number;
  /** The rights of the reader leave the charges out. */
  chargesWithheld: boolean;
};
/** The first pools by name. */
export type PoolList = { pools: PoolWindows[]; total: number };

export type Duty = {
  id: string;
  key: string;
  type: string;
  state: string;
  waitsFor: string[];
  dueAt?: number;
};
export type TermPosition = {
  key: string;
  quantity?: number;
  unit?: Amount;
  tax?: Amount;
  total?: Amount;
  tariff?: UsageTariff;
  /** The rate in hundredths of a percent. */
  taxBps?: number;
};
export type AgreementView = {
  id: string;
  orderId?: string;
  offerId: string;
  model: string;
  state: string;
  revision: number;
  parties: string[];
  duties: Duty[];
  /** The agreed positions, oldest version first. */
  terms: TermPosition[][];
  events: {
    id: string;
    type: string;
    duty: Pick<Duty, "key" | "type">;
    at: string;
    by: string;
  }[];
};

export type LedgerAccount = {
  id: string;
  kind: string;
  holder: string;
  balance: Amount;
};
export type Statement = {
  accounts: LedgerAccount[];
  transactions: {
    id: string;
    description: string;
    /** What the entry moved, per unit; debits and credits of a unit are equal. */
    moved: Amount[];
  }[];
};

export type OrderHistory = {
  id: string;
  revision: number;
  events: (OrderEvent & {
    id: number;
    actor: string;
    /** The person behind the actor; none for a payment provider or the system. */
    actorName: string | null;
    at: string;
  })[];
  /** The states the merchant gave this kind of order. */
  workflow: OrderStates;
};

export type ProductDetail = {
  id: string;
  name: string;
  variants: { id: string; label: string; price: Amount; stock: number }[];
  /** Prices from a quantity on; one entry means that every quantity costs the same. */
  tiers: { quantity: number; price: Amount; discountPercent: number }[];
};

export type Quote = {
  id: string;
  offerId: string;
  total: Amount;
  tax: Amount;
  validUntil: number;
  lines: { id: string; quantity: number; unit: Amount; total: Amount }[];
};

export type PatternData = {
  offers: Source<OfferSummary[]>;
  /** The product of the chosen offer; `null` when none prices it. */
  product: Source<ProductDetail | null>;
  /** Products to choose from for an offer that names none. */
  choices: { id: string; name: string }[];
  windows: Source<PoolList>;
  reservations: Source<RecordList>;
  records: Source<RecordList>;
  agreements: Source<RecordList>;
  agreement: Source<AgreementView>;
  statement: Source<Statement>;
  /** `null` when the agreement belongs to no order. */
  order: Source<OrderHistory | null>;
  usage: Source<UsageList>;
  totals: Source<Partial<Record<CountedKind, number>>>;
  approvals: Source<readonly HeadlessApproval[]>;
  quote: Source<Quote | null>;
};

/** Days of a calendar that show a pool. */
export const CALENDAR_DAYS = 14;

/** What a page of agreements looks like as lanes: something to do now, waiting, or finished. */
export function laneOf(row: RecordRow): "ready" | "waiting" | "done" {
  if (row.state !== "open") return "done";
  return row.ready ? "ready" : "waiting";
}

/**
 * Consumption per unit and period, oldest period first. Units are never added to each other. When more records exist
 * than were read, the oldest period read may lack some of them and is left out.
 */
export function usageTrend({ rows, total }: UsageList) {
  const cut = rows.length < total ? rows.at(-1)?.periodKey : undefined;
  const units = new Map<string, Map<string, number>>();
  for (const row of rows) {
    if (row.periodKey === cut) continue;
    const periods = units.get(row.unit) ?? new Map<string, number>();
    periods.set(
      row.periodKey,
      (periods.get(row.periodKey) ?? 0) + row.consumed,
    );
    units.set(row.unit, periods);
  }
  return [...units].map(([unit, periods]) => ({
    unit,
    periods: [...periods]
      .map(([period, consumed]) => ({ period, consumed }))
      .sort((a, b) => a.period.localeCompare(b.period)),
  }));
}

/** The tier a quantity reaches. */
export const tierOf = (tiers: ProductDetail["tiers"], quantity: number) =>
  tiers
    .filter((tier) => tier.quantity <= quantity)
    .reduce<ProductDetail["tiers"][number] | undefined>(
      (best, tier) => (!best || tier.quantity > best.quantity ? tier : best),
      undefined,
    );

/** What differs between the first and the current terms, by position. */
export function changedPositions(terms: AgreementView["terms"]) {
  const first = terms[0] ?? [];
  const last = terms.at(-1) ?? [];
  const same = (a?: TermPosition, b?: TermPosition) =>
    JSON.stringify(a) === JSON.stringify(b);
  return [...new Set([...first, ...last].map((position) => position.key))]
    .map((key) => ({
      key,
      before: first.find((position) => position.key === key),
      after: last.find((position) => position.key === key),
    }))
    .filter(({ before, after }) => !same(before, after));
}

const amount = (minor: number, unit: string): Amount => ({ minor, unit });

type Json = Record<string, any>;

/** The rows of `/api/merchant/commerce/records/{kind}` in the shared columns. */
export function readRecords(kind: RecordKind, page: Json): RecordList {
  const order = (id: string | null | undefined) =>
    id ? { order: (page.orderNumbers?.[id] as string | null) ?? id } : {};
  const row = (r: Json): RecordRow => {
    switch (kind) {
      case "agreements":
        return {
          id: r.agreementId,
          // The version the offer was published as; the record itself names the terms of this one order.
          name: r.model
            ? `${r.model.id}@${r.model.version}`
            : `${r.modelId}@${r.modelVersion}`,
          state: r.status,
          ...order(r.orderId),
          count: { value: r.openObligations },
          agreement: r.agreementId,
          ready: r.ready?.length ?? 0,
        };
      case "rentals":
        return {
          id: r.id,
          name: r.resourceKey,
          state: r.state,
          ...order(r.orderId),
          period: {
            startsAt: r.startsAt ?? undefined,
            endsAt: r.dueAt ?? undefined,
          },
          ...(r.currency ? { amount: amount(r.depositMinor, r.currency) } : {}),
        };
      case "reservations":
        return {
          id: r.id,
          name: r.resourceKey,
          state: r.state,
          ...order(r.orderId),
          period: { startsAt: r.startsAt, endsAt: r.endsAt },
          count: { value: r.quantity },
        };
      case "entitlements":
        return {
          id: r.id,
          name: r.title || String(r.subjectId).split(":").at(-1) || r.subjectId,
          state: r.state,
          ...order(r.orderId),
          period: { endsAt: r.validUntil ?? undefined },
          count: { value: r.usedCount, of: r.maxUses ?? undefined },
        };
      case "splits":
        return {
          id: r.orderId,
          name: (r.shares as Json[]).map((share) => share.partyId).join(", "),
          state: r.state,
          ...order(r.orderId),
          amount: amount(r.grossMinor, r.currency),
        };
    }
  };
  return { rows: (page.elements ?? []).map(row), total: page.total ?? 0 };
}

export const readUsage = (pages: Json[]): UsageList => ({
  total: pages[0]?.total ?? 0,
  chargesWithheld: !!pages[0]?.withheld?.includes("amounts"),
  rows: pages
    .flatMap((page) => page.elements ?? [])
    .map((r: Json) => ({
      subscriptionId: r.subscriptionId,
      periodKey: r.periodKey,
      unit: r.meterUnit ?? "",
      consumed: r.totalUnits,
      billed: r.state === "rated",
      ...(r.includedUnits === null || r.includedUnits === undefined
        ? {}
        : { included: r.includedUnits }),
      ...(r.totalMinor !== null && r.totalMinor !== undefined && r.currency
        ? { charge: amount(r.totalMinor, r.currency) }
        : {}),
    })),
});

/** The answer of `/api/merchant/commerce/agreements/{id}`, whose facts live in the projection of the kernel. */
export function readAgreement(answer: Json): AgreementView {
  const projection: Json = answer.kernelProjection ?? {};
  const agreement: Json | undefined = projection.agreement;
  if (!agreement) throw Error(`Agreement ${answer.agreementId} has no terms`);
  const nodes = (projection.obligations ?? []) as [string, Json][];
  const dutyOf = (id: string) => {
    const node = nodes.find(([key]) => key === id)?.[1];
    return { key: node?.nodeKey ?? id, type: node?.typeUri ?? id };
  };
  const keyOf = (id: string) => dutyOf(id).key;
  const open = (key: string) =>
    nodes.some(
      ([id, node]) =>
        (id === key || node.nodeKey === key) &&
        (node.state === "ready" || node.state === "pending"),
    );
  const due: Record<string, number> = projection.agreed?.dueDates ?? {};
  return {
    id: agreement.id,
    ...(answer.orderId ? { orderId: answer.orderId } : {}),
    offerId: agreement.offerId,
    model: agreement.modelLockId,
    state: agreement.state,
    revision: agreement.revision,
    parties: agreement.parties ?? [],
    duties: nodes.map(([id, node]) => ({
      id,
      key: node.nodeKey,
      type: node.typeUri,
      state: node.state,
      waitsFor: ((projection.edges ?? []) as Json[])
        .filter((edge) => edge.toNode === id || edge.toNode === node.nodeKey)
        .map((edge) => String(edge.fromNode))
        .filter(open)
        .map(keyOf),
      ...(due[node.nodeKey] ? { dueAt: due[node.nodeKey] } : {}),
    })),
    terms: ((projection.agreed?.terms ?? []) as Json[]).map((version) => {
      const { currency, positions, taxBasis } = version.terms as Json;
      return (positions as Json[]).map((position): TermPosition =>
        position.tariff
          ? {
              key: position.key,
              taxBps: position.taxBps,
              tariff: {
                currency: currency.code,
                taxBasis,
                ...position.tariff,
              },
            }
          : {
              key: position.key,
              quantity: position.amount.quantity,
              unit: amount(position.amount.unitMinor, currency.code),
              tax: amount(position.amount.taxMinor, currency.code),
              total: amount(position.amount.totalMinor, currency.code),
            },
      );
    }),
    events: ((projection.attestations ?? []) as Json[])
      .map((event) => ({
        id: event.id,
        type: event.attestationType,
        duty: dutyOf(event.obligationId),
        at: event.recordedAt,
        by: event.attesterPrincipalId,
      }))
      .sort((a, b) => a.at.localeCompare(b.at)),
  };
}

/** Accounts whose credit is their size: what is owed to somebody and what was earned. The ledger counts debits positive. */
const CREDIT_KINDS = ["payable", "revenue"];

/** The result of `read_ledger_statement`. */
export const readStatement = (result: Json): Statement => ({
  accounts: ((result.accounts ?? []) as Json[]).map((account) => ({
    id: account.id,
    kind: account.accountKind,
    holder: account.holderRef,
    balance: amount(
      CREDIT_KINDS.includes(account.accountKind)
        ? 0 - account.balanceMinor
        : account.balanceMinor,
      account.unit,
    ),
  })),
  transactions: ((result.transactions ?? []) as Json[]).map((transaction) => {
    const debits = (transaction.entries as Json[]).filter(
      (entry) => entry.side === "debit",
    );
    return {
      id: transaction.id,
      description: transaction.description,
      moved: [...new Set(debits.map((entry) => entry.unit as string))].map(
        (unit) =>
          amount(
            debits
              .filter((entry) => entry.unit === unit)
              .reduce((sum, entry) => sum + entry.amountMinor, 0),
            unit,
          ),
      ),
    };
  }),
});

export const readOrder = (order: Json): OrderHistory => ({
  id: order.id,
  revision: order.revision,
  events: ((order.activity ?? []) as Json[]).map((event) => ({
    id: event.id,
    kind: event.kind,
    actor: event.actor,
    actorName: event.actorName ?? null,
    data: event.data ?? {},
    at: event.createdAt,
  })),
  workflow: order.workflow ?? {},
});

/** The quote a receipt of `request_quote` carries; every other receipt has none. */
export function readQuote(result: Json | undefined): Quote | null {
  const quote: Json | undefined = result?.quote;
  if (!quote?.id) return null;
  const unit = String(quote.currency);
  const output: Json = quote.valuationOutput ?? {};
  return {
    id: quote.id,
    offerId: quote.offerId,
    total: amount(quote.totalMinor, unit),
    tax: amount(output.taxMinor ?? 0, unit),
    validUntil: quote.expiresAtEpochSecs,
    lines: ((output.lines ?? []) as Json[]).map((line) => ({
      id: line.lineId,
      quantity: line.quantity,
      unit: amount(line.unitMinor, line.unit ?? unit),
      total: amount(line.totalMinor, line.unit ?? unit),
    })),
  };
}
