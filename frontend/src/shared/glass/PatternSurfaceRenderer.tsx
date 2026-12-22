/** Lays out the interface patterns a business calls for and fills each with the shop's records; an action counts as carried out only after the shop answered. */
import { useCallback, useState, type ComponentType } from "react";
import { Badge, Notice } from "../../kit/ui";
import type {
  ApiPath,
  HeadlessActionEntry,
  HeadlessApproval,
  HeadlessRequest,
} from "../../kit/api";
import { OfferSession } from "../commerce/offer-session";
import type { RequestFn } from "../api/types";
import { usePatternText } from "../i18n/pattern-i18n";
import { PATTERNS, type UniversalPatternId } from "./pattern-catalog";
import type { Quote, RecordKind } from "./pattern-data";
import {
  PatternViewProvider,
  type ActionOutcome,
  type PatternView,
} from "./pattern-view";
import { usePatternData } from "./usePatternData";
import * as offers from "./patterns/offers";
import * as capacity from "./patterns/capacity";
import * as agreements from "./patterns/agreements";
import * as operations from "./patterns/operations";
import * as figures from "./patterns/figures";
import "./glass.css";

const VIEWS: Record<UniversalPatternId, ComponentType> = {
  search_bar: offers.SearchBar,
  facet_filter: offers.FacetFilter,
  card_grid: offers.OfferCards,
  comparison_table: offers.OfferComparison,
  alternative_picker: offers.AlternativePicker,
  diff_summary: agreements.DiffSummary,
  variant_selector: offers.VariantSelector,
  option_configurator: operations.OptionConfigurator,
  quantity_stepper: capacity.QuantityStepper,
  availability_calendar: capacity.AvailabilityCalendar,
  time_slot_picker: capacity.TimeSlotPicker,
  occupancy_schedule: capacity.OccupancySchedule,
  price_breakdown: offers.PriceBreakdown,
  tariff_comparison: offers.TariffComparison,
  discount_preview: offers.DiscountPreview,
  quote_review: agreements.QuoteReview,
  consent_acceptance: agreements.ConsentAcceptance,
  amendment_editor: agreements.AmendmentEditor,
  data_table: agreements.RecordTable,
  detail_drawer: agreements.DetailDrawer,
  bulk_action_bar: operations.BulkActionBar,
  kanban_board: agreements.AgreementBoard,
  lifecycle_timeline: agreements.LifecycleTimeline,
  resource_planner: capacity.ResourcePlanner,
  kpi_stat_strip: figures.KeyFigures,
  trend_chart: figures.TrendChart,
  variance_report: figures.VarianceReport,
  approval_queue: operations.ApprovalQueue,
  task_checklist: agreements.TaskChecklist,
  progress_stepper: agreements.ProgressStepper,
  invoice_ledger: figures.LedgerEntries,
  credit_balance: figures.Balances,
  usage_meter: figures.UsageMeters,
  comment_thread: operations.CommentThread,
  audit_history: operations.AuditHistory,
};

export type PatternSurfaceProps = {
  patterns: readonly UniversalPatternId[];
  /** Task tokens no pattern answers; the surface names them. */
  unknown?: readonly string[];
  request: HeadlessRequest;
  /** The business in view; its offer is shown even when the shop keeps no own model. */
  modelId?: string;
  /** The acting person, for records the shop shows by mandate. */
  principalId?: string;
  agreementId: string;
  /** Receives the ID of the agreement a person opens. */
  onChooseAgreement: (agreementId: string) => void;
  actions: readonly HeadlessActionEntry[];
  approvals: readonly HeadlessApproval[];
  /** The latest quote that was issued and not yet accepted. */
  quote: Quote | null;
  busy?: boolean;
  onExecute: (
    action: HeadlessActionEntry,
    args?: Record<string, unknown>,
  ) => Promise<ActionOutcome>;
};

const toggled = (set: ReadonlySet<string>, item: string, on: boolean) => {
  const next = new Set(set);
  if (on) next.add(item);
  else next.delete(item);
  return next;
};

