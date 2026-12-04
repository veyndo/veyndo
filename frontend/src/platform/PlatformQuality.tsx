/** Operator quality view: deployed commit, nightly verification, production smoke, journeys against production and the latest releases with their smoke result, read from GitHub Actions when configured. */
import { Badge, Card, EmptyState, LinkButton, Notice } from "../kit/ui";
import { useLocale } from "../shared/i18n/i18n";
import {
  usePlatformOperationsText,
  type PlatformOperationsWord,
} from "../shared/i18n/platform-operations-i18n";
import {
  usePlatformResource,
  type Quality,
  type RunPart,
} from "./operations-api";
import { ResourceState } from "./PlatformOperations";

/** The badge of a run's state; an unfinished run is running whatever its conclusion. */
export function outcome(
  status: string,
  conclusion: string | null,
): [PlatformOperationsWord, "positive" | "danger" | "warning" | "neutral"] {
  if (status !== "completed") return ["running", "warning"];
  if (conclusion === "success") return ["success", "positive"];
  if (conclusion === "cancelled" || conclusion === "skipped")
    return ["cancelled", "neutral"];
  return ["failure", "danger"];
}

function Runs({ title, part }: { title: string; part?: RunPart }) {
  const o = usePlatformOperationsText(),
    { date } = useLocale();
  return (
    <Card level={2} title={title}>
      {!part ? (
        <p className="platform-muted">{o("journeysOff")}</p>
      ) : !part.available ? (
        <Notice tone="warning">
          {o("sourceUnavailable", { error: part.error ?? "—" })}
        </Notice>
      ) : part.runs.length ? (
        <div className="platform-table-scroll">
          <table className="platform-table">
            <thead>
              <tr>
                <th>{o("result")}</th>
                <th>{o("commit")}</th>
                <th>{o("started")}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {part.runs.slice(0, 10).map((r) => {
                const [word, tone] = outcome(r.status, r.conclusion);
                return (
                  <tr key={r.id}>
                    <td>
                      <Badge tone={tone}>{o(word)}</Badge>
                    </td>
                    <td>
                      <code>{r.commit ?? "—"}</code>
                      {r.title && (
                        <small className="platform-muted">{r.title}</small>
                      )}
                    </td>
                    <td>{r.startedAt ? date(r.startedAt) : "—"}</td>
                    <td>
                      <LinkButton
                        size="sm"
                        tone="ghost"
                        href={r.url}
                        target="_blank"
                        rel="noreferrer"
                      >
                        {o("openRun")}
                      </LinkButton>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      ) : (
        <EmptyState title={o("noRuns")} />
      )}
    </Card>
  );
}

export default function PlatformQuality({ token }: { token: string }) {
  const o = usePlatformOperationsText(),
    { date } = useLocale();
  const r = usePlatformResource<Quality>(token, "/api/platform/quality");
  const d = r.data;
  return (
    <>
      <ResourceState
        loading={r.loading}
        error={r.error}
        hasData={!!d}
        onRetry={r.reload}
      />
      {d && (
        <>
          <dl className="platform-facts" data-testid="quality-deployed">
            <div>
              <dt>{o("deployed")}</dt>
              <dd>
                <code>{d.deployedCommit ?? o("unknown")}</code>
              </dd>
            </div>
          </dl>
          {!d.configured ? (
            <Notice tone="neutral">{o("qualityOff")}</Notice>
          ) : (
            <>
              <Card level={2} title={o("releases")}>
                {d.releases?.length ? (
                  <div className="platform-table-scroll">
                    <table className="platform-table">
                      <thead>
                        <tr>
                          <th>{o("commit")}</th>
                          <th>{o("started")}</th>
                          <th>{o("smoke")}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {d.releases.map((x, i) => {
                          const [word, tone] = outcome(x.status, x.smoke);
                          return (
                            <tr key={`${x.commit}-${i}`}>
                              <td>
                                <code>{x.commit ?? "—"}</code>
                                {x.title && (
                                  <small className="platform-muted">
                                    {x.title}
                                  </small>
                                )}
                              </td>
                              <td>{x.at ? date(x.at) : "—"}</td>
                              <td>
                                <Badge tone={tone}>{o(word)}</Badge>
                              </td>
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                ) : (
                  <EmptyState title={o("noRuns")} />
                )}
              </Card>
              <div className="platform-provider-grid">
                <Runs title={o("nightly")} part={d.nightly?.runs} />
                <Runs title={o("smoke")} part={d.smoke?.runs} />
                <Runs title={o("journeys")} part={d.journeys?.runs} />
              </div>
            </>
          )}
        </>
      )}
    </>
  );
}
