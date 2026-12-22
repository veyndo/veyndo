/** One business view of the modular workspace: the machines, meters, access rights, contracts or payouts an active model works with. */
import type { ReactNode } from "react";
import {
  Button,
  Card,
  Notice,
  Spinner,
} from "../../../../../frontend/src/kit/ui";
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import {
  overviewCounts,
  recordCount,
  type OverviewData,
  type OverviewList,
} from "./business-overview";
import {
  DynamicModelWorkspace,
  type DynamicModelSummary,
} from "./DynamicModelWorkspace";
import {
  useModularText,
  type BusinessViewId,
  type ModularWord,
} from "./modular-i18n";
import "../../../../../frontend/src/shared/glass/glass.css";

/** The commitments whose offer lines a view explains; the Studio extension lists the same view for them. */
const viewCommitments: Record<BusinessViewId, string[]> = {
  reservations: ["loan_and_return", "reserve_window"],
  metering: ["meter_usage"],
  access: ["grant_access"],
  agreements: ["provide_service", "quote_agreement"],
  settlements: ["split_settlement"],
};

type ActiveModels = { models: DynamicModelSummary[] };

function RecordTable({
  overview,
  list,
  heading,
  columns,
  rows,
}: {
  overview: OverviewData;
  list: OverviewList;
  heading: string;
  columns: ModularWord[];
  rows: { key: string; cells: ReactNode[] }[];
}) {
  const { m } = useModularText();
  const count = recordCount(overview, list);
  return (
    <Card title={heading} level={2} aria-label={heading}>
      {typeof count !== "number" ? (
        <p>
          {m(count === "withheld" ? "recordsWithheld" : "recordsUnavailable")}
        </p>
      ) : !rows.length ? (
        <p>{m("noRecords")}</p>
      ) : (
        <div style={{ overflowX: "auto" }}>
          <table className="vy-pat-table">
            <thead>
              <tr>
                {columns.map((column) => (
                  <th key={column} scope="col">
                    {m(column)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.key}>
                  {row.cells.map((cell, index) => (
                    <td key={columns[index]}>{cell}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Card>
  );
}

function BusinessRecords({
  view,
  overview,
}: {
  view: BusinessViewId;
  overview: OverviewData;
}) {
  const { m, modelName, stateName } = useModularText();
  const { locale, date, number } = useLocale();
  const time = (seconds: number) =>
    date(new Date(seconds * 1000).toISOString());
  if (view === "reservations")
    return (
      <>
        <RecordTable
          overview={overview}
          list="pools"
          heading={m("machines")}
          columns={["machine", "capacityColumn"]}
          rows={(overview.pools ?? []).map((pool) => ({
            key: pool.resourceKey,
            cells: [
              pool.resourceKey,
              `${number(pool.totalCapacity)} ${pool.unit}`,
            ],
          }))}
        />
        <RecordTable
          overview={overview}
          list="reservations"
          heading={m("reservations")}
          columns={["machine", "from", "until", "quantity", "orderColumn"]}
          rows={(overview.reservations ?? []).map((slot) => ({
            key: slot.id,
            cells: [
              slot.resourceKey,
              time(slot.startsAt),
              time(slot.endsAt),
              number(slot.quantity),
              slot.orderId || m("noOrder"),
            ],
          }))}
        />
        <RecordTable
          overview={overview}
          list="rentals"
          heading={m("rentalsHeading")}
          columns={["machine", "orderColumn", "status"]}
          rows={(overview.rentals ?? []).map((rental) => ({
            key: rental.id,
            cells: [
              rental.resourceKey,
              rental.orderId,
              stateName(rental.state),
            ],
          }))}
        />
      </>
    );
  if (view === "metering") {
    const rated = new Map(
      (overview.periodRatings ?? []).map((rating) => [
        `${rating.subscriptionId}:${rating.periodKey}`,
        formatMinorUnits(rating.totalMinor, rating.currency, locale),
      ]),
    );
    return (
      <RecordTable
        overview={overview}
        list="usagePeriods"
        heading={m("usageHeading")}
        columns={["meter", "period", "consumption", "amount"]}
        rows={(overview.usagePeriods ?? []).map((usage) => {
          const key = `${usage.subscriptionId}:${usage.periodKey}`;
          return {
            key,
            cells: [
              usage.subscriptionId,
              usage.periodKey,
              number(usage.totalUnits),
              rated.get(key) ?? m("recordsWithheld"),
            ],
          };
        })}
      />
    );
  }
  if (view === "access")
    return (
      <RecordTable
        overview={overview}
        list="entitlements"
        heading={m("accessHeading")}
        columns={["accessSubject", "orderColumn", "uses", "status"]}
        rows={(overview.entitlements ?? []).map((right) => ({
          key: right.id,
          cells: [
            right.subjectId,
            right.orderId,
            right.maxUses == null
              ? number(right.usedCount)
              : `${number(right.usedCount)} / ${number(right.maxUses)}`,
            stateName(right.state),
          ],
        }))}
      />
    );
  if (view === "agreements")
    return (
      <RecordTable
        overview={overview}
        list="agreements"
        heading={m("contractsHeading")}
        columns={["contract", "modelColumn", "openSteps", "status"]}
        rows={(overview.agreements ?? []).map((contract) => ({
          key: contract.agreementId,
          cells: [
            contract.agreementId,
            `${modelName(contract.modelId)} (${contract.modelVersion})`,
            number(contract.openObligations),
            stateName(contract.status),
          ],
        }))}
      />
    );
  return (
    <RecordTable
      overview={overview}
      list="splits"
      heading={m("tradersHeading")}
      columns={["trader", "orderColumn", "share", "payout"]}
      rows={(overview.splits ?? []).flatMap((split) =>
        split.shares.map((share) => ({
          key: `${split.orderId}:${share.partyId}`,
          cells: [
            share.partyId,
            split.orderId,
            new Intl.NumberFormat(locale, {
              style: "currency",
              currency: split.currency,
            }).format(share.shareMinor / 10 ** split.currencyScale),
            m(
              split.releasedParties.includes(share.partyId)
                ? "payoutReleased"
                : "payoutOpen",
            ),
          ],
        })),
      )}
    />
  );
}

export default function BusinessObjectsView({
  view,
  request,
  onOpenWorkspace,
}: {
  view: BusinessViewId;
  request: RequestFn;
  onOpenWorkspace: () => void;
}) {
  const { m, viewName, viewHint } = useModularText();
  const overview = useRead<OverviewData>(
    request,
    "/api/merchant/commerce/overview",
  );
  const active = useRead<ActiveModels>(
    request,
    "/api/merchant/commerce/models/active",
  );
  const failure = overview.error ?? active.error;
  const models = active.data?.models ?? [];
  const lines = models.flatMap((model) =>
    (model.offerPlan?.lines ?? [])
      .filter((line) => viewCommitments[view].includes(line.commitment))
      .map((line) => ({
        ...line,
        lineId: models.length > 1 ? `${model.id}: ${line.lineId}` : line.lineId,
      })),
  );
  return (
    <div className="studio-page workbench operations">
      <div className="page-intro">
        <h1>{viewName(view)}</h1>
        <p>{viewHint(view)}</p>
        <Button type="button" tone="secondary" onClick={onOpenWorkspace}>
          {m("openWorkspace")}
        </Button>
      </div>
      {failure ? (
        <Notice
          tone="danger"
          title={m("overviewFailed")}
          action={
            <Button
              type="button"
              onClick={() => {
                void overview.refetch();
                void active.refetch();
              }}
            >
              {m("retry")}
            </Button>
          }
        >
          {failure instanceof Error ? failure.message : String(failure)}
        </Notice>
      ) : null}
      {!failure && !overview.data && <Spinner label={m("loading")} />}
      {overview.data && !overview.error && (
        <>
          <BusinessRecords view={view} overview={overview.data} />
          <p>{m("latestRecords")}</p>
        </>
      )}
      {lines.length > 0 && (
        <DynamicModelWorkspace
          model={{
            id: view,
            offerPlan: { authority: "declared_model", lines },
          }}
          counts={overviewCounts(
            overview.error ? null : (overview.data ?? null),
          )}
        />
      )}
    </div>
  );
}
