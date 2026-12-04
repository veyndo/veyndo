/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs12 {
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
  "account.profile": JsonValue;
  "merchant.app.history": {
    app: string;
    approve?: boolean;
    entity: string;
    id: string;
    revision?: number;
    version?: number;
  };
  "merchant.app.restore": {
    app: string;
    approve: boolean;
    entity: string;
    id: string;
    revision: number;
    version: number;
  };
  "merchant.site.task": {
    agent?: "codex" | "claude_code";
    id: string;
    instruction: string;
    revision: number;
    selected?: string;
  };
  "merchant.site.propose": {
    fields: JsonValue;
    id: string;
    instruction: string;
    revision: number;
    selected?: string;
    summary?: string;
  };
  "merchant.site.plan": {
    content?: boolean;
    id: string;
    images?: Array<string>;
    instruction: string;
    revision: number;
    selected?: string;
    structure?: boolean;
    style?: boolean;
    urls?: Array<string>;
  };
  "merchant.site.apply": { approve: boolean; taskId: string };
  "merchant.site.edit": {
    breakpoint?: "base" | "tablet" | "mobile";
    id: string;
    instruction: string;
    language?: string;
    mode?: "edit" | "create";
    revision: number;
    selection?: Array<string>;
    variants?: number;
  };
}
