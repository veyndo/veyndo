/** The four knowledge domains with their real sources, searchable passages and last change; an unread status is never shown as zero. */
import { Card, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  useKnowledgeText,
  type KnowledgeWord,
} from "../../../../../frontend/src/shared/i18n/knowledge-i18n";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const domainKey: Record<string, KnowledgeWord> = {
  enterprise: "domain_enterprise",
  business_model: "domain_business_model",
  software_architecture: "domain_software_architecture",
  experience: "domain_experience",
};
type DomainStatus = {
  domain: string;
  documents: number;
  chunks: number;
  indexedChunks: number;
  pendingChunks: number;
  updatedAt?: string | null;
};
type IndexStatus = {
  domainStatus?: DomainStatus[];
  /** When the shop's own records were last projected; null until the worker did so once. */
  projectedAt?: string | null;
  authoritativeLedger?: boolean;
};
export default function KnowledgeDomains({ request }: { request: RequestFn }) {
  const k = useKnowledgeText(),
    { number, locale } = useLocale();
  const { data, error } = useRead<IndexStatus>(
    request,
    "/api/knowledge/status",
  );
  const domains = data?.domainStatus ?? [];
  if (error)
    return (
      <Card title={k("graphDomainsTitle")} level={2}>
        <Notice tone="danger">{k("domainStatusError")}</Notice>
      </Card>
    );
  if (!domains.length) return null;
  const facts = (d: DomainStatus) => {
    if (!d.documents)
      return [
        k(
          d.domain !== "enterprise" && !data?.projectedAt
            ? "domainNotBuilt"
            : "domainEmpty",
        ),
      ];
    const lines = [
      k("domainSources").replace("{count}", number(d.documents)),
      k("domainSearchable")
        .replace("{indexed}", number(d.indexedChunks))
        .replace("{count}", number(d.chunks)),
    ];
    if (d.pendingChunks > 0)
      lines.push(
        k("domainPending").replace("{count}", number(d.pendingChunks)),
      );
    if (d.updatedAt) {
      const date = new Intl.DateTimeFormat(locale, {
        dateStyle: "medium",
        timeStyle: "short",
      }).format(new Date(d.updatedAt));
      lines.push(k("domainChanged").replace("{date}", date));
    }
    return lines;
  };
  return (
    <Card title={k("graphDomainsTitle")} level={2}>
      {data?.authoritativeLedger === false && (
        <Notice tone="neutral">{k("graphDomainsBoundary")}</Notice>
      )}
      <ul>
        {domains.map((d) => (
          <li key={d.domain}>
            <Stack gap="1">
              <strong>
                {domainKey[d.domain] ? k(domainKey[d.domain]) : d.domain}
              </strong>
              <Stack direction="row" wrap gap="4">
                {facts(d).map((fact) => (
                  <small key={fact}>{fact}</small>
                ))}
              </Stack>
            </Stack>
          </li>
        ))}
      </ul>
    </Card>
  );
}
