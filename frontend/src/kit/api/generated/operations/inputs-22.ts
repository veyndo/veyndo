/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs22 {
  "commerce.splits.release": {
    orderId: string;
    partyId: string;
    revision: number;
  } & Record<string, JsonValue>;
  "commerce.splits.refund": {
    orderId: string;
    refundMinor: number;
    revision: number;
  } & Record<string, JsonValue>;
  "commerce.records.list": {
    after?: string;
    direction?: "asc" | "desc";
    due?: "overdue" | "today" | "tomorrow" | "week";
    endsBefore?: number;
    endsFrom?: number;
    kind:
      | "rentals"
      | "entitlements"
      | "reservations"
      | "pools"
      | "usage"
      | "splits"
      | "agreements";
    limit?: number;
    model?: string;
    order?: string;
    query?: string;
    risk?: string;
    sort?: "created" | "start" | "end";
    state?: string;
    zone?: string;
  };
  "commerce.reconcile": { openBalanceMinor?: number; orderId: string } & Record<
    string,
    JsonValue
  >;
  "commerce.tasks.plan": {
    channel: "agent" | "storefront" | "admin" | "embed";
    profileId: string;
  } & Record<string, JsonValue>;
  "commerce.tools.discover": { q?: string };
  "commerce.eis.inspect_project_lock": JsonValue;
  "commerce.eis.discover_offers": { modelId?: string | null };
  "commerce.eis.inspect_action_space": { agreementId?: string | null };
  "commerce.eis.read_ledger_statement": {
    accountId?: string | null;
    agreementId?: string | null;
  };
  "commerce.eis.reserve_allocation": {
    poolId: string;
    quantity: number;
    slotEndSecs?: number | null;
    slotStartSecs?: number | null;
    ttlSeconds: number;
  };
  "commerce.eis.request_quote": {
    offerId: string;
    offerVersion: number;
    ttlSeconds?: number | null;
    valuationInput: {
      context?: JsonValue;
      currency: string;
      quantity: number;
      selectionKey: string;
      taxBps: number;
      timeEpochSecs?: number;
      unitMinor: number;
      usageUnits: number;
    } & Record<string, JsonValue>;
    valuationPortId?: string | null;
  };
}
