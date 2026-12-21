import { createHeadlessClient, formatMinorUnits } from "@veyndo/headless";
import { useEffect, useState } from "react";
import "./themes.css";
import "./experience.css";

// Generated against @veyndo/headless v__SDK_VERSION__
// ModelLockDigest: __MODEL_DIGEST__
type ActionItem = {
  actionId: string;
  title?: string;
  verb: string;
  executable?: boolean;
  requiresApproval?: boolean;
  defaults?: Record<string, unknown>;
};

export default function GeneratedExperience({
  client,
}: {
  client: ReturnType<typeof createHeadlessClient>;
}) {
  const [space, setSpace] = useState<{ actions: ActionItem[] } | null>(null);
  const [drafts, setDrafts] = useState<Record<string, Record<string, unknown>>>({});
  const [receipt, setReceipt] = useState<Record<string, unknown> | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  useEffect(() => {
    void client.inspectActionSpace().then((next) => setSpace(next as { actions: ActionItem[] }));
  }, [client]);

  const actions = (space?.actions ?? []).filter((a) => a.executable !== false);
  const setField = (id: string, key: string, value: unknown) =>
    setDrafts((prev) => ({ ...prev, [id]: { ...(prev[id] ?? {}), [key]: value } }));
  const runAction = async (act: ActionItem) => {
    setBusyId(act.actionId);
    try {
      const out = await client.discoverAndExecute(act.actionId, drafts[act.actionId] ?? act.defaults ?? {});
      setReceipt(out as Record<string, unknown>);
    } finally {
      setBusyId(null);
    }
  };
  const result = (receipt?.result ?? null) as { totalMinor?: number; currency?: string } | null;

  return (
    <div className="vy-shell" data-direction="__DIR_ID__">
      <section className="vy-hero" aria-labelledby="vy-heading">
        <div className="vy-hero-copy">
          <p className="vy-eyebrow">__DIR_LABEL__</p>
          <h1 id="vy-heading">__BRAND__</h1>
          // @veyndo:locked:start:brandHero
          __CUSTOM_HERO__
          // @veyndo:locked:end:brandHero
        </div>
        <div className="vy-kpis">
          <article className="vy-kpi"><small>Actions</small><strong>{actions.length}</strong><span>Live EIS surface</span></article>
          <article className="vy-kpi"><small>SDK</small><strong>v__SDK_VERSION__</strong><span>@veyndo/headless</span></article>
          <article className="vy-kpi"><small>Isolation</small><strong>Zero</strong><span>External egress</span></article>
          <article className="vy-kpi"><small>Total</small><strong>{result?.totalMinor != null ? formatMinorUnits(result.totalMinor, result.currency ?? "EUR") : "-"}</strong><span>Latest receipt</span></article>
        </div>
      </section>
      <section className="vy-workspace">
        <main className="vy-panel" aria-label="Action controls">
          <div className="vy-actions-grid">
            {actions.map((act) => (
              <article key={act.actionId} className="vy-action-card">
                <div><span className="vy-stage">{act.verb.replace(/_/g, " ")}</span><h3>{act.title ?? act.verb}</h3></div>
                <div className="vy-fields">
                  {Object.entries(act.defaults ?? {}).map(([k, v]) => (
                    <label key={k} className="vy-field">
                      <span>{k}</span>
                      <input
                        value={String(drafts[act.actionId]?.[k] ?? v ?? "")}
                        onChange={(e) => setField(act.actionId, k, e.target.value)}
                      />
                    </label>
                  ))}
                </div>
                <button className="vy-btn" disabled={busyId === act.actionId} onClick={() => void runAction(act)}>
                  {busyId === act.actionId ? "Running..." : (act.title ?? act.verb)}
                </button>
              </article>
            ))}
          </div>
        </main>
        <aside className="vy-panel" aria-label="Verified receipt">
          <h2>Verified receipt</h2>
          <pre data-testid="glass-receipt">{receipt ? JSON.stringify(receipt, null, 2) : "Awaiting action..."}</pre>
        </aside>
      </section>
    </div>
  );
}
