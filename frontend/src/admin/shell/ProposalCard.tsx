/** ProposalCard shows how a need ended and keeps the review of its changes separate from workspace orchestration; approval waits for a usable shop twin simulation. */
import { Button, LinkButton, Notice } from "../../kit/ui";
import { useAgentWorkspaceText } from "../../shared/i18n/agent-workspace-i18n";
import { useAppText } from "../../shared/i18n/app-i18n";
import { useLocale } from "../../shared/i18n/i18n";
import { useBuildingText } from "../../shared/i18n/app-building-i18n";
import { useStudioNavigation } from "./navigation";
import Icon from "../../shared/ui/Icon";
import type { Message } from "./studio-types";
import { useCompositionText } from "../../../../components/studio/ui/admin/workspace/composition-i18n";
import { matchesWorkspaceNavigation } from "../../shared/grid/workspace-view";
import { useExperienceUIText } from "../../shared/i18n/experience-ui-i18n";
import type { WorkspaceView } from "../../shared/grid/workspace-view";
import { useScenarioText } from "../../../../components/intelligence/ui/admin/scenarios/scenario-i18n";
import OperationFacts, {
  useOperationFacts,
  type OperationFactsIndex,
} from "../../shared/agents/OperationFacts";
import type { RequestFn } from "./studio-types";
import ProposalSimulation from "../../../../components/studio/ui/admin/proposals/ProposalSimulation";
import MergeReview from "../../shared/merge/MergeReview";
import {
  settledMerge,
  type MergeDecision,
} from "../../shared/merge/useMergeDecision";
import type { Met } from "../../shared/merge/merge";
import { useMergeText } from "../../shared/i18n/merge-i18n";
import NeedVerdict, {
  type NeedSteps,
} from "../../../../components/intelligence/ui/admin/assistant/NeedVerdict";
import DescribedViewCard from "../../../../components/studio/ui/admin/views/DescribedViewCard";
import type { DescribedView } from "../../../../components/studio/ui/admin/views/view-model";
import { GoalReview } from "../../../../components/intelligence/ui/admin/intelligence/GoalTerms";
import { approvable } from "../../../../components/studio/ui/admin/proposals/proposal-simulation-model";
export default function ProposalCard({
  message,
  onApply,
  busy,
  canApply,
  approvalStarted = false,
  reviewLabel,
  onOpenView,
  onOpenWorkspace,
  onOpenDraft,
  onTest,
  request,
  operationFacts,
  decision,
  merged,
  needSteps,
  developmentStarted,
}: {
  message: Message;
  /** Documents of this proposal that wait for a person because both sides changed the same place. */
  decision?: MergeDecision;
  /** Documents this proposal was merged into when it was approved. */
  merged?: Met[];
  /** How the next step of the verdict is taken; without it the card only names the step. */
  needSteps?: NeedSteps;
  /** The development this verdict proposes was already approved. */
  developmentStarted?: boolean;
  /** Loads the typed facts of each proposed operation for review; without it steps show no facts. */
  request?: RequestFn;
  /** Facts already loaded by the caller, keyed by operation name. */
  operationFacts?: OperationFactsIndex;
  onApply: () => void;
  busy: boolean;
  canApply: boolean;
  approvalStarted?: boolean;
  reviewLabel?: string;
  onTest?: () => void;
  onOpenWorkspace?: (view: WorkspaceView, document?: unknown) => void;
  /** Opens a described view in its editor, where the member checks and saves it. */
  onOpenDraft?: (view: DescribedView) => void;
  onOpenView?: (
    view: NonNullable<
      NonNullable<Message["data"]["preview"]>["proposal"]["view"]
    >,
  ) => void;
}) {
  const { t, money } = useLocale();
  const { a } = useAppText();
  const composed = useCompositionText();
  const b = useBuildingText(),
    aw = useAgentWorkspaceText();
  const { u } = useExperienceUIText();
  const { m } = useMergeText();
  const { tabLabel } = useStudioNavigation();
  const preview = message.data.preview;
  const scenarioText = useScenarioText();
  // Only a proposal with operation steps reads the operations graph.
  const loadedFacts = useOperationFacts(
    operationFacts || !preview?.proposal.operations?.length
      ? undefined
      : request,
  );
  const factsIndex = operationFacts ?? loadedFacts;
  const factsReady = Object.keys(factsIndex).length > 0;
  if (!preview) return null;
  const view = preview.proposal.view;
  const viewMatches =
    !view || matchesWorkspaceNavigation(view, preview.proposal.navigation);
  const changes = preview.proposal.changes;
  const verdict = (
    <NeedVerdict
      verdict={preview.verdict}
      cost={preview.cost}
      steps={needSteps}
      busy={busy}
      started={developmentStarted}
    />
  );
  const described = preview.proposal.saved_view && (
    <DescribedViewCard
      described={preview.proposal.saved_view}
      request={request}
      busy={busy}
      onOpen={onOpenDraft}
    />
  );
  const translations = new URL(location.href);
  translations.searchParams.set("studio", "commerce");
  translations.searchParams.set("settings", "languages");
  translations.searchParams.set("translationJob", message.data.taskId ?? "");
  translations.hash = "merchant";
  if (
    !changes.length &&
    !preview.proposal.experience &&
    !preview.proposal.app_action &&
    !preview.proposal.translation &&
    !preview.proposal.operations?.length &&
    !preview.proposal.view
  )
    return (
      <>
        {verdict}
        {described}
      </>
    );
  const review = (
    <section
      className={`proposal-review ${message.applied ? "is-applied" : ""}`}
    >
      {!canApply && !busy && !message.applied && !approvalStarted && (
        <p>{t("readOnly")}</p>
      )}
      <header>
        <div className="review-status">
          <Icon name={message.applied ? "check" : "pulse"} size={18} />
          <span>{message.applied ? t("applied") : t("pending")}</span>
        </div>
        <span>
          {preview.proposal.operations?.length || changes.length || 1}
        </span>
      </header>
      {preview.proposal.operations?.map((step, index) => (
        <div className="review-product" key={index}>
          <b>
            {index + 1}. {step.label}
          </b>
          <OperationFacts
            operation={factsIndex[step.name]}
            known={!factsReady || step.name in factsIndex}
          />
          {step.name === "knowledge.goal.create" && (
            <GoalReview value={step.arguments_json} />
          )}
          <details>
            <summary>{step.name}</summary>
            <pre>{step.arguments_json}</pre>
          </details>
        </div>
      ))}
      {preview.proposal.view && (
        <div className="review-product">
          <strong>
            {tabLabel(
              view!.entity === "products" ? "productData" : view!.entity,
            )}
          </strong>
          {!viewMatches && <Notice tone="danger">{u("viewMismatch")}</Notice>}
          {viewMatches && onOpenWorkspace && (
            <Button
              tone="primary"
              type="button"
              disabled={busy}
              onClick={() =>
                onOpenWorkspace(
                  preview.proposal.view!,
                  preview.proposal.view_document,
                )
              }
            >
              <Icon name="box" />
              {composed("open")}
            </Button>
          )}
          <details>
            <summary>{t("details")}</summary>
            <pre>{JSON.stringify(preview.proposal.view.criteria, null, 2)}</pre>
          </details>
          {viewMatches && onOpenView && (
            <Button
              tone="primary"
              type="button"
              disabled={busy}
              onClick={() => onOpenView(preview.proposal.view!)}
            >
              {aw("openView")}
            </Button>
          )}
        </div>
      )}
      {changes.map((c) => {
        const before = preview.catalogBefore.find((p) => p.id === c.product_id);
        return (
          <div className="review-product" key={c.product_id}>
            <b>{before?.name || c.product_id}</b>
            {c.price != null && (
              <div>
                <span>{t("grossPrice")}</span>
                <div className="before-after">
                  <span>
                    <small>{t("before")}</small>
                    {money(before?.price || 0)}
                  </span>
                  <Icon name="arrow" size={16} />
                  <strong>
                    <small>{t("after")}</small>
                    {money(c.price)}
                  </strong>
                </div>
              </div>
            )}
            {c.stock != null && (
              <div>
                <span>{t("stock")}</span>
                <div className="before-after">
                  <span>{before?.stock}</span>
                  <Icon name="arrow" size={16} />
                  <strong>{c.stock}</strong>
                </div>
              </div>
            )}
          </div>
        );
      })}
      {preview.proposal.translation && (
        <div className="review-product">
          <b>
            {b("translationDrafts")} · {preview.proposal.translation}
          </b>
          <p>
            {preview.proposal.translation_products
              ? b("selectedTranslationBoundary").replace(
                  "{count}",
                  String(preview.proposal.translation_products.length),
                )
              : b("translationBoundary")}
          </p>
          {preview.proposal.translation_products && (
            <ul>
              {preview.proposal.translation_products.map((id) => (
                <li key={id}>
                  {preview.catalogBefore.find((p) => p.id === id)?.name ?? id}
                </li>
              ))}
            </ul>
          )}
          {message.applied && (
            <LinkButton href={translations.href}>
              {b("reviewTranslations")}
            </LinkButton>
          )}
        </div>
      )}
      {preview.proposal.app_action && (
        <div className="review-product">
          <b>{preview.proposal.app_action.app}</b>
          <p>{preview.proposal.app_action.action}</p>
          {Object.entries(
            JSON.parse(preview.proposal.app_action.arguments_json).fields ?? {},
          ).map(([field, value]) => (
            <p key={field}>
              <span>{a(field)}</span> ·{" "}
              <strong>
                {field === "fee_minor" && typeof value === "number"
                  ? money(value / 100)
                  : String(value)}
              </strong>
            </p>
          ))}
        </div>
      )}
      {preview.proposal.experience && (
        <div className="review-product">
          <b>{t("storefront")}</b>
          <p>
            {preview.proposal.experience.mode === "comparison"
              ? t("comparison")
              : preview.proposal.experience.mode === "discovery"
                ? t("discovery")
                : t("summary")}
          </p>
          <blockquote>{preview.proposal.experience.headline}</blockquote>
        </div>
      )}
      <ProposalSimulation
        simulation={preview.simulation}
        explanation={preview.explanation}
        names={Object.fromEntries(
          preview.catalogBefore.map((p) => [p.id, p.name]),
        )}
      />
      {decision && <MergeReview decision={decision} disabled={busy} />}
      {!decision?.documents.length && !!merged?.length && (
        <MergeReview decision={settledMerge(merged)} disabled />
      )}
      {!message.applied && !approvalStarted && !preview.proposal.view && (
        <footer>
          <span>
            <Icon name="lock" size={14} />
            {t("trust")}
          </span>
          <Button
            tone="primary"
            type="submit"
            disabled={busy || !canApply || !approvable(preview.simulation)}
            onClick={onApply}
          >
            {decision?.documents.length ? m("decide") : t("approve")}
            <Icon name="check" size={18} />
          </Button>
        </footer>
      )}
      {message.applied && onTest && (
        <footer>
          <Button type="submit" onClick={onTest}>
            <Icon name="people" />
            {scenarioText("title")}
          </Button>
        </footer>
      )}
    </section>
  );
  return (
    <>
      {verdict}
      {described}
      {reviewLabel ? (
        <details className="verified-facts">
          <summary>{reviewLabel}</summary>
          {review}
        </details>
      ) : (
        review
      )}
    </>
  );
}
