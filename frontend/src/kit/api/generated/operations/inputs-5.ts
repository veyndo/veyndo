/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs5 {
  "merchant.receipt.create": {
    deliveryIndex?: number;
    id: string;
    kind: "invoice" | "delivery_note" | "cancellation";
    locale: "en" | "de" | "fr" | "es";
    referenceId?: string;
    requestKey: string;
    revision: number;
  };
  "merchant.custom.types": {
    resource?:
      | "product"
      | "variant"
      | "category"
      | "customer"
      | "cart"
      | "order"
      | "line-item";
  };
  "merchant.custom.type.save": {
    definition: JsonValue;
    id?: string;
    revision?: number;
  };
  "merchant.custom.values": {
    id: string;
    resource:
      "product" | "variant" | "category" | "customer" | "cart" | "order";
  };
  "merchant.custom.values.set": {
    fields?: JsonValue;
    id: string;
    lineItem?: string;
    resource:
      "product" | "variant" | "category" | "customer" | "cart" | "order";
    revision?: number;
    type: string | null;
  };
  "merchant.custom.search": {
    after?: string;
    filter: Array<
      { field: string; value: JsonValue } & Record<string, JsonValue>
    >;
    limit?: number;
    resource:
      "product" | "variant" | "category" | "customer" | "cart" | "order";
    type: string;
  };
  "developer.archive": { app: string; approve: boolean; archived: boolean };
  "developer.builds": JsonValue;
  "developer.import": {
    current?: JsonValue;
    environment: string;
    manifest: JsonValue;
    parent?: string;
    prompt: string;
    summary: JsonValue;
  };
  "developer.stage": {
    approve: boolean;
    buildId: string;
    contractDigest?: string;
    digest: string;
  };
  "developer.task": {
    agent: string;
    context?: {
      channel: "*";
      language: string;
      selected: string;
      view: string;
    };
    environment: string;
    manifest?: JsonValue;
    parent?: string;
    prompt: string;
    references?: { images?: Array<string>; urls?: Array<string> };
  };
  "catalog.search": {
    after?: string;
    category?: string;
    categoryId?: string;
    ids?: Array<string>;
    limit?: number;
    query?: string;
    search?: string;
  };
}
