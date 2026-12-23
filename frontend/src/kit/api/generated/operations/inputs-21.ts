/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs21 {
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
    approvalDigest?: string | null;
    deltaDag?: JsonValue | null;
    deltaLedger?: JsonValue | null;
    reason: string;
    terms?: JsonValue | null;
  };
  "commerce.eis.accept_amendment": {
    agreementId: string;
    amendmentId: string;
    approvalDigest?: string | null;
    proposalDigest: string;
  };
  "commerce.eis.submit_attestation": {
    agreementId: string;
    approvalDigest?: string | null;
    attestationType: string;
    evidence?: JsonValue;
    obligationId: string;
    outboxEffect?: JsonValue | null;
    proofDigest: string;
  };
  "commerce.eis.record_meter_reading": {
    agreementId: string;
    meterKey: string;
    periodKey: string;
    quantity: number;
    unit: string;
  };
  "commerce.eis.close_billing_period": {
    agreementId: string;
    approvalDigest?: string | null;
    periodKey: string;
  };
  "commerce.eis.approve_mandate_action": {
    approvalDigest: string;
    mandateId: string;
    ttlSeconds?: number | null;
  };
  "commerce.eis.reconcile_effect": { effectId: string };
  "merchant.project.resolve": {
    desired: {
      capabilities: Array<{ id: string; provider?: string; version: string }>;
      format: 1;
    };
    expectedLockSha256?: string;
    previous?: {
      capabilities: Array<{ id: string; provider?: string; version: string }>;
      format: 1;
    };
  };
}
