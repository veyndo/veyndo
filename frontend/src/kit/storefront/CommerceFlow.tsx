/** The steps a published offer declares for shoppers, each with the actions the shop admits; what an action does is the host's. */
import { Button } from "../ui";
import { actionText, stepText, storefrontText } from "./storefront-i18n";

export interface StorefrontTaskAction {
  id: string;
  operation: string;
}

export interface StorefrontTaskItem {
  id: string;
  /** The pattern token or the capability the step belongs to. */
  capability: string;
  goal?: string;
  state?: string;
  allowedActions?: StorefrontTaskAction[];
  actions?: StorefrontTaskAction[];
}

export interface StorefrontBlockItem {
  blockId: string;
  taskId: string;
  pattern: string;
  operation: string;
  slotIndex: number;
}

export interface StorefrontTaskBundle {
  profileId: string;
  requiresAiSession: boolean;
  preservesHostChrome: boolean;
  tasks?: StorefrontTaskItem[];
  blocks?: StorefrontBlockItem[];
}

const steps = (bundle: StorefrontTaskBundle): StorefrontTaskItem[] =>
  bundle.tasks ??
  (bundle.blocks ?? []).map((block) => ({
    id: block.blockId || block.taskId,
    capability: block.pattern,
    allowedActions: block.operation
      ? [{ id: block.blockId || block.taskId, operation: block.operation }]
      : [],
  }));

export function CommerceFlow({
  bundle,
  failed = false,
  busy = false,
  locale,
  onSelectAction,
}: {
  /** The steps as `/store-api/commerce/tasks/{profile}` answers them; nothing while they load. */
  bundle?: StorefrontTaskBundle;
  failed?: boolean;
  /** An action is running; the next one waits for its result. */
  busy?: boolean;
  locale: string;
  onSelectAction?: (
    task: StorefrontTaskItem,
    action: StorefrontTaskAction,
  ) => unknown;
}) {
  const t = storefrontText(locale);
  if (!bundle)
    return (
      <div className="vy-sf-flow" role={failed ? "alert" : "status"}>
        <p>{t(failed ? "loadFlowFailed" : "loading")}</p>
      </div>
    );
  return (
    <section
      className="vy-sf-flow"
      aria-label={t("commerceFlowTitle")}
      aria-busy={busy}
    >
      <div className="vy-sf-flow-head">
        <h2>{t("commerceFlowTitle")}</h2>
      </div>
      <div className="vy-sf-flow-steps">
        {steps(bundle).map((task) => {
          const actions = task.allowedActions ?? task.actions ?? [];
          return (
            <article key={task.id} className="vy-sf-flow-step">
              <header>
                <strong>{task.goal ?? stepText(t, task.capability)}</strong>
                {task.state && (
                  <span className="vy-sf-badge">
                    {t("stepState", { state: task.state })}
                  </span>
                )}
              </header>
              {actions.length > 0 && (
                <div
                  className="vy-sf-flow-actions"
                  role="group"
                  aria-label={t("taskActions")}
                >
                  {actions.map((action) =>
                    onSelectAction ? (
                      <Button
                        key={action.id}
                        type="button"
                        tone="secondary"
                        disabled={busy}
                        onClick={() => onSelectAction(task, action)}
                      >
                        {actionText(t, action.operation)}
                      </Button>
                    ) : (
                      // Where nothing can run an action, the step only names it.
                      <span key={action.id} className="vy-sf-badge">
                        {actionText(t, action.operation)}
                      </span>
                    ),
                  )}
                </div>
              )}
            </article>
          );
        })}
      </div>
    </section>
  );
}
