/** Selection-aware agent rail: edit or create a page through `merchant.site.edit`; server-validated commands appear live as tracked changes, optionally as variants side by side. Each agent turn is a stored review task: it resumes after a reload, is merged by the server when the page moved on, and records the merchant's decision. */
import { useEffect, useRef, useState } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { applyCommands, protection } from "../commands";
import { newPage, type Breakpoint, type Page, type Theme } from "../model";
import SiteRenderer, { type SiteProduct } from "../Renderer";
import MergeReview from "../../../../frontend/src/shared/merge/MergeReview";
import { useMergeDecision } from "../../../../frontend/src/shared/merge/useMergeDecision";
import type {
  Decisions,
  Met,
} from "../../../../frontend/src/shared/merge/merge";
import { useMergeText } from "../../../../frontend/src/shared/i18n/merge-i18n";
import type { AgentChange, Designer } from "./useDesigner";
import TrackedChanges, { useTargetLabel } from "./TrackedChanges";
import { useWysiwygText } from "./wysiwyg-i18n";

type Plan = {
  taskId?: string | null;
  summary: string;
  changes: AgentChange[];
  refused: { index: number; code: string; field: string }[];
  explanation?: { actions?: unknown[] };
};
type Reply = Plan & { revision: number; alternatives?: Plan[] };
type Message =
  | { role: "user"; text: string; context: string }
  | {
      role: "agent";
      text: string;
      count: number;
      refused: number;
      /** Names of protected sections the agent tried to change. */
      kept: string;
    };
type StoredTask = {
  id: string;
  applied: boolean;
  preview: {
    source?: string;
    kind?: string;
    page?: string;
    revision?: number;
    changes?: AgentChange[];
    explanation?: { actions?: unknown[] };
  };
};

