/** One kind of record as the server lists it: exact total, model and state filters, and next to each record the steps this member may take. */
import { useEffect, useState, type ReactNode } from "react";
import { Notice, Stack } from "../../../../../frontend/src/kit/ui";
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import AgenticGrid from "../../../../../frontend/src/shared/grid/AgenticGrid";
import { consumePinnedView } from "../../../../../frontend/src/shared/grid/pinned-view";
import type {
  GridColumn,
  GridCriteria,
  GridFilter,
} from "../../../../../frontend/src/shared/grid/types";
import { useGridPage } from "../../../../../frontend/src/shared/grid/useGridPage";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useModularText, type ModularWord } from "./modular-i18n";
import { useRecordText } from "./record-i18n";
import RecordActions from "./RecordActions";
import { recordView } from "./record-view";
import "../../../../../frontend/src/shared/history/history.css";
import {
  recordStates,
  type AgreementRow,
  type EntitlementRow,
  type Offer,
  type PoolRow,
  type RecordKind,
  type RecordPage,
  type RecordRows,
  type RentalRow,
  type ReservationRow,
  type SplitRow,
  type UsageRow,
} from "./record-lists";

const DAY = 86_400;
export const recordHeading: Record<RecordKind, ModularWord> = {
  rentals: "rentalsHeading",
  entitlements: "accessHeading",
  reservations: "reservations",
  pools: "machines",
  usage: "usageHeading",
  splits: "tradersHeading",
  agreements: "contractsHeading",
};

type Shown<Row> = {
  key: (row: Row) => string;
  /** The record as a member would name it. */
  name: (row: Row) => string;
  columns: GridColumn<Row>[];
};
type Tools = {
  /** The number of an order, or the reference a record carries instead. */
  number: (id: string) => string;
  /** An order by its number, as a link when it is an order of this shop. */
  order: (id: string | null) => ReactNode;
  steps: (offers: Offer[], name: string) => ReactNode;
  withheld: string[];
};

