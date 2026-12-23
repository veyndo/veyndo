/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs17 {
  "pos.detail": {
    after?: string;
    cartToken?: string;
    channelId: string;
    productId: string;
  };
  "pos.currency": {
    cartToken: string;
    channelId: string;
    currency: string;
    revision: number;
  };
  "pos.coupons": {
    cartToken: string;
    channelId: string;
    codes: Array<string>;
    revision: number;
  };
  "pos.create": { channelId: string };
  "pos.cart": { cartToken: string; channelId: string };
  "pos.replace": {
    add?: Array<{
      id: string;
      offer?: {
        charge: {
          included?: number;
          kind: string;
          period?: string;
          schedule?: string;
          timing?: string;
          unit?: string;
        };
        commitment: { code?: string; kind: string };
        lineId: string;
        offerId: string;
        offerVersion: number;
        subject: {
          id: string;
          resourceType: string;
          source: string;
          tenant: string;
          version: string;
        };
        term?: { endEpochSecs: number; startEpochSecs: number };
      };
      quantity: number;
    }>;
    cartToken: string;
    channelId: string;
    items?: Array<{
      id: string;
      offer?: {
        charge: {
          included?: number;
          kind: string;
          period?: string;
          schedule?: string;
          timing?: string;
          unit?: string;
        };
        commitment: { code?: string; kind: string };
        lineId: string;
        offerId: string;
        offerVersion: number;
        subject: {
          id: string;
          resourceType: string;
          source: string;
          tenant: string;
          version: string;
        };
        term?: { endEpochSecs: number; startEpochSecs: number };
      };
      quantity: number;
    }>;
    revision: number;
  };
  "pos.select": {
    cartToken: string;
    channelId: string;
    checkout: JsonValue;
    revision: number;
  };
  "pos.accept": {
    cartToken: string;
    channelId: string;
    digitalImmediate: boolean;
    policyVersion: string;
    terms: boolean;
  };
  "pos.complete": {
    cartToken: string;
    channelId: string;
    requestKey: string;
    revision: number;
    tenderMinor?: string;
    totalMinor: string;
  };
  "pos.held": { channelId: string };
  "pos.sales": { channelId: string };
  "b2b.company.create": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
}
