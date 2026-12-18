/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs19 {
  "commerce.quotes.receipt": { idempotencyKey: string; quoteId: string };
  "commerce.offers.publish": {
    compiledDigest: string;
    currency: string;
    lines: Array<JsonValue>;
    modelId: string;
    modelVersion: string;
    offerId: string;
    offerVersion: number;
    ttlSeconds: number;
  };
  "commerce.offers.quote": {
    holds?: Record<string, string>;
    offerId: string;
    offerVersion: number;
    quantity: number;
  };
  "commerce.quotes.accept": { idempotencyKey: string; quoteId: string };
  "commerce.models.compile": {
    definitions: Array<JsonValue>;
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
}