export default function DesignChat({
  request,
  d,
  breakpoint,
  disabled,
  onPrepare,
  onOpenPage,
  theme,
  products,
}: {
  request: RequestFn;
  d: Designer;
  breakpoint: Breakpoint;
  disabled: boolean;
  /** Saves the draft privately (or prepares the native home) and returns the saved page. */
  onPrepare: () => Promise<{ id: string; revision: number } | undefined>;
  onOpenPage: (page: Page) => void;
  theme: Theme;
  products: SiteProduct[];
}) {
  const w = useWysiwygText(),
    label = useTargetLabel(d.draft),
    { language, mainLocale } = useContentLanguage();
  const [instruction, setInstruction] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [messages, setMessages] = useState<Message[]>([]),
    [revision, setRevision] = useState<number>(),
    [mode, setMode] = useState<"edit" | "create">("edit"),
    [title, setTitle] = useState(""),
    [variants, setVariants] = useState(1),
    [options, setOptions] = useState<Plan[]>([]),
    [stored, setStored] = useState<StoredTask[]>([]),
    [waiting, setWaiting] = useState<Plan>();
  const decision = useMergeDecision(),
    { m } = useMergeText();
  /** The saved version the last request was made for. */
  const started = useRef<number | undefined>(undefined);
  const designer = useRef(d);
  designer.current = d;
  const input = useRef<HTMLTextAreaElement>(null);
  const decided = useRef(new Set<string>());
  const sections = d.selection.filter((id) =>
    d.draft?.content.blocks.some((b) => b.id === id),
  );
  const context = sections.length
    ? sections.length === 1
      ? label(sections[0])
      : w("sectionsCount", { count: sections.length })
    : w("wholePage");
  const guarded =
    mode === "edit" &&
    sections.length > 0 &&
    sections.every((id) => protection(d.draft!, id));
  useEffect(() => {
    if (!disabled) input.current?.focus();
  }, [disabled]);
  // Open agent edits of this page from earlier sessions (the Studio review queue holds the same tasks).
  useEffect(() => {
    let active = true;
    const page = d.draft?.id;
    if (!page || disabled) return;
    void Promise.resolve(request("/api/agent/tasks"))
      .then((v: { tasks?: StoredTask[] } | undefined) => {
        if (!active) return;
        setStored(
          (v?.tasks ?? []).filter(
            (t) =>
              !t.applied &&
              t.preview?.source === "site.designer" &&
              t.preview.kind === "commands" &&
              t.preview.page === page &&
              !d.tracked.some((c) => c.batch === t.id),
          ),
        );
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [d.draft?.id, disabled]);
  // Once every change of a stored task is decided, the decision is recorded on the task.
  useEffect(() => {
    const batches = [...new Set(d.tracked.map((t) => t.batch))].filter(
      (b) => !b.startsWith("agent_") && !decided.current.has(b),
    );
    for (const batch of batches) {
      const items = d.tracked.filter((t) => t.batch === batch);
      if (items.some((t) => t.status === "pending")) continue;
      decided.current.add(batch);
      void Promise.resolve(
        request("/api/merchant/site/commands", {
          taskId: batch,
          decision: {
            accepted: items
              .filter((t) => t.status === "accepted")
              .map((t) => t.change),
            rejected: items
              .filter((t) => t.status === "rejected")
              .map((t) => t.change),
          },
        }),
      ).catch(() => {});
    }
  }, [d.tracked]);
  const resumable = stored.filter(
    (t) => t.preview.revision === d.draft?.revision,
  );
  const earlier = stored.filter((t) => !resumable.includes(t));
  const amount = (tasks: StoredTask[]) =>
    tasks.reduce((n, t) => n + (t.preview.changes?.length ?? 0), 0);
  /** Adds an answer to the draft: as it is on the version it was made for, on a later one as the server merges it. Places both sides changed wait for the person first. */
  const place = async (
    plan: Plan,
    revision: number | undefined,
    merge?: Decisions,
  ): Promise<boolean> => {
    if (!plan.changes.length) return false;
    const task = plan.taskId ?? undefined;
    if (revision !== undefined && designer.current.isAt(revision))
      return designer.current.track(plan.changes, plan.explanation, task);
    if (!task) throw new Error(w("changedSince"));
    // An edit typed while the server merged is saved and merged again.
    for (let attempt = 0; attempt < 3; attempt++) {
      if (!(await onPrepare())) return false;
      const { documents }: { documents: Met[] } = await request(
        `/api/agent/tasks/${task}/merge`,
        { merge },
      );
      const met = documents[0];
      if (!met) return false;
      if (met.open) {
        decision.show(documents);
        setWaiting(plan);
        return false;
      }
      const outcome = designer.current.trackMerged(
        met,
        plan.changes,
        plan.explanation,
        task,
      );
      if (outcome === "moved") continue;
      decision.clear();
      setWaiting(undefined);
      if (outcome === "nothing") decline([plan]);
      return outcome === "shown";
    }
    return false;
  };
  const resume = async (tasks: StoredTask[]) => {
    setError("");
    try {
      for (const task of tasks) {
        setStored((rest) => rest.filter((t) => t.id !== task.id));
        await place(
          {
            taskId: task.id,
            summary: "",
            changes: task.preview.changes ?? [],
            refused: [],
            explanation: task.preview.explanation,
          },
          task.preview.revision,
        );
      }
    } catch (e) {
      setError((e as Error).message);
    }
  };
  const settle = async () => {
    if (!waiting || busy) return;
    setBusy(true);
    setError("");
    try {
      const plan = waiting;
      if (await place(plan, undefined, decision.chosen()))
        setMessages((all) => [
          ...all,
          {
            role: "agent",
            text: plan.summary,
            count: plan.changes.length,
            refused: 0,
            kept: "",
          },
        ]);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const show = async (plan: Plan, revision: number | undefined) => {
    const shown = await place(plan, revision);
    setMessages((m) => [
      ...m,
      {
        role: "agent",
        text: plan.summary || (plan.changes.length ? "" : w("noChanges")),
        count: shown ? plan.changes.length : 0,
        refused: plan.refused.filter((r) => r.code !== "protectedSection")
          .length,
        kept: [
          ...new Set(
            plan.refused
              .filter((r) => r.code === "protectedSection")
              .map((r) => label(r.field)),
          ),
        ].join(", "),
      },
    ]);
  };
  const decline = (plans: Plan[]) => {
    for (const plan of plans)
      if (plan.taskId)
        void Promise.resolve(
          request("/api/merchant/site/commands", {
            taskId: plan.taskId,
            decision: { accepted: [], rejected: plan.changes.map((c) => c.id) },
          }),
        ).catch(() => {});
  };
  const send = async (text = instruction) => {
    const value = text.trim();
    if (!value || busy || disabled || guarded) return;
    setBusy(true);
    setError("");
    setOptions([]);
    setMessages((m) => [
      ...m,
      {
        role: "user",
        text: value,
        context: mode === "create" ? title || w("newPage") : context,
      },
    ]);
    setInstruction("");
    try {
      let saved: { id: string; revision: number } | undefined;
      if (mode === "create") {
        // A new private page record; the agent fills it with sections as tracked changes.
        const name = (title || value).slice(0, 60);
        const page = newPage(d.channel, mainLocale, name, "landing");
        page.content.blocks = [];
        const created = await d.createPage(page);
        onOpenPage(created);
        saved = created;
      } else {
        // The agent plans against a saved revision; unsaved edits are saved privately first.
        saved = await onPrepare();
      }
      if (!saved?.revision) throw new Error(d.error || w("saveFirst"));
      started.current = saved.revision;
      const reply: Reply = await request("/api/merchant/site/edit", {
        id: saved.id,
        revision: saved.revision,
        instruction: value,
        selection: mode === "create" ? [] : sections,
        breakpoint,
        language,
        mode,
        variants,
      });
      setRevision(reply.revision);
      if (reply.alternatives) setOptions(reply.alternatives);
      else await show(reply, started.current);
      if (mode === "create") setMode("edit");
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className="designer-chat" aria-labelledby="designer-chat-title">
      <h2 id="designer-chat-title">
        <Icon name="spark" size={18} />
        {w("chat")}
      </h2>
      <p className="designer-chat-hint">{w("chatHint")}</p>
      {resumable.length > 0 && (
        <button
          type="button"
          className="designer-resume"
          disabled={!!waiting}
          onClick={() => void resume(resumable)}
        >
          <Icon name="history" size={14} />
          {w("resume", { count: amount(resumable) })}
        </button>
      )}
      {earlier.length > 0 && (
        <button
          type="button"
          className="designer-resume"
          disabled={!!waiting}
          onClick={() => void resume(earlier.slice(0, 1))}
        >
          <Icon name="history" size={14} />
          {w("resumeStale", { count: amount(earlier.slice(0, 1)) })}
        </button>
      )}
      <ol className="designer-chat-log" aria-live="polite">
        {messages.map((message, index) => (
          <li key={index} className={`is-${message.role}`}>
            <strong>{w(message.role === "user" ? "you" : "agent")}</strong>
            {message.role === "user" ? (
              <>
                <small>{w("editing", { target: message.context })}</small>
                <p>{message.text}</p>
              </>
            ) : (
              <>
                {message.text && <p title={w("modelText")}>{message.text}</p>}
                {message.count > 0 && (
                  <p>{w("changesAdded", { count: message.count })}</p>
                )}
                {message.kept && (
                  <p role="status">
                    {w("protectedKept", { sections: message.kept })}
                  </p>
                )}
                {message.refused > 0 && (
                  <p role="status" className="designer-chat-refused">
                    {w("refused", { count: message.refused })}
                  </p>
                )}
              </>
            )}
          </li>
        ))}
        {busy && (
          <li className="is-agent" role="status">
            {mode === "create" ? w("creating") : w("thinking")}
          </li>
        )}
      </ol>
      {options.length > 0 && d.draft && (
        <section className="designer-variants" aria-label={w("variants")}>
          <div className="designer-variant-grid">
            {options.map((plan, index) => {
              let page: Page | undefined;
              try {
                page = applyCommands(
                  d.draft!,
                  plan.changes.map((c) => c.command),
                ).page;
              } catch {
                page = undefined;
              }
              return (
                <article key={index} className="designer-variant">
                  <h3>{w("variant", { n: index + 1 })}</h3>
                  {page && plan.changes.length > 0 ? (
                    <div
                      className="designer-variant-preview"
                      aria-hidden="true"
                    >
                      <SiteRenderer
                        page={page}
                        products={products}
                        theme={{ ...theme, ...page.theme }}
                        language={language}
                        mainLocale={mainLocale}
                        request={request}
                        channel={d.channel}
                      />
                    </div>
                  ) : (
                    <p>{w("noChanges")}</p>
                  )}
                  <p title={w("modelText")}>{plan.summary}</p>
                  <button
                    type="button"
                    className="is-primary"
                    disabled={!plan.changes.length}
                    onClick={() => {
                      void show(plan, started.current).catch((e) =>
                        setError((e as Error).message),
                      );
                      decline(options.filter((o) => o !== plan));
                      setOptions([]);
                    }}
                  >
                    {w("useVariant")} · {w("variant", { n: index + 1 })}
                  </button>
                </article>
              );
            })}
          </div>
          <button
            type="button"
            onClick={() => {
              decline(options);
              setOptions([]);
            }}
          >
            {w("discardVariants")}
          </button>
        </section>
      )}
      {waiting && (
        <MergeReview decision={decision} disabled={busy} name={label}>
          <div className="designer-toolbar-actions">
            <button
              type="button"
              onClick={() => {
                decline([waiting]);
                decision.clear();
                setWaiting(undefined);
              }}
            >
              {w("rejectAll")}
            </button>
            <button
              type="button"
              className="is-primary"
              disabled={busy}
              onClick={() => void settle()}
            >
              {m("decide")}
            </button>
          </div>
        </MergeReview>
      )}
      <TrackedChanges d={d} revision={revision} />
      {error && (
        <p role="alert" className="designer-error">
          {error === "changedSince" ? w("changedSince") : error}
        </p>
      )}
      <form
        className="designer-chat-form"
        onSubmit={(e) => {
          e.preventDefault();
          void send();
        }}
      >
        <div
          className="designer-chat-modes"
          role="radiogroup"
          aria-label={w("chat")}
        >
          <label>
            <input
              type="radio"
              name="designer-chat-mode"
              checked={mode === "edit"}
              onChange={() => setMode("edit")}
            />
            {w("editing", { target: context })}
          </label>
          <label>
            <input
              type="radio"
              name="designer-chat-mode"
              checked={mode === "create"}
              onChange={() => setMode("create")}
            />
            {w("newPage")}
          </label>
        </div>
        {guarded && (
          <p role="status">{w("protectedSelection", { section: context })}</p>
        )}
        {mode === "create" && (
          <label className="designer-chat-title">
            {w("createTitle")}
            <input
              value={title}
              maxLength={60}
              onChange={(e) => setTitle(e.target.value)}
            />
          </label>
        )}
        <textarea
          ref={input}
          aria-label={w("chatLabel")}
          placeholder={
            mode === "create" ? w("createPlaceholder") : w("chatPlaceholder")
          }
          value={instruction}
          disabled={disabled || busy}
          maxLength={2000}
          rows={3}
          onChange={(e) => setInstruction(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
              e.preventDefault();
              void send();
            }
          }}
        />
        <label className="designer-chat-variants">
          {w("variants")}
          <select
            value={variants}
            onChange={(e) => setVariants(Number(e.target.value))}
          >
            <option value={1}>{w("oneOption")}</option>
            <option value={2}>{w("variantsCount", { count: 2 })}</option>
            <option value={3}>{w("variantsCount", { count: 3 })}</option>
          </select>
        </label>
        {
          <div className="designer-chat-suggestions">
            {(mode === "create"
              ? (["suggestLaunchPage", "suggestLookbookPage"] as const)
              : sections.length
                ? (["suggestShorter", "suggestCinematic"] as const)
                : (["suggestCinematicPage", "suggestMobile"] as const)
            ).map((key) => (
              <button
                key={key}
                type="button"
                disabled={disabled || guarded || busy}
                onClick={() => void send(w(key))}
              >
                {w(key)}
              </button>
            ))}
          </div>
        }
        <button
          type="submit"
          className="is-primary"
          disabled={disabled || guarded || busy || !instruction.trim()}
        >
          <Icon name="send" size={14} />
          {w("send")}
        </button>
      </form>
    </section>
  );
}
