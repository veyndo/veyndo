/** Real React renderer for Veyndo's 36 domain-agnostic UI patterns (`ui_generator.rs`) across 12 categories with zero business-model branches. */
import { useState, type ReactNode } from "react";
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

const PATTERN_SET: ReadonlySet<string> = new Set(PATTERN_IDS);

const SEMANTIC_PATTERN_MAP: Record<string, readonly UniversalPatternId[]> = {
  discovery: ["search_bar", "facet_filter", "card_grid"],
  allocation: ["availability_calendar", "time_slot_picker", "quantity_stepper"],
  valuation: ["price_breakdown", "tariff_comparison", "quote_review"],
  settlement: ["invoice_ledger", "consent_acceptance", "audit_history"],
  approval: ["approval_queue", "diff_summary", "comment_thread"],
  fulfillment: ["task_checklist", "progress_stepper", "lifecycle_timeline"],
  metering: ["usage_meter", "trend_chart", "kpi_stat_strip"],
  billing: ["invoice_ledger", "credit_balance", "usage_meter"],
  identity: ["assignee_picker", "consent_acceptance"],
  process: ["kanban_board", "task_checklist", "progress_stepper"],
  assessment: ["comparison_table", "variance_report", "detail_drawer"],
};

/** Derives deduplicated universal UI pattern IDs purely from semantic TaskSpec pattern tokens. */
export function derivePatternsFromTasks(
  tasks: ReadonlyArray<{ pattern?: string }>,
): UniversalPatternId[] {
  const out: UniversalPatternId[] = [];
  const seen = new Set<UniversalPatternId>();
  const push = (id: UniversalPatternId) => {
    if (!seen.has(id)) {
      seen.add(id);
      out.push(id);
    }
  };
  for (const task of tasks) {
    const raw = (task.pattern ?? "").trim().toLowerCase();
    if (!raw) continue;
    if (PATTERN_SET.has(raw)) {
      push(raw as UniversalPatternId);
      continue;
    }
    const mapped = SEMANTIC_PATTERN_MAP[raw];
    if (mapped) {
      for (const id of mapped) push(id);
    }
  }
  return out;
}

