/** Review list of agent changes shown live in the canvas: per-change explanation, accept or reject one by one or all at once; rejecting applies the inverse command. */
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import type { Page } from "../model";
import { locate, type CommandOp } from "../commands";
import { useDesignText } from "./design-i18n";
import { blockWord } from "../site-parts";
import type { Designer, TrackedChange } from "./useDesigner";
import { useWysiwygText, type WysiwygWord } from "./wysiwyg-i18n";

export const opWord = (op: CommandOp) =>
  `op${op[0].toUpperCase()}${op.slice(1)}` as WysiwygWord;

/** A readable name for a command target: the section's text or kind, or the chrome/theme/page field. */
export function useTargetLabel(page?: Page) {
  const t = useDesignText(),
    w = useWysiwygText(),
    { language, mainLocale } = useContentLanguage();
  return (target: string) => {
    if (target.startsWith("chrome."))
      return w(
        target === "chrome.announcement"
          ? "announcement"
          : target === "chrome.footer"
            ? "footer"
            : "navigation",
      );
    if (target.startsWith("theme."))
      return `${w("globalStyles")} · ${target.slice(6)}`;
    if (target.startsWith("page.")) return target.slice(5);
    const block = page && locate(page, target)?.block;
    return block
      ? contentText(block.text, language, mainLocale) || t(blockWord(block))
      : target;
  };
}

export default function TrackedChanges({
  d,
  revision,
}: {
  d: Designer;
  revision?: number;
}) {
  const w = useWysiwygText(),
    label = useTargetLabel(d.draft);
  const list = d.tracked;
  if (!list.length) return null;
  const pending = list.filter((c) => c.status === "pending");
  const reason = (change: TrackedChange) => change.reason;
  return (
    <section
      className="designer-tracked"
      aria-labelledby="designer-tracked-title"
    >
      <header>
        <h3 id="designer-tracked-title">
          {w("tracked")} <span>{pending.length}</span>
        </h3>
        <div className="designer-toolbar-actions">
          <button
            type="button"
            disabled={!pending.length}
            onClick={() => d.rejectAll()}
          >
            {w("rejectAll")}
          </button>
          <button
            type="button"
            className="is-primary"
            disabled={!pending.length}
            onClick={d.acceptAll}
          >
            {w("acceptAll")}
          </button>
        </div>
      </header>
      <ol>
        {list.map((change) => (
          <li
            key={change.id}
            className={`designer-tracked-change is-${change.status}`}
          >
            <button
              type="button"
              className="designer-tracked-target"
              onClick={() =>
                !change.target.includes(".") && d.setSelected(change.target)
              }
            >
              <strong>{w(opWord(change.command.op))}</strong>
              <span>{label(change.target)}</span>
              {change.outsideSelection && <em>{w("outside")}</em>}
            </button>
            {reason(change) && (
              <blockquote aria-label={w("modelText")} title={w("modelText")}>
                <Icon name="spark" size={12} /> {reason(change)}
              </blockquote>
            )}
            <small>{w("basedOn", { revision: revision ?? "?" })}</small>
            {change.status === "pending" ? (
              <div className="designer-toolbar-actions">
                <button type="button" onClick={() => d.reject(change.id)}>
                  <Icon name="close" size={14} />
                  {w("reject")}
                </button>
                <button
                  type="button"
                  className="is-primary"
                  onClick={() => d.accept(change.id)}
                >
                  <Icon name="check" size={14} />
                  {w("accept")}
                </button>
              </div>
            ) : (
              <p className="designer-tracked-status">
                {w(change.status === "accepted" ? "accepted" : "rejected")}
              </p>
            )}
          </li>
        ))}
      </ol>
    </section>
  );
}
