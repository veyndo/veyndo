/** Shop design uses the shared agent workspace and existing native proposal/approval owners. */
import { Button } from "../../../../frontend/src/kit/ui";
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
  const prepared = useRef<string | undefined>(undefined);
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
  useEffect(() => {
    if (prepared.current && prepared.current !== fingerprint) {
      setPlan(undefined);
      setTask(undefined);
      onPreview(null);
    }
  }, [fingerprint]);
  useEffect(() => {
    setPlan(undefined);
    setTask(undefined);
    onPreview(null);
  }, [selected, scope, request]);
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
    onPreview(null);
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
      if (stale() || latest.current !== expected) return;
      if (engine === "platform") {
        setPlan(result);
        setIndex(-1);
      } else setTask(result);
    } catch (e) {
      if (!stale()) setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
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
          const stale = begin(),
            expected = fingerprint;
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
            const result = await request("/api/merchant/site/propose", value);
            if (stale() || latest.current !== expected) return;
            prepared.current = expected;
            setPlan(result);
            setIndex(-1);
            onPreview(null);
          } finally {
            setBusy(false);
          }
        }}
      />
      {plan && page && (
        <section className="designer-variants">
          <p>{plan.interpretation}</p>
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
                after={variant.fields}
                onPreview={(device) => {
                  setIndex(i);
                  onPreview({ ...page, ...variant.fields });
                  onViewport?.(device);
                }}
              />
              <div className="designer-variant-actions">
                <button
                  type="button"
                  aria-pressed={index === i}
                  onClick={() => {
                    setIndex(i);
                    onPreview({ ...page, ...variant.fields });
                  }}
                >
                  {t("after")} {i + 1}
                </button>
                <Button
                  tone="primary"
                  type="button"
                  disabled={disabled || busy}
                  onClick={async () => {
                    setBusy(true);
                    setError("");
                    try {
                      await request("/api/merchant/site/apply", {
                        taskId: variant.taskId,
                        approve: true,
                      });
                      setPlan(undefined);
                      onPreview(null);
                      await onApplied();
                    } catch (e) {
                      setError((e as Error).message);
                    } finally {
                      setBusy(false);
                    }
                  }}
                >
                  {t("apply")}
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
