/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs20 {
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
  "commerce.reconcile": { openBalanceMinor?: number; orderId: string } & Record<
    string,
    JsonValue
  >;
  "commerce.tasks.plan": {
    channel: "agent" | "storefront" | "admin" | "embed";
    profileId: string;
  } & Record<string, JsonValue>;
  "commerce.tools.discover": {
    channel?: "agent" | "storefront" | "admin" | "embed";
    includeSchema?: boolean;
    profileId?: string;
    q?: string;
    state?: string;
    taskId?: string;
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
}
