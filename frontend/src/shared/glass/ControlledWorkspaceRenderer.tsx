/** Model-agnostic, LLM-free Controlled Workspace Renderer over EIS ActionSpace, Obligation DAG, Ledger, and Mandates. */
import { useCallback, useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Stack,
  TextInput,
} from "../../kit/ui";
import {
  createHeadlessEisBridge,
  formatMinorUnits,
  neededApproval,
  type HeadlessActionEntry,
  type HeadlessActionSpace,
  type HeadlessOperationReceipt,
  type HeadlessRequest,
} from "../../kit/api";
import { useLocale } from "../i18n/i18n";
import { useGlassText } from "../i18n/glass-i18n";
import type { DerivedPatterns } from "./pattern-catalog";
import { readQuote, type Quote } from "./pattern-data";
import { attestationArgs } from "./pattern-input";
import type { ActionOutcome } from "./pattern-view";
import { PatternSurfaceRenderer } from "./PatternSurfaceRenderer";
import { MandateQueue } from "./MandateQueue";
import "./glass.css";

function humanizeFieldKey(key: string): string {
  return key
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/_/g, " ")
    .replace(/^./, (c) => c.toUpperCase());
}

type LedgerStatement = {
  conservedNetByUnit?: Record<string, number>;
  accounts?: Array<{
    id: string;
    accountKind: string;
    unit: string;
    balanceMinor: number;
  }>;
};

