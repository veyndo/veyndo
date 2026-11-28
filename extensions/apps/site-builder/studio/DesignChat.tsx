/** Selection-aware agent rail: the instruction, page revision and selection go to `merchant.site.edit`; the server-validated commands appear live in the canvas as tracked changes. */
import { useEffect, useRef, useState } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import type { Command } from "../commands";
import type { Breakpoint } from "../model";
import type { Designer } from "./useDesigner";
import TrackedChanges, { useTargetLabel } from "./TrackedChanges";
import { useWysiwygText } from "./wysiwyg-i18n";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";

type Reply = {
  summary: string;
  revision: number;
  changes: {
    id: string;
    command: Command;
    reason: string;
    outsideSelection?: boolean;
  }[];
  refused: { index: number; code: string; field: string }[];
  explanation?: { actions?: unknown[] };
};
type Message =
  | { role: "user"; text: string; context: string }
  | { role: "agent"; text: string; count: number; refused: number };

export default function DesignChat({
  request,
  d,
  breakpoint,
  disabled,
  onPrepare,
}: {
  request: RequestFn;
  d: Designer;
  breakpoint: Breakpoint;
  disabled: boolean;
  /** Saves the draft privately (or prepares the native home) and returns the saved page. */
  onPrepare: () => Promise<{ id: string; revision: number } | undefined>;
}) {
  const w = useWysiwygText(),
    label = useTargetLabel(d.draft),
    { language } = useContentLanguage();
  const [instruction, setInstruction] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [messages, setMessages] = useState<Message[]>([]),
    [revision, setRevision] = useState<number>();
  const input = useRef<HTMLTextAreaElement>(null);
  const sections = d.selection.filter((id) =>
    d.draft?.content.blocks.some((b) => b.id === id),
  );
  const context = sections.length
    ? sections.length === 1
      ? label(sections[0])
      : w("sectionsCount", { count: sections.length })
    : w("wholePage");
  useEffect(() => {
    if (!disabled) input.current?.focus();
  }, [disabled]);
  const send = async (text = instruction) => {
    const value = text.trim();
    if (!value || busy || disabled) return;
    setBusy(true);
    setError("");
    setMessages((m) => [...m, { role: "user", text: value, context }]);
    setInstruction("");
    try {
      // The agent plans against a saved revision; unsaved edits are saved privately first.
      const saved = await onPrepare();
      if (!saved?.revision) throw new Error(d.error || w("saveFirst"));
      const reply: Reply = await request("/api/merchant/site/edit", {
        id: saved.id,
        revision: saved.revision,
        instruction: value,
        selection: sections,
        breakpoint,
        language,
      });
      setRevision(reply.revision);
      const shown = reply.changes.length
        ? d.track(reply.changes, reply.explanation)
        : false;
      setMessages((m) => [
        ...m,
        {
          role: "agent",
          text: reply.summary || (reply.changes.length ? "" : w("noChanges")),
          count: shown ? reply.changes.length : 0,
          refused: reply.refused.length,
        },
      ]);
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
            {w("thinking")}
          </li>
        )}
      </ol>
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
        <span className="designer-chat-context">
          <Icon name="frame" size={14} />
          {w("editing", { target: context })}
        </span>
        <textarea
          ref={input}
          aria-label={w("chatLabel")}
          placeholder={w("chatPlaceholder")}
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
        <div className="designer-chat-suggestions">
          {(sections.length
            ? (["suggestShorter", "suggestTestimonial"] as const)
            : (["suggestBrand", "suggestMobile"] as const)
          ).map((key) => (
            <button
              key={key}
              type="button"
              disabled={disabled || busy}
              onClick={() => void send(w(key))}
            >
              {w(key)}
            </button>
          ))}
        </div>
        <button
          type="submit"
          className="is-primary"
          disabled={disabled || busy || !instruction.trim()}
        >
          <Icon name="send" size={14} />
          {w("send")}
        </button>
      </form>
    </section>
  );
}
