/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs14 {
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
  "merchant.site.commands": {
    commands: Array<JsonValue>;
    decision?: { accepted?: Array<string>; rejected?: Array<string> } & Record<
      string,
      JsonValue
    >;
    id: string;
    revision: number;
    taskId?: string;
  };
  "merchant.reports.read": {
    channel?: string | null;
    channelType?: "all" | "storefront" | "headless" | "marketplace" | "pos";
    compare?: boolean;
    currency?: string | null;
    from?: string | null;
    interval?: "auto" | "day" | "week" | "month" | "year";
    period?:
      | "today"
      | "yesterday"
      | "week"
      | "last7"
      | "last30"
      | "last90"
      | "month"
      | "lastMonth"
      | "year"
      | "lastYear"
      | "all"
      | "custom";
    timezone?: string;
    to?: string | null;
  };
  "studio.workspace.work.read": JsonValue;
  "studio.workspace.read": JsonValue;
  "studio.workspace.save": { data: JsonValue; revision: number };
  "studio.workspace.views": JsonValue;
  "studio.workspace.view.sources": JsonValue;
  "studio.workspace.view.read": {
    after?: string;
    id: string;
    limit?: number;
    zone?: string;
  };
  "studio.workspace.view.preview": {
    after?: string;
    definition: {
      actions?: Array<string>;
      columns: Array<string>;
      filter?: JsonValue;
      order?: { by: string; direction?: "asc" | "desc" };
      source: string;
    };
    limit?: number;
    zone?: string;
  };
  "studio.workspace.view.save": {
    definition: {
      actions?: Array<string>;
      columns: Array<string>;
      filter?: JsonValue;
      order?: { by: string; direction?: "asc" | "desc" };
      source: string;
    };
    id: string;
    revision: number;
    sharedRole?: string | null;
    titles: Record<string, string>;
  };
}
