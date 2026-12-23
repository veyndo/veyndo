/** StudioConversation: focused Studio view; state and commands come from the session-scoped controller. */
import { forApps } from "../../shared/api/types";
import { useCatalogIntakeText } from "../../shared/i18n/catalog-intake-i18n";
import { useScenarioNavigation } from "./useScenarioNavigation";
import { canTestCustomers } from "../../../../components/intelligence/ui/admin/scenarios/scenario-access";
import { lazy, Suspense, useEffect, useState } from "react";
import CopilotNavigation from "../../../../components/intelligence/ui/admin/assistant/CopilotNavigation";
import StudioComposer from "./StudioComposer";
import AgentRunCard from "./AgentRunCard";
import { useAgentRunText } from "../../shared/i18n/agent-runs-i18n";
import { useExperienceUIText } from "../../shared/i18n/experience-ui-i18n";

import "../../shared/styles/workbench.css";
import Icon from "../../shared/ui/Icon";
import ConversationAppViews from "../../shared/apps/ConversationAppViews";
import { draftWithAppFilter } from "../../shared/apps/conversation-app-context";
import { conversationAppText } from "../../shared/i18n/conversation-app-i18n";
import { useLocale } from "../../shared/i18n/i18n";
import AssistantMarkdown from "../../shared/content/AssistantMarkdown";
import {
  NEW_VIEW,
  openDescribed,
  type DescribedView,
} from "../../../../components/studio/ui/admin/views/view-model";
import { openReviewedView } from "../../shared/grid/pinned-view";
import ProposalCard from "./ProposalCard";
import type { Tab } from "./navigation";
import type { NeedSteps } from "../../../../components/intelligence/ui/admin/assistant/NeedVerdict";
import {
  rememberTarget,
  type TakenBack,
} from "../../../../components/intelligence/ui/admin/assistant/need-verdict-model";
import "../styles/operations.css";
import "../styles/studio.css";
import "../styles/assistant-layout.css";
import { useAgentWorkspaceText } from "../../shared/i18n/agent-workspace-i18n";

import { useStudio } from "./StudioContext";
const AgentWorkSurface = lazy(
  () =>
    import("../../../../components/studio/ui/admin/workspace/AgentWorkSurface"),
);
import type { WorkspaceView } from "../../shared/grid/workspace-view";
import type { RequestFn } from "./studio-types";

