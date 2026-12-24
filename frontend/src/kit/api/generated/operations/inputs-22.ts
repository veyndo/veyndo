/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs22 {
  "commerce.entitlements.grant": {
    holderId: string;
    maxUses?: number;
    orderId: string;
    paid?: boolean;
    subjectId: string;
  } & Record<string, JsonValue>;
  "commerce.entitlements.transition": {
    action: "activate" | "redeem" | "renew" | "suspend" | "revoke";
    id: string;
    newValidUntil?: number;
    revision: number;
  } & Record<string, JsonValue>;
  "commerce.rentals.create": {
    allocationId?: string;
    depositMinor: number;
    endsAt?: number;
    orderId: string;
    resourceKey: string;
    startsAt?: number;
  } & Record<string, JsonValue>;
  "commerce.rentals.transition": {
    action: "handover" | "return_clean" | "claim_damage" | "close";
    damageMinor?: number;
    id: string;
    revision: number;
  } & Record<string, JsonValue>;
  "commerce.metering.record": {
    externalEventId: string;
    meterUnit: string;
    periodKey: string;
    quantity: number;
    source: string;
    subscriptionId: string;
  } & Record<string, JsonValue>;
  "commerce.metering.rate": {
    approvalDigest?: string | null;
    periodKey: string;
    subscriptionId: string;
  };
  "commerce.splits.record": { orderId: string; split: JsonValue } & Record<
    string,
    JsonValue
  >;
  "commerce.splits.release": {
    orderId: string;
    partyId: string;
    preview?: boolean;
    revision: number;
    setOffMinor?: number;
  } & Record<string, JsonValue>;
  "commerce.splits.recover": {
    amountMinor: number;
    id: string;
    orderId: string;
    partyId: string;
    reference?: string;
    revision: number;
  };
  "commerce.splits.refund": {
    orderId: string;
    refundMinor: number;
    revision: number;
  } & Record<string, JsonValue>;
  "commerce.usage.payment.record": {
    amountMinor: number;
    kind: "paid" | "refunded";
    orderId: string;
    periodKey: string;
    receipt: string;
  };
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
}
