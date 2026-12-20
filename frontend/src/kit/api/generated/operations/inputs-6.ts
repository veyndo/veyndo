/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs6 {
  "catalog.detail": { after?: string; limit?: number; productId: string };
  "checkout.options": { cartToken?: string };
  "checkout.select": {
    cartToken?: string;
    checkout: {
      address?: JsonValue | null;
      billingAddress?: JsonValue | null;
      billingAddressId?: string | null;
      country?: string;
      customerEmail?: string | null;
      paymentMethodId?: string;
      shippingAddressId?: string | null;
      shippingMethodId?: string;
    };
    revision: number;
  };
  "knowledge.graph": JsonValue;
  "knowledge.search": { query?: string };
  "knowledge.external": { query?: string };
  "knowledge.product": { id?: string };
  "knowledge.workspace": {
    after?: string;
    archived?: boolean;
    kind?: string;
    query?: string;
  };
  "knowledge.preview": {
    audience?: "customer" | "merchant";
    productId?: string;
    query?: string;
  };
  "knowledge.source.detail": { id?: string };
  "knowledge.source.create": {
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
}
