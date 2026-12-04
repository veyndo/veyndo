/** Merchant shop health: the shop's own measured requests and server times, status light, rate limits, AI quota, imports, background events and limit warnings from `/api/merchant/health`. */
import { useEffect, useMemo, useState } from "react";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Field,
  Notice,
  Select,
  Spinner,
} from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useHealthText, type HealthWord } from "./health-i18n";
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
  warnings: {
    kind: "aiQuota" | "rateLimited" | "objectives" | "quarantine" | "importFailed";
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
const lights: Record<Light, [HealthWord, "neutral" | "positive" | "warning" | "danger"]> = {
  idle: ["lightIdle", "neutral"],
  healthy: ["lightHealthy", "positive"],
  degraded: ["lightDegraded", "warning"],
  breach: ["lightBreach", "danger"],
};
const pct = (v: number | null) =>
  v === null ? "—" : `${(v * 100).toFixed(v < 0.01 ? 2 : 1)} %`;
const mean = (w: { timedCalls: number; totalMs: number }) =>
  w.timedCalls ? w.totalMs / w.timedCalls : null;

/** Hourly totals over all channels and per-channel totals of the timeline. */
export function summarize(timeline: ShopHealth["timeline"]) {
  const hours = new Map<string, number>(),
    channels = new Map<string, { calls: number; failures: number; timedCalls: number; totalMs: number; maxMs: number }>();
  for (const r of timeline) {
    hours.set(r.hour, (hours.get(r.hour) ?? 0) + r.calls);
    const c = channels.get(r.channel) ?? { calls: 0, failures: 0, timedCalls: 0, totalMs: 0, maxMs: 0 };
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

export default function ShopHealthRoute() {
  const { request, workspace } = useStudio();
  const h = useHealthText(),
    { number, date } = useLocale();
  const [hours, setHours] = useState(24),
    [data, setData] = useState<ShopHealth>(),
    [error, setError] = useState(false),
    [loading, setLoading] = useState(false),
    [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let live = true;
    setLoading(true);
    setError(false);
    request(`/api/merchant/health?hours=${hours}`)
      .then((v: ShopHealth) => live && setData(v))
      .catch(() => live && setError(true))
      .finally(() => live && setLoading(false));
    return () => {
      live = false;
    };
  }, [request, workspace, hours, attempt]);
  const summary = useMemo(() => summarize(data?.timeline ?? []), [data]);
  const peak = Math.max(1, ...summary.hours.map(([, c]) => c));
  const [lightWord, tone] = lights[data?.health.light ?? "idle"];
  return (
    <div className="studio-page shop-health" data-testid="shop-health">
      <div className="page-intro">
        <h1>{h("title")}</h1>
        <p>{h("hint")}</p>
      </div>
      {error && (
        <Notice
          tone="danger"
          action={
            <Button onClick={() => setAttempt((x) => x + 1)}>{h("retry")}</Button>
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
            <div className="shop-health-stats">
              <div>
                <span>{h("requestsDay")}</span>
                <strong>{number(data.usage.day.calls)}</strong>
              </div>
              <div>
                <span>{h("requestsMonth")}</span>
                <strong>{number(data.usage.month.calls)}</strong>
              </div>
              <div>
                <span>{h("serverErrors")}</span>
                <strong>{pct(data.health.errorRate)}</strong>
              </div>
              <div>
                <span>{h("meanLatency")}</span>
                <strong>
                  {data.health.meanMs === null
                    ? "—"
                    : `${data.health.meanMs.toFixed(0)} ms`}
                </strong>
              </div>
              <div>
                <span>{h("throttled")}</span>
                <strong>{number(data.usage.day.throttled)}</strong>
              </div>
            </div>
            <p className="muted">
              {h("objectivesHint", {
                errorWarn: pct(data.objectives.errorWarn),
                errorBreach: pct(data.objectives.errorBreach),
                latencyWarn: data.objectives.latencyWarnMs,
                latencyBreach: data.objectives.latencyBreachMs,
                minCalls: data.objectives.minCalls,
              })}
            </p>
          </Card>
          <Card title={h("warnings")} data-testid="shop-health-warnings">
            {data.warnings.length ? (
              <ul className="shop-health-warnings">
                {data.warnings.map((w) => (
                  <li key={w.kind}>
                    <Notice tone={w.severity === "critical" ? "danger" : "warning"}>
                      {h(w.kind, {
                        value: number(w.value),
                        limit: number(w.limit),
                      })}
                    </Notice>
                  </li>
                ))}
              </ul>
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
                <div className="shop-health-bars" aria-hidden="true">
                  {summary.hours.map(([hour, calls]) => (
                    <div
                      key={hour}
                      title={`${date(hour)}: ${calls}`}
                      style={{ height: `${Math.max(2, (calls / peak) * 100)}%` }}
                    />
                  ))}
                </div>
                <div className="shop-health-scroll">
                  <table className="shop-health-table">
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
                          <td>{channel}</td>
                          <td>{number(c.calls)}</td>
                          <td>{number(c.failures)}</td>
                          <td>
                            {mean(c) === null ? "—" : `${mean(c)!.toFixed(0)} ms`}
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
            <p className="muted">{h("scope")}</p>
          </Card>
          <div className="shop-health-grid">
            <Card title={h("limits")}>
              <p>{`${h("plan")}: ${data.rateLimits.plan}`}</p>
              {data.rateLimits.overridesExpireAt && (
                <Notice tone="warning">
                  {h("limitsUntil", { date: date(data.rateLimits.overridesExpireAt) })}
                </Notice>
              )}
              <table className="shop-health-table">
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
                      <td>
                        {h(
                          s === "store"
                            ? "surfaceStore"
                            : s === "admin"
                              ? "surfaceAdmin"
                              : "surfaceMcp",
                        )}
                      </td>
                      <td>{number(data.rateLimits.effective[s].rate)}</td>
                      <td>{number(data.rateLimits.effective[s].burst)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Card>
            <Card title={h("ai")}>
              <p>
                {h("aiLine", {
                  used: number(data.ai.usedToday),
                  limit: number(data.ai.dailyLimit),
                })}
              </p>
              <progress
                className="shop-health-meter"
                max={Math.max(1, data.ai.dailyLimit)}
                value={Math.min(data.ai.usedToday, data.ai.dailyLimit)}
              />
            </Card>
            <Card title={h("imports")}>
              <p>
                {h("importLine", {
                  active: number(data.imports.active),
                  failed: number(data.imports.failed),
                  limit: number(data.imports.rowLimit),
                })}
              </p>
            </Card>
            <Card title={h("background")}>
              <p>
                {h("backgroundLine", {
                  pending: number(data.background.pending),
                  retrying: number(data.background.retrying),
                  quarantined: number(data.background.quarantined),
                })}
              </p>
            </Card>
          </div>
        </>
      )}
    </div>
  );
}
