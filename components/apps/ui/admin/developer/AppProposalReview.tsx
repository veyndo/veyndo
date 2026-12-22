/** AI generation is an explicit reviewed proposal: every changed member with both values, open decisions between a person and the AI, and no automatic canvas replacement. */
import { Button, Notice } from "../../../../../frontend/src/kit/ui";
import { useCanvasText } from "../../../../../frontend/src/shared/canvas/canvas-i18n";
import type { AppStudio } from "./useAppStudio";
import { overtaken } from "./useAppProposal";
import {
  differenceGroups,
  proposalChanges,
  type Difference,
} from "./app-proposal";
import MergeConflicts from "../../../../../frontend/src/shared/merge/MergeConflicts";
import {
  DocumentPath,
  DocumentValue,
} from "../../../../../frontend/src/shared/merge/DocumentValues";
import { SourceDiff } from "./AppSourceDiff";
import { useBuildingText } from "../../../../../frontend/src/shared/i18n/app-building-i18n";
import { useAppReviewText } from "../../../../../frontend/src/shared/i18n/app-review-i18n";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import type { NativeLifecycle } from "../../../../../frontend/src/shared/apps/native/types";
import { useLifecycleText } from "../../../../../frontend/src/shared/i18n/native-lifecycle-i18n";
import { useWorkflowStateText } from "../../../../../frontend/src/shared/i18n/workflow-state-text";
import { usePermissionText } from "../../../../identity/ui/admin/team/permission-i18n";
export default function AppProposalReview({
  studio,
  comparing,
  onPreview,
}: {
  studio: AppStudio;
  comparing?: boolean;
  onPreview?: (value: boolean) => void;
}) {
  const cv = useCanvasText();
  const t = useBuildingText(),
    life = useLifecycleText(),
    { r } = useAppReviewText(),
    { locale } = useLocale(),
    p = studio.proposal,
    stale = overtaken(p, studio.manifest, studio.env);
  if (!p) return null;
  const changes = proposalChanges(studio.manifest, p.build.manifest);
  const heading = (group: Difference["group"]) =>
    group === "workflows"
      ? life("title")
      : group === "details" || group === "code"
        ? r(group)
        : t(group);
  return (
    <section className="app-proposal" aria-label={t("proposal")}>
      <h3>{t("proposal")}</h3>
      <p>{t("proposalHint")}</p>
      <p>{contentText(p.build.summary, locale, studio.mainLocale)}</p>
      {p.build.designEvidence && (
        <details>
          <summary>{cv("references")}</summary>
          <ul>
            {p.build.designEvidence.sources.map((source, index) => (
              <li key={index}>
                <code>{source.url ?? cv("references")}</code> ·{" "}
                {cv(
                  source.status === "provided" ||
                    source.status === "partial" ||
                    source.status === "unavailable"
                    ? source.status
                    : "references",
                )}
                {source.digest && (
                  <small> · {source.digest.slice(0, 12)}</small>
                )}
                {source.status !== "provided" && (
                  <p>
                    {cv(
                      source.status === "partial"
                        ? "captureHint"
                        : "unavailableHint",
                    )}
                  </p>
                )}
              </li>
            ))}
          </ul>
        </details>
      )}
      <MergeConflicts
        kind="app"
        conflicts={p.build.conflicts ?? []}
        accept={p.accept}
        disabled={studio.busy}
        onChoose={studio.chooseConflicts}
      />
      <div className="app-proposal-groups">
        {differenceGroups.map((group) => {
          const rows = changes.filter((c) => c.group === group);
          return (
            <div key={group}>
              <strong>{heading(group)}</strong>
              <ul>
                {rows.map((c) => (
                  <Change
                    key={`${c.kind}:${c.pointer}`}
                    change={c}
                    contract={p.build.manifest.lifecycles?.find(
                      (w) => c.pointer === `/lifecycles/${w.object}`,
                    )}
                    mainLocale={studio.mainLocale}
                  />
                ))}
              </ul>
              {!rows.length && <small>{t("noChanges")}</small>}
            </div>
          );
        })}
      </div>
      {stale && <Notice tone="danger">{r("stale")}</Notice>}
      <div className="app-agent-options">
        {onPreview && (
          <Button
            type="button"
            aria-pressed={!!comparing}
            disabled={stale}
            onClick={() => onPreview(!comparing)}
          >
            {cv(comparing ? "before" : "after")}
          </Button>
        )}
        {stale && (
          <Button
            tone="primary"
            type="button"
            disabled={studio.busy}
            onClick={() => void studio.run(studio.mergeProposal)}
          >
            {r("merge")}
          </Button>
        )}
        <Button
          tone={stale ? undefined : "primary"}
          type="button"
          disabled={stale || studio.busy}
          onClick={() => void studio.run(studio.acceptProposal)}
        >
          {t("accept")}
        </Button>
        <Button type="button" onClick={studio.discardProposal}>
          {t("discard")}
        </Button>
      </div>
    </section>
  );
}
function Change({
  change,
  contract,
  mainLocale,
}: {
  change: Difference;
  contract?: NativeLifecycle;
  mainLocale: string;
}) {
  const t = useBuildingText(),
    { r } = useAppReviewText(),
    { before, after, kind, pointer } = change;
  const source =
    /\/(source|wasmSource)$/.test(pointer) &&
    typeof (before ?? "") === "string" &&
    typeof (after ?? "") === "string";
  return (
    <li>
      <span>{kind === "moved" ? r("moved") : t(kind)}</span>{" "}
      <DocumentPath kind="app" pointer={pointer} />
      {contract && kind !== "removed" && (
        <WorkflowSummary contract={contract} mainLocale={mainLocale} />
      )}
      <details>
        <summary>{r(source ? "sourceChanges" : "showValues")}</summary>
        {source ? (
          <SourceDiff
            before={(before as string) ?? ""}
            after={(after as string) ?? ""}
          />
        ) : (
          <>
            {kind !== "added" && (
              <div>
                <small>{r("before")}</small> <DocumentValue value={before} />
              </div>
            )}
            {kind !== "removed" && (
              <div>
                <small>{r("after")}</small> <DocumentValue value={after} />
              </div>
            )}
          </>
        )}
      </details>
    </li>
  );
}
function WorkflowSummary({
  contract,
  mainLocale,
}: {
  contract: NativeLifecycle;
  mainLocale: string;
}) {
  const life = useLifecycleText(),
    nativeState = useWorkflowStateText(),
    permission = usePermissionText(),
    { locale } = useLocale();
  const name = (id: string) =>
    contentText(
      contract.states.find((s) => s.id === id)?.label ?? {},
      locale,
      mainLocale,
    ) || nativeState(contract.object, id);
  return (
    <div className="app-workflow-edges">
      {contract.transitions.map((edge) => (
        <span key={edge.id}>
          <strong>{contentText(edge.label, locale, mainLocale)}</strong>
          {name(edge.from)} → {name(edge.to)}
          {edge.guards?.map((g) => (
            <small key={g}>{life(g as "payment.ready")}</small>
          ))}
          {edge.requiredPermissions?.map((scope) => (
            <small key={scope}>
              {permission(scope)} ({scope})
            </small>
          ))}
        </span>
      ))}
    </div>
  );
}
