/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs12 {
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
  "merchant.site.commands": {
    commands: Array<JsonValue>;
    decision?: {
      accepted?: Array<string>;
      rejected?: Array<string>;
      [key: string]: JsonValue | undefined;
    };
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
}
