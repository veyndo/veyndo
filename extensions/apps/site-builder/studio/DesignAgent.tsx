/** Shop design uses the shared agent workspace and existing native proposal/approval owners. A proposal stays when the page changes: the server merges it into the current page, and places both sides changed wait for the person. */
import { Button, Notice } from "../../../../frontend/src/kit/ui";
import MergeReview from "../../../../frontend/src/shared/merge/MergeReview";
import { useMergeDecision } from "../../../../frontend/src/shared/merge/useMergeDecision";
import type {
  Decisions,
  Met,
} from "../../../../frontend/src/shared/merge/merge";
import { useMergeText } from "../../../../frontend/src/shared/i18n/merge-i18n";
import DesignReview from "./DesignReview";
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import AgentComposer, {
  type AgentEngine,
} from "../../../../frontend/src/shared/agents/AgentComposer";
import AgentTaskTransfer from "../../../../frontend/src/shared/agents/AgentTaskTransfer";
import type { Page, PageFields } from "../model";
import { useEditorText } from "./editor-i18n";
import { useWorkspaceText } from "./workspace-i18n";
import DesignReferences from "./DesignReferences";
import { designUrls } from "./design-images";
import { useInteractionText } from "./interaction-i18n";
import type { GlassProposal } from "./useGlassProposal";
import { protection } from "../commands";
import { useTargetLabel } from "./TrackedChanges";
import { useWysiwygText } from "./wysiwyg-i18n";
type Plan = {
  interpretation: string;
  sources: { url?: string; status: string; digest?: string; note?: string }[];
  variants: {
    taskId: string;
    fields: PageFields;
    summary: string;
    /** Protected sections the model had changed; the server put them back. */
    protected?: string[];
  }[];
};
export default function DesignAgent({
  request,
  page,
  selected,
  disabled,
  onPreview,
  onApplied,
  onPrepare,
  onViewport,
  initialReference,
  proposal,
  proposalNotice,
}: {
  request: RequestFn;
  initialReference?: string;
  /** A request from the generated page; it is sent only after the merchant starts it, and never while its section is undecided. */
  proposal?: GlassProposal;
  proposalNotice?: ReactNode;
  onViewport?: (device: "desktop" | "mobile") => void;
  page?: Page;
  selected: string;
  disabled: boolean;
  onPreview: (page: Page | null) => void;
  onApplied: () => Promise<void>;
  onPrepare: () => Promise<Page | undefined>;
}) {
  const t = useEditorText(),
    w = useWorkspaceText(),
    i = useInteractionText();
  const [instruction, setInstruction] = useState(proposal?.instruction ?? ""),
    [engine, setEngine] = useState<AgentEngine>("platform"),
    [task, setTask] = useState<unknown>(),
    [urls, setUrls] = useState(initialReference ?? ""),
    [images, setImages] = useState<string[]>([]);
  const [style, setStyle] = useState(!selected),
    [structure, setStructure] = useState(true),
    [content, setContent] = useState(!!selected),
    [scope, setScope] = useState<"page" | "selected">(
      selected ? "selected" : "page",
    );
  const [plan, setPlan] = useState<Plan>(),
    [index, setIndex] = useState(-1),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [preparingImages, setPreparingImages] = useState(false);
  const fingerprint = JSON.stringify(page);
  const latest = useRef(fingerprint),
    currentRequest = useRef(request),
    generation = useRef(0);
  // Set while rendering, not in an effect: an effect that runs just after a click would drop that click's request.
  const target = `${scope}:${selected}`,
    currentTarget = useRef(target);
  latest.current = fingerprint;
  currentRequest.current = request;
  currentTarget.current = target;
  /** The page the shown proposals started from, and the later one they were last merged with. */
  const prepared = useRef<string | undefined>(undefined),
    met = useRef<string | undefined>(undefined);
  const decision = useMergeDecision(),
    { m } = useMergeText(),
    [reviewed, setReviewed] = useState(""),
    [added, setAdded] = useState<Met[]>([]);
  const overtaken = !!plan && prepared.current !== fingerprint;
  const undecided = proposal?.target === "choose";
  const x = useWysiwygText(),
    label = useTargetLabel(page);
  const guarded =
    scope === "selected" && !!page && !!protection(page, selected);
  useEffect(() => {
    if (proposal) setInstruction(proposal.instruction);
  }, [proposal?.instruction]);
  /** The scope and what may change in it move together, so a request never mixes both. */
  const changeScope = (next: "page" | "selected") => {
    setScope(next);
    setStyle(next === "page");
    setContent(next === "selected");
  };
  useEffect(() => {
    changeScope(selected ? "selected" : "page");
  }, [selected]);
  const forget = () => {
    setIndex(-1);
    setReviewed("");
    decision.clear();
    onPreview(null);
  };
  // An edit ends the preview of the older page; the proposal itself is merged with the edit when it is used.
  useEffect(() => {
    if (
      prepared.current &&
      prepared.current !== fingerprint &&
      met.current !== fingerprint
    )
      forget();
  }, [fingerprint]);
  useEffect(() => {
    setTask(undefined);
    forget();
  }, [selected, scope]);
  useEffect(() => {
    setPlan(undefined);
    setTask(undefined);
    setAdded([]);
    forget();
  }, [page?.id, request]);
  /** Starts a request for the shown target; the returned check says whether another one, target or shop took over. */
  const begin = () => {
    const ticket = ++generation.current;
    return () =>
      ticket !== generation.current ||
      request !== currentRequest.current ||
      target !== currentTarget.current;
  };
  const generate = async () => {
    if (disabled || undecided || guarded || busy || preparingImages) return;
    const stale = begin();
    setBusy(true);
    setError("");
    setPlan(undefined);
    setAdded([]);
    forget();
    try {
      if (
        engine === "platform" &&
        scope === "selected" &&
        !structure &&
        !content
      )
        throw new Error(w("sectionTheme"));
      let references: string[] = [];
      if (engine === "platform") {
        try {
          references = designUrls(urls);
        } catch {
          throw new Error(i("urlError"));
        }
      }
      const current = await onPrepare();
      if (!current || stale()) return;
      const expected = JSON.stringify(current);
      prepared.current = expected;
      const selectedId = scope === "selected" ? selected : "";
      const input = {
        id: current.id,
        revision: current.revision,
        instruction,
        selected: selectedId,
      };
      const result = await request(
        engine === "platform"
          ? "/api/merchant/site/plan"
          : "/api/merchant/site/task",
        engine === "platform"
          ? {
              ...input,
              urls: references,
              images,
              style,
              structure,
              content,
            }
          : { ...input, agent: engine },
      );
      if (stale()) return;
      if (engine === "platform") setPlan(result);
      else if (latest.current === expected) setTask(result);
    } catch (e) {
      if (!stale()) setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  /** The proposal as the server merges it into the page as it is now, with the places that wait for a decision. */
  const merged = async (taskId: string, merge?: Decisions) => {
    const current = await onPrepare();
    if (!current) return;
    met.current = JSON.stringify(current);
    const { documents }: { documents: Met[] } = await request(
      `/api/agent/tasks/${taskId}/merge`,
      { merge },
    );
    const later = documents.filter((d) => d.revision !== d.started);
    if (reviewed !== taskId) decision.clear();
    setReviewed(taskId);
    decision.show(later);
    return { ...current, ...(documents[0]?.document as PageFields) };
  };
  const work = async (run: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await run();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const preview = (variant: Plan["variants"][number], i: number) => {
    if (!overtaken) {
      setIndex(i);
      onPreview({ ...page!, ...variant.fields });
      return;
    }
    void work(async () => {
      const next = await merged(
        variant.taskId,
        reviewed === variant.taskId ? decision.chosen() : undefined,
      );
      if (!next) return;
      setIndex(i);
      onPreview(next);
    });
  };
  const apply = (variant: Plan["variants"][number]) =>
    work(async () => {
      const current = await onPrepare();
      if (!current) return;
      met.current = JSON.stringify(current);
      const done = await decision.run(
        (merge) =>
          request("/api/merchant/site/apply", {
            taskId: variant.taskId,
            approve: true,
            merge,
          }),
        reviewed === variant.taskId ? decision.chosen() : undefined,
      );
      if (!done) {
        setReviewed(variant.taskId);
        return;
      }
      setPlan(undefined);
      setAdded(done.merged ?? []);
      forget();
      await onApplied();
    });
  return (
    <div className="designer-agent-workspace">
      <div className="designer-panel-heading">
        <div>
          <h2>{w("agent")}</h2>
          <p>{w("saveFirst")}</p>
        </div>
      </div>
      {proposalNotice}
      {engine === "platform" && (
        <DesignReferences
          urls={urls}
          images={images}
          onUrls={setUrls}
          onImages={setImages}
          disabled={disabled || busy}
          onBusy={setPreparingImages}
          onError={setError}
          onPrompt={setInstruction}
        />
      )}
      <AgentComposer
        prompt={instruction}
        onPrompt={setInstruction}
        engine={engine}
        onEngine={setEngine}
        busy={busy || preparingImages}
        disabled={disabled || undecided || guarded}
        placeholder={t("instructionHint")}
        maxLength={2000}
        onSubmit={() => void generate()}
      >
        {selected && (
          <label>
            {w("scope")}
            <select
              value={scope}
              onChange={(event) =>
                changeScope(event.target.value as "page" | "selected")
              }
            >
              <option value="page">{w("wholePage")}</option>
              <option value="selected">{w("selection")}</option>
            </select>
          </label>
        )}
        {engine === "platform" && (
          <div className="designer-reference-options-panel">
            {scope === "selected" && <p>{w("sectionTheme")}</p>}
            <div className="designer-reference-options">
              {(
                [
                  [style, setStyle, "style"],
                  [structure, setStructure, "structure"],
                  [content, setContent, "content"],
                ] as const
              ).map(([value, set, key]) => (
                <label className="designer-check" key={key}>
                  <input
                    type="checkbox"
                    checked={value}
                    disabled={scope === "selected" && key === "style"}
                    onChange={(event) => set(event.target.checked)}
                  />
                  {t(key)}
                </label>
              ))}
            </div>
          </div>
        )}
      </AgentComposer>
      {guarded && (
        <p role="status">
          {x("protectedSelection", { section: label(selected) })}
        </p>
      )}
      {busy && <p role="status">{t("generating")}</p>}
      {error && (
        <p role="alert" className="designer-error">
          {error}
        </p>
      )}
      <AgentTaskTransfer
        task={task}
        name="shop-design-agent-task.json"
        busy={busy}
        disabled={disabled}
        onImport={async (value) => {
          if (disabled || busy) return;
          const stale = begin();
          setBusy(true);
          setError("");
          try {
            if (
              value &&
              typeof value === "object" &&
              "id" in value &&
              value.id !== page?.id
            )
              throw new Error(w("unavailable"));
            const current = await onPrepare();
            if (!current || stale()) return;
            const result = await request("/api/merchant/site/propose", value);
            if (stale()) return;
            // An answer written for an earlier version is merged like any other overtaken proposal.
            prepared.current =
              (value as { revision?: number }).revision === current.revision
                ? JSON.stringify(current)
                : "earlier";
            setAdded([]);
            forget();
            setPlan(result);
          } finally {
            setBusy(false);
          }
        }}
      />
      {!plan && added.length > 0 && (
        <Notice tone="positive">
          <p role="status">{m("merged")}</p>
          {added.some((d) => d.protected.length) && (
            <p>
              {x("protectedKept", {
                sections: added
                  .flatMap((d) => d.protected)
                  .map(label)
                  .join(", "),
              })}
            </p>
          )}
        </Notice>
      )}
      {plan && page && (
        <section className="designer-variants">
          <p>{plan.interpretation}</p>
          {overtaken && !reviewed && <Notice>{m("merged")}</Notice>}
          {!!plan.sources.length && (
            <details>
              <summary>{t("references")}</summary>
              <ul>
                {plan.sources.map((source, i) => (
                  <li key={i}>
                    {source.url ?? source.digest?.slice(0, 12)} ·{" "}
                    {t(
                      source.status === "provided"
                        ? "provided"
                        : source.status === "partial"
                          ? "partial"
                          : "notCaptured",
                    )}
                    {source.status !== "provided" && (
                      <small>
                        {t(
                          source.status === "partial"
                            ? "partialHint"
                            : "sourceHint",
                        )}
                      </small>
                    )}
                  </li>
                ))}
              </ul>
            </details>
          )}
          <button
            type="button"
            onClick={() => {
              setIndex(-1);
              onPreview(null);
            }}
          >
            {t("before")}
          </button>
          {plan.variants.map((variant, i) => (
            <article key={variant.taskId}>
              <p>{variant.summary}</p>
              {!!variant.protected?.length && (
                <p className="designer-context-hint">
                  {x("protectedKept", {
                    sections: variant.protected.map(label).join(", "),
                  })}
                </p>
              )}
              <DesignReview
                before={page}
                after={
                  (reviewed === variant.taskId &&
                    (decision.documents[0]?.document as PageFields)) ||
                  variant.fields
                }
                onPreview={(device) => {
                  preview(variant, i);
                  onViewport?.(device);
                }}
              />
              {reviewed === variant.taskId && (
                <MergeReview
                  decision={{
                    ...decision,
                    choose: (key, pointers, ai) => {
                      const merge = decision.choose(key, pointers, ai);
                      // A shown preview follows the choice.
                      if (index === i)
                        void work(async () => {
                          const next = await merged(variant.taskId, merge);
                          if (next) onPreview(next);
                        });
                    },
                  }}
                  disabled={busy}
                  name={label}
                />
              )}
              <div className="designer-variant-actions">
                <button
                  type="button"
                  aria-pressed={index === i}
                  disabled={busy}
                  onClick={() => preview(variant, i)}
                >
                  {t("after")} {i + 1}
                </button>
                <Button
                  tone="primary"
                  type="button"
                  disabled={disabled || busy}
                  onClick={() => void apply(variant)}
                >
                  {reviewed === variant.taskId &&
                  decision.documents.some((d) => d.conflicts.length)
                    ? m("decide")
                    : t("apply")}
                </Button>
              </div>
            </article>
          ))}
          <button
            type="button"
            onClick={() => {
              setPlan(undefined);
              onPreview(null);
            }}
          >
            {t("discard")}
          </button>
        </section>
      )}
    </div>
  );
}