export type PatternSurfaceProps = {
  patterns: readonly UniversalPatternId[];
  actions: readonly HeadlessActionEntry[];
  onExecute?: (
    action: HeadlessActionEntry,
    extraArgs?: Record<string, unknown>,
  ) => void;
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

function toggleSetMember(prev: string[], id: string): string[] {
  return prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id];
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
  const [amendmentNote, setAmendmentNote] = useState("");
  const [assignee, setAssignee] = useState("");
  const [comment, setComment] = useState("");
  const [bulkIds, setBulkIds] = useState<string[]>([]);
  const [checkedIds, setCheckedIds] = useState<string[]>([]);
  const [enabledOptions, setEnabledOptions] = useState<Record<string, boolean>>(
    {},
  );

  const hasQty = patterns.includes("quantity_stepper");
  const hasConsent = patterns.includes("consent_acceptance");
  const normalized = query.trim().toLowerCase();
  const filtered = normalized
    ? actions.filter(
        (a) =>
          a.title.toLowerCase().includes(normalized) ||
          a.verb.toLowerCase().includes(normalized),
      )
    : actions;
  const activeAction =
    filtered.find((a) => a.actionId === selectedId) ??
    filtered[0] ??
    actions[0];
  const ready = actions.filter((a) => a.executable);
  const gated = actions.filter((a) => a.requiresMandateApproval);
  const blocked = actions.filter((a) => !a.executable);
  const pct = actions.length
    ? Math.round((ready.length / actions.length) * 100)
    : 0;

  const buildExtraArgs = (
    overrides?: Record<string, unknown>,
  ): Record<string, unknown> => {
    const args: Record<string, unknown> = {};
    if (hasQty) args.quantity = qty;
    if (hasConsent) args.consentConfirmed = consent;
    if (assignee.trim()) args.assignee = assignee.trim();
    if (overrides) Object.assign(args, overrides);
    return args;
  };

  const triggerExecute = (
    action: HeadlessActionEntry,
    overrides?: Record<string, unknown>,
  ) => {
    if (!onExecute) return;
    const extra = buildExtraArgs(overrides);
    onExecute(action, Object.keys(extra).length > 0 ? extra : undefined);
  };

  const renderTable = () =>
    filtered.length === 0 ? (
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

  const renderChips = () => (
    <div className="vy-pat-chips" role="listbox">
      {filtered.map((a) => (
        <button
          key={a.actionId}
          type="button"
          className="vy-pat-chip"
          aria-selected={activeAction?.actionId === a.actionId}
          onClick={() => setSelectedId(a.actionId)}
        >
          <span>{a.title}</span>
          <Badge tone="neutral">{t("availableLabel")}</Badge>
        </button>
      ))}
    </div>
  );

  const renderBody = (pattern: UniversalPatternId): ReactNode => {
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
      case "card_grid":
        return filtered.length === 0 ? (
          <p className="vy-glass-action-desc">{t("noMatches")}</p>
        ) : (
          <div className="vy-pat-card-grid">
            {filtered.map((a) => (
              <div key={a.actionId} className="vy-pat-mini-card">
                <div className="vy-glass-action-head">
                  <strong>{a.title}</strong>
                  <Badge tone="neutral">{a.riskLevel}</Badge>
                </div>
                <p className="vy-glass-action-desc">{a.description}</p>
                {onExecute && (
                  <Button
                    type="button"
                    tone="secondary"
                    disabled={!a.executable}
                    onClick={() => triggerExecute(a)}
                  >
                    {t("executeLabel")}
                  </Button>
                )}
              </div>
            ))}
          </div>
        );
      case "comparison_table":
      case "tariff_comparison":
      case "data_table":
      case "invoice_ledger":
      case "variance_report":
        return renderTable();
      case "alternative_picker":
      case "variant_selector":
      case "availability_calendar":
      case "time_slot_picker":
      case "occupancy_schedule":
      case "resource_planner":
        return renderChips();
      case "diff_summary": {
        const entries = Object.entries(activeAction?.defaults ?? {});
        return entries.length === 0 ? (
          <p className="vy-glass-action-desc">{t("noDefaultsLabel")}</p>
        ) : (
          <dl className="vy-pat-kv">
            {entries.map(([key, val]) => (
              <div key={key} style={{ display: "contents" }}>
                <dt>{key}</dt>
                <dd>{String(val)}</dd>
              </div>
            ))}
          </dl>
        );
      }
      case "option_configurator": {
        const entries = Object.entries(activeAction?.defaults ?? {});
        return entries.length === 0 ? (
          <p className="vy-glass-action-desc">{t("noDefaultsLabel")}</p>
        ) : (
          <div className="vy-pat-list">
            {entries.map(([key, val]) => (
              <Checkbox
                key={key}
                label={key}
                checked={enabledOptions[key] ?? Boolean(val)}
                onChange={(e) =>
                  setEnabledOptions((prev) => ({
                    ...prev,
                    [key]: e.target.checked,
                  }))
                }
              />
            ))}
          </div>
        );
      }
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
      case "price_breakdown":
      case "discount_preview":
        return (
          <dl className="vy-pat-kv">
            <dt>{t("priceTotalLabel")}</dt>
            <dd>{activeAction?.title ?? t("noMatches")}</dd>
            <dt>{t("quantityLabel")}</dt>
            <dd>{qty}</dd>
            <dt>{t("readyLabel")}</dt>
            <dd>{ready.length}</dd>
            <dt>{t("approvedLabel")}</dt>
            <dd>{gated.length}</dd>
          </dl>
        );
      case "quote_review":
        return activeAction ? (
          <div className="vy-pat-list">
            <div className="vy-pat-row">
              <div>
                <strong>{activeAction.title}</strong>
                <div className="vy-glass-action-desc">
                  <code>{activeAction.verb}</code> · {t("quantityLabel")}: {qty}
                </div>
              </div>
              {onExecute && (
                <Button
                  type="button"
                  tone="primary"
                  disabled={
                    !activeAction.executable || (hasConsent && !consent)
                  }
                  onClick={() => triggerExecute(activeAction)}
                >
                  {t("reviewSubmitLabel")}
                </Button>
              )}
            </div>
            {hasConsent && !consent && (
              <p className="vy-glass-action-desc">{t("consentRequiredHint")}</p>
            )}
          </div>
        ) : (
          <p className="vy-glass-action-desc">{t("noMatches")}</p>
        );
      case "consent_acceptance":
        return (
          <Checkbox
            label={t("consentLabel")}
            checked={consent}
            onChange={(e) => setConsent(e.target.checked)}
          />
        );
      case "amendment_editor":
        return (
          <div className="vy-pat-list">
            <TextInput
              value={amendmentNote}
              placeholder={t("amendmentPlaceholder")}
              aria-label={t("pat_amendment_editor")}
              onChange={(e) => setAmendmentNote(e.target.value)}
            />
            {activeAction && onExecute && (
              <Button
                type="button"
                tone="secondary"
                disabled={!activeAction.executable || !amendmentNote.trim()}
                onClick={() =>
                  triggerExecute(activeAction, {
                    amendmentNote: amendmentNote.trim(),
                  })
                }
              >
                {t("executeLabel")}
              </Button>
            )}
          </div>
        );
      case "detail_drawer":
        return activeAction ? (
          <details className="vy-glass-disclosure" open>
            <summary>{t("detailsSummary")}</summary>
            <p className="vy-glass-action-desc">{activeAction.description}</p>
            <pre>{JSON.stringify(activeAction.defaults ?? {}, null, 2)}</pre>
          </details>
        ) : (
          <p className="vy-glass-action-desc">{t("noMatches")}</p>
        );
      case "bulk_action_bar":
        return (
          <div className="vy-pat-list">
            {filtered.map((a) => (
              <Checkbox
                key={a.actionId}
                label={a.title}
                checked={bulkIds.includes(a.actionId)}
                onChange={() =>
                  setBulkIds((prev) => toggleSetMember(prev, a.actionId))
                }
              />
            ))}
            <div className="vy-pat-row">
              <span className="vy-glass-action-desc">
                {t("selectedCountLabel")}: {bulkIds.length}
              </span>
              {onExecute && (
                <Button
                  type="button"
                  tone="secondary"
                  disabled={bulkIds.length === 0}
                  onClick={() => {
                    for (const a of filtered) {
                      if (bulkIds.includes(a.actionId) && a.executable) {
                        triggerExecute(a);
                      }
                    }
                  }}
                >
                  {t("bulkRunLabel")}
                </Button>
              )}
            </div>
          </div>
        );
      case "kanban_board":
        return (
          <div className="vy-pat-kanban">
            <div className="vy-pat-lane">
              <strong>
                {t("readyLabel")} ({ready.length})
              </strong>
              {ready.map((a) => (
                <span key={a.actionId}>{a.title}</span>
              ))}
            </div>
            <div className="vy-pat-lane">
              <strong>
                {t("approvedLabel")} ({gated.length})
              </strong>
              {gated.map((a) => (
                <span key={a.actionId}>{a.title}</span>
              ))}
            </div>
            <div className="vy-pat-lane">
              <strong>
                {t("blockedLabel")} ({blocked.length})
              </strong>
              {blocked.map((a) => (
                <span key={a.actionId}>{a.title}</span>
              ))}
            </div>
          </div>
        );
      case "kpi_stat_strip":
      case "credit_balance":
      case "usage_meter":
        return (
          <div className="vy-pat-meter-wrap">
            <div className="vy-glass-kpis">
              <div className="vy-glass-kpi">
                <small>{t("readyLabel")}</small>
                <strong>{ready.length}</strong>
              </div>
              <div className="vy-glass-kpi">
                <small>{t("approvedLabel")}</small>
                <strong>{gated.length}</strong>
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
      case "trend_chart": {
        const total = Math.max(actions.length, 1);
        const rows = [
          { label: t("readyLabel"), count: ready.length },
          { label: t("approvedLabel"), count: gated.length },
          { label: t("blockedLabel"), count: blocked.length },
        ];
        return (
          <div
            className="vy-pat-bars"
            role="img"
            aria-label={t("pat_trend_chart")}
          >
            {rows.map((row) => (
              <div key={row.label} className="vy-pat-bar-row">
                <span>{row.label}</span>
                <div className="vy-pat-meter">
                  <span
                    style={{
                      width: `${Math.round((row.count / total) * 100)}%`,
                    }}
                  />
                </div>
                <strong>{row.count}</strong>
              </div>
            ))}
          </div>
        );
      }
      case "approval_queue":
        return gated.length === 0 ? (
          <p className="vy-glass-action-desc">{t("noApprovalsLabel")}</p>
        ) : (
          <div className="vy-pat-list">
            {gated.map((a) => (
              <div key={a.actionId} className="vy-pat-row">
                <span>{a.title}</span>
                {onExecute && (
                  <Button
                    type="button"
                    tone="secondary"
                    onClick={() => triggerExecute(a)}
                  >
                    {t("executeLabel")}
                  </Button>
                )}
              </div>
            ))}
          </div>
        );
      case "task_checklist":
        return filtered.length === 0 ? (
          <p className="vy-glass-action-desc">{t("noMatches")}</p>
        ) : (
          <div className="vy-pat-list">
            {filtered.map((a) => (
              <Checkbox
                key={a.actionId}
                label={a.title}
                checked={checkedIds.includes(a.actionId)}
                onChange={() =>
                  setCheckedIds((prev) => toggleSetMember(prev, a.actionId))
                }
              />
            ))}
          </div>
        );
      case "progress_stepper":
        return (
          <ol className="vy-pat-steps" aria-label={t("progressLabel")}>
            {filtered.map((a) => (
              <li key={a.actionId} data-done={checkedIds.includes(a.actionId)}>
                {a.title}
              </li>
            ))}
          </ol>
        );
      case "comment_thread":
        return (
          <div className="vy-pat-list">
            {events.length === 0 ? (
              <p className="vy-glass-action-desc">{t("historyEmpty")}</p>
            ) : (
              <ol className="vy-pat-rail">
                {events.map((ev, idx) => (
                  <li key={`${ev}-${idx}`}>{ev}</li>
                ))}
              </ol>
            )}
            <TextInput
              value={comment}
              placeholder={t("commentPlaceholder")}
              aria-label={t("pat_comment_thread")}
              onChange={(e) => setComment(e.target.value)}
            />
          </div>
        );
      case "assignee_picker":
        return (
          <TextInput
            value={assignee}
            placeholder={t("assigneePlaceholder")}
            aria-label={t("pat_assignee_picker")}
            onChange={(e) => setAssignee(e.target.value)}
          />
        );
      case "audit_history":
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
