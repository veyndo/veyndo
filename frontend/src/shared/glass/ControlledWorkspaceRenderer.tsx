/** Model-agnostic, LLM-free Controlled Workspace Renderer over EIS ActionSpace, Obligation DAG, Ledger, and Mandates. */
import { useCallback, useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Stack,
  TextInput,
} from "../../kit/ui";
import {
  createHeadlessEisBridge,
  formatMinorUnits,
  type HeadlessActionEntry,
  type HeadlessActionSpace,
  type HeadlessOperationReceipt,
  type HeadlessRequest,
} from "../../kit/api";
import { useLocale } from "../i18n/i18n";
import { useGlassText } from "../i18n/glass-i18n";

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
}: {
  request: HeadlessRequest;
  initialPrincipalId?: string;
  initialAgreementId?: string;
  role?: string;
}) {
  const t = useGlassText();
  const { locale } = useLocale();
  const [principalId, setPrincipalId] = useState(initialPrincipalId);
  const [agreementId, setAgreementId] = useState(initialAgreementId);
  const [space, setSpace] = useState<HeadlessActionSpace | null>(null);
  const [ledger, setLedger] = useState<LedgerStatement | null>(null);
  const [payloads, setPayloads] = useState<Record<string, string>>({});
  const [receipt, setReceipt] = useState<HeadlessOperationReceipt | null>(null);
  const [error, setError] = useState("");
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

  const executeEntry = async (entry: HeadlessActionEntry) => {
    setBusy(true);
    setError("");
    try {
      const rawJson =
        payloads[entry.actionId] ?? JSON.stringify(entry.defaults ?? {});
      const parsed = JSON.parse(rawJson) as Record<string, unknown>;
      const targetVerb = entry.mcpToolName.startsWith("eis.port.")
        ? entry.mcpToolName
        : entry.verb;
      const client = createHeadlessEisBridge(request);
      const out = await client.executeVerb(targetVerb, parsed, {
        principalId: principalId || undefined,
        role,
      });
      setReceipt(out);
      const maybeAgr =
        (out.result?.agreement as { id?: string } | undefined)?.id ??
        (parsed.agreementId as string | undefined);
      if (maybeAgr && maybeAgr !== agreementId) {
        setAgreementId(maybeAgr);
      }
      await loadWorkspace();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const readyObligations =
    space?.actions.filter((a) => a.verb === "submit_attestation") ?? [];
  const blockedObligations =
    space?.blockedActions.filter((a) => a.verb === "submit_attestation") ?? [];
  const mandateActions =
    space?.actions.filter((a) => a.verb === "approve_mandate_action") ?? [];

  return (
    <Card data-testid="controlled-workspace-renderer">
      <Stack gap="3">
        <div>
          <h2>{t("controlledTitle")}</h2>
          <p>{t("controlledSubtitle")}</p>
          <Badge tone="neutral">{t("llmFreeBadge")}</Badge>
        </div>

        <Stack direction="row" gap="2">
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
        </Stack>

        {error && <Notice tone="danger">{error}</Notice>}

        {space && (
          <Stack gap="3">
            <section aria-label={t("availableActionsHeading")}>
              <h3>{t("availableActionsHeading")}</h3>
              {space.actions.length === 0 ? (
                <p>{t("noActionsText")}</p>
              ) : (
                <Stack gap="2">
                  {space.actions.map((entry) => (
                    <Card key={entry.actionId} data-action-id={entry.actionId}>
                      <Stack gap="2">
                        <div>
                          <strong>{entry.title}</strong> ·{" "}
                          <code>{entry.verb}</code> ·{" "}
                          <Badge tone="neutral">{entry.riskLevel}</Badge>
                        </div>
                        <p>{entry.description}</p>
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
                        <Button
                          type="button"
                          tone="secondary"
                          disabled={busy}
                          onClick={() => void executeEntry(entry)}
                        >
                          {t("executeActionButton")}
                        </Button>
                      </Stack>
                    </Card>
                  ))}
                </Stack>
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
                        onClick={() => void executeEntry(ob)}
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

            {mandateActions.length > 0 && (
              <section aria-label={t("mandateQueueHeading")}>
                <h3>{t("mandateQueueHeading")}</h3>
                {mandateActions.map((mAct) => (
                  <Button
                    key={mAct.actionId}
                    type="button"
                    tone="secondary"
                    disabled={busy}
                    onClick={() => void executeEntry(mAct)}
                  >
                    {t("approveMandateButton")}
                  </Button>
                ))}
              </section>
            )}
          </Stack>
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
            <h3>{t("receiptHeading")}</h3>
            <pre>{JSON.stringify(receipt, null, 2)}</pre>
          </section>
        )}
      </Stack>
    </Card>
  );
}
