/** Display only native admission metadata; a report is never an installation permission. */
import { Notice, Stack } from "../../../../../frontend/src/kit/ui";
import { type UpgradeBreak, useUpgradeText } from "./upgrade-i18n";
import { responseError } from "../../../../../frontend/src/shared/i18n/errors-i18n";
export type UpgradeReport = {
  ready: boolean;
  migrationRequired: boolean;
  migrationSteps: number;
  models: { name: string; records: number }[];
  /** What callers lose; anything not announced by a new major version blocks the installation. */
  breaks?: UpgradeBreak[];
  issue: { detail?: string; pointer?: string; kind?: string } | null;
};
function Breaks({ title, breaks }: { title: string; breaks: UpgradeBreak[] }) {
  const { t, explain } = useUpgradeText();
  if (!breaks.length) return null;
  return (
    <>
      <h4>{title}</h4>
      <Stack as="ul" gap="2" aria-label={title}>
        {breaks.map((b) => (
          <Stack
            as="li"
            gap="1"
            key={`${b.capability}:${b.consumer}:${b.kind}:${b.subject}:${b.from}`}
          >
            {explain(b)}
            <small>
              <code>{b.capability}</code> {b.fromVersion} → {b.toVersion}
              {b.consumer && <> · {t("usedBy", { app: b.consumer })}</>}
            </small>
          </Stack>
        ))}
      </Stack>
    </>
  );
}
export default function AppUpgradeReport({
  report,
}: {
  report: UpgradeReport;
}) {
  const { t } = useUpgradeText();
  const breaks = report.breaks ?? [],
    announced = breaks.filter((b) => b.announced);
  return (
    <section className="app-upgrade-report" aria-label={t("title")}>
      <h3>{t(report.ready ? "ready" : "blocked")}</h3>
      <p>{t("hint")}</p>
      {report.migrationRequired && (
        <p>
          <strong>{t("migration")}</strong> · {t("steps")}:{" "}
          {report.migrationSteps}
        </p>
      )}
      {!!report.models.length && (
        <dl aria-label={t("records")}>
          {report.models.map((m) => (
            <div key={m.name}>
              <dt>{m.name}</dt>
              <dd>
                {m.records} · {t("records")}
              </dd>
            </div>
          ))}
        </dl>
      )}
      {report.issue && (
        <div>
          <Notice tone="danger">
            {
              responseError(report.issue.detail ?? "", 400, report.issue)
                .message
            }
            {report.issue.pointer && <code>{report.issue.pointer}</code>}
          </Notice>
          <details>
            <summary>{t("diagnostic")}</summary>
            <code>{report.issue.detail}</code>
          </details>
        </div>
      )}
      <Breaks
        title={t("refused")}
        breaks={breaks.filter((b) => !b.announced)}
      />
      <Breaks title={t("announced")} breaks={announced} />
      {!!announced.length && <p>{t("announcedHint")}</p>}
    </section>
  );
}
