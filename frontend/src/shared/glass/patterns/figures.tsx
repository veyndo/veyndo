/** Interface patterns with figures: counts of the business, consumption, and the ledger of an agreement. */
import type { ReactNode } from "react";
import { usageMeter } from "../../../kit/storefront";
import { minorUnitDigits } from "../../../kit/api";
import {
  usageTrend,
  type CountedKind,
  type LedgerAccount,
  type UsageList,
  type UsageRow,
} from "../pattern-data";
import {
  Empty,
  Meter,
  PatternTable,
  PatternValues,
  Remainder,
  Shown,
  usePatternFormat,
  usePatternView,
} from "../pattern-view";

const COUNTED: readonly CountedKind[] = [
  "agreements",
  "rentals",
  "reservations",
  "entitlements",
  "usage",
  "splits",
  "pools",
];

export function KeyFigures() {
  const { t } = usePatternFormat();
  const { data } = usePatternView();
  return (
    <Shown source={data.totals} empty="noRecords">
      {(totals) => (
        <div className="vy-glass-kpis">
          {COUNTED.flatMap((kind) =>
            totals[kind] === undefined ? (
              []
            ) : (
              <div key={kind} className="vy-glass-kpi" data-figure={kind}>
                <small>{t(`kind_${kind}`)}</small>
                <strong>{totals[kind]}</strong>
              </div>
            ),
          )}
        </div>
      )}
    </Shown>
  );
}

/** Rows of a list of metered periods; a trend may have read more. */
const LISTED = 100;
const noRows = ({ rows }: UsageList) => rows.length === 0;

/** The newest metered periods, and what the list leaves out. */
function Periods({
  children,
}: {
  children: (rows: UsageRow[], chargesWithheld: boolean) => ReactNode;
}) {
  const { t } = usePatternFormat();
  const { data } = usePatternView();
  return (
    <Shown source={data.usage} empty="noUsage" isEmpty={noRows}>
      {({ rows, total, chargesWithheld }) => {
        const listed = rows.slice(0, LISTED);
        return (
          <>
            {children(listed, chargesWithheld)}
            {chargesWithheld && (
              <p className="vy-glass-action-desc">{t("chargesWithheld")}</p>
            )}
            <Remainder shown={listed.length} total={total} />
          </>
        );
      }}
    </Shown>
  );
}

export function TrendChart() {
  const { t } = usePatternFormat();
  const { data } = usePatternView();
  return (
    <Shown source={data.usage} empty="noUsage" isEmpty={noRows}>
      {(usage) => {
        const trend = usageTrend(usage);
        return (
          <div className="vy-pat-list">
            {trend.length === 0 && <Empty text="trendTooLong" />}
            {trend.map(({ unit, periods }) => {
              const most = Math.max(...periods.map((one) => one.consumed));
              return (
                <section
                  key={unit}
                  className="vy-pat-bars"
                  aria-label={`${t("pat_trend_chart")} · ${unit}`}
                >
                  {periods.map(({ period, consumed }) => (
                    <div key={period} className="vy-pat-bar-row">
                      <span>{period}</span>
                      <Meter
                        label={`${period} · ${unit}`}
                        value={consumed}
                        max={most}
                      />
                      <strong>
                        {consumed} {unit}
                      </strong>
                    </div>
                  ))}
                </section>
              );
            })}
            <Remainder shown={usage.rows.length} total={usage.total} />
          </div>
        );
      }}
    </Shown>
  );
}

export function VarianceReport() {
  const { t, money } = usePatternFormat();
  return (
    <Periods>
      {(rows) => (
        <PatternTable
          label={t("pat_variance_report")}
          head={[
            t("record"),
            t("period"),
            t("included"),
            t("consumed"),
            t("difference"),
            t("value"),
          ]}
          rows={rows.map((row) => {
            const over =
              row.included === undefined
                ? undefined
                : row.consumed - row.included;
            return {
              id: `${row.subscriptionId}:${row.periodKey}`,
              cells: [
                row.subscriptionId,
                row.periodKey,
                row.included === undefined
                  ? t("noAllowance")
                  : `${row.included} ${row.unit}`,
                `${row.consumed} ${row.unit}`,
                over === undefined
                  ? "–"
                  : `${over > 0 ? "+" : ""}${over} ${row.unit}`,
                row.charge ? money(row.charge) : "–",
              ],
            };
          })}
        />
      )}
    </Periods>
  );
}

export function UsageMeters() {
  const { locale } = usePatternFormat();
  return (
    <Periods>
      {(rows, chargesWithheld) => (
        <div className="vy-pat-list">
          {rows.map((row) => (
            <usageMeter.Component
              key={`${row.subscriptionId}:${row.periodKey}`}
              locale={locale}
              title={row.subscriptionId}
              periodKey={row.periodKey}
              unit={row.unit}
              consumed={row.consumed}
              included={row.included}
              chargeWithheld={chargesWithheld && row.billed}
              {...(row.charge
                ? {
                    ratedCharge:
                      row.charge.minor / 10 ** minorUnitDigits(row.charge.unit),
                    currency: row.charge.unit,
                  }
                : {})}
            />
          ))}
        </div>
      )}
    </Periods>
  );
}

export function LedgerEntries() {
  const { t, money } = usePatternFormat();
  const { data } = usePatternView();
  return (
    <Shown
      source={data.statement}
      empty="noLedger"
      isEmpty={(statement) => statement.transactions.length === 0}
    >
      {({ transactions }) => (
        <PatternTable
          label={t("pat_invoice_ledger")}
          head={[t("entry"), t("value")]}
          rows={transactions.map((entry) => ({
            id: entry.id,
            cells: [entry.description, entry.moved.map(money).join(", ")],
          }))}
        />
      )}
    </Shown>
  );
}

export function Balances() {
  const { money, accountName } = usePatternFormat();
  const { data } = usePatternView();
  const name = (account: LedgerAccount) =>
    accountName(account.kind, account.holder);
  return (
    <Shown
      source={data.statement}
      empty="noLedger"
      isEmpty={(statement) => statement.accounts.length === 0}
    >
      {({ accounts }) => (
        <PatternValues
          rows={accounts.map((account) => ({
            label: name(account),
            value: money(account.balance),
          }))}
        />
      )}
    </Shown>
  );
}
