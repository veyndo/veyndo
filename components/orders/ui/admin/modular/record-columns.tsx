/** What each kind of business record shows of a row, shared by the record lists and saved views. */
import type { ReactNode } from "react";
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import {
  momentText,
  periodText,
} from "../../../../../frontend/src/kit/storefront";
import { Stack } from "../../../../../frontend/src/kit/ui";
import type { GridColumn } from "../../../../../frontend/src/shared/grid/types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMeteredAmount } from "../../../../../frontend/src/shared/i18n/meter-units-i18n";
import { useModularText, type ModularWord } from "./modular-i18n";
import PartnerAccountNotes from "./PartnerAccountNotes";
import { useRecordText } from "./record-i18n";
import type {
  AgreementRow,
  EntitlementRow,
  Offer,
  PoolRow,
  RecordKind,
  RecordRows,
  RentalRow,
  ReservationRow,
  SplitRow,
  UsageRow,
} from "./record-lists";

export const recordHeading: Record<RecordKind, ModularWord> = {
  rentals: "rentalsHeading",
  entitlements: "accessHeading",
  reservations: "reservations",
  pools: "machines",
  usage: "usageHeading",
  splits: "tradersHeading",
  agreements: "contractsHeading",
};

export type RecordColumns<Row> = {
  key: (row: Row) => string;
  /** The record as a member would name it. */
  name: (row: Row) => string;
  columns: GridColumn<Row>[];
};
export type RecordTools = {
  /** The number of an order, or the reference a record carries instead. */
  number: (id: string) => string;
  /** An order by its number, as a link when it is an order of this shop. */
  order: (id: string | null) => ReactNode;
  /** The name of a trader or of the shop itself, or the reference a share carries instead. */
  party: (id: string) => string;
  steps: (offers: Offer[], name: string) => ReactNode;
  withheld: string[];
};

