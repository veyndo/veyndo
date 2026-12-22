/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs7 {
  "knowledge.source.edit": {
    content?: string;
    id?: string;
    kind?:
      | "document"
      | "datasheet"
      | "manual"
      | "care"
      | "faq"
      | "shipping"
      | "returns"
      | "warranty"
      | "brand"
      | "guidance";
    locale?: string;
    productId?: string | null;
    revision?: number;
    title?: string;
    translations?: Record<
      string,
      { content?: string | null; title?: string | null }
    >;
  };
  "knowledge.source.visibility": {
    approve?: boolean;
    id?: string;
    revision?: number;
    visibility?: "private" | "public";
  };
  "knowledge.source.archive": {
    approve?: boolean;
    archived?: boolean;
    id?: string;
    revision?: number;
  };
  "cart.create": { session?: string };
  "cart.replace": {
    cartToken?: string;
    items: Array<{ id: string; quantity: number } & Record<string, JsonValue>>;
    revision: number;
  };
  "cart.quote": { cartToken?: string };
  "cart.offer": { cartToken?: string };
  "offer.verify": { payloadBase64: string; signature: string };
  "checkout.complete": { cartToken?: string; idempotency_key: string };
  "merchant.plan": { instruction: string };
  "merchant.apply": { approve: boolean; task_id: string };
  "merchant.orders": {
    after?: string;
    appFilter?: string;
    channelId?: string;
    customer?: string;
    deliveryState?: string;
    direction?: "asc" | "desc";
    from?: string;
    limit?: number;
    paymentState?: string;
    query?: string;
    sort?: "created" | "number" | "customer" | "total" | "state";
    state?: string;
    to?: string;
  };
}
