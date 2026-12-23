/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs20 {
  "commerce.models.compile": {
    bindApps?: Array<{ app: string; version?: string }>;
    composeProfiles?: Array<
      {
        billingPeriods?: Record<
          string,
          "day" | "week" | "month" | "quarter" | "year"
        >;
        id: string;
        products?: Record<string, string>;
        resources?: Array<
          { lineId: string; resourceKey: string } & Record<string, JsonValue>
        >;
        tariffs?: Record<
          string,
          {
            baseMinor?: number;
            capMinor?: number;
            currency?: string;
            includedUnits?: number;
            minorPerUnit: number;
            taxBasis?: "net" | "gross";
            unit: string;
          }
        >;
        version: string;
      } & Record<string, JsonValue>
    >;
    definitions: Array<JsonValue>;
    previewOnly?: boolean;
    relations?: Array<{
      from: string;
      kind: "depends_on" | "parallel";
      to: string;
    }>;
    reviewedDigest?: string;
    rootId: string;
    versionReq?: string;
  } & Record<string, JsonValue>;
  "commerce.offers.list": JsonValue;
  "commerce.offers.revise": {
    accessTerms?: Record<string, { days?: number; maxUses?: number }>;
    currency?: string;
    expectedVersion?: number;
    offerId: string;
    priceProducts?: Record<string, string>;
    taxBps?: number;
    unitMinor?: number;
  };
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
}
