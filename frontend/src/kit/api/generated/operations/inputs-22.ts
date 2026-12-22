/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs22 {
  "merchant.operations.list": {
    includeUnavailable?: boolean;
    names?: Array<string>;
  };
  "merchant.operations.check": {
    steps: Array<{ arguments?: JsonValue; name: string }>;
  };
  "merchant.operations.index": {
    availability?: "native" | "active" | "inactive" | "installable" | "shared";
    kind?: "native" | "local" | "app";
    limit?: number;
    module?: string;
    need?: string;
    offset?: number;
    operation?: string;
  };
}
