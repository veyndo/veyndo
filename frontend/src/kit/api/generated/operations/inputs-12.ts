/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs12 {
  "checkout.payment.methods": JsonValue;
  "checkout.payment.method.revoke": {
    approve: boolean;
    id: string;
    requestKey: string;
  };
  "checkout.payment.instructions": { id: string };
  "merchant.payment.instructions": { id: string };
  "merchant.payment": {
    amountMinor?: number;
    approve: boolean;
    captureId?: string;
    finalCapture?: boolean;
    id: string;
    operation:
      "capture" | "authorize" | "void" | "refund" | "reconcile" | "cancel";
    requestKey: string;
  };
  "merchant.payment.details": { id: string };
  "merchant.payment.providers": JsonValue;
  "merchant.payment.onboarding": {
    approve?: boolean;
    channel?: string;
    country?: string;
    environment?: "sandbox" | "live" | "simulation" | "contract-fixture";
    id?: string;
    operation?: "start" | "status" | "disconnect";
    requestKey?: string;
  };
  "catalog.lookup": {
    country?: string;
    limit?: number;
    postalCode?: string;
    productId: string;
  };
  "checkout.continue": { cartToken?: string };
  "account.orders": { after?: string; query?: string };
  "account.reorder": {
    cartToken?: string;
    lineItemId?: string;
    orderId: string;
    quantity?: number;
  };
}
