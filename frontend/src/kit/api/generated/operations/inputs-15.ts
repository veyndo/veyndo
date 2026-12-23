/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs15 {
  "studio.workspace.view.delete": { id: string; revision: number };
  "merchant.package.preview": {
    business: {
      card?: {
        description?: Record<string, string>;
        license: string;
        title: Record<string, string>;
      };
      decisions?: Record<string, Array<JsonValue>>;
      name: string;
      publisher: string;
      together?: Array<"freeText" | "terms">;
      version?: string;
      with?: Array<string>;
      without?: Array<string>;
    };
  };
  "merchant.package.export": {
    approve: boolean;
    business: {
      card?: {
        description?: Record<string, string>;
        license: string;
        title: Record<string, string>;
      };
      decisions?: Record<string, Array<JsonValue>>;
      name: string;
      publisher: string;
      together?: Array<"freeText" | "terms">;
      version?: string;
      with?: Array<string>;
      without?: Array<string>;
    };
    digest: string;
  };
  "merchant.package.review": { files: Record<string, string>; id: string };
  "merchant.package.import": {
    approve: boolean;
    approved?: Array<string>;
    digest: string;
    files: Record<string, string>;
    id: string;
    inputs?: Record<string, string>;
  };
  "merchant.import.inspect": {
    details?: boolean;
    options: {
      acknowledgedWarnings?: Array<string>;
      channelId?: string;
      customerGroup?: string;
      destinationDigest?: string;
      locale?: string;
      sourcePriceBasis?: "gross" | "net";
      taxRate?: number;
    };
    record: {
      data: JsonValue;
      kind:
        | "products"
        | "categories"
        | "pages"
        | "customers"
        | "orders"
        | "assets"
        | "reviews"
        | "coupons";
      source: string;
      sourceId: string;
      sourceShop: string;
      version: 1;
      warnings: Array<string>;
    };
  };
  "merchant.import.record": {
    approve: boolean;
    assetChunks?: Array<string>;
    options: {
      acknowledgedWarnings?: Array<string>;
      channelId?: string;
      customerGroup?: string;
      destinationDigest?: string;
      locale?: string;
      sourcePriceBasis?: "gross" | "net";
      taxRate?: number;
    };
    record: {
      data: JsonValue;
      kind:
        | "products"
        | "categories"
        | "pages"
        | "customers"
        | "orders"
        | "assets"
        | "reviews"
        | "coupons";
      source: string;
      sourceId: string;
      sourceShop: string;
      version: 1;
      warnings: Array<string>;
    };
  };
  "merchant.customer.creation": JsonValue;
  "merchant.customer.create": {
    additionalAddresses?: Array<JsonValue>;
    billingAddress: JsonValue;
    customerGroup: string;
    email: string;
    profile: JsonValue;
    requestKey: string;
    shippingAddress?: JsonValue | null;
  };
  "merchant.order.context": { channelId: string; locale?: string };
  "merchant.order.review": {
    channelId: string;
    checkout: JsonValue;
    codes?: Array<string>;
    currency: string;
    customerId: string;
    items: Array<{ id: string; quantity: number }>;
    locale: string;
  };
  "merchant.order.complete": {
    approve: boolean;
    cartToken: string;
    channelId: string;
    customerAcknowledgement: boolean;
    digitalImmediate: boolean;
    locale: string;
    policyVersion: string;
    requestKey: string;
    revision: number;
    terms: boolean;
    totalMinor: string;
  };
}
