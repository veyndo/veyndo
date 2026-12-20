/** Deterministic TaskSpec flow renderer for Storefront & external embedded hosts (zero runtime AI). */
import { useEffect, useState } from "react";
import { Button } from "../ui";
import { storefrontText } from "./storefront-i18n";

export interface StorefrontTaskAction {
  id: string;
  operation: string;
}

export interface StorefrontTaskItem {
  id: string;
  capability: string;
  goal: string;
  state: string;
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

export function CommerceFlow({
  profileId,
  tenant,
  locale,
  initialBundle,
  onSelectAction,
}: {
  profileId: string;
  tenant: string;
  locale: string;
  initialBundle?: StorefrontTaskBundle;
  onSelectAction?: (
    task: StorefrontTaskItem,
    action: StorefrontTaskAction,
  ) => unknown;
}) {
  const t = storefrontText(locale);
  const [bundle, setBundle] = useState<StorefrontTaskBundle | undefined>(
    initialBundle,
  );
  const [error, setError] = useState("");
  const [lastSelected, setLastSelected] = useState("");

  useEffect(() => {
    if (initialBundle) {
      setBundle(initialBundle);
      return;
    }
    let cancelled = false;
    fetch(`/store-api/commerce/tasks/${encodeURIComponent(profileId)}`, {
      headers: { "x-tenant": tenant },
    })
      .then((res) => {
        if (!res.ok) throw new Error(`${res.status}`);
        return res.json() as Promise<StorefrontTaskBundle>;
      })
      .then((data) => {
        if (!cancelled) {
          setBundle(data);
          setError("");
        }
      })
      .catch(() => {
        if (!cancelled) setError(t("loadFlowFailed"));
      });
    return () => {
      cancelled = true;
    };
  }, [profileId, tenant, initialBundle, locale]);

  if (error) {
    return (
      <div className="vy-sf-flow" role="alert">
        <p>{error}</p>
      </div>
    );
  }
  if (!bundle) {
    return (
      <div className="vy-sf-flow" role="status">
        <p>{t("loading")}</p>
      </div>
    );
  }

  const normalizedTasks: StorefrontTaskItem[] =
    bundle.tasks ??
    (bundle.blocks ?? []).map((b) => ({
      id: b.blockId || b.taskId,
      capability: b.pattern,
      goal: b.taskId,
      state: "ready",
      allowedActions: b.operation
        ? [{ id: b.blockId || b.taskId, operation: b.operation }]
        : [],
    }));

  return (
    <section
      className="vy-sf-flow"
      aria-label={`${t("commerceFlowTitle")} · ${bundle.profileId}`}
    >
      <div className="vy-sf-flow-head">
        <span className="vy-sf-kicker">{bundle.profileId}</span>
        <h2>{t("commerceFlowTitle")}</h2>
      </div>
      <div className="vy-sf-flow-steps">
        {normalizedTasks.map((task) => {
          const actions = task.allowedActions ?? task.actions ?? [];
          return (
            <article key={task.id} className="vy-sf-flow-step">
              <header>
                <strong>{task.goal}</strong>
                <span className="vy-sf-badge">
                  {t("stepState", { state: task.state })}
                </span>
              </header>
              <small>{task.capability}</small>
              {actions.length > 0 && (
                <div
                  className="vy-sf-flow-actions"
                  aria-label={t("taskActions")}
                >
                  {actions.map((act) => (
                    <Button
                      key={act.id}
                      type="button"
                      tone={
                        lastSelected === `${task.id}:${act.id}`
                          ? "primary"
                          : "secondary"
                      }
                      onClick={() => {
                        setLastSelected(`${task.id}:${act.id}`);
                        onSelectAction?.(task, act);
                      }}
                    >
                      {act.operation}
                    </Button>
                  ))}
                </div>
              )}
            </article>
          );
        })}
      </div>
    </section>
  );
}
