/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs19 {
  "commerce.capacity.pool.save": {
    resourceKey: string;
    totalCapacity: number;
    unit?: string;
  } & Record<string, JsonValue>;
  "commerce.capacity.reserve": {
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
    paid: boolean;
    subjectId: string;
  } & Record<string, JsonValue>;
  "commerce.entitlements.transition": {
    action: string;
    id: string;
    revision: number;
  } & Record<string, JsonValue>;
  "commerce.rentals.create": {
    allocationId?: string;
    depositMinor: number;
    orderId: string;
    resourceKey: string;
  } & Record<string, JsonValue>;
  "commerce.rentals.transition": {
    action: string;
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
    currency: string;
    meterUnit: string;
    periodKey: string;
    subscriptionId: string;
    tariff: JsonValue;
    tariffVersion: string;
  } & Record<string, JsonValue>;
  "commerce.splits.record": { orderId: string; split: JsonValue } & Record<
    string,
    JsonValue
  >;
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
}
