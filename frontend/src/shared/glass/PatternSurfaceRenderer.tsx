/** Real React renderer for Veyndo's 36 domain-agnostic UI patterns (`ui_generator.rs`) across 12 categories with zero business-model branches. */
import { useState } from "react";
import { Badge, Button, Checkbox, TextInput } from "../../kit/ui";
import type { HeadlessActionEntry } from "../../kit/api";
import { usePatternText, type PatternTextKey } from "../i18n/pattern-i18n";
import "./glass.css";

export const PATTERN_IDS = [
  "search_bar",
  "facet_filter",
  "card_grid",
  "comparison_table",
  "alternative_picker",
  "diff_summary",
  "variant_selector",
  "option_configurator",
  "quantity_stepper",
  "availability_calendar",
  "time_slot_picker",
  "occupancy_schedule",
  "price_breakdown",
  "tariff_comparison",
  "discount_preview",
  "quote_review",
  "consent_acceptance",
  "amendment_editor",
  "data_table",
  "detail_drawer",
  "bulk_action_bar",
  "kanban_board",
  "lifecycle_timeline",
  "resource_planner",
  "kpi_stat_strip",
  "trend_chart",
  "variance_report",
  "approval_queue",
  "task_checklist",
  "progress_stepper",
  "invoice_ledger",
  "credit_balance",
  "usage_meter",
  "comment_thread",
  "assignee_picker",
  "audit_history",
] as const;

export type UniversalPatternId = (typeof PATTERN_IDS)[number];

export type PatternSurfaceProps = {
  patterns: readonly UniversalPatternId[];
  actions: readonly HeadlessActionEntry[];
  onExecute?: (action: HeadlessActionEntry) => void;
  events?: readonly string[];
};

const PATTERN_CATEGORY: Record<UniversalPatternId, PatternTextKey> = {
  search_bar: "cat_discover",
  facet_filter: "cat_discover",
  card_grid: "cat_discover",
  comparison_table: "cat_compare",
  alternative_picker: "cat_compare",
  diff_summary: "cat_compare",
  variant_selector: "cat_select",
  option_configurator: "cat_select",
  quantity_stepper: "cat_select",
  availability_calendar: "cat_availability",
  time_slot_picker: "cat_availability",
  occupancy_schedule: "cat_availability",
  price_breakdown: "cat_pricing",
  tariff_comparison: "cat_pricing",
  discount_preview: "cat_pricing",
  quote_review: "cat_agreements",
  consent_acceptance: "cat_agreements",
  amendment_editor: "cat_agreements",
  data_table: "cat_admin",
  detail_drawer: "cat_admin",
  bulk_action_bar: "cat_admin",
  kanban_board: "cat_planning",
  lifecycle_timeline: "cat_planning",
  resource_planner: "cat_planning",
  kpi_stat_strip: "cat_analytics",
  trend_chart: "cat_analytics",
  variance_report: "cat_analytics",
  approval_queue: "cat_workflows",
  task_checklist: "cat_workflows",
  progress_stepper: "cat_workflows",
  invoice_ledger: "cat_billing",
  credit_balance: "cat_billing",
  usage_meter: "cat_billing",
  comment_thread: "cat_collaboration",
  assignee_picker: "cat_collaboration",
  audit_history: "cat_collaboration",
};

function patternLabelKey(id: UniversalPatternId): PatternTextKey {
  return `pat_${id}` as PatternTextKey;
}