export function ControlledWorkspaceRenderer({
  request,
  initialPrincipalId = "@self",
  initialAgreementId = "",
  role = "merchant",
  patterns,
  modelId,
}: {
  request: HeadlessRequest;
  initialPrincipalId?: string;
  initialAgreementId?: string;
  role?: string;
  /** What the tasks of the business call for, as `derivePatternsFromTasks` returns it. */
  patterns?: DerivedPatterns;
  /** The business in view; its offer is among those the patterns show. */
  modelId?: string;
}) {
  const t = useGlassText();
  const { locale } = useLocale();
  const [principalId, setPrincipalId] = useState(initialPrincipalId);
  const [agreementId, setAgreementId] = useState(initialAgreementId);
  const [space, setSpace] = useState<HeadlessActionSpace | null>(null);
  const [ledger, setLedger] = useState<LedgerStatement | null>(null);
  const [payloads, setPayloads] = useState<Record<string, string>>({});
  const [receipt, setReceipt] = useState<HeadlessOperationReceipt | null>(null);
  const [quote, setQuote] = useState<Quote | null>(null);
  const [error, setError] = useState("");
  const [waiting, setWaiting] = useState(false);
  const [busy, setBusy] = useState(false);

  const loadWorkspace = useCallback(async () => {
    setBusy(true);
    setError("");
    try {
      const client = createHeadlessEisBridge(request);
      const rawSpace = await client.inspectActionSpace({
        principalId: principalId || undefined,
        agreementId: agreementId || undefined,
        role,
      });
      const nextSpace: HeadlessActionSpace = {
        ...rawSpace,
        actions: Array.isArray(rawSpace?.actions) ? rawSpace.actions : [],
        blockedActions: Array.isArray(rawSpace?.blockedActions)
          ? rawSpace.blockedActions
          : [],
        approvals: Array.isArray(rawSpace?.approvals) ? rawSpace.approvals : [],
      };
      setSpace(nextSpace);
      setPayloads((prev) => {
        const next = { ...prev };
        for (const act of nextSpace.actions) {
          if (!(act.actionId in next)) {
            next[act.actionId] = JSON.stringify(act.defaults ?? {}, null, 2);
          }
        }
        return next;
      });
      if (agreementId.trim()) {
        const ledReceipt = await client.queryVerb(
          "read_ledger_statement",
          { agreementId: agreementId.trim() },
          principalId || undefined,
        );
        setLedger((ledReceipt.result ?? null) as LedgerStatement | null);
      } else {
        setLedger(null);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [request, principalId, agreementId, role]);

  useEffect(() => {
    // shell-effect: load initial EIS ActionSpace when mounted
    void loadWorkspace();
  }, [loadWorkspace]);

  const executeEntry = async (
    entry: HeadlessActionEntry,
    extraArgs?: Record<string, unknown>,
  ): Promise<ActionOutcome> => {
    setBusy(true);
    setError("");
    setWaiting(false);
    try {
      const rawJson =
        payloads[entry.actionId] ?? JSON.stringify(entry.defaults ?? {});
      const parsed = {
        ...(JSON.parse(rawJson) as Record<string, unknown>),
        ...(extraArgs ?? {}),
      };
      const targetVerb = entry.mcpToolName.startsWith("eis.port.")
        ? entry.mcpToolName
        : entry.verb;
      const client = createHeadlessEisBridge(request);
      const out = await client.executeVerb(targetVerb, parsed, {
        principalId: principalId || undefined,
        role,
      });
      setReceipt(out);
      const issued = readQuote(out.result);
      if (issued) setQuote(issued);
      else if (entry.verb === "commit_agreement") setQuote(null);
      const maybeAgr =
        (out.result?.agreement as { id?: string } | undefined)?.id ??
        (parsed.agreementId as string | undefined);
      if (maybeAgr && maybeAgr !== agreementId) {
        setAgreementId(maybeAgr);
      }
      await loadWorkspace();
      return { state: "done", receipt: out };
    } catch (err) {
      const approval = neededApproval(err);
      if (approval) {
        // The same action names the approval when it runs again.
        updateDefaultField(entry, "approvalDigest", approval.approvalDigest);
        await loadWorkspace();
        setWaiting(true);
        return { state: "waiting" };
      }
      const reason = err instanceof Error ? err.message : String(err);
      setError(reason);
      return { state: "refused", reason };
    } finally {
      setBusy(false);
    }
  };

  const updateDefaultField = (
    entry: HeadlessActionEntry,
    fieldKey: string,
    nextVal: string | number | boolean,
  ) => {
    setPayloads((prev) => {
      let current: Record<string, unknown> = { ...(entry.defaults ?? {}) };
      try {
        const parsed = JSON.parse(
          prev[entry.actionId] ?? JSON.stringify(entry.defaults ?? {}),
        );
        if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
          current = parsed as Record<string, unknown>;
        }
      } catch {
        // Fallback to defaults when operator cleared JSON buffer
      }
      current[fieldKey] = nextVal;
      return { ...prev, [entry.actionId]: JSON.stringify(current, null, 2) };
    });
  };

  const readDraftObject = (
    entry: HeadlessActionEntry,
  ): Record<string, unknown> => {
    try {
      const parsed = JSON.parse(
        payloads[entry.actionId] ?? JSON.stringify(entry.defaults ?? {}),
      );
      if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
        return parsed as Record<string, unknown>;
      }
    } catch {
      // Keep defaults visible while raw JSON is mid-edit
    }
    return { ...(entry.defaults ?? {}) };
  };

  const readyObligations =
    space?.actions.filter((a) => a.verb === "submit_attestation") ?? [];
  const blockedObligations =
    space?.blockedActions.filter((a) => a.verb === "submit_attestation") ?? [];
  const mandateActions =
    space?.actions.filter((a) => a.verb === "approve_mandate_action") ?? [];
  const currencyCount = Object.keys(ledger?.conservedNetByUnit ?? {}).length;

  return (
    <Card data-testid="controlled-workspace-renderer">
      <Stack gap="3">
        <div className="vy-glass-header">
          <div className="vy-glass-title-group">
            <h2>{t("controlledTitle")}</h2>
            <p>{t("controlledSubtitle")}</p>
          </div>
          <Badge tone="neutral">{t("llmFreeBadge")}</Badge>
        </div>

        <div className="vy-glass-toolbar">
          <Field label={t("principalLabel")}>
            <TextInput
              placeholder={t("principalPlaceholder")}
              value={principalId}
              onChange={(e) => setPrincipalId(e.target.value)}
            />
          </Field>
          <Field label={t("agreementFilterLabel")}>
            <TextInput
              placeholder={t("agreementFilterPlaceholder")}
              value={agreementId}
              onChange={(e) => setAgreementId(e.target.value)}
            />
          </Field>
          <Button
            type="button"
            tone="primary"
            disabled={busy}
            data-testid="controlled-refresh-btn"
            onClick={() => void loadWorkspace()}
          >
            {busy ? t("loadingLabel") : t("refreshActionSpace")}
          </Button>
        </div>

        {space && (
          <div className="vy-glass-kpis">
            <div className="vy-glass-kpi">
              <small>{t("kpiActionsLabel")}</small>
              <strong>{space.actions.length}</strong>
            </div>
            <div className="vy-glass-kpi">
              <small>{t("kpiBlockedLabel")}</small>
              <strong>{space.blockedActions.length}</strong>
            </div>
            <div className="vy-glass-kpi">
              <small>{t("kpiObligationsLabel")}</small>
              <strong>
                {readyObligations.length + blockedObligations.length}
              </strong>
            </div>
            <div className="vy-glass-kpi">
              <small>{t("kpiLedgerLabel")}</small>
              <strong>{currencyCount}</strong>
            </div>
          </div>
        )}

        {error && <Notice tone="danger">{error}</Notice>}
        {waiting && <Notice tone="warning">{t("mandateNeededText")}</Notice>}

        {space && (
          <Stack gap="3">
            <section aria-label={t("availableActionsHeading")}>
              <h3 className="vy-glass-section-heading">
                {t("availableActionsHeading")}
              </h3>
              {space.actions.length === 0 ? (
                <p>{t("noActionsText")}</p>
              ) : (
                <div className="vy-glass-grid">
                  {space.actions.map((entry) => {
                    const draft = readDraftObject(entry);
                    // A nested value has no single field; it is edited as JSON below.
                    const fieldEntries = Object.entries(
                      entry.defaults ?? {},
                    ).filter(
                      ([, value]) =>
                        value === null || typeof value !== "object",
                    );
                    return (
                      <article
                        key={entry.actionId}
                        className="vy-glass-action-card"
                        data-action-id={entry.actionId}
                      >
                        <div className="vy-glass-action-head">
                          <strong>{entry.title}</strong>
                          <Badge tone="neutral">{entry.riskLevel}</Badge>
                        </div>
                        <div className="vy-glass-action-desc">
                          <code>{entry.verb}</code>
                        </div>
                        <p className="vy-glass-action-desc">
                          {entry.description}
                        </p>
                        {fieldEntries.length > 0 && (
                          <div className="vy-glass-fields">
                            {fieldEntries.map(([key, initialVal]) => {
                              const currentVal = draft[key] ?? initialVal;
                              if (typeof initialVal === "boolean") {
                                return (
                                  <Checkbox
                                    key={key}
                                    label={humanizeFieldKey(key)}
                                    checked={Boolean(currentVal)}
                                    onChange={(e) =>
                                      updateDefaultField(
                                        entry,
                                        key,
                                        e.target.checked,
                                      )
                                    }
                                  />
                                );
                              }
                              return (
                                <Field key={key} label={humanizeFieldKey(key)}>
                                  <TextInput
                                    type={
                                      typeof initialVal === "number"
                                        ? "number"
                                        : "text"
                                    }
                                    value={
                                      currentVal == null
                                        ? ""
                                        : String(currentVal)
                                    }
                                    onChange={(e) =>
                                      updateDefaultField(
                                        entry,
                                        key,
                                        typeof initialVal === "number"
                                          ? Number(e.target.value)
                                          : e.target.value,
                                      )
                                    }
                                  />
                                </Field>
                              );
                            })}
                          </div>
                        )}
                        <details className="vy-glass-disclosure">
                          <summary>{t("rawJsonLabel")}</summary>
                          <Field label={t("schemaArgsLabel")}>
                            <TextInput
                              value={
                                payloads[entry.actionId] ??
                                JSON.stringify(entry.defaults ?? {})
                              }
                              onChange={(e) =>
                                setPayloads((prev) => ({
                                  ...prev,
                                  [entry.actionId]: e.target.value,
                                }))
                              }
                            />
                          </Field>
                        </details>
                        <div className="vy-glass-action-footer">
                          <Button
                            type="button"
                            tone="secondary"
                            disabled={busy}
                            onClick={() => void executeEntry(entry)}
                          >
                            {t("executeActionButton")}
                          </Button>
                        </div>
                      </article>
                    );
                  })}
                </div>
              )}
            </section>

            <section aria-label={t("blockedActionsHeading")}>
              <h3>{t("blockedActionsHeading")}</h3>
              {space.blockedActions.length === 0 ? (
                <p>{t("noBlockedActionsText")}</p>
              ) : (
                <ul>
                  {space.blockedActions.map((b) => (
                    <li key={b.actionId}>
                      <code>{b.actionId}</code> · {b.denialReason}
                    </li>
                  ))}
                </ul>
              )}
            </section>

            <section aria-label={t("obligationDagHeading")}>
              <h3>{t("obligationDagHeading")}</h3>
              {readyObligations.length === 0 &&
              blockedObligations.length === 0 ? (
                <p>{t("noObligationsText")}</p>
              ) : (
                <ul>
                  {readyObligations.map((ob) => (
                    <li key={ob.actionId} data-obligation-state="ready">
                      <code>{ob.obligationNodeKey ?? ob.actionId}</code>{" "}
                      <Button
                        type="button"
                        tone="secondary"
                        disabled={busy}
                        onClick={() =>
                          void attestationArgs(ob, "").then((args) =>
                            executeEntry(ob, args),
                          )
                        }
                      >
                        {t("attestReadyButton")}
                      </Button>
                    </li>
                  ))}
                  {blockedObligations.map((ob) => (
                    <li key={ob.actionId} data-obligation-state="blocked">
                      <code>{ob.obligationNodeKey ?? ob.actionId}</code> ·{" "}
                      {ob.denialReason}
                    </li>
                  ))}
                </ul>
              )}
            </section>

            <MandateQueue
              approvals={space.approvals}
              actions={mandateActions}
              busy={busy}
              onApprove={(action) => void executeEntry(action)}
            />
          </Stack>
        )}

        {space &&
          patterns &&
          (patterns.patterns.length > 0 || patterns.unknown.length > 0) && (
            <PatternSurfaceRenderer
              patterns={patterns.patterns}
              unknown={patterns.unknown}
              request={request}
              modelId={modelId}
              principalId={principalId || undefined}
              agreementId={agreementId.trim()}
              onChooseAgreement={setAgreementId}
              actions={space.actions}
              approvals={space.approvals}
              quote={quote}
              busy={busy}
              onExecute={executeEntry}
            />
          )}

        {ledger && (
          <section
            aria-label={t("ledgerHeading")}
            data-testid="controlled-ledger"
          >
            <h3>{t("ledgerHeading")}</h3>
            {ledger.conservedNetByUnit && (
              <ul>
                {Object.entries(ledger.conservedNetByUnit).map(
                  ([unit, net]) => (
                    <li key={unit}>
                      {t("conservedLabel")} ({unit}):{" "}
                      <strong>{formatMinorUnits(net, unit, locale)}</strong>
                    </li>
                  ),
                )}
              </ul>
            )}
            {ledger.accounts && ledger.accounts.length > 0 && (
              <ul>
                {ledger.accounts.map((acct) => (
                  <li key={acct.id}>
                    <code>{acct.id}</code> ({acct.accountKind}):{" "}
                    {formatMinorUnits(acct.balanceMinor, acct.unit, locale)}
                  </li>
                ))}
              </ul>
            )}
          </section>
        )}

        {receipt && (
          <section
            aria-label={t("receiptHeading")}
            data-testid="controlled-receipt"
          >
            <h3 className="vy-glass-section-heading">{t("receiptHeading")}</h3>
            <details className="vy-glass-disclosure" open>
              <summary>{t("rawReceiptLabel")}</summary>
              <pre>{JSON.stringify(receipt, null, 2)}</pre>
            </details>
          </section>
        )}
      </Stack>
    </Card>
  );
}
