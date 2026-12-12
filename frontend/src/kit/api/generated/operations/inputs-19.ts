/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs19 {
  "merchant.operations.launch": {
    approve: true;
    digest: string;
    permissions: Array<string>;
    source: JsonValue;
  };
  "merchant.operations.run": {
    approve?: true;
    digest?: string;
    preflight?: { business: JsonValue; requireAll: boolean };
    program?: JsonValue;
    requestId: string;
    source?: JsonValue;
  };
  "merchant.operations.simulate": {
    approve: true;
    digest: string;
    program: {
      maxCalls: number;
      scope: string;
      steps: Array<{
        arguments: JsonValue;
        bindings?: Array<{ from: number; source: string; target: string }>;
        name: string;
      }>;
      version: 1;
    };
  };
  "merchant.operations.check": {
    steps: Array<{ arguments?: JsonValue; name: string }>;
  };
}
