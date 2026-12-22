/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs21 {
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
  "commerce.eis.accept_amendment": {
    agreementId: string;
    amendmentId: string;
    approvalDigest?: string | null;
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
    buyerAccountId?: string | null;
    currency?: string | null;
    periodKey: string;
    sellerAccountId?: string | null;
    taxBps?: number | null;
    unitMinorPerUnit?: number | null;
    valuationPortId?: string | null;
  };
  "commerce.eis.approve_mandate_action": {
    approvalDigest: string;
    mandateId: string;
  };
  "commerce.eis.reconcile_effect": {
    approvalDigest?: string | null;
    effectId: string;
  };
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
  "merchant.operations.list": {
    includeUnavailable?: boolean;
    names?: Array<string>;
  };
  "merchant.operations.check": {
    steps: Array<{ arguments?: JsonValue; name: string }>;
  };
  "merchant.operations.index": {
    kind?: "native" | "local" | "app";
    limit?: number;
    module?: string;
    offset?: number;
    operation?: string;
  };
}
