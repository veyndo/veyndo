/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs21 {
  "commerce.offers.withdraw": { expectedVersion?: number; offerId: string };
  "commerce.authority.check": JsonValue;
  "commerce.authority.take_over": JsonValue;
  "commerce.authority.switch": { strict: boolean };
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
}