export function PatternSurfaceRenderer({
  patterns,
  actions,
  onExecute,
  events = [],
}: PatternSurfaceProps) {
  const t = usePatternText();
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string>(
    actions[0]?.actionId ?? "",
  );
  const [qty, setQty] = useState(1);
  const [consent, setConsent] = useState(false);

  const normalized = query.trim().toLowerCase();
  const filtered = normalized
    ? actions.filter(
        (a) =>
          a.title.toLowerCase().includes(normalized) ||
          a.verb.toLowerCase().includes(normalized),
      )
    : actions;

  const renderBody = (pattern: UniversalPatternId) => {
    switch (pattern) {
      case "search_bar":
      case "facet_filter":
        return (
          <TextInput
            value={query}
            placeholder={t("searchPlaceholder")}
            aria-label={t(patternLabelKey(pattern))}
            onChange={(e) => setQuery(e.target.value)}
          />
        );
      case "comparison_table":
      case "tariff_comparison":
      case "data_table":
      case "invoice_ledger":
      case "variance_report":
        return filtered.length === 0 ? (
          <p className="vy-glass-action-desc">{t("noMatches")}</p>
        ) : (
          <table className="vy-pat-table">
            <thead>
              <tr>
                <th>{t("compareHeaderName")}</th>
                <th>{t("compareHeaderVerb")}</th>
                <th>{t("compareHeaderRisk")}</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((a) => (
                <tr key={a.actionId}>
                  <td>{a.title}</td>
                  <td>
                    <code>{a.verb}</code>
                  </td>
                  <td>
                    <Badge tone="neutral">{a.riskLevel}</Badge>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        );
      case "quantity_stepper":
        return (
          <div className="vy-pat-stepper">
            <Button
              type="button"
              tone="secondary"
              onClick={() => setQty((n) => Math.max(1, n - 1))}
            >
              -
            </Button>
            <strong>
              {t("quantityLabel")}: {qty}
            </strong>
            <Button
              type="button"
              tone="secondary"
              onClick={() => setQty((n) => n + 1)}
            >
              +
            </Button>
          </div>
        );
      case "consent_acceptance":
        return (
          <Checkbox
            label={t("consentLabel")}
            checked={consent}
            onChange={(e) => setConsent(e.target.checked)}
          />
        );
      case "kpi_stat_strip":
      case "credit_balance":
      case "usage_meter": {
        const ready = actions.filter((a) => a.executable).length;
        const gated = actions.filter((a) => a.requiresMandateApproval).length;
        const pct = actions.length
          ? Math.round((ready / actions.length) * 100)
          : 0;
        return (
          <div className="vy-pat-meter-wrap">
            <div className="vy-glass-kpis">
              <div className="vy-glass-kpi">
                <small>{t("readyLabel")}</small>
                <strong>{ready}</strong>
              </div>
              <div className="vy-glass-kpi">
                <small>{t("approvedLabel")}</small>
                <strong>{gated}</strong>
              </div>
            </div>
            <div
              className="vy-pat-meter"
              role="meter"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={pct}
            >
              <span style={{ width: `${pct}%` }} />
            </div>
          </div>
        );
      }
      case "audit_history":
      case "comment_thread":
      case "lifecycle_timeline":
        return events.length === 0 ? (
          <p className="vy-glass-action-desc">{t("historyEmpty")}</p>
        ) : (
          <ol className="vy-pat-rail">
            {events.map((ev, idx) => (
              <li key={`${ev}-${idx}`}>{ev}</li>
            ))}
          </ol>
        );
      case "availability_calendar":
      case "time_slot_picker":
      case "occupancy_schedule":
      case "resource_planner":
        return (
          <div className="vy-pat-chips" role="listbox">
            {filtered.map((a) => (
              <button
                key={a.actionId}
                type="button"
                className="vy-pat-chip"
                aria-selected={selectedId === a.actionId}
                onClick={() => setSelectedId(a.actionId)}
              >
                <span>{a.title}</span>
                <Badge tone="neutral">{t("availableLabel")}</Badge>
              </button>
            ))}
          </div>
        );
      default:
        return (
          <div className="vy-pat-list">
            {filtered.length === 0 ? (
              <p className="vy-glass-action-desc">{t("noMatches")}</p>
            ) : (
              filtered.map((a) => (
                <div key={a.actionId} className="vy-pat-row">
                  <div>
                    <strong>{a.title}</strong>
                    <div className="vy-glass-action-desc">
                      <code>{a.verb}</code>
                    </div>
                  </div>
                  {onExecute && (
                    <Button
                      type="button"
                      tone="secondary"
                      disabled={!a.executable}
                      onClick={() => onExecute(a)}
                    >
                      {t("executeLabel")}
                    </Button>
                  )}
                </div>
              ))
            )}
          </div>
        );
    }
  };

  return (
    <section
      className="vy-pat-surface"
      aria-label={t("heading")}
      data-testid="pattern-surface-renderer"
    >
      <div className="vy-glass-header">
        <div className="vy-glass-title-group">
          <h3 className="vy-glass-section-heading">{t("heading")}</h3>
          <p className="vy-glass-action-desc">{t("subtitle")}</p>
        </div>
        <Badge tone="neutral">{patterns.length}</Badge>
      </div>
      <div className="vy-glass-grid">
        {patterns.map((pattern) => (
          <article
            key={pattern}
            className="vy-glass-action-card"
            data-pattern-id={pattern}
          >
            <div className="vy-glass-action-head">
              <strong>{t(patternLabelKey(pattern))}</strong>
              <Badge tone="neutral">{t(PATTERN_CATEGORY[pattern])}</Badge>
            </div>
            {renderBody(pattern)}
          </article>
        ))}
      </div>
    </section>
  );
}
