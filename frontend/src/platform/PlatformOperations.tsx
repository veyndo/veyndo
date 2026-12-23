/** Operator platform overview: every live shop by size with measured requests, 5xx share and a status light against the objectives, sorted and filtered on the server. */
import { useState } from "react";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Field,
  Notice,
  Select,
  Spinner,
} from "../kit/ui";
import { useLocale } from "../shared/i18n/i18n";
import { useMeasures } from "../shared/i18n/measures";
import {
  usePlatformOperationsText,
  type PlatformOperationsWord,
} from "../shared/i18n/platform-operations-i18n";
import {
  lightTone,
  usePlatformResource,
  type Light,
  type Operations,
} from "./operations-api";

export const lightWord: Record<Light, PlatformOperationsWord> = {
  idle: "lightIdle",
  healthy: "lightHealthy",
  degraded: "lightDegraded",
  breach: "lightBreach",
};
export const windows: [number, PlatformOperationsWord][] = [
  [1, "lastHour"],
  [24, "lastDay"],
  [168, "lastWeek"],
  [720, "lastMonth"],
];
const sorts: [string, PlatformOperationsWord][] = [
  ["products", "products"],
  ["categories", "categories"],
  ["orders", "orders"],
  ["calls", "calls"],
  ["errors", "errorRate"],
  ["latency", "meanLatency"],
];

/** Loading and error states shared by the operations pages. */
export function ResourceState({
  loading,
  error,
  hasData,
  onRetry,
}: {
  loading: boolean;
  error?: Error;
  hasData: boolean;
  onRetry: () => void;
}) {
  const o = usePlatformOperationsText();
  return (
    <>
      {error && (
        <Notice
          tone="danger"
          action={<Button onClick={onRetry}>{o("retry")}</Button>}
        >
          {o("loadFailed")}
        </Notice>
      )}
      {loading && !hasData && (
        <div className="platform-loading">
          <Spinner label={o("loading")} />
        </div>
      )}
    </>
  );
}

export default function PlatformOperations({
  token,
  onShop,
}: {
  token: string;
  onShop: (id: string) => void;
}) {
  const o = usePlatformOperationsText(),
    { number } = useLocale(),
    { share, decimal, milliseconds } = useMeasures();
  const [hours, setHours] = useState(24),
    [sort, setSort] = useState("products"),
    [light, setLight] = useState<Light | "">("");
  const { data, error, loading, reload } = usePlatformResource<Operations>(
    token,
    `/api/platform/operations?hours=${hours}&sort=${sort}&limit=200${light ? `&light=${light}` : ""}`,
  );
  const s = data?.summary;
  return (
    <>
      <div className="platform-filters">
        <Field label={o("window")}>
          <Select
            value={hours}
            onChange={(e) => setHours(Number(e.target.value))}
          >
            {windows.map(([h, w]) => (
              <option key={h} value={h}>
                {o(w)}
              </option>
            ))}
          </Select>
        </Field>
        <Field label={o("sortBy")}>
          <Select value={sort} onChange={(e) => setSort(e.target.value)}>
            {sorts.map(([k, w]) => (
              <option key={k} value={k}>
                {o(w)}
              </option>
            ))}
          </Select>
        </Field>
        <Field label={o("filterLight")}>
          <Select
            value={light}
            onChange={(e) => setLight(e.target.value as Light | "")}
          >
            <option value="">{o("allLights")}</option>
            {(Object.keys(lightWord) as Light[]).map((l) => (
              <option key={l} value={l}>
                {o(lightWord[l])}
              </option>
            ))}
          </Select>
        </Field>
        {loading && data && <Spinner label={o("loading")} />}
      </div>
      <ResourceState
        loading={loading}
        error={error}
        hasData={!!data}
        onRetry={reload}
      />
      {data && s && (
        <>
          <div className="platform-stats" data-testid="operations-summary">
            {(["healthy", "degraded", "breach", "idle"] as Light[]).map((l) => (
              <div key={l} className="platform-stat">
                <span>
                  <Badge tone={lightTone[l]}>{o(lightWord[l])}</Badge>
                </span>
                <strong>{number(s[l])}</strong>
              </div>
            ))}
          </div>
          <p className="platform-muted">
            {o("shopsSummary", {
              shops: number(s.shops),
              calls: number(s.calls),
              errors: number(s.serverErrors),
              throttled: number(s.throttled),
            })}
          </p>
          {data.cut && (
            <Notice tone="warning">
              {o("shopsCut", { count: number(data.matched) })}
            </Notice>
          )}
          <Card level={2}>
            {data.elements.length ? (
              <div className="platform-table-scroll">
                <table
                  className="platform-table"
                  data-testid="operations-table"
                >
                  <thead>
                    <tr>
                      <th>{o("shop")}</th>
                      <th>{o("filterLight")}</th>
                      <th>{o("products")}</th>
                      <th>{o("categories")}</th>
                      <th>{o("orders")}</th>
                      <th>{o("calls")}</th>
                      <th>{o("errorRate")}</th>
                      <th>{o("meanLatency")}</th>
                      <th>{o("throttled")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.elements.map((r) => (
                      <tr key={r.id}>
                        <td>
                          <button
                            type="button"
                            className="platform-link"
                            title={o("openShop")}
                            onClick={() => onShop(r.id)}
                          >
                            <strong>{r.name}</strong>
                            <code>{r.id}</code>
                          </button>
                        </td>
                        <td>
                          <Badge tone={lightTone[r.health.light]}>
                            {o(lightWord[r.health.light])}
                          </Badge>
                          {r.health.reasons.length > 0 && (
                            <small className="platform-muted">
                              {r.health.reasons
                                .map((x) =>
                                  o(
                                    x === "errors"
                                      ? "reasonErrors"
                                      : "reasonLatency",
                                  ),
                                )
                                .join(", ")}
                            </small>
                          )}
                        </td>
                        <td>{number(r.products)}</td>
                        <td>{number(r.categories)}</td>
                        <td>{number(r.orders)}</td>
                        <td>{number(r.health.calls)}</td>
                        <td>{share(r.health.errorRate)}</td>
                        <td>
                          {r.health.meanMs === null
                            ? "—"
                            : `${decimal(r.health.meanMs, 1)} / ${milliseconds(r.health.maxMs)}`}
                        </td>
                        <td>{number(r.health.throttled)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <EmptyState title={o("noShops")}>{o("noShopsHint")}</EmptyState>
            )}
            <p className="platform-muted">
              {o("objectivesHint", {
                errorWarn: share(data.objectives.errorWarn),
                errorBreach: share(data.objectives.errorBreach),
                latencyWarn: number(data.objectives.latencyWarnMs),
                latencyBreach: number(data.objectives.latencyBreachMs),
                minCalls: number(data.objectives.minCalls),
              })}
            </p>
            <p className="platform-muted">{o("trafficScope")}</p>
          </Card>
        </>
      )}
    </>
  );
}
