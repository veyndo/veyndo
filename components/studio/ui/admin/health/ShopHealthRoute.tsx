/** Merchant shop health: the shop's own measured requests and server times, status light, rate limits, AI quota, imports, background events, what agreements made due and limit warnings from `/api/merchant/health`. */
import { useMemo, useState } from "react";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Field,
  Notice,
  Select,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMeasures } from "../../../../../frontend/src/shared/i18n/measures";
import { useHealthText, type HealthWord } from "./health-i18n";
import "../reports/reports.css";
import "./health.css";

type Light = "idle" | "healthy" | "degraded" | "breach";
type Window = {
  calls: number;
  failures: number;
  serverErrors: number;
  throttled: number;
  timedCalls: number;
  totalMs: number;
  maxMs: number;
};
type Rule = { rate: number; burst: number };
type DueStep = { due: number; oldestSeconds: number | null; failing: number };
export type ShopHealth = {
  hours: number;
  health: {
    light: Light;
    calls: number;
    errorRate: number | null;
    meanMs: number | null;
    maxMs: number;
  };
  usage: { day: Window; month: Window };
  timeline: {
    hour: string;
    channel: string;
    calls: number;
    failures: number;
    timedCalls: number;
    totalMs: number;
    maxMs: number;
  }[];
  rateLimits: {
    plan: string;
    effective: Record<"store" | "admin" | "mcp", Rule>;
    overridesExpireAt: string | null;
  };
  ai: { usedToday: number; dailyLimit: number };
  imports: { rowLimit: number; active: number; failed: number };
  background: { pending: number; retrying: number; quarantined: number };
  due: {
    billingPeriods: DueStep;
    billingError: string | null;
    overdueMarks: DueStep;
  };
  warnings: {
    kind:
      | "aiQuota"
      | "rateLimited"
      | "objectives"
      | "quarantine"
      | "importFailed"
      | "billingPeriods"
      | "overdueMarks";
    severity: "warning" | "critical";
    value: number;
    limit: number;
  }[];
  objectives: {
    errorWarn: number;
    errorBreach: number;
    latencyWarnMs: number;
    latencyBreachMs: number;
    minCalls: number;
  };
};
const lights: Record<
  Light,
  [HealthWord, "neutral" | "positive" | "warning" | "danger"]
> = {
  idle: ["lightIdle", "neutral"],
  healthy: ["lightHealthy", "positive"],
  degraded: ["lightDegraded", "warning"],
  breach: ["lightBreach", "danger"],
};
const mean = (w: { timedCalls: number; totalMs: number }) =>
  w.timedCalls ? w.totalMs / w.timedCalls : null;

/** Hourly totals over all channels and per-channel totals of the timeline. */
export function summarize(timeline: ShopHealth["timeline"]) {
  const hours = new Map<string, number>(),
    channels = new Map<
      string,
      {
        calls: number;
        failures: number;
        timedCalls: number;
        totalMs: number;
        maxMs: number;
      }
    >();
  for (const r of timeline) {
    hours.set(r.hour, (hours.get(r.hour) ?? 0) + r.calls);
    const c = channels.get(r.channel) ?? {
      calls: 0,
      failures: 0,
      timedCalls: 0,
      totalMs: 0,
      maxMs: 0,
    };
    channels.set(r.channel, {
      calls: c.calls + r.calls,
      failures: c.failures + r.failures,
      timedCalls: c.timedCalls + r.timedCalls,
      totalMs: c.totalMs + r.totalMs,
      maxMs: Math.max(c.maxMs, r.maxMs),
    });
  }
  return {
    hours: [...hours].sort(([a], [b]) => a.localeCompare(b)),
    channels: [...channels].sort(([, a], [, b]) => b.calls - a.calls),
  };
}

