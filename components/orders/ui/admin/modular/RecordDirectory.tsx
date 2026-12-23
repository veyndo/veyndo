/** One kind of record as the server lists it: exact total, model and state filters, and next to each record the steps this member may take. */
import { useEffect, useState } from "react";
import { Notice, Stack } from "../../../../../frontend/src/kit/ui";
import AgenticGrid from "../../../../../frontend/src/shared/grid/AgenticGrid";
import { consumePinnedView } from "../../../../../frontend/src/shared/grid/pinned-view";
import type {
  GridCriteria,
  GridFilter,
} from "../../../../../frontend/src/shared/grid/types";
import { useGridPage } from "../../../../../frontend/src/shared/grid/useGridPage";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useModularText } from "./modular-i18n";
import { usePartyName } from "./partner-companies";
import { useRecordText } from "./record-i18n";
import RecordActions from "./RecordActions";
import { recordView } from "./record-view";
import "../../../../../frontend/src/shared/history/history.css";
import { recordHeading, useRecordColumns } from "./record-columns";
import {
  recordStates,
  rentalRisks,
  type Offer,
  type RecordKind,
  type RecordPage,
  type RecordRows,
} from "./record-lists";

const DAY = 86_400;
function useFilters(
  kind: RecordKind,
  models: { id: string; title?: string }[],
  criteria: GridCriteria,
  shopTime: number | undefined,
): GridFilter[] {
  const { stateName, modelName } = useModularText();
  const { r, riskName } = useRecordText();
  const { date } = useLocale();
  const [opened] = useState(() => Math.floor(Date.now() / 1000));
  // The choices keep the moment of the first page, so that a chosen one stays the same while the list is read again.
  const [first, setFirst] = useState(shopTime);
  if (first === undefined && shopTime !== undefined) setFirst(shopTime);
  const now = first ?? opened;
  const filters: GridFilter[] = [];
  if (kind !== "pools")
    filters.push({
      key: "model",
      label: r("filterModel"),
      options: [
        { value: "active", label: r("everyActive") },
        ...models.map(({ id, title }) => ({
          value: id,
          label: modelName(id, title),
        })),
        { value: "unassigned", label: r("unassigned") },
      ],
    });
  if (recordStates[kind].length)
    filters.push({
      key: "state",
      label: r("filterState"),
      options: recordStates[kind].map((state) => ({
        value: state,
        label: stateName(state),
      })),
    });
  if (kind === "rentals")
    filters.push({
      key: "risk",
      label: r("filterRisk"),
      options: rentalRisks.map((risk) => ({
        value: risk,
        label: riskName(risk),
      })),
    });
  if (kind === "rentals" || kind === "reservations") {
    const options = [
      { value: String(now), label: r("ended") },
      { value: String(now + DAY), label: r("withinDay") },
    ];
    const chosen = String(criteria.endsBefore ?? "");
    // A view opened from a figure names the moment the figure was counted for.
    if (chosen && !options.some((option) => option.value === chosen))
      options.push({
        value: chosen,
        label: r("before", {
          date: date(new Date(Number(chosen) * 1000).toISOString()),
        }),
      });
    filters.push({ key: "endsBefore", label: r("filterEnd"), options });
  }
  return filters;
}

export default function RecordDirectory<Kind extends RecordKind>({
  kind,
  request,
  models = [],
  initial,
  heading: named,
  changes = 0,
  onChange,
  onOrder,
}: {
  kind: Kind;
  request: RequestFn;
  /** The active models, to choose one of them. */
  models?: { id: string; title?: string }[];
  initial?: GridCriteria;
  /** What the list is called where it is one task of several. */
  heading?: string;
  /** Counts the steps taken in this and other lists; a new number reads the list again. */
  changes?: number;
  onChange?: () => void;
  onOrder?: (id: string) => void;
}) {
  const { m } = useModularText();
  const { r } = useRecordText();
  const [done, setDone] = useState("");
  const page = useGridPage(
    request,
    `/api/merchant/commerce/records/${kind}`,
    initial,
  );
  const answer = page.answer as RecordPage | undefined;
  const { onCriteria, onRefresh } = page;
  useEffect(() => {
    const view = consumePinnedView(recordView(kind));
    if (view) onCriteria(view);
  }, [kind]);
  useEffect(() => {
    if (changes) onRefresh();
  }, [changes]);
  const steps = (offers: Offer[], name: string) => (
    <RecordActions
      offers={offers}
      name={name}
      request={request}
      onDone={(step) => {
        setDone(r("done", { step: `${step} (${name})` }));
        if (onChange) onChange();
        else onRefresh();
      }}
      onStale={onRefresh}
    />
  );
  const numberOf = (id: string) => answer?.orderNumbers[id] || id;
  const party = usePartyName(request, kind === "splits");
  const shown = useRecordColumns({
    number: numberOf,
    order: (id) => {
      if (!id) return m("noOrder");
      const number = numberOf(id);
      return onOrder && answer && id in answer.orderNumbers ? (
        <button
          type="button"
          className="entity-link"
          aria-label={r("openOrder", { number })}
          onClick={() => onOrder(id)}
        >
          {number}
        </button>
      ) : (
        number
      );
    },
    party,
    steps,
    withheld: answer?.withheld ?? [],
  })[kind];
  const filters = useFilters(kind, models, page.criteria, answer?.now);
  const heading = named ?? m(recordHeading[kind]);
  return (
    <Stack gap="3">
      <Stack direction="row" align="center" gap="3" wrap>
        <h2>{heading}</h2>
        {steps(answer?.create ?? [], heading)}
      </Stack>
      {done && <Notice tone="positive">{done}</Notice>}
      {answer?.payoutProvider === false && answer.total > 0 && (
        <Notice tone="warning">{r("noProvider")}</Notice>
      )}
      <AgenticGrid<RecordRows[Kind]>
        id={named ? `records.${kind}.${initial?.state}` : `records.${kind}`}
        title={heading}
        cards
        columns={shown.columns}
        rows={page.rows as RecordRows[Kind][]}
        rowKey={shown.key}
        criteria={page.criteria}
        onCriteria={(criteria) => {
          setDone("");
          onCriteria(criteria);
        }}
        filters={filters}
        loading={page.loading}
        error={page.error}
        total={page.total}
        next={page.next}
        previous={page.previous}
        onNext={page.onNext}
        onFirst={page.onFirst}
        onRefresh={onRefresh}
      />
    </Stack>
  );
}
