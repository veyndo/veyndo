/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs20 {
  "commerce.reconcile": { openBalanceMinor?: number; orderId: string } & Record<
    string,
    JsonValue
  >;
  "commerce.tasks.plan": {
    channel: "agent" | "storefront" | "admin" | "embed";
    profileId: string;
  } & Record<string, JsonValue>;
  "commerce.tools.discover": { q?: string };
  "merchant.project.resolve": {
    desired: {
      capabilities: Array<{ id: string; provider?: string; version: string }>;
      format: 1;
    };
    expectedLockSha256?: string;
    previous?: {
      capabilities: Array<{ id: string; provider?: string; version: string }>;
      format: 1;
    };
  };
  "merchant.operations.list": {
    includeUnavailable?: boolean;
    names?: Array<string>;
  };
  "merchant.operations.check": {
    steps: Array<{ arguments?: JsonValue; name: string }>;
  };
}
