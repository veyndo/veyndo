/** Draft and live status beside the save button, the private preview link and the save-conflict resolution. */
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { storefrontURL } from "../../../../frontend/src/shared/api/shop-scope";
import { useLocale } from "../../../../frontend/src/shared/i18n/i18n";
import type { Designer } from "./useDesigner";
import { useWysiwygText } from "./wysiwyg-i18n";

export default function DesignerStatus({
  d,
  workspace,
  sandbox,
}: {
  d: Designer;
  workspace: string;
  sandbox: boolean;
}) {
  const w = useWysiwygText(),
    { locale } = useLocale();
  if (!d.draft || !sandbox) return null;
  const pending = d.pendingChanges.length;
  const state = d.busy
    ? w("saving")
    : pending
      ? w("waitingReview", { count: pending })
      : d.dirty
        ? w("unsaved")
        : d.savedAt
          ? w("savedAt", {
              time: d.savedAt.toLocaleTimeString(locale, {
                hour: "2-digit",
                minute: "2-digit",
              }),
            })
          : d.draft.revision
            ? w("revision", { revision: d.draft.revision })
            : w("unsaved");
  return (
    <>
      <span className="designer-status" role="status" aria-live="polite">
        <Icon name="lock" size={14} />
        <strong>{w("draft")}</strong>
        <span>{state}</span>
        <small>{w("notLive")}</small>
      </span>
      <a
        className="designer-preview-link"
        href={storefrontURL(workspace)}
        target="_blank"
        rel="noopener"
      >
        <Icon name="eye" size={14} />
        {w("previewTwin")}
      </a>
      {d.conflict && (
        <div
          className="designer-conflict"
          role="alertdialog"
          aria-labelledby="designer-conflict-title"
        >
          <h2 id="designer-conflict-title">{w("conflictTitle")}</h2>
          <p>
            {w("conflictHint", {
              revision: d.conflict.revision,
              count: d.unsavedCount,
            })}
          </p>
          <div className="designer-toolbar-actions">
            <button
              type="button"
              onClick={() => void d.resolveConflict("discard")}
            >
              {w("discardMine")}
            </button>
            <button
              type="button"
              className="is-primary"
              onClick={() => void d.resolveConflict("rebase")}
            >
              {w("rebase")}
            </button>
          </div>
        </div>
      )}
      {d.message && (
        <p role="status" className="designer-conflict-result">
          {d.message === "rebase"
            ? w("rebased")
            : d.message === "discard"
              ? w("discarded")
              : d.message.startsWith("skipped:")
                ? w("skipped", { count: d.message.slice(8) })
                : null}
        </p>
      )}
    </>
  );
}
