/** Real infrastructure probes, bounded lifetime traffic and process-local resource counters. */
import HTTPResponses from "./HTTPResponses";
import { useEffect, useState } from "react";
import { useControlText } from "../shared/i18n/control-i18n";
import { usePlatformAIText } from "../shared/i18n/platform-ai-i18n";
import { Badge, Button, Card, EmptyState, Notice, Spinner } from "../kit/ui";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import { useLocale } from "../shared/i18n/i18n";
import { useMeasures } from "../shared/i18n/measures";
import {
  platformRequest as request,
  type Infrastructure,
  type Traffic,
} from "./platform-api";
export function TrafficTable({ rows }: { rows: Traffic[] }) {
  const c = useControlText(),
    t = usePlatformText(),
    { number } = useLocale(),
    { decimal, milliseconds } = useMeasures();
  return (
    <div className="platform-table-scroll">
      <table className="platform-table">
        <thead>
          <tr>
            <th>{t("channels")}</th>
            <th>{c("calls")}</th>
            <th>{t("failures")}</th>
            <th>{c("latency")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.channel}>
              <td>{r.channel}</td>
              <td>{number(r.calls)}</td>
              <td>
                <HTTPResponses traffic={r} />
              </td>
              <td>
                {r.timedCalls
                  ? `${decimal(r.totalMs / r.timedCalls, 1)} / ${milliseconds(r.maxMs)}`
                  : "—"}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
export default function PlatformInfrastructure({ token }: { token: string }) {
  const c = useControlText(),
    a = usePlatformAIText(),
    t = usePlatformText(),
    { number } = useLocale(),
    { share, fileSize, milliseconds } = useMeasures();
  const [data, setData] = useState<Infrastructure>(),
    [error, setError] = useState(false),
    [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let live = true;
    setError(false);
    request<Infrastructure>(token, "/api/platform/infrastructure")
      .then((v) => {
        if (live) setData(v);
      })
      .catch(() => {
        if (live) setError(true);
      });
    return () => {
      live = false;
    };
  }, [token, attempt]);
  return (
    <>
      <p className="platform-muted">{c("metricsHint")}</p>
      {error && (
        <Notice
          tone="danger"
          action={
            <Button onClick={() => setAttempt((x) => x + 1)}>
              {a("reload")}
            </Button>
          }
        >
          {t("retry")}
        </Notice>
      )}
      {!data ? (
        !error && (
          <div className="platform-loading">
            <Spinner label={t("loading")} />
          </div>
        )
      ) : (
        <>
          <div className="platform-provider-grid">
            <Card
              level={2}
              title={c("database")}
              actions={
                <Badge tone={data.database.healthy ? "positive" : "danger"}>
                  {c(data.database.healthy ? "healthy" : "unavailable")}
                </Badge>
              }
            >
              <p className="platform-muted">{c("databaseHint")}</p>
              <dl className="platform-facts">
                <div>
                  <dt>{c("probe")}</dt>
                  <dd>{milliseconds(data.database.probeMs)}</dd>
                </div>
                <div>
                  <dt>{c("size")}</dt>
                  <dd>{fileSize(data.database.bytes)}</dd>
                </div>
                <div>
                  <dt>{c("connections")}</dt>
                  <dd>
                    {data.process.poolConnections} / {data.process.poolIdle}
                  </dd>
                </div>
              </dl>
              <small className="platform-muted">{data.database.version}</small>
            </Card>
            <Card
              level={2}
              title={c("vectors")}
              actions={
                <Badge tone={data.qdrant.healthy ? "positive" : "danger"}>
                  {c(data.qdrant.healthy ? "healthy" : "unavailable")}
                </Badge>
              }
            >
              <p className="platform-muted">{c("vectorsHint")}</p>
              <dl className="platform-facts">
                <div>
                  <dt>{c("probe")}</dt>
                  <dd>{milliseconds(data.qdrant.probeMs)}</dd>
                </div>
              </dl>
            </Card>
            <Card level={2} title={c("runtime")}>
              <p className="platform-muted">{c("runtimeHint")}</p>
              <dl className="platform-facts">
                <div>
                  <dt>{c("cpu")}</dt>
                  <dd>
                    {share(
                      data.resources.containerCpuPercent === null
                        ? null
                        : data.resources.containerCpuPercent / 100,
                    )}
                  </dd>
                </div>
                <div>
                  <dt>{c("memory")}</dt>
                  <dd>
                    {fileSize(data.resources.containerMemoryBytes)} /{" "}
                    {fileSize(data.resources.containerMemoryLimitBytes)}
                  </dd>
                </div>
                <div>
                  <dt>{c("processMemory")}</dt>
                  <dd>{fileSize(data.resources.processResidentBytes)}</dd>
                </div>
                <div>
                  <dt>{t("events")}</dt>
                  <dd>{number(data.pendingEvents)}</dd>
                </div>
                <div>
                  <dt>{c("cache")}</dt>
                  <dd>
                    {number(data.process.readCache.decodedHits)} /{" "}
                    {number(data.process.readCache.payloadLoads)}
                  </dd>
                </div>
              </dl>
            </Card>
          </div>
          <Card level={2} title={t("traffic")}>
            {data.channels.length ? (
              <TrafficTable rows={data.channels} />
            ) : (
              <EmptyState title={a("noTraffic")} />
            )}
            <p className="platform-muted">{c("resourceHint")}</p>
          </Card>
        </>
      )}
    </>
  );
}