/** What each kind shows of a record. */
function useShown(tools: Tools): {
  [Kind in RecordKind]: Shown<RecordRows[Kind]>;
} {
  const { m, stateName, modelName } = useModularText();
  const { r, roleName } = useRecordText();
  const { locale, date, number } = useLocale();
  const time = (seconds: number) =>
    date(new Date(seconds * 1000).toISOString());
  const money = (minor: number, currency: string | null) =>
    currency ? formatMinorUnits(minor, currency, locale) : number(minor);
  const tag = (state: string) => (
    <span className="agent-grid-tag">{stateName(state)}</span>
  );
  const model = <Row extends RecordRows[RecordKind]>(): GridColumn<Row> => ({
    id: "model",
    label: m("modelColumn"),
    hidden: true,
    render: (row) => (row.model ? modelName(row.model.id) : r("unassigned")),
  });
  const next = <Row extends RecordRows[RecordKind]>(
    name: (row: Row) => string,
  ): GridColumn<Row> => ({
    id: "actions",
    label: r("actions"),
    render: (row) =>
      row.actions.length ? tools.steps(row.actions, name(row)) : r("noStep"),
  });
  const rental = (row: RentalRow) =>
    `${row.resourceKey}, ${tools.number(row.orderId)}`;
  const access = (row: EntitlementRow) => `${row.subjectId} (${row.holderId})`;
  const slot = (row: ReservationRow) =>
    `${row.resourceKey}, ${time(row.startsAt)}`;
  const pool = (row: PoolRow) => row.resourceKey;
  const period = (row: UsageRow) => `${row.subscriptionId}, ${row.periodKey}`;
  const split = (row: SplitRow) => tools.number(row.orderId);
  const contract = (row: AgreementRow) => row.agreementId;
  return {
    rentals: {
      key: (row) => row.id,
      name: rental,
      columns: [
        {
          id: "machine",
          label: m("machine"),
          render: (row) => row.resourceKey,
        },
        {
          id: "order",
          label: m("orderColumn"),
          render: (row) => tools.order(row.orderId),
        },
        { id: "state", label: m("status"), render: (row) => tag(row.state) },
        {
          id: "due",
          label: r("due"),
          render: (row) => (row.dueAt ? time(row.dueAt) : r("noDate")),
        },
        {
          id: "deposit",
          label: r("deposit"),
          align: "end",
          render: (row) => (
            <span>
              {row.depositMinor
                ? money(row.depositMinor, row.currency)
                : r("noDeposit")}
              {row.depositCapturedMinor > 0 && (
                <small className="grid-secondary">
                  {r("depositKept", {
                    amount: money(row.depositCapturedMinor, row.currency),
                  })}
                </small>
              )}
            </span>
          ),
        },
        model(),
        next(rental),
      ],
    },
    entitlements: {
      key: (row) => row.id,
      name: access,
      columns: [
        {
          id: "subject",
          label: m("accessSubject"),
          render: (row) => row.subjectId,
        },
        { id: "holder", label: r("holder"), render: (row) => row.holderId },
        {
          id: "order",
          label: m("orderColumn"),
          render: (row) => tools.order(row.orderId),
        },
        {
          id: "uses",
          label: m("uses"),
          render: (row) =>
            row.maxUses === null
              ? number(row.usedCount)
              : `${number(row.usedCount)} / ${number(row.maxUses)}`,
        },
        { id: "state", label: m("status"), render: (row) => tag(row.state) },
        {
          id: "until",
          label: r("validUntil"),
          render: (row) =>
            row.validUntil ? time(row.validUntil) : r("unlimited"),
        },
        model(),
        next(access),
      ],
    },
    reservations: {
      key: (row) => row.id,
      name: slot,
      columns: [
        {
          id: "machine",
          label: m("machine"),
          render: (row) => row.resourceKey,
        },
        { id: "from", label: m("from"), render: (row) => time(row.startsAt) },
        { id: "until", label: m("until"), render: (row) => time(row.endsAt) },
        {
          id: "quantity",
          label: m("quantity"),
          align: "end",
          render: (row) => number(row.quantity),
        },
        {
          id: "order",
          label: m("orderColumn"),
          render: (row) => tools.order(row.orderId),
        },
        { id: "state", label: m("status"), render: (row) => tag(row.state) },
        model(),
        next(slot),
      ],
    },
    pools: {
      key: pool,
      name: pool,
      columns: [
        { id: "machine", label: m("machine"), render: pool },
        {
          id: "capacity",
          label: m("capacityColumn"),
          render: (row) => `${number(row.totalCapacity)} ${row.unit}`,
        },
        next(pool),
      ],
    },
    usage: {
      key: (row) => `${row.subscriptionId}:${row.periodKey}`,
      name: period,
      columns: [
        {
          id: "meter",
          label: m("meter"),
          render: (row) => row.subscriptionId,
        },
        { id: "period", label: m("period"), render: (row) => row.periodKey },
        {
          id: "consumption",
          label: m("consumption"),
          align: "end",
          render: (row) => (
            <span>
              <span>{number(row.totalUnits)}</span>
              {row.meterUnit && (
                <small className="grid-secondary">{row.meterUnit}</small>
              )}
            </span>
          ),
        },
        {
          id: "amount",
          label: m("amount"),
          align: "end",
          render: (row) =>
            row.state === "open"
              ? r(row.priced ? "notBilled" : "noTariff")
              : tools.withheld.includes("amounts") || row.totalMinor === null
                ? m("recordsWithheld")
                : money(row.totalMinor, row.currency),
        },
        {
          id: "state",
          label: m("status"),
          render: (row) => (
            <span>
              {tag(row.state)}
              {row.closedBy && (
                <small className="grid-secondary">
                  {r(
                    row.closedBy === "shop" ? "closedByShop" : "closedByMember",
                  )}
                </small>
              )}
            </span>
          ),
        },
        model(),
        next(period),
      ],
    },
    splits: {
      key: (row) => row.orderId,
      name: split,
      columns: [
        {
          id: "order",
          label: m("orderColumn"),
          render: (row) => tools.order(row.orderId),
        },
        {
          id: "shares",
          label: r("shares"),
          render: (row) => (
            <Stack gap="2" role="list">
              {row.shares.map((share, index) => (
                <Stack
                  key={`${share.partyId}:${index}`}
                  role="listitem"
                  direction="row"
                  align="center"
                  gap="3"
                  wrap
                >
                  <span>
                    <strong>{share.partyId}</strong>
                    <small className="grid-secondary">
                      {roleName(share.role)}
                    </small>
                  </span>
                  <span>
                    {money(share.shareMinor, row.currency)}
                    {share.refundedMinor > 0 && (
                      <small className="grid-secondary">
                        {r("refunded", {
                          amount: money(share.refundedMinor, row.currency),
                        })}
                      </small>
                    )}
                  </span>
                  <span className="agent-grid-tag">
                    {share.released
                      ? m("payoutReleased")
                      : row.state === "refunded"
                        ? stateName("refunded")
                        : m("payoutOpen")}
                  </span>
                  {tools.steps(share.actions, share.partyId)}
                </Stack>
              ))}
            </Stack>
          ),
        },
        {
          id: "total",
          label: r("total"),
          align: "end",
          render: (row) => (
            <span>
              {money(row.grossMinor, row.currency)}
              {row.refundedMinor > 0 && (
                <small className="grid-secondary">
                  {r("refunded", {
                    amount: money(row.refundedMinor, row.currency),
                  })}
                </small>
              )}
            </span>
          ),
        },
        model(),
        next(split),
      ],
    },
    agreements: {
      key: contract,
      name: contract,
      columns: [
        { id: "contract", label: m("contract"), render: contract },
        {
          id: "order",
          label: m("orderColumn"),
          render: (row) => tools.order(row.orderId),
        },
        {
          id: "model",
          label: m("modelColumn"),
          render: (row) =>
            row.model
              ? `${modelName(row.model.id)} (${row.model.version})`
              : r("unassigned"),
        },
        {
          id: "open",
          label: m("openSteps"),
          align: "end",
          render: (row) => number(row.openObligations),
        },
        { id: "state", label: m("status"), render: (row) => tag(row.status) },
        next(contract),
      ],
    },
  };
}

function useFilters(
  kind: RecordKind,
  models: { id: string; title?: string }[],
  criteria: GridCriteria,
): GridFilter[] {
  const { stateName, modelName } = useModularText();
  const { r } = useRecordText();
  const { date } = useLocale();
  const [now] = useState(() => Math.floor(Date.now() / 1000));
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
  const shown = useShown({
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
    steps,
    withheld: answer?.withheld ?? [],
  })[kind];
  const filters = useFilters(kind, models, page.criteria);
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