/** What each kind shows of a record. */
export function useRecordColumns(tools: RecordTools): {
  [Kind in RecordKind]: RecordColumns<RecordRows[Kind]>;
} {
  const { m, stateName, modelName } = useModularText();
  const { r, roleName, riskName } = useRecordText();
  const { locale, number } = useLocale();
  const metered = useMeteredAmount();
  const units = (count: number, unit: string | null | undefined) =>
    unit ? metered(count, unit) : number(count);
  // A membership or a hire can end in another year; the text names the year whenever it could be mistaken.
  const time = (seconds: number) => momentText(locale, seconds);
  const money = (minor: number, currency: string | null) =>
    currency ? formatMinorUnits(minor, currency, locale) : number(minor);
  const tag = (state: string) => (
    <span className="agent-grid-tag">{stateName(state)}</span>
  );
  const soldAs = (model: { id: string; title?: string }) =>
    model.title || modelName(model.id);
  const model = <Row extends RecordRows[RecordKind]>(): GridColumn<Row> => ({
    id: "model",
    label: m("modelColumn"),
    hidden: true,
    render: (row) => (row.model ? soldAs(row.model) : r("unassigned")),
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
  /** What was bought. A right somebody gave by hand has only the readable end of its reference. */
  const right = (row: EntitlementRow) =>
    row.title || row.subjectId.split(":").at(-1) || row.subjectId;
  /** Who may use it. An ID of an account says nothing to a person, so it is not shown. */
  const holder = (row: EntitlementRow) =>
    row.holderName ||
    (row.holderId.startsWith("cart:")
      ? r("guest")
      : /^[0-9a-f]{32}$/.test(row.holderId)
        ? r("customer")
        : row.holderId);
  const access = (row: EntitlementRow) =>
    `${row.model ? soldAs(row.model) : right(row)} (${holder(row)})`;
  const slot = (row: ReservationRow) =>
    `${row.resourceKey}, ${time(row.startsAt)}`;
  const pool = (row: PoolRow) => row.resourceKey;
  // A period belongs to a meter of its own or to the order that sold the metered service.
  const period = (row: UsageRow) =>
    `${tools.number(row.subscriptionId)}, ${periodText(locale, row.periodKey)}`;
  const split = (row: SplitRow) =>
    [
      tools.number(row.orderId),
      row.periodKey && periodText(locale, row.periodKey),
    ]
      .filter(Boolean)
      .join(", ");
  const contract = (row: AgreementRow) => row.agreementId;
  const agreed = (row: AgreementRow) =>
    [row.model && soldAs(row.model), row.orderId && tools.number(row.orderId)]
      .filter(Boolean)
      .join(", ") || row.agreementId;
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
          id: "from",
          label: m("from"),
          hidden: true,
          render: (row) => (row.startsAt ? time(row.startsAt) : r("noDate")),
        },
        {
          id: "due",
          label: r("due"),
          render: (row) => (row.dueAt ? time(row.dueAt) : r("noDate")),
        },
        {
          id: "risk",
          label: r("risk"),
          render: (row) =>
            row.risk ? (
              <span>
                <span className="agent-grid-tag">{riskName(row.risk)}</span>
                {row.neededAt && (
                  <small className="grid-secondary">
                    {r("neededFor", { date: time(row.neededAt) })}
                  </small>
                )}
              </span>
            ) : (
              r("noRisk")
            ),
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
          render: (row) =>
            row.model && soldAs(row.model) !== right(row) ? (
              <span>
                {soldAs(row.model)}
                <small className="grid-secondary">{right(row)}</small>
              </span>
            ) : (
              right(row)
            ),
        },
        { id: "holder", label: r("holder"), render: holder },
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
        {
          id: "state",
          label: m("status"),
          render: (row) =>
            row.heldUntil ? (
              <span>
                {tag(row.state)}
                <small className="grid-secondary">
                  {r("heldUntil", { time: time(row.heldUntil) })}
                </small>
              </span>
            ) : (
              tag(row.state)
            ),
        },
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
          render: (row) => units(row.totalCapacity, row.unit),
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
          render: (row) => tools.order(row.subscriptionId),
        },
        {
          id: "period",
          label: m("period"),
          render: (row) => periodText(locale, row.periodKey),
        },
        {
          id: "consumption",
          label: m("consumption"),
          align: "end",
          // A sum over different units says nothing, so each meter is shown by itself.
          render: (row) =>
            row.meters.length > 1 ? (
              <Stack gap="1" role="list">
                {row.meters.map((meter) => (
                  <span role="listitem" key={`${meter.source}:${meter.unit}`}>
                    {units(meter.units, meter.unit)}
                    <small className="grid-secondary">{meter.source}</small>
                  </span>
                ))}
              </Stack>
            ) : (
              units(row.totalUnits, row.meterUnit)
            ),
        },
        {
          id: "amount",
          label: m("amount"),
          align: "end",
          render: (row) =>
            row.state === "open" ? (
              r(row.priced ? "notBilled" : "noTariff")
            ) : tools.withheld.includes("amounts") ||
              row.totalMinor === null ? (
              m("recordsWithheld")
            ) : (
              <span>
                {money(row.totalMinor, row.currency)}
                {(row.paidMinor ?? 0) > 0 && (
                  <small className="grid-secondary">
                    {r("paidOf", {
                      amount: money(row.paidMinor ?? 0, row.currency),
                    })}
                  </small>
                )}
                {(row.positions ?? []).length > 1 &&
                  row.positions?.map((position) => (
                    <small className="grid-secondary" key={position.key}>
                      {r("position", {
                        units: units(position.units, position.unit),
                        amount: money(position.totalMinor, row.currency),
                      })}
                    </small>
                  ))}
              </span>
            ),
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
      key: (row) => row.reference,
      name: split,
      columns: [
        {
          id: "order",
          label: m("orderColumn"),
          render: (row) => (
            <span>
              {tools.order(row.orderId)}
              {row.periodKey && (
                <small className="grid-secondary">
                  {r("useOf", { period: periodText(locale, row.periodKey) })}
                </small>
              )}
            </span>
          ),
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
                    <strong>{tools.party(share.partyId)}</strong>
                    {/* What the business itself keeps needs no reason. */}
                    {share.state !== "own" && (
                      <small className="grid-secondary">
                        {roleName(share.role)}
                      </small>
                    )}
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
                  <span>
                    <span className="agent-grid-tag">
                      {share.state !== "own"
                        ? stateName(share.state)
                        : share.refundedMinor > 0 &&
                            share.refundedMinor >= share.shareMinor
                          ? stateName("refunded")
                          : r("ownShare")}
                    </span>
                    <PartnerAccountNotes
                      account={share}
                      state={share.state}
                      currency={row.currency}
                    />
                  </span>
                  {tools.steps(share.actions, tools.party(share.partyId))}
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
      name: agreed,
      columns: [
        {
          id: "contract",
          label: m("contract"),
          hidden: true,
          render: contract,
        },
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
              ? `${soldAs(row.model)} (${row.model.version})`
              : r("unassigned"),
        },
        {
          id: "open",
          label: m("openSteps"),
          align: "end",
          render: (row) => number(row.openObligations),
        },
        { id: "state", label: m("status"), render: (row) => tag(row.status) },
        next(agreed),
      ],
    },
  };
}
