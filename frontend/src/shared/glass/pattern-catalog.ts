/** The interface patterns of the generated surfaces: their category, the records each one shows, and the task tokens of the server they answer. */
import type { PatternTextKey } from "../i18n/pattern-i18n";

/** The records a pattern reads; the loader requests only those the shown patterns name. */
export type PatternSource =
  | "offers"
  | "product"
  | "windows"
  | "reservations"
  | "records"
  | "agreements"
  | "agreement"
  | "statement"
  | "order"
  | "usage"
  | "totals"
  | "approvals"
  | "quote";

type Entry = { category: PatternTextKey; sources: readonly PatternSource[] };

/**
 * Every pattern with a source in the product. A picker for the person in charge is not among them: no record of the
 * product names one, so it could never show or store anything.
 */
export const PATTERNS = {
  search_bar: { category: "cat_discover", sources: ["offers"] },
  facet_filter: { category: "cat_discover", sources: ["offers"] },
  card_grid: { category: "cat_discover", sources: ["offers"] },
  comparison_table: { category: "cat_compare", sources: ["offers"] },
  alternative_picker: { category: "cat_compare", sources: ["offers"] },
  diff_summary: { category: "cat_compare", sources: ["agreement"] },
  variant_selector: { category: "cat_select", sources: ["offers", "product"] },
  option_configurator: { category: "cat_select", sources: [] },
  quantity_stepper: { category: "cat_select", sources: [] },
  availability_calendar: { category: "cat_availability", sources: ["windows"] },
  time_slot_picker: {
    category: "cat_availability",
    sources: ["windows", "offers"],
  },
  occupancy_schedule: { category: "cat_availability", sources: ["windows"] },
  price_breakdown: {
    category: "cat_pricing",
    sources: ["offers", "agreement"],
  },
  tariff_comparison: { category: "cat_pricing", sources: ["offers"] },
  discount_preview: { category: "cat_pricing", sources: ["offers", "product"] },
  quote_review: { category: "cat_agreements", sources: ["quote"] },
  consent_acceptance: { category: "cat_agreements", sources: ["quote"] },
  amendment_editor: { category: "cat_agreements", sources: ["agreement"] },
  data_table: { category: "cat_admin", sources: ["records"] },
  detail_drawer: { category: "cat_admin", sources: ["agreement"] },
  bulk_action_bar: { category: "cat_admin", sources: [] },
  kanban_board: { category: "cat_planning", sources: ["agreements"] },
  lifecycle_timeline: { category: "cat_planning", sources: ["agreement"] },
  resource_planner: { category: "cat_planning", sources: ["reservations"] },
  kpi_stat_strip: { category: "cat_analytics", sources: ["totals"] },
  trend_chart: { category: "cat_analytics", sources: ["usage"] },
  variance_report: { category: "cat_analytics", sources: ["usage"] },
  approval_queue: { category: "cat_workflows", sources: ["approvals"] },
  task_checklist: { category: "cat_workflows", sources: ["agreement"] },
  progress_stepper: { category: "cat_workflows", sources: ["agreement"] },
  invoice_ledger: { category: "cat_billing", sources: ["statement"] },
  credit_balance: { category: "cat_billing", sources: ["statement"] },
  usage_meter: { category: "cat_billing", sources: ["usage"] },
  comment_thread: { category: "cat_collaboration", sources: ["order"] },
  audit_history: { category: "cat_collaboration", sources: ["order"] },
} as const satisfies Record<string, Entry>;

export type UniversalPatternId = keyof typeof PATTERNS;
export const PATTERN_IDS = Object.keys(PATTERNS) as UniversalPatternId[];

/** The patterns that answer each token a task of the server carries. What belongs to one agreement comes with the list it is chosen from. */
const TOKEN_PATTERNS: Record<string, readonly UniversalPatternId[]> = {
  discovery: ["search_bar", "facet_filter", "card_grid", "comparison_table"],
  allocation: [
    "availability_calendar",
    "time_slot_picker",
    "occupancy_schedule",
    "resource_planner",
    "quantity_stepper",
  ],
  valuation: [
    "alternative_picker",
    "variant_selector",
    "option_configurator",
    "price_breakdown",
    "tariff_comparison",
    "discount_preview",
    "quote_review",
  ],
  settlement: [
    "data_table",
    "invoice_ledger",
    "credit_balance",
    "consent_acceptance",
  ],
  approval: [
    "approval_queue",
    "data_table",
    "diff_summary",
    "amendment_editor",
  ],
  fulfillment: [
    "data_table",
    "detail_drawer",
    "task_checklist",
    "progress_stepper",
    "lifecycle_timeline",
  ],
  metering: ["usage_meter", "trend_chart", "variance_report"],
  entitlement: ["data_table", "kpi_stat_strip"],
  identity: ["data_table", "audit_history", "comment_thread"],
  process: ["kpi_stat_strip", "kanban_board", "bulk_action_bar"],
};

export type DerivedPatterns = {
  patterns: UniversalPatternId[];
  /** Tokens without a pattern; the surface names them instead of leaving a gap. */
  unknown: string[];
};

/** The patterns the tasks of a surface call for, each once, by token or by pattern name. */
export function derivePatternsFromTasks(
  tasks: ReadonlyArray<{ pattern?: string }>,
): DerivedPatterns {
  const patterns = new Set<UniversalPatternId>();
  const unknown = new Set<string>();
  for (const task of tasks) {
    const token = (task.pattern ?? "").trim().toLowerCase();
    if (!token) continue;
    if (Object.hasOwn(PATTERNS, token))
      patterns.add(token as UniversalPatternId);
    else if (Object.hasOwn(TOKEN_PATTERNS, token))
      TOKEN_PATTERNS[token].forEach((id) => patterns.add(id));
    else unknown.add(token);
  }
  return { patterns: [...patterns], unknown: [...unknown] };
}
