/** Whole-shop knowledge census, operational next steps and provenance activity; examples never masquerade as learned facts. */
import { Card, Notice } from "../../../../../frontend/src/kit/ui";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  useKnowledgeText,
  type KnowledgeWord,
} from "../../../../../frontend/src/shared/i18n/knowledge-i18n";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import Icon from "../../../../../frontend/src/shared/ui/Icon";
import type { Workspace } from "./knowledge-types";
const eventKey: Record<string, KnowledgeWord> = {
  "knowledge.document.ingested": "event_ingested",
  "knowledge.document.updated": "event_updated",
  "knowledge.document.visibility": "event_visibility",
  "knowledge.document.archived": "event_archived",
  "knowledge.document.restored": "event_restored",
  "intelligence.decision": "event_decision",
  "intelligence.claim.reviewed": "event_claimReviewed",
  "intelligence.experiment.changed": "event_experimentChanged",
  "intelligence.experiment.result": "event_experimentResult",
  "merchant.change.applied": "event_changeApplied",
};
const domainKey: Record<string, KnowledgeWord> = {
  enterprise: "domain_enterprise",
  business_model: "domain_business_model",
  software_architecture: "domain_software_architecture",
  experience: "domain_experience",
};
type IndexStatus = {
  domains?: string[];
  authoritativeLedger?: boolean;
};
export default function KnowledgeOverview({
  workspace,
  request,
  onTab,
  onCreate,
}: {
  workspace: Workspace;
  request: RequestFn;
  onTab: (tab: string) => void;
  onCreate: () => void;
}) {
  const k = useKnowledgeText(),
    { number, locale } = useLocale();
  const statusRead = useRead<IndexStatus>(request, "/api/knowledge/status");
  const domains = statusRead.data?.domains ?? [];
  const { totals } = workspace;
  return (
    <>
      <div className="knowledge-census">
        {(
          [
            ["products", "products", "explorer"],
            ["sources", "sources", "sources"],
            ["published", "published", "sources"],
            ["external", "external", "sources"],
            ["observedPairs", "observed", "observations"],
            ["approvedSuggestions", "approved", "observations"],
          ] as const
        ).map(([field, label, tab]) => (
          <button key={field} onClick={() => onTab(tab)}>
            <span className="knowledge-stat-label">{k(label)}</span>
            <strong>{number(totals[field] ?? 0)}</strong>
            <Icon name="arrow" />
          </button>
        ))}
      </div>
      <Card className="knowledge-how">
        <h2>{k("how")}</h2>
        <div>
          {(["collect", "connect", "apply"] as const).map((step, i) => (
            <article key={step}>
              <span className="knowledge-step-icon">
                <Icon name={i === 0 ? "layers" : i === 1 ? "graph" : "spark"} />
              </span>
              <h3>{k(step)}</h3>
              <p>{k(`${step}Text`)}</p>
            </article>
          ))}
        </div>
        <p className="knowledge-boundary">{k("boundary")}</p>
      </Card>
      {domains.length > 0 && (
        <Card>
          <h2>{k("graphDomainsTitle")}</h2>
          {statusRead.data?.authoritativeLedger === false && (
            <Notice tone="neutral">{k("graphDomainsBoundary")}</Notice>
          )}
          <ul>
            {domains.map((domain) => (
              <li key={domain}>
                {domainKey[domain] ? k(domainKey[domain]) : domain}
              </li>
            ))}
          </ul>
        </Card>
      )}
      <div className="knowledge-overview-grid">
        <Card>
          <h2>{k("gaps")}</h2>
          <div className="knowledge-next">
            {workspace.canWrite && (
              <button onClick={onCreate}>
                <Icon name="plus" />
                <span>
                  <strong>{k("addSource")}</strong>
                  <small>{k("gapSource")}</small>
                </span>
                <Icon name="arrow" />
              </button>
            )}
            <button onClick={() => onTab("sources")}>
              <Icon name="lock" />
              <span>
                <strong>
                  {number((totals.sources ?? 0) - (totals.published ?? 0))} ·{" "}
                  {k("private")}
                </strong>
                <small>{k("gapReview")}</small>
              </span>
              <Icon name="arrow" />
            </button>
            <button onClick={() => onTab("preview")}>
              <Icon name="chat" />
              <span>
                <strong>{k("preview")}</strong>
                <small>{k("gapTest")}</small>
              </span>
              <Icon name="arrow" />
            </button>
          </div>
        </Card>
        <Card>
          <h2>{k("activity")}</h2>
          {!workspace.activity.length && <p>{k("emptyActivity")}</p>}
          <ol className="knowledge-timeline">
            {workspace.activity.map((e) => (
              <li key={e.id}>
                <span className="knowledge-timeline-dot" />
                <div>
                  <strong>
                    {eventKey[e.kind] ? k(eventKey[e.kind]) : e.kind}
                  </strong>
                  <small>
                    {new Intl.DateTimeFormat(locale, {
                      dateStyle: "medium",
                      timeStyle: "short",
                    }).format(new Date(e.time))}
                  </small>
                  {e.sourceId && <code>{e.sourceId}</code>}
                </div>
              </li>
            ))}
          </ol>
        </Card>
      </div>
    </>
  );
}