function Surface({
  patterns,
  unknown = [],
  request,
  modelId,
  principalId,
  agreementId,
  onChooseAgreement,
  actions,
  approvals,
  quote,
  busy = false,
  onExecute,
}: PatternSurfaceProps) {
  const { t, verbName } = usePatternText();
  const [query, setQuery] = useState("");
  const [facets, setFacets] = useState<ReadonlySet<string>>(new Set());
  const [offerId, setOfferId] = useState("");
  const [productId, setProductId] = useState("");
  const [quantity, setQuantity] = useState(1);
  const [kind, setKind] = useState<RecordKind>("agreements");
  const [consents, setConsents] = useState<ReadonlySet<string>>(new Set());
  const [running, setRunning] = useState(false);
  const [notice, setNotice] = useState<{
    verb: string;
    outcome: ActionOutcome;
  }>();
  const { data, refresh, findAgreement, addComment } = usePatternData({
    patterns,
    request,
    principalId,
    agreementId,
    modelId,
    offerId,
    productId,
    recordKind: kind,
    approvals,
    quote,
  });
  const text = query.trim().toLowerCase();
  const all = data.offers.state === "ready" ? data.offers.value : [];
  const found = all.filter(
    (offer) =>
      (!text ||
        [offer.title, ...offer.lines.map((line) => line.label)].some((name) =>
          name.toLowerCase().includes(text),
        )) &&
      (!facets.size || offer.lines.some((line) => facets.has(line.commitment))),
  );
  const view: PatternView = {
    shows: (pattern) => patterns.includes(pattern),
    data,
    actions,
    busy: busy || running,
    offers: found,
    query,
    search: setQuery,
    facets,
    toggleFacet: (facet) =>
      setFacets((before) => toggled(before, facet, !before.has(facet))),
    offer: found.find((offer) => offer.id === offerId) ?? found[0],
    chooseOffer: (id) => {
      setOfferId(id);
      setProductId("");
    },
    chooseProduct: setProductId,
    quantity,
    setQuantity,
    kind,
    setKind,
    consents,
    setConsent: (subject, given) =>
      setConsents((before) => toggled(before, subject, given)),
    openAgreement: (id) =>
      void findAgreement(id).then(
        (agreement) => {
          setNotice(undefined);
          onChooseAgreement(agreement.id);
        },
        (error: unknown) =>
          setNotice({
            verb: t("openAgreement"),
            outcome: {
              state: "refused",
              reason: error instanceof Error ? error.message : String(error),
            },
          }),
      ),
    run: async (action, args) => {
      setRunning(true);
      setNotice(undefined);
      try {
        const outcome = await onExecute(action, args);
        setNotice({ verb: action.verb, outcome });
        if (outcome.state === "done") refresh();
        return outcome;
      } finally {
        setRunning(false);
      }
    },
    addComment,
  };
  return (
    <PatternViewProvider value={view}>
      <section
        className="vy-pat-surface"
        aria-label={t("heading")}
        data-testid="pattern-surface-renderer"
      >
        <div className="vy-glass-title-group">
          <h3 className="vy-glass-section-heading">{t("heading")}</h3>
          <p className="vy-glass-action-desc">{t("subtitle")}</p>
        </div>
        {unknown.length > 0 && (
          <Notice tone="danger">
            {t("unknownTokens", { tokens: unknown.join(", ") })}
          </Notice>
        )}
        {notice && (
          <Notice
            tone={
              notice.outcome.state === "done"
                ? "positive"
                : notice.outcome.state === "waiting"
                  ? "warning"
                  : "danger"
            }
          >
            {notice.outcome.state === "refused"
              ? t("refusedNotice", {
                  action: verbName(notice.verb),
                  reason: notice.outcome.reason,
                })
              : t(
                  notice.outcome.state === "done"
                    ? "doneNotice"
                    : "waitingNotice",
                  { action: verbName(notice.verb) },
                )}
          </Notice>
        )}
        <div className="vy-glass-grid">
          {patterns.map((pattern) => {
            const View = VIEWS[pattern];
            return (
              <article
                key={pattern}
                className="vy-glass-action-card"
                data-pattern-id={pattern}
              >
                <div className="vy-glass-action-head">
                  <strong>{t(`pat_${pattern}`)}</strong>
                  <Badge tone="neutral">{t(PATTERNS[pattern].category)}</Badge>
                </div>
                <View />
              </article>
            );
          })}
        </div>
      </section>
    </PatternViewProvider>
  );
}

/** The offers of the surface come from the shop's own session: it reads them and sells nothing. */
export function PatternSurfaceRenderer(props: PatternSurfaceProps) {
  const { request } = props;
  const read = useCallback<RequestFn>(
    (path, body, method) =>
      request(path as ApiPath, body, method) as Promise<any>,
    [request],
  );
  return (
    <OfferSession scope="patterns" tenant="" request={read} buyer="preview">
      <Surface {...props} />
    </OfferSession>
  );
}
