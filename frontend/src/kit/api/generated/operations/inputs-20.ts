/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs20 {
  "commerce.records.list": {
    after?: string;
    endsBefore?: number;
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
    state?: string;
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
      timeEpochSecs: number;
      unitMinor: number;
      usageUnits: number;
    } & Record<string, JsonValue>;
    valuationPortId?: string | null;
  };
  "commerce.eis.commit_agreement": {
    allocationIds?: Array<string>;
    approvalDigest?: string | null;
    buyerAccountId?: string | null;
    ledgerTransaction?: JsonValue | null;
    partyIds?: Array<string>;
    quoteId: string;
    sellerAccountId?: string | null;
    skipInitialLedger?: boolean | null;
  };
  "commerce.eis.propose_amendment": {
    agreementId: string;
    amendmentId?: string | null;
    deltaDag?: JsonValue | null;
    deltaLedger?: JsonValue | null;
    reason: string;
  };
}