export default function StudioConversation({
  compact = false,
  context,
  onProviderSettings,
}: {
  compact?: boolean;
  context?: string;
  onProviderSettings?: () => void;
}) {
  const { u } = useExperienceUIText();
  const c = useCatalogIntakeText();
  const aw = useAgentWorkspaceText();
  const runText = useAgentRunText();
  const { locale } = useLocale();
  const appText = conversationAppText(locale);
  const {
    t,
    setSettings,
    provider,
    providers,
    model,
    messages,
    pendingText,
    data,
    selectTab,
    intent,
    connected,
    role,
    busy,
    run,
    apply,
    mergeOf,
    bottom,
    savedRun,
    progressUnavailable,
    controlRun,
    developNeed,
    takeBack,
    environments,
    request,
    draft,
    setDraft,
    composer,
    environment,
    access,
  } = useStudio();
  const openCustomerTests = useScenarioNavigation();
  const openApps = (app?: string) => {
    if (app) rememberTarget("app", app);
    selectTab("apps");
  };
  const openDraft = (described: DescribedView) => {
    openDescribed(described);
    selectTab("savedViews", NEW_VIEW);
  };
  const needSteps = (
    taskId?: string,
    described?: DescribedView | null,
  ): NeedSteps => ({
    open: (step) => {
      if (step.kind === "open" && step.view === "savedViews" && described)
        return openDraft(described);
      if (step.kind === "open") selectTab(step.view as Tab);
      if (step.kind === "workspace") selectTab("environments");
      if (step.kind === "install" || step.kind === "activate")
        openApps(step.app);
      if (step.kind === "reuse") {
        rememberTarget("capability", step.capability);
        selectTab("developers");
      }
    },
    workspaces: environment ? undefined : environments,
    develop:
      taskId && access.includes("developer.manage")
        ? (workspace) => run(() => developNeed(taskId, workspace))
        : undefined,
  });
  const [workingView, setWorkingView] = useState<{
    view: WorkspaceView;
    document?: unknown;
    request: RequestFn;
  }>();
  const [elapsed, setElapsed] = useState(0);
  const activeViews =
    savedRun?.state === "running" && !progressUnavailable
      ? savedRun.appViews
      : undefined;
  const visibleMessages =
    activeViews?.length &&
    savedRun &&
    !messages.some(
      (m) => m.role === "assistant" && m.data.taskId === savedRun.taskId,
    )
      ? [
          ...messages,
          {
            id: -1,
            role: "assistant",
            content: "",
            applied: false,
            data: { taskId: savedRun.taskId },
          },
        ]
      : messages;
  useEffect(() => {
    if (!busy) {
      setElapsed(0);
      return;
    }
    const update = (event: Event) =>
      setElapsed(
        (event as CustomEvent<{ elapsedSeconds: number }>).detail
          .elapsedSeconds,
      );
    window.addEventListener("veyndo-agent-progress", update);
    return () => window.removeEventListener("veyndo-agent-progress", update);
  }, [busy]);
  return (
    <section
      className={`studio-conversation ${!compact && !messages.length && !pendingText ? "is-empty" : ""}`}
    >
      <div className="conversation-topline">
        <span>
          <Icon name="spark" size={15} />
          {t("assistant")}
        </span>
        <button onClick={onProviderSettings ?? (() => setSettings(true))}>
          {provider === "ollama"
            ? t("local")
            : provider === "platform"
              ? u("platformModel")
              : (providers.find((entry) => entry.id === provider)?.name ??
                t("assistant"))}
          <span>{model}</span>
          <Icon name="settings" size={15} />
        </button>
      </div>
      <div className="studio-messages">
        {!messages.length && !pendingText && !compact ? (
          <div className="assistant-welcome">
            <div className="welcome-symbol">
              <Icon name="spark" size={32} />
            </div>
            <h1>{t("welcome")}</h1>
            <p>{t("welcomeSub")}</p>
            {data && (
              <div className="welcome-pulse">
                <button onClick={() => selectTab("overview")}>
                  <strong>{data.summary.ordersToday}</strong>
                  {t("orders")} · {t("today")}
                  <Icon name="arrow" size={14} />
                </button>
                <button onClick={() => selectTab("knowledge")}>
                  <strong>{data.knowledge.indexedProducts}</strong>
                  {t("embeddings")}
                  <Icon name="arrow" size={14} />
                </button>
              </div>
            )}
            <div className="studio-prompts">
              {[
                ["graph", "merchantCatalogue"],
                ["pulse", "askStock"],
                ["box", "learningPrompt"],
              ].map(([icon, key]) => (
                <button
                  key={key}
                  onClick={() =>
                    intent(
                      key === "merchantCatalogue"
                        ? c("merchantPrompt")
                        : t(key as "promptRead"),
                    )
                  }
                >
                  <Icon name={icon as "graph" | "pulse" | "box"} />
                  <span>
                    {key === "merchantCatalogue"
                      ? c("title")
                      : aw(
                          key === "askStock" ? "reviewStock" : "reviewSignals",
                        )}
                  </span>
                  <Icon name="arrow" size={16} />
                </button>
              ))}
            </div>
            {!connected && (
              <button className="access-cta" onClick={() => selectTab("users")}>
                <Icon name="lock" size={16} />
                {t("connectFirst")}
                <Icon name="arrow" size={16} />
              </button>
            )}
          </div>
        ) : (
          visibleMessages.map((m) => (
            <article
              className={`studio-message ${m.role === "user" ? "from-user" : "from-assistant"}`}
              key={
                m.role === "assistant" && m.data.taskId ? m.data.taskId : m.id
              }
            >
              <div className="message-avatar">
                <Icon name={m.role === "user" ? "chat" : "spark"} size={18} />
              </div>
              <div className="message-body">
                <span className="message-name">
                  {m.role === "user" ? t("you") : t("assistant")}
                </span>
                {m.id === -1 ? null : m.role === "assistant" &&
                  !m.data.error ? (
                  <AssistantMarkdown text={m.content} />
                ) : (
                  <p>
                    {m.data.error
                      ? savedRun?.execution && savedRun.taskId === m.data.runId
                        ? runText("workError")
                        : t("errorReply")
                      : m.content}
                  </p>
                )}
                {m.data.error && (
                  <details>
                    <summary>{t("details")}</summary>
                    {m.content}
                  </details>
                )}
                {m.role === "assistant" && (
                  <ConversationAppViews
                    views={m.id === -1 ? activeViews : m.data.preview?.appViews}
                    readCurrent
                    request={forApps(request)}
                    onUseFilter={(filter, previous) => {
                      const next = draftWithAppFilter(
                        draft,
                        filter,
                        locale,
                        context ? Math.max(1, 4000 - context.length - 2) : 4000,
                        "\n",
                        previous,
                      );
                      if (!connected || next === undefined) return false;
                      setDraft(next);
                      composer.current?.focus();
                      return true;
                    }}
                  />
                )}
                {m.data.preview && (
                  <>
                    <CopilotNavigation
                      value={m.data.preview.proposal.navigation}
                    />
                    <ProposalCard
                      request={request}
                      needSteps={needSteps(
                        m.data.taskId,
                        m.data.preview.proposal.saved_view,
                      )}
                      onOpenDraft={openDraft}
                      developmentStarted={
                        savedRun?.taskId === m.data.taskId &&
                        !!savedRun?.development
                      }
                      onTest={
                        environment && canTestCustomers(access) && m.data.taskId
                          ? () =>
                              run(() =>
                                openCustomerTests(
                                  "default",
                                  undefined,
                                  m.data.taskId,
                                ),
                              )
                          : undefined
                      }
                      onOpenWorkspace={(view, document) =>
                        setWorkingView({ view, document, request })
                      }
                      onOpenView={(view) => {
                        const tab =
                          view.entity === "products"
                            ? "productData"
                            : view.entity;
                        openReviewedView(tab, view.criteria);
                        selectTab(tab);
                      }}
                      message={m}
                      {...mergeOf(m.data.taskId)}
                      reviewLabel={
                        m.data.preview.appViews?.length &&
                        m.data.preview.proposal.changes.length
                          ? appText.review
                          : undefined
                      }
                      canApply={
                        role !== "viewer" &&
                        (!m.data.preview.proposal.changes.length ||
                          access.includes("catalog.write"))
                      }
                      busy={busy}
                      onApply={() => run(() => apply(m))}
                    />
                    {m.data.preview.verifiedFacts && (
                      <details className="verified-facts">
                        <summary>
                          {t("savedContext")} · {t("evidence")}
                        </summary>
                        <dl>
                          <div>
                            <dt>{t("orders")}</dt>
                            <dd>{m.data.preview.verifiedFacts.orderCount}</dd>
                          </div>
                          {m.data.preview.verifiedFacts.learningSignals?.map(
                            (signal) => (
                              <div key={signal.variant}>
                                <dt>
                                  {signal.variant === "comparison"
                                    ? t("comparison")
                                    : t("discovery")}
                                </dt>
                                <dd>
                                  {signal.views} {t("views")}
                                </dd>
                                <dd>
                                  {signal.purchases} {t("purchases")}
                                </dd>
                              </div>
                            ),
                          )}
                        </dl>
                      </details>
                    )}
                    <small className="message-metadata">
                      {m.data.preview.model} · {t("savedContext")}
                    </small>
                  </>
                )}
              </div>
            </article>
          ))
        )}
        {pendingText && (
          <article className="studio-message from-user">
            <div className="message-avatar">
              <Icon name="chat" size={18} />
            </div>
            <div className="message-body">
              <span className="message-name">{t("you")}</span>
              <p>{pendingText}</p>
            </div>
          </article>
        )}
        {progressUnavailable && <p role="status">{runText("loadError")}</p>}
        {savedRun && (
          <AgentRunCard
            value={savedRun}
            onTranslations={(jobId) => {
              const target = new URL(location.href);
              target.searchParams.set("settings", "languages");
              target.searchParams.set("translationJob", jobId);
              history.replaceState(null, "", target);
              selectTab("commerce");
            }}
            control={(action) => run(() => controlRun(action))}
            development={{
              openBuild: (id) => {
                rememberTarget("build", id);
                selectTab("developers");
              },
              openApps,
              takeBack: access.includes("apps.manage")
                ? async () => {
                    let taken: TakenBack | undefined;
                    await run(async () => {
                      taken = await takeBack(savedRun.taskId);
                    });
                    return taken;
                  }
                : undefined,
            }}
          />
        )}
        {busy && !savedRun && (
          <div className="studio-thinking" role="status">
            <span className="thinking-dots">
              <i />
              <i />
              <i />
            </span>
            {elapsed > 0
              ? t("thinkingElapsed").replace("{seconds}", String(elapsed))
              : t("thinking")}
          </div>
        )}
        <div ref={bottom} />
      </div>
      <StudioComposer context={context} compact={compact} />
      {workingView && workingView.request === request && (
        <Suspense fallback={null}>
          <AgentWorkSurface
            candidate={workingView.view}
            document={workingView.document}
            onClose={() => setWorkingView(undefined)}
          />
        </Suspense>
      )}
    </section>
  );
}
