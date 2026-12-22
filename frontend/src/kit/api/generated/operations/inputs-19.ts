/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs19 {
  "commerce.models.compile": {
    composeProfiles?: Array<
      {
        id: string;
        products?: Record<string, string>;
        resources?: Array<
          { lineId: string; resourceKey: string } & Record<string, JsonValue>
        >;
        version: string;
      } & Record<string, JsonValue>
    >;
    definitions: Array<JsonValue>;
    previewOnly?: boolean;
    reviewedDigest?: string;
    rootId: string;
    versionReq?: string;
  } & Record<string, JsonValue>;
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
    currency: string;
    meterUnit: string;
    periodKey: string;
    subscriptionId: string;
    tariff: JsonValue;
    tariffVersion: string;
  } & Record<string, JsonValue>;
}
