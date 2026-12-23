/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs21 {
  "commerce.agreements.bind": {
    agreementId?: string;
    compiledDigest: string;
    modelId: string;
    modelVersion: string;
    openObligations: number;
  } & Record<string, JsonValue>;
  "commerce.agreements.settle": {
    agreementId: string;
    obligation?: string;
    revision: number;
  } & Record<string, JsonValue>;
  "commerce.capacity.pool.save": {
    resourceKey: string;
    totalCapacity: number;
    unit?: string;
  } & Record<string, JsonValue>;
  "commerce.capacity.reserve": {
    cartId?: string;
    endsAt: number;
    id?: string;
    orderId?: string;
    quantity: number;
    resourceKey: string;
    startsAt: number;
  } & Record<string, JsonValue>;
  "commerce.capacity.release": { id: string } & Record<string, JsonValue>;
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
}
