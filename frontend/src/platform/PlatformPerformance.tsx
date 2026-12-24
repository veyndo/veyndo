/** Operator performance view: route percentiles of the answering replica, slowest shops of the window, slowest SQL statements, public cache hit rate, replica lag, queue ages and the connection budget. */
import { useMemo, useState } from "react";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Field,
  Notice,
  Select,
  TextInput,
} from "../kit/ui";
import { useLocale } from "../shared/i18n/i18n";
import { useMeasures } from "../shared/i18n/measures";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import { usePlatformOperationsText } from "../shared/i18n/platform-operations-i18n";
import {
  lightTone,
  usePlatformResource,
  type Backlogs,
  type Operations,
  type PublicCache,
  type RouteMetrics,
  type Statements,
} from "./operations-api";
import { ResourceState, lightWord, windows } from "./PlatformOperations";

function Routes({ token }: { token: string }) {
  const o = usePlatformOperationsText(),
    t = usePlatformText(),
    { number } = useLocale(),
    { duration, milliseconds } = useMeasures();
  const [filter, setFilter] = useState("");
  const m = usePlatformResource<RouteMetrics>(token, "/api/platform/metrics");
  const rows = useMemo(
    () =>
      (m.data?.routes ?? [])
        .filter((r) =>
          `${r.method} ${r.route}`.toLowerCase().includes(filter.toLowerCase()),
        )
        .sort((x, y) => y.latency.p95Ms - x.latency.p95Ms)
        .slice(0, 100),
    [m.data, filter],
  );
  const replica = m.data?.database?.replica;
  const budget = m.data?.connectionBudget;
  return (
    <>
      <ResourceState
        loading={m.loading}
        error={m.error}
        hasData={!!m.data}
        onRetry={m.reload}
      />
      {m.data && (
        <>
          <Card
            level={2}
            title={o("routes")}
            actions={
              <Button size="sm" tone="ghost" onClick={m.reload}>
                {t("refresh")}
              </Button>
            }
          >
            <p className="platform-muted">
              {o("routesHint", {
                instance: m.data.instance || "—",
                uptime: duration(m.data.uptimeSeconds),
              })}
            </p>
            <Field label={o("filterRoutes")}>
              <TextInput
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
              />
            </Field>
            {rows.length ? (
              <div className="platform-table-scroll">
                <table className="platform-table" data-testid="route-table">
                  <thead>
                    <tr>
                      <th>{o("route")}</th>
                      <th>{o("count")}</th>
                      <th>{o("p50")}</th>
                      <th>{o("p95")}</th>
                      <th>{o("p99")}</th>
                      <th>{o("maxLatency")}</th>
                      <th>{o("serverErrors")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {rows.map((r) => (
                      <tr key={`${r.method} ${r.route}`}>
                        <td>
                          <code>{`${r.method} ${r.route}`}</code>
                        </td>
                        <td>{number(r.count)}</td>
                        <td>{milliseconds(r.latency.p50Ms, 1)}</td>
                        <td>{milliseconds(r.latency.p95Ms, 1)}</td>
                        <td>{milliseconds(r.latency.p99Ms, 1)}</td>
                        <td>{milliseconds(r.latency.maxMs, 1)}</td>
                        <td>{number(r.status["5xx"] ?? 0)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <EmptyState title={o("noRoutes")} />
            )}
          </Card>
          <div className="platform-provider-grid">
            <Card
              level={2}
              title={o("replica")}
              actions={
                replica?.configured ? (
                  <Badge tone={replica.admitting ? "positive" : "warning"}>
                    {o(replica.admitting ? "replicaAdmitting" : "replicaHeld")}
                  </Badge>
                ) : undefined
              }
            >
              {replica?.configured ? (
                <dl className="platform-facts">
                  <div>
                    <dt>{o("replicaLag")}</dt>
                    <dd>
                      {replica.lagMs === null
                        ? "—"
                        : `${number(replica.lagMs)} / ${milliseconds(replica.maxLagMs)}`}
                    </dd>
                  </div>
                  <div>
                    <dt>{o("calls")}</dt>
                    <dd>{number(replica.replicaReads)}</dd>
                  </div>
                </dl>
              ) : (
                <p className="platform-muted">{o("replicaOff")}</p>
              )}
            </Card>
            <Card level={2} title={o("connectionBudget")}>
              {budget && (
                <p>
                  {o("budgetLine", {
                    used: number(budget.processWeight * m.data.httpReplicas),
                    budget: number(budget.clusterBudget),
                    processes: number(m.data.httpReplicas),
                    weight: number(budget.processWeight),
                  })}
                </p>
              )}
              {m.data.draining && (
                <Notice tone="warning">{o("draining")}</Notice>
              )}
              <div className="platform-table-scroll">
                <table className="platform-table">
                  <caption>{o("pools")}</caption>
                  <thead>
                    <tr>
                      <th>{o("lane")}</th>
                      <th>{o("inUse")}</th>
                      <th>{o("waiting")}</th>
                      <th>{o("timeouts")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {m.data.pools.map((p) => (
                      <tr key={p.pool}>
                        <td>{p.pool}</td>
                        <td>{`${p.inUse} / ${p.maxConnections}`}</td>
                        <td>{p.waiting}</td>
                        <td>{p.timeouts}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </Card>
          </div>
        </>
      )}
    </>
  );
}

function SlowShops({ token }: { token: string }) {
  const o = usePlatformOperationsText(),
    { number } = useLocale(),
    { milliseconds, share } = useMeasures();
  const [hours, setHours] = useState(24);
  const r = usePlatformResource<Operations>(
    token,
    `/api/platform/operations?hours=${hours}&sort=latency&limit=20`,
  );
  const rows = r.data?.elements.filter((e) => e.health.meanMs !== null) ?? [];
  return (
    <Card
      level={2}
      title={o("perShop")}
      actions={
        <Select
          aria-label={o("window")}
          value={hours}
          onChange={(e) => setHours(Number(e.target.value))}
        >
          {windows.map(([h, w]) => (
            <option key={h} value={h}>
              {o(w)}
            </option>
          ))}
        </Select>
      }
    >
      <p className="platform-muted">{o("perShopHint")}</p>
      <ResourceState
        loading={r.loading}
        error={r.error}
        hasData={!!r.data}
        onRetry={r.reload}
      />
      {r.data &&
        (rows.length ? (
          <div className="platform-table-scroll">
            <table className="platform-table">
              <thead>
                <tr>
                  <th>{o("shop")}</th>
                  <th>{o("meanLatency")}</th>
                  <th>{o("maxLatency")}</th>
                  <th>{o("calls")}</th>
                  <th>{o("errorRate")}</th>
                  <th>{o("filterLight")}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((e) => (
                  <tr key={e.id}>
                    <td>
                      <code>{e.id}</code>
                    </td>
                    <td>{milliseconds(e.health.meanMs ?? 0, 1)}</td>
                    <td>{milliseconds(e.health.maxMs)}</td>
                    <td>{number(e.health.calls)}</td>
                    <td>{share(e.health.errorRate)}</td>
                    <td>
                      <Badge tone={lightTone[e.health.light]}>
                        {o(lightWord[e.health.light])}
                      </Badge>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <EmptyState title={o("noRoutes")} />
        ))}
    </Card>
  );
}

function SlowQueries({ token }: { token: string }) {
  const o = usePlatformOperationsText(),
    { number, date } = useLocale(),
    { decimal } = useMeasures();
  const [order, setOrder] = useState<"total" | "mean">("total");
  const r = usePlatformResource<Statements>(
    token,
    `/api/platform/statements?order=${order}&limit=20`,
  );
  return (
    <Card
      level={2}
      title={o("slowQueries")}
      actions={
        <Select
          aria-label={o("sortBy")}
          value={order}
          onChange={(e) => setOrder(e.target.value as "total" | "mean")}
        >
          <option value="total">{o("byTotal")}</option>
          <option value="mean">{o("byMean")}</option>
        </Select>
      }
    >
      <ResourceState
        loading={r.loading}
        error={r.error}
        hasData={!!r.data}
        onRetry={r.reload}
      />
      {r.data &&
        (!r.data.collecting ? (
          <Notice tone="neutral">
            {o("statementsOff", {
              installed: o(r.data.availability.installed ? "yes" : "no"),
              preloaded: o(r.data.availability.preloaded ? "yes" : "no"),
            })}
          </Notice>
        ) : r.data.statements.length ? (
          <>
            {r.data.since && (
              <p className="platform-muted">
                {o("statementsSince", { since: date(r.data.since) })}
              </p>
            )}
            <div className="platform-table-scroll">
              <table className="platform-table" data-testid="statement-table">
                <thead>
                  <tr>
                    <th>{o("statement")}</th>
                    <th>{o("calls")}</th>
                    <th>{o("totalMs")}</th>
                    <th>{o("meanMs")}</th>
                    <th>{o("maxLatency")}</th>
                  </tr>
                </thead>
                <tbody>
                  {r.data.statements.map((s, i) => (
                    <tr key={s.id ?? i}>
                      <td className="platform-statement">
                        {s.statement &&
                        !s.statement.includes("<insufficient") ? (
                          <code>{s.statement}</code>
                        ) : (
                          <small className="platform-muted">
                            {o("hiddenStatement")}
                          </small>
                        )}
                      </td>
                      <td>{number(s.calls)}</td>
                      <td>{number(Math.round(s.totalMs))}</td>
                      <td>{decimal(s.meanMs, 2)}</td>
                      <td>{decimal(s.maxMs, 1)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        ) : (
          <EmptyState title={o("noRoutes")} />
        ))}
    </Card>
  );
}

function Queues({ token }: { token: string }) {
  const o = usePlatformOperationsText(),
    { number } = useLocale(),
    { share, duration } = useMeasures();
  const b = usePlatformResource<Backlogs>(token, "/api/platform/backlogs");
  const i = usePlatformResource<{ process: { publicCache: PublicCache } }>(
    token,
    "/api/platform/infrastructure",
  );
  const cache = i.data?.process.publicCache;
  const lookups = cache ? cache.hits + cache.misses : 0;
  return (
    <div className="platform-provider-grid">
      <Card level={2} title={o("cache")}>
        <ResourceState
          loading={i.loading}
          error={i.error}
          hasData={!!i.data}
          onRetry={i.reload}
        />
        {cache &&
          (cache.enabled && cache.listening ? (
            <dl className="platform-facts">
              <div>
                <dt>{o("hitRate")}</dt>
                <dd>{lookups ? share(cache.hits / lookups) : "—"}</dd>
              </div>
              <div>
                <dt>{o("hits")}</dt>
                <dd>{number(cache.hits)}</dd>
              </div>
              <div>
                <dt>{o("misses")}</dt>
                <dd>{number(cache.misses)}</dd>
              </div>
              <div>
                <dt>{o("entries")}</dt>
                <dd>{number(cache.entries)}</dd>
              </div>
            </dl>
          ) : (
            <p className="platform-muted">{o("cacheOff")}</p>
          ))}
      </Card>
      <Card level={2} title={o("queues")}>
        <ResourceState
          loading={b.loading}
          error={b.error}
          hasData={!!b.data}
          onRetry={b.reload}
        />
        {b.data && (
          <>
            <div className="platform-table-scroll">
              <table className="platform-table" data-testid="queue-table">
                <thead>
                  <tr>
                    <th>{o("lane")}</th>
                    <th>{o("pending")}</th>
                    <th>{o("oldest")}</th>
                    <th>{o("retrying")}</th>
                    <th>{o("quarantined")}</th>
                  </tr>
                </thead>
                <tbody>
                  {b.data.outbox.lanes.map((l) => (
                    <tr key={l.subscriber}>
                      <td>{l.subscriber}</td>
                      <td>{number(l.pending)}</td>
                      <td>{duration(l.oldestPendingSeconds)}</td>
                      <td>{number(l.retrying)}</td>
                      <td>{number(l.quarantined)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <dl className="platform-facts">
              <div>
                <dt>{o("flows")}</dt>
                <dd>
                  {b.data.flows.oldestDueSeconds === null
                    ? o("nothingDue")
                    : duration(b.data.flows.oldestDueSeconds)}
                </dd>
              </div>
              <div>
                <dt>{o("deliveries")}</dt>
                <dd>
                  {b.data.appDeliveries.oldestDueSeconds === null
                    ? o("nothingDue")
                    : duration(b.data.appDeliveries.oldestDueSeconds)}
                </dd>
              </div>
              {(["billingPeriods", "overdueMarks"] as const).map((step) => (
                <div key={step}>
                  <dt>{o(step)}</dt>
                  <dd>
                    {b.data!.due[step].due === 0
                      ? o("nothingDue")
                      : `${number(b.data!.due[step].due)} · ${duration(b.data!.due[step].oldestSeconds)}`}
                  </dd>
                </div>
              ))}
              <div>
                <dt>{o("imports")}</dt>
                <dd>
                  {b.data.imports.length
                    ? b.data.imports
                        .map((x) => `${x.state}: ${number(x.jobs)}`)
                        .join(" · ")
                    : o("nothingDue")}
                </dd>
              </div>
            </dl>
          </>
        )}
      </Card>
    </div>
  );
}

export default function PlatformPerformance({ token }: { token: string }) {
  return (
    <>
      <Routes token={token} />
      <SlowShops token={token} />
      <Queues token={token} />
      <SlowQueries token={token} />
    </>
  );
}