/** Hourly bars and the lower cards: chart geometry on the spacing and colour tokens. */
const bars = {
  display: "flex",
  alignItems: "end",
  gap: 2,
  height: 120,
  marginBottom: "var(--vy-space-3)",
} as const;
const bar = {
  flex: 1,
  minWidth: 2,
  borderRadius: "2px 2px 0 0",
  background: "var(--vy-color-accent)",
} as const;
const tile = { flex: "1 1 260px", minWidth: 0 } as const;

export default function ShopHealthRoute() {
  const { request } = useStudio();
  const h = useHealthText(),
    { number, date } = useLocale(),
    { share } = useMeasures();
  const [hours, setHours] = useState(24);
  // The read key carries the request's shop, so switching shops reads again.
  const read = useRead<ShopHealth>(
    request,
    `/api/merchant/health?hours=${hours}`,
  );
  const data = read.data,
    error = read.status === "error",
    loading = read.fetching;
  const summary = useMemo(() => summarize(data?.timeline ?? []), [data]);
  const peak = Math.max(1, ...summary.hours.map(([, c]) => c));
  const [lightWord, tone] = lights[data?.health.light ?? "idle"];
  return (
    <Stack gap="4" className="studio-page" data-testid="shop-health">
      <div className="page-intro">
        <h1>{h("title")}</h1>
        <p>{h("hint")}</p>
      </div>
      {error && (
        <Notice
          tone="danger"
          action={
            <Button onClick={() => void read.refetch()}>{h("retry")}</Button>
          }
        >
          {h("loadFailed")}
        </Notice>
      )}
      {!data && loading && <Spinner label={h("loading")} />}
      {data && (
        <>
          <Card
            title={h("status")}
            actions={<Badge tone={tone}>{h(lightWord)}</Badge>}
          >
            <Stack direction="row" wrap gap="3">
              <div className="metric">
                <span>{h("requestsDay")}</span>
                <strong>{number(data.usage.day.calls)}</strong>
              </div>
              <div className="metric">
                <span>{h("requestsMonth")}</span>
                <strong>{number(data.usage.month.calls)}</strong>
              </div>
              <div className="metric">
                <span>{h("serverErrors")}</span>
                <strong>{share(data.health.errorRate)}</strong>
              </div>
              <div className="metric">
                <span>{h("meanLatency")}</span>
                <strong>
                  {data.health.meanMs === null
                    ? "—"
                    : `${number(Math.round(data.health.meanMs))} ms`}
                </strong>
              </div>
              <div className="metric">
                <span>{h("throttled")}</span>
                <strong>{number(data.usage.day.throttled)}</strong>
              </div>
            </Stack>
            <p className="muted shop-health-objectives">
              {h("objectivesHint", {
                errorWarn: share(data.objectives.errorWarn),
                errorBreach: share(data.objectives.errorBreach),
                latencyWarn: data.objectives.latencyWarnMs,
                latencyBreach: data.objectives.latencyBreachMs,
                minCalls: data.objectives.minCalls,
              })}
            </p>
          </Card>
          <Card title={h("warnings")} data-testid="shop-health-warnings">
            {data.warnings.length ? (
              <Stack
                as="ul"
                gap="2"
                style={{ listStyle: "none", margin: 0, padding: 0 }}
              >
                {data.warnings.map((w) => (
                  <li key={w.kind}>
                    <Notice
                      tone={w.severity === "critical" ? "danger" : "warning"}
                    >
                      {h(w.kind, {
                        value: number(w.value),
                        limit: number(w.limit),
                      })}
                    </Notice>
                  </li>
                ))}
              </Stack>
            ) : (
              <p className="muted">{h("noWarnings")}</p>
            )}
          </Card>
          <Card
            title={h("timeline")}
            actions={
              <Field label={h("window")}>
                <Select
                  value={hours}
                  onChange={(e) => setHours(Number(e.target.value))}
                >
                  <option value={24}>{h("lastDay")}</option>
                  <option value={168}>{h("lastWeek")}</option>
                </Select>
              </Field>
            }
          >
            {summary.hours.length ? (
              <>
                <div style={bars} aria-hidden="true">
                  {summary.hours.map(([hour, calls]) => (
                    <div
                      key={hour}
                      title={`${date(hour)}: ${calls}`}
                      style={{
                        ...bar,
                        height: `${Math.max(2, (calls / peak) * 100)}%`,
                      }}
                    />
                  ))}
                </div>
                <div className="report-table-wrap">
                  <table className="report-table">
                    <thead>
                      <tr>
                        <th>{h("channel")}</th>
                        <th>{h("requests")}</th>
                        <th>{h("failures")}</th>
                        <th>{h("meanLatency")}</th>
                        <th>{h("maxLatency")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {summary.channels.map(([channel, c]) => (
                        <tr key={channel}>
                          <th scope="row">{channel}</th>
                          <td>{number(c.calls)}</td>
                          <td>{number(c.failures)}</td>
                          <td>
                            {mean(c) === null
                              ? "—"
                              : `${number(Math.round(mean(c)!))} ms`}
                          </td>
                          <td>{`${c.maxMs} ms`}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </>
            ) : (
              <EmptyState title={h("noTraffic")} />
            )}
            <p className="muted shop-health-objectives">{h("scope")}</p>
          </Card>
          <Stack direction="row" wrap gap="4">
            <Card title={h("limits")} style={tile}>
              <p>{`${h("plan")}: ${data.rateLimits.plan}`}</p>
              {data.rateLimits.overridesExpireAt && (
                <Notice tone="warning">
                  {h("limitsUntil", {
                    date: date(data.rateLimits.overridesExpireAt),
                  })}
                </Notice>
              )}
              <div className="report-table-wrap">
                <table className="report-table shop-health-limits">
                  <thead>
                    <tr>
                      <th>{h("surface")}</th>
                      <th>{h("perSecond")}</th>
                      <th>{h("burst")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {(["store", "admin", "mcp"] as const).map((s) => (
                      <tr key={s}>
                        <th scope="row">
                          {h(
                            s === "store"
                              ? "surfaceStore"
                              : s === "admin"
                                ? "surfaceAdmin"
                                : "surfaceMcp",
                          )}
                        </th>
                        <td>{number(data.rateLimits.effective[s].rate)}</td>
                        <td>{number(data.rateLimits.effective[s].burst)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </Card>
            <Card title={h("ai")} style={tile}>
              <p>
                {h("aiLine", {
                  used: number(data.ai.usedToday),
                  limit: number(data.ai.dailyLimit),
                })}
              </p>
              <progress
                style={{ width: "100%" }}
                max={Math.max(1, data.ai.dailyLimit)}
                value={Math.min(data.ai.usedToday, data.ai.dailyLimit)}
              />
            </Card>
            <Card title={h("imports")} style={tile}>
              <p>
                {h("importLine", {
                  active: number(data.imports.active),
                  failed: number(data.imports.failed),
                  limit: number(data.imports.rowLimit),
                })}
              </p>
            </Card>
            <Card title={h("background")} style={tile}>
              <p>
                {h("backgroundLine", {
                  pending: number(data.background.pending),
                  retrying: number(data.background.retrying),
                  quarantined: number(data.background.quarantined),
                })}
              </p>
            </Card>
            <Card title={h("due")} style={tile} data-testid="shop-health-due">
              <p>
                {h("billingPeriodsLine", {
                  due: number(data.due.billingPeriods.due),
                  failing: number(data.due.billingPeriods.failing),
                })}
              </p>
              {data.due.billingError && (
                <p className="muted">
                  {h("billingError", { reason: data.due.billingError })}
                </p>
              )}
              <p>
                {h("overdueMarksLine", {
                  due: number(data.due.overdueMarks.due),
                })}
              </p>
            </Card>
          </Stack>
        </>
      )}
    </Stack>
  );
}
