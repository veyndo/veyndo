/** Deterministic TaskSpec flow renderer for Storefront & external embedded hosts (zero runtime AI). */
import { TaskCollection } from "@veyndo/ui-patterns";
import {
  type Surface,
  type OfferSelection,
  isBuyerTask,
} from "@veyndo/ui-headless";
import { taskDispatch } from "./task-dispatch";
import { CommercialOffers } from "./CommercialOffers";
import { ExperienceFrame } from "./ExperienceFrame";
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
  surface?: Surface;
  tasks?: StorefrontTaskItem[];
  blocks?: StorefrontBlockItem[];
}

export function CommerceFlow({
  profileId,
  tenant,
  locale,
  initialBundle,
  onSelectAction,
  invoke,
  publishedUrl,
  salesChannel = "default",
  embed = false,
  version,
}: {
  profileId: string;
  tenant: string;
  locale: string;
  initialBundle?: StorefrontTaskBundle;
  invoke?: (body: unknown) => Promise<unknown>;
  publishedUrl?: string;
  salesChannel?: string;
  embed?: boolean;
  version?: string;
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
    fetch(
      `/store-api/commerce/tasks/${encodeURIComponent(profileId)}${embed ? "?channel=embed" : ""}`,
      {
        headers: { "x-tenant": tenant },
      },
    )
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
  }, [profileId, tenant, initialBundle, locale, embed]);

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

  if (bundle.surface) {
    if (
      bundle.surface.profileId !== profileId ||
      bundle.surface.channel !== (embed ? "embed" : "storefront") ||
      (version && bundle.surface.profileVersion !== version) ||
      bundle.surface.missingBindings.length
    )
      return <p role="alert">{t("loadFlowFailed")}</p>;
    const surface = bundle.surface;
    const send =
      invoke ??
      (async (body: unknown) => {
        const result = await fetch("/store-api/commerce/tasks/invoke", {
          method: "POST",
          headers: { "x-tenant": tenant, "Content-Type": "application/json" },
          body: JSON.stringify(body),
        });
        if (!result.ok) throw Error(String(result.status));
        return result.json();
      });
    const dispatch = taskDispatch(surface, send);
    const renderTasks = (selection?: OfferSelection) =>
      publishedUrl ? (
        <ExperienceFrame
          key={JSON.stringify([tenant, profileId, publishedUrl, locale])}
          surface={surface}
          locale={locale}
          send={send}
          url={publishedUrl}
          selection={selection}
        />
      ) : (
        <TaskCollection
          key={JSON.stringify([tenant, profileId, surface.profileVersion])}
          surface={
            selection
              ? {
                  ...surface,
                  tasks: surface.tasks.filter((t) => !isBuyerTask(t)),
                }
              : surface
          }
          locale={locale}
          dispatch={dispatch}
        />
      );
    if (
      !surface.tasks.some((t) =>
        t.actions.some((a) => a.operation === "commerce.offers.list"),
      )
    )
      return renderTasks();
    return (
      <CommercialOffers
        key={JSON.stringify([
          tenant,
          profileId,
          salesChannel,
          surface.profileVersion,
        ])}
        tenant={tenant}
        surface={surface}
        locale={locale}
        channel={salesChannel}
        render={renderTasks}
      />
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
