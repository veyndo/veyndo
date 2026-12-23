/** Operator capacity view: live processes and HTTP replicas, observed replica range, database size and growth, largest tables, requests per day and the cost per million requests where the deployment states its cost. */
import { useState } from "react";
import { Card, EmptyState, Field, Notice, Select } from "../kit/ui";
import { useLocale } from "../shared/i18n/i18n";
import { useMeasures } from "../shared/i18n/measures";
import { usePlatformOperationsText } from "../shared/i18n/platform-operations-i18n";
import { usePlatformResource, type Capacity } from "./operations-api";
import { ResourceState } from "./PlatformOperations";

export default function PlatformCapacity({ token }: { token: string }) {
  const o = usePlatformOperationsText(),
    { number, locale } = useLocale(),
    { fileSize } = useMeasures();
  const [days, setDays] = useState(30);
  const r = usePlatformResource<Capacity>(
    token,
    `/api/platform/capacity?days=${days}`,
  );
  const d = r.data;
  const money = (amount: number, currency: string) => {
    try {
      return new Intl.NumberFormat(locale, {
        style: "currency",
        currency,
      }).format(amount);
    } catch {
      return `${amount} ${currency}`;
    }
  };
  const peak = Math.max(1, ...(d?.requestsPerDay.map((x) => x.calls) ?? []));
  return (
    <>
      <div className="platform-filters">
        <Field label={o("window")}>
          <Select
            value={days}
            onChange={(e) => setDays(Number(e.target.value))}
          >
            <option value={7}>{o("lastWeek")}</option>
            <option value={30}>{o("lastMonth")}</option>
          </Select>
        </Field>
      </div>
      <ResourceState
        loading={r.loading}
        error={r.error}
        hasData={!!d}
        onRetry={r.reload}
      />
      {d && (
        <>
          <div className="platform-stats" data-testid="capacity-stats">
            <div className="platform-stat">
              <span>{o("processes")}</span>
              <strong>{`${number(d.processes.processes)} / ${number(d.processes.slots)}`}</strong>
            </div>
            <div className="platform-stat">
              <span>{o("httpReplicas")}</span>
              <strong>{number(d.processes.httpReplicas)}</strong>
            </div>
            <div className="platform-stat">
              <span>{o("databaseSize")}</span>
              <strong>{fileSize(d.database.bytes)}</strong>
            </div>
            <div className="platform-stat">
              <span>{o("growth")}</span>
              <strong>
                {d.database.growthBytesPerDay === null
                  ? "—"
                  : fileSize(d.database.growthBytesPerDay)}
              </strong>
            </div>
          </div>
          {d.draining && <Notice tone="warning">{o("draining")}</Notice>}
          <div className="platform-provider-grid">
            <Card level={2} title={o("autoscaling")}>
              <p className="platform-muted">
                {o("autoscalingNote", {
                  min: d.autoscaling.observedReplicasMin ?? "—",
                  max: d.autoscaling.observedReplicasMax ?? "—",
                })}
              </p>
              {d.database.growthBytesPerDay === null && (
                <p className="platform-muted">{o("growthUnknown")}</p>
              )}
              {!d.samples.length && (
                <p className="platform-muted">{o("noSamples")}</p>
              )}
            </Card>
            <Card level={2} title={o("costPerMillion")}>
              {d.costPerMillionRequests && d.cost ? (
                <>
                  <p className="platform-stat-value" data-testid="cost">
                    {money(
                      d.costPerMillionRequests.amount,
                      d.costPerMillionRequests.currency,
                    )}
                  </p>
                  <p className="platform-muted">
                    {o("costBasis", {
                      amount: money(d.cost.monthly, d.cost.currency),
                      days: d.costPerMillionRequests.basedOnDays,
                    })}
                  </p>
                </>
              ) : (
                <p className="platform-muted">{o("costUnknown")}</p>
              )}
            </Card>
          </div>
          <Card level={2} title={o("requestsPerDay")}>
            {d.requestsPerDay.length ? (
              <>
                <div className="platform-bars" aria-hidden="true">
                  {d.requestsPerDay.map((x) => (
                    <div
                      key={x.day}
                      title={`${x.day}: ${x.calls}`}
                      style={{
                        height: `${Math.max(2, (x.calls / peak) * 100)}%`,
                      }}
                    />
                  ))}
                </div>
                <details className="platform-details">
                  <summary>{o("requestsPerDay")}</summary>
                  <div className="platform-table-scroll">
                    <table className="platform-table">
                      <tbody>
                        {d.requestsPerDay.map((x) => (
                          <tr key={x.day}>
                            <td>{x.day}</td>
                            <td>{number(x.calls)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </details>
              </>
            ) : (
              <EmptyState title={o("noSamples")} />
            )}
            <p className="platform-muted">{o("trafficScope")}</p>
          </Card>
          <Card level={2} title={o("largestTables")}>
            <div className="platform-table-scroll">
              <table className="platform-table" data-testid="table-sizes">
                <thead>
                  <tr>
                    <th>{o("table")}</th>
                    <th>{o("databaseSize")}</th>
                    <th>{o("estimatedRows")}</th>
                  </tr>
                </thead>
                <tbody>
                  {d.database.largestTables.map((t) => (
                    <tr key={t.table}>
                      <td>
                        <code>{t.table}</code>
                      </td>
                      <td>{fileSize(t.bytes)}</td>
                      <td>{number(t.estimatedRows)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Card>
        </>
      )}
    </>
  );
}
