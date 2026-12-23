/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
export interface Inputs23 {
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
