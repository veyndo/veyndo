/** On-demand entity history, field comparisons and explicitly confirmed revision-checked restoration. */
import { childPath, withQuery, type ApiRoutePath } from "../../kit/api";
import { Button } from "../../kit/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ApiRequestFn as RequestFn } from "../api/types";
import { useCrmText } from "../i18n/crm-i18n";
import ConfirmDialog from "../ui/ConfirmDialog";
import { useActorName } from "./actor-name";
import { fieldChanges } from "./history-fields";
import { useHistoryText } from "./history-i18n";
import { proposalReason } from "./history-model";
import "./history.css";
type Entry = {
  id: number;
  revision: number | null;
  actor: string | null;
  actorLabel?: string;
  source: string;
  reason: string | null;
  createdAt: string;
  hasPrevious: boolean;
};
type Detail = { id: number; before: unknown; after: unknown };
export default function EntityHistory({
  request,
  entity,
  id,
  revision,
  dirty = false,
  onRestored,
}: {
  request: RequestFn;
  entity: string;
  id: string;
  revision?: number;
  dirty?: boolean;
  onRestored?: () => Promise<unknown>;
}) {
  const { r, locale } = useCrmText(),
    actorName = useActorName(),
    { names, same, source } = useHistoryText();
  const [open, setOpen] = useState(false),
    [entries, setEntries] = useState<Entry[]>([]),
    [cursor, setCursor] = useState<number | null>(null),
    [canRestore, setCanRestore] = useState(false);
  const [detail, setDetail] = useState<Detail>(),
    [pending, setPending] = useState<"before" | "after">(),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [feedback, setFeedback] = useState("");
  const current = useRef(request);
  current.current = request;
  const scope = useRef(0),
    inflight = useRef(false);
  const path: ApiRoutePath = `/api/history/${entity}/${encodeURIComponent(id)}`;
  const load = async (before?: number, generation = scope.current) => {
    const v = await current.current(
      withQuery(path, { before: before || undefined }),
    );
    if (generation !== scope.current) return;
    setEntries((old) => (before ? [...old, ...v.elements] : v.elements));
    setCursor(v.nextCursor);
    setCanRestore(v.canRestore);
  };
  useEffect(() => {
    const generation = ++scope.current;
    setDetail(undefined);
    setPending(undefined);
    setEntries([]);
    setError("");
    setFeedback("");
    if (open)
      void load(undefined, generation).catch((e) => {
        if (generation === scope.current) setError(e.message);
      });
    return () => {
      scope.current++;
    };
  }, [path, open, revision]);
  const run = async (fn: () => Promise<unknown>) => {
    if (inflight.current) return;
    inflight.current = true;
    setBusy(true);
    setError("");
    try {
      await fn();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      inflight.current = false;
      setBusy(false);
    }
  };
  const compared = useMemo(
    () => (detail ? fieldChanges(detail.before, detail.after, names) : []),
    [detail, names],
  );
  return (
    <section className="entity-history">
      <button
        type="button"
        className="history-disclosure"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <span>◷ {r("history")}</span>
        <span>{open ? "−" : "+"}</span>
      </button>
      {open && (
        <div className="history-body">
          <p className="history-hint">{r("historyHint")}</p>
          {error && <p role="alert">{error}</p>}
          {feedback && <p role="status">{feedback}</p>}
          {entity === "order" && <p>{r("readonly")}</p>}
          {!entries.length && !error && <p>{r("empty")}</p>}
          <div className="history-entries">
            {entries.map((entry) => (
              <button
                type="button"
                className="history-entry"
                aria-pressed={detail?.id === entry.id}
                key={entry.id}
                disabled={busy}
                onClick={() =>
                  void run(async () => {
                    const generation = scope.current,
                      next = await current.current(childPath(path, entry.id));
                    if (generation === scope.current) {
                      setDetail(next);
                      setPending(undefined);
                    }
                  })
                }
              >
                <span>
                  <strong>
                    {entry.revision == null
                      ? `#${entry.id}`
                      : `v${entry.revision}`}
                  </strong>
                  <small>
                    {new Date(entry.createdAt).toLocaleString(locale)}
                  </small>
                </span>
                <span>
                  {actorName(
                    entry.actor,
                    entry.actorLabel !== entry.actor ? entry.actorLabel : null,
                  )}
                  <small>
                    {source(entry.source)}
                    {entry.reason
                      ? ` · ${
                          proposalReason(entry.reason)
                            ? r("agentProposal").replace(
                                "{id}",
                                proposalReason(entry.reason)!,
                              )
                            : entry.reason
                        }`
                      : ""}
                  </small>
                </span>
                <span>{r("inspect")} →</span>
              </button>
            ))}
          </div>
          {cursor && (
            <Button
              type="button"
              disabled={busy}
              onClick={() => void run(() => load(cursor))}
            >
              {r("more")}
            </Button>
          )}
          {detail && (
            <div className="history-comparison">
              {compared.length ? (
                <table>
                  <thead>
                    <tr>
                      <th>{r("field")}</th>
                      <th>{r("before")}</th>
                      <th>{r("after")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {compared.map((c, i) => (
                      <tr key={i}>
                        <th scope="row">{c.label}</th>
                        <td>{c.before}</td>
                        <td>{c.after}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              ) : (
                <p>{same}</p>
              )}
              {dirty && <p role="status">{r("dirty")}</p>}
              {canRestore && onRestored && (
                <div className="history-actions">
                  {(["before", "after"] as const)
                    .filter((side) => detail[side] != null)
                    .map((side) => (
                      <Button
                        type="button"
                        disabled={dirty || busy || revision == null}
                        key={side}
                        onClick={() => setPending(side)}
                      >
                        {r(
                          side === "before" ? "restoreBefore" : "restoreAfter",
                        )}
                      </Button>
                    ))}
                </div>
              )}
            </div>
          )}
        </div>
      )}
      {pending && detail && (
        <ConfirmDialog
          title={r("restore")}
          confirmLabel={r("restore")}
          disabled={busy || dirty}
          onCancel={() => {
            if (!busy) setPending(undefined);
          }}
          onConfirm={() =>
            void run(async () => {
              if (dirty || revision == null || !onRestored) return;
              await current.current(childPath(path, detail.id, "restore"), {
                approve: true,
                revision,
                side: pending,
              });
              await onRestored();
              setPending(undefined);
              setDetail(undefined);
              await load();
              setFeedback(r("restored"));
            })
          }
        >
          <p>{r("restoreHint")}</p>
        </ConfirmDialog>
      )}
    </section>
  );
}
