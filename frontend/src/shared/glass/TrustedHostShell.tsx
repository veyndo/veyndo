/** Immutable Trusted Host Shell: keeps auth, tenant switching, mandate approvals, CAS artifact promotion/rollback, and scoped postMessage bridge outside untrusted generated Glass iframes. */
import { useCallback, useEffect, useRef, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../kit/ui";
import {
  createHeadlessEisBridge,
  withQuery,
  type HeadlessRequest,
} from "../../kit/api";
import { SURFACE_WORDS, useGlassText, type Surface } from "../i18n/glass-i18n";
import { refusedOverLock } from "../i18n/glass-errors-i18n";
import { useLocale } from "../i18n/i18n";
import "./glass.css";

/** Reviewable design edit proposal emitted by an isolated Glass iframe before explicit Site Builder handoff. */
export type StudioProposal = {
  region: string;
  /** The Site Builder page (ID or address) and section (ID) the region stands for, when the generated page knows them. */
  page?: string;
  block?: string;
  /** The Glass surface the digest belongs to. */
  surface?: string;
  instruction: string;
  receivedAt: string;
  activeDigest?: string | null;
};

const MAX_PROPOSAL_INSTRUCTION = 2000;
const MAX_PROPOSAL_REGION = 64;
/** A page or section reference from the untrusted frame: a bounded name, resolved later against the merchant's own draft. */
const proposalTarget = (value: unknown) =>
  typeof value === "string" && value.trim()
    ? value.trim().slice(0, MAX_PROPOSAL_REGION)
    : undefined;
const QUALITY_POLL_MS = 5000;

/** Whether the server lets an experience go live. It decides from the browser audit of exactly this digest. */
type Promotion = { allowed: boolean; reason?: string | null };

/** Whether a page verifier can measure at all, and since when it has left work waiting. */
type Verifier = { configured: boolean; unansweredSince?: string | null };

type Candidate = {
  digest: string;
  runId: string;
  state: string;
  error?: string | null;
  promotion: Promotion | null;
  verifier: Verifier | null;
};

type RunResponse = {
  run?: {
    id: string;
    state: string;
    error?: string | null;
    candidateDigest?: string | null;
  } | null;
  promotion?: Promotion | null;
  verifier?: Verifier | null;
};

/** The setting both sides of the measurement share; an identifier, not interface text. */
const VERIFIER_SETTING = "GLASS_QA_SIGNING_KEY";

/** A custom frontend gets its final digest only from the build, so every answer may carry a newer one. */
function candidateOf(res: RunResponse): Candidate | null {
  if (!res.run?.candidateDigest) return null;
  return {
    digest: res.run.candidateDigest,
    runId: res.run.id,
    state: res.run.state,
    error: res.run.error,
    promotion: res.promotion ?? null,
    verifier: res.verifier ?? null,
  };
}

type DeploymentState = {
  active: boolean;
  activeDigest?: string | null;
  frameUrl?: string | null;
  rollback?: Promotion | null;
  directionId?: string | null;
  sdkVersion?: string | null;
  contractDigest?: string | null;
  deployment?: {
    activeDigest: string;
    previousDigest?: string | null;
    revision: number;
  } | null;
  artifact?: {
    digest: string;
    directionId: string;
    sdkVersion: string;
    contractDigest: string;
  } | null;
};

export function TrustedHostShell({
  request: currentRequest,
  tenant,
  surface: firstSurface = "storefront",
  mode = "merchant",
  onStudioProposal,
}: {
  request: HeadlessRequest;
  tenant: string;
  /** Shown first; a merchant can choose another one, because each surface has its own live experience. */
  surface?: Surface;
  mode?: "merchant" | "storefront";
  onStudioProposal?: (proposal: StudioProposal) => void;
}) {
  const t = useGlassText();
  const { locale } = useLocale();
  // Hosts pass a new function with every render; only a change of shop or surface may load the experience again.
  const requestRef = useRef(currentRequest);
  useEffect(() => {
    // shell-effect: keep the newest transport for later calls
    requestRef.current = currentRequest;
  }, [currentRequest]);
  const request = useCallback<HeadlessRequest>(
    (path, body, method) => requestRef.current(path, body, method),
    [],
  );
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const activeDigestRef = useRef<string | null>(null);
  /** Counts the reads of the live experience: an answer that a later read has overtaken is dropped. */
  const activeReadRef = useRef(0);
  const [chosenSurface, setChosenSurface] = useState<Surface | null>(null);
  const surface = chosenSurface ?? firstSurface;
  const [modelId, setModelId] = useState("");
  const [directionId, setDirectionId] = useState("editorial");
  const [activeState, setActiveState] = useState<DeploymentState | null>(null);
  const [candidate, setCandidate] = useState<Candidate | null>(null);
  const [pendingProposal, setPendingProposal] = useState<StudioProposal | null>(
    null,
  );
  const [serverSnapshot, setServerSnapshot] = useState<unknown>(null);
  const [reloadPayload, setReloadPayload] = useState<Record<
    string,
    unknown
  > | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  /** Set once the server refused a page over locked areas of the live one; then a person may let them give way. */
  const [replaceLocked, setReplaceLocked] = useState<boolean | null>(null);

  // Design proposals exist only where a merchant can hand them on; a shop page never opens the dock.
  const acceptsProposals = mode === "merchant" && Boolean(onStudioProposal);
  const measuring =
    candidate?.state === "queued" || candidate?.state === "running";
  const candidateRun = candidate?.runId;

  const eisBasePath =
    mode === "storefront"
      ? "/store-api/commerce/eis"
      : "/api/merchant/commerce/eis";
  const storageKey = `veyndo.glass.ref.${tenant || "default"}.${surface}`;

  const saveServerRef = useCallback(
    (receipt: {
      idempotencyKey?: string;
      operation?: string;
      verb?: string;
      result?: Record<string, unknown>;
    }) => {
      try {
        const existingRaw = sessionStorage.getItem(storageKey);
        const prev = existingRaw
          ? (JSON.parse(existingRaw) as Record<string, string>)
          : {};
        const quoteObj = receipt.result?.quote as { id?: string } | undefined;
        const agrObj = receipt.result?.agreement as { id?: string } | undefined;
        const nextRef = {
          idempotencyKey: receipt.idempotencyKey ?? prev.idempotencyKey ?? "",
          operation: receipt.operation ?? prev.operation ?? "",
          quoteId: quoteObj?.id ?? prev.quoteId ?? "",
          agreementId: agrObj?.id ?? prev.agreementId ?? "",
        };
        if (nextRef.idempotencyKey || nextRef.quoteId || nextRef.agreementId) {
          sessionStorage.setItem(storageKey, JSON.stringify(nextRef));
        }
      } catch {
        // Ignore storage restriction inside privacy modes
      }
    },
    [storageKey],
  );

  const loadActive = useCallback(async () => {
    const read = ++activeReadRef.current;
    const overtaken = () => read !== activeReadRef.current;
    setError("");
    try {
      const path = withQuery(
        mode === "storefront"
          ? "/store-api/commerce/glass/active"
          : "/api/merchant/commerce/glass/active",
        { surface },
      );
      const res = (await request(path, undefined, "GET")) as DeploymentState;
      if (overtaken()) return;
      activeDigestRef.current =
        res?.deployment?.activeDigest ?? res?.activeDigest ?? null;
      setActiveState(res);
      if (res?.active) {
        try {
          const refRaw = sessionStorage.getItem(storageKey);
          if (refRaw) {
            const ref = JSON.parse(refRaw) as {
              idempotencyKey?: string;
              operation?: string;
              quoteId?: string;
              agreementId?: string;
            };
            if (ref.agreementId || ref.quoteId || ref.idempotencyKey) {
              const bridge = createHeadlessEisBridge(request, eisBasePath);
              const space = await bridge.inspectActionSpace({
                agreementId: ref.agreementId || undefined,
                role: mode === "storefront" ? "buyer" : "merchant",
              });
              let ledgerResult: unknown = null;
              if (ref.agreementId) {
                const ledgerPath =
                  mode === "storefront"
                    ? "/store-api/commerce/eis/execute"
                    : "/api/merchant/commerce/eis/query";
                const led = (await request(
                  ledgerPath,
                  {
                    verb: "read_ledger_statement",
                    args: { agreementId: ref.agreementId },
                  },
                  "POST",
                )) as { result?: unknown };
                ledgerResult = led?.result ?? null;
              }
              if (overtaken()) return;
              const verifiedSnapshot = {
                reloadedFromServer: true,
                lastIdempotencyKey: ref.idempotencyKey || null,
                lastOperation: ref.operation || null,
                lastQuoteId: ref.quoteId || null,
                persistedAgreementId: ref.agreementId || null,
                persistedLedger: ledgerResult,
                actions: Array.isArray(space?.actions) ? space.actions : [],
              };
              setServerSnapshot(verifiedSnapshot);
              setReloadPayload({
                type: "veyndo.headless.actionSpace",
                ...verifiedSnapshot,
              });
              iframeRef.current?.contentWindow?.postMessage(
                { type: "veyndo.headless.actionSpace", ...verifiedSnapshot },
                "*",
              );
            }
          }
        } catch {
          // Optional server re-sync if agreement/session is not seeded yet
        }
      }
    } catch (err) {
      if (!overtaken())
        setError(err instanceof Error ? err.message : String(err));
    }
  }, [request, mode, surface, storageKey, eisBasePath]);

  useEffect(() => {
    // shell-effect: load active signed Glass deployment in trusted shell
    void loadActive();
  }, [loadActive]);

  useEffect(() => {
    const handler = async (ev: MessageEvent) => {
      if (!iframeRef.current || ev.source !== iframeRef.current.contentWindow) {
        return;
      }
      const msg = ev.data as {
        type?: string;
        requestId?: string;
        verb?: string;
        args?: Record<string, unknown>;
        region?: string;
        page?: string;
        block?: string;
        instruction?: string;
      };
      if (!msg || typeof msg !== "object") return;
      if (msg.type === "veyndo.studio.propose") {
        const rawInstruction =
          typeof msg.instruction === "string" ? msg.instruction.trim() : "";
        const rawRegion =
          typeof msg.region === "string" ? msg.region.trim() : "";
        // The person selects the region; the shell never guesses one.
        if (!acceptsProposals || !rawInstruction || !rawRegion) return;
        setPendingProposal({
          region: rawRegion.slice(0, MAX_PROPOSAL_REGION),
          page: proposalTarget(msg.page),
          block: proposalTarget(msg.block),
          surface,
          instruction: rawInstruction.slice(0, MAX_PROPOSAL_INSTRUCTION),
          receivedAt: new Date().toISOString(),
          activeDigest: activeDigestRef.current,
        });
        return;
      }
      if (!msg.requestId) return;
      if (msg.type === "veyndo.headless.exec" && msg.verb) {
        try {
          const bridge = createHeadlessEisBridge(request, eisBasePath);
          const receipt = await bridge.executeVerb(msg.verb, msg.args ?? {});
          saveServerRef(receipt);
          setServerSnapshot(receipt);
          iframeRef.current.contentWindow?.postMessage(
            {
              type: "veyndo.headless.result",
              requestId: msg.requestId,
              receipt,
            },
            "*",
          );
        } catch (err) {
          iframeRef.current.contentWindow?.postMessage(
            {
              type: "veyndo.headless.result",
              requestId: msg.requestId,
              error: err instanceof Error ? err.message : String(err),
            },
            "*",
          );
        }
      }
    };
    window.addEventListener("message", handler);
    return () => window.removeEventListener("message", handler);
  }, [request, eisBasePath, saveServerRef, acceptsProposals, surface]);

  const refreshCandidate = useCallback(async () => {
    if (!candidateRun) return;
    try {
      const res = (await request(
        `/api/merchant/commerce/glass/runs/${encodeURIComponent(candidateRun)}`,
        undefined,
        "GET",
      )) as RunResponse;
      // After a change of the surface there is no candidate any more; a late answer brings none back.
      setCandidate((current) =>
        current?.runId === candidateRun
          ? (candidateOf(res) ?? current)
          : current,
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }, [candidateRun, request]);

  useEffect(() => {
    // shell-effect: follow the quality check of the built experience until it ends
    if (!measuring) return;
    const timer = setInterval(() => void refreshCandidate(), QUALITY_POLL_MS);
    return () => clearInterval(timer);
  }, [measuring, refreshCandidate]);

  // What was built, measured or proposed belongs to the surface it was made for.
  const chooseSurface = (next: Surface) => {
    setChosenSurface(next);
    setActiveState(null);
    setCandidate(null);
    setPendingProposal(null);
    setReplaceLocked(null);
  };

  const buildExperience = async () => {
    setBusy(true);
    setError("");
    setReplaceLocked(null);
    try {
      const res = (await request(
        "/api/merchant/commerce/glass/runs",
        {
          role: "builder",
          modelLockId: modelId.trim(),
          directionId: directionId.trim() || "editorial",
          surface,
        },
        "POST",
      )) as RunResponse;
      setCandidate(candidateOf(res));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  /** Puts another page on this surface. Locked areas of the live one give way only by the word of a person. */
  const turn = async (
    path: Parameters<HeadlessRequest>[0],
    page: Record<string, unknown> = {},
  ) => {
    setBusy(true);
    setError("");
    try {
      await request(
        path,
        {
          role: "operator",
          surface,
          ...page,
          ...(replaceLocked ? { allowLockedOverride: true } : {}),
        },
        "POST",
      );
      setReplaceLocked(null);
      await loadActive();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      if (refusedOverLock(err)) setReplaceLocked(false);
    } finally {
      setBusy(false);
    }
  };
  const promoteCas = async () => {
    if (!candidate) return;
    await turn("/api/merchant/commerce/glass/promote", {
      expectedActiveDigest:
        activeState?.deployment?.activeDigest ??
        activeState?.activeDigest ??
        null,
      candidateDigest: candidate.digest,
    });
  };
  const rollbackUi = () => turn("/api/merchant/commerce/glass/rollback");

  /** What a waiting or running check means for the merchant; a missing or stopped verifier comes first. */
  const checkText = () => {
    const verifier = candidate?.verifier;
    if (verifier && !verifier.configured)
      return t("verifierMissingText").replace("{setting}", VERIFIER_SETTING);
    if (verifier?.unansweredSince)
      return t("verifierSilentText").replace(
        "{since}",
        new Date(verifier.unansweredSince).toLocaleString(locale),
      );
    return t(
      candidate?.state === "running"
        ? "qualityRunningText"
        : "qualityWaitingText",
    );
  };
  const verifierFault =
    candidate?.verifier?.configured === false ||
    Boolean(candidate?.verifier?.unansweredSince);

  const activeFrameUrl = activeState?.frameUrl ?? null;
  const activeDigest =
    activeState?.deployment?.activeDigest ?? activeState?.activeDigest ?? "";
  const directions = [
    { id: "editorial", label: t("directionEditorialLabel") },
    { id: "utilitarian", label: t("directionUtilitarianLabel") },
    { id: "expressive", label: t("directionExpressiveLabel") },
  ];

  return (
    <Card data-testid="trusted-host-shell">
      <Stack gap="3">
        <div className="vy-glass-header">
          <div className="vy-glass-title-group">
            <h2>{t("trustedShellTitle")}</h2>
            <p>{t("trustedShellSubtitle")}</p>
          </div>
          <div className="vy-glass-badges">
            <Badge tone="neutral">
              {t("tenantBoundaryBadge")}: {tenant}
            </Badge>
            <Badge tone="neutral">{t("studioProposalProtectedBadge")}</Badge>
          </div>
        </div>

        {error && <Notice tone="danger">{error}</Notice>}

        {pendingProposal && (
          <section
            className="vy-glass-proposal"
            aria-label={t("studioProposalHeading")}
            data-testid="studio-proposal-banner"
          >
            <div className="vy-glass-header">
              <strong>{t("studioProposalHeading")}</strong>
              <Badge tone="neutral">
                {t("studioProposalRegionLabel")}: {pendingProposal.region}
              </Badge>
            </div>
            <p>{pendingProposal.instruction}</p>
            <div className="vy-glass-action-desc">
              {t("studioProposalAwaitingHost")}
            </div>
            <div className="vy-glass-badges">
              {onStudioProposal && (
                <Button
                  type="button"
                  tone="primary"
                  data-testid="studio-proposal-send-btn"
                  onClick={() => {
                    onStudioProposal(pendingProposal);
                    setPendingProposal(null);
                  }}
                >
                  {t("studioProposalSendButton")}
                </Button>
              )}
              <Button
                type="button"
                tone="secondary"
                data-testid="studio-proposal-dismiss-btn"
                onClick={() => setPendingProposal(null)}
              >
                {t("studioProposalDismissButton")}
              </Button>
            </div>
          </section>
        )}

        {mode === "merchant" && (
          <Stack gap="2">
            <div className="vy-glass-toolbar">
              <Field label={t("modelIdLabel")}>
                <TextInput
                  value={modelId}
                  onChange={(e) => setModelId(e.target.value)}
                />
              </Field>
              <Field label={t("surfaceSelectLabel")}>
                <Select
                  value={surface}
                  disabled={busy}
                  onChange={(e) => chooseSurface(e.target.value as Surface)}
                >
                  {(Object.keys(SURFACE_WORDS) as Surface[]).map((id) => (
                    <option key={id} value={id}>
                      {t(SURFACE_WORDS[id])}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={t("directionSelectLabel")}>
                <TextInput
                  value={directionId}
                  onChange={(e) => setDirectionId(e.target.value)}
                />
              </Field>
              <Button
                type="button"
                tone="primary"
                disabled={busy || !modelId.trim()}
                onClick={() => void buildExperience()}
              >
                {t("buildExperienceButton")}
              </Button>
            </div>

            <div className="vy-glass-directions">
              {directions.map((dir) => (
                <Button
                  key={dir.id}
                  type="button"
                  tone={directionId === dir.id ? "primary" : "secondary"}
                  onClick={() => setDirectionId(dir.id)}
                >
                  {dir.label}
                </Button>
              ))}
              <Button
                type="button"
                tone="secondary"
                disabled={busy || !candidate?.promotion?.allowed}
                data-testid="trusted-promote-btn"
                onClick={() => void promoteCas()}
              >
                {t("promoteButton")}
              </Button>
              <Button
                type="button"
                tone="secondary"
                disabled={busy || !activeState?.rollback?.allowed}
                data-testid="trusted-rollback-btn"
                onClick={() => void rollbackUi()}
              >
                {t("rollbackButton")}
              </Button>
            </div>

            {replaceLocked !== null && (
              <Checkbox
                label={t("replaceLockedLabel")}
                checked={replaceLocked}
                disabled={busy}
                onChange={(e) => setReplaceLocked(e.target.checked)}
              />
            )}

            {candidate && (
              <Notice
                tone={
                  candidate.promotion?.allowed
                    ? "positive"
                    : measuring && !verifierFault
                      ? "neutral"
                      : "danger"
                }
              >
                <div data-testid="glass-quality-status">
                  {candidate.promotion?.allowed
                    ? t("qualityPassedText")
                    : measuring
                      ? checkText()
                      : t("qualityFailedText")}
                </div>
                {!candidate.promotion?.allowed && candidate.error && (
                  <pre className="vy-glass-action-desc">{candidate.error}</pre>
                )}
              </Notice>
            )}
            {activeState?.rollback && !activeState.rollback.allowed && (
              <div className="vy-glass-action-desc">
                {t("rollbackBlockedText")}
              </div>
            )}
          </Stack>
        )}

        {(activeDigest || candidate) && (
          <div className="vy-glass-digests">
            {activeDigest && (
              <span>
                {t("activeBundleLabel")}: <code>{activeDigest}</code>
              </span>
            )}
            {candidate && (
              <span>
                {t("candidateBundleLabel")}: <code>{candidate.digest}</code>
              </span>
            )}
          </div>
        )}

        {activeFrameUrl && (
          <section aria-label={t("isolatedPreviewHeading")}>
            <h3 className="vy-glass-section-heading">
              {t("isolatedPreviewHeading")}
            </h3>
            <iframe
              ref={iframeRef}
              title={t("iframeTitle")}
              sandbox="allow-scripts allow-forms"
              src={activeFrameUrl}
              data-testid="isolated-glass-iframe"
              onLoad={() => {
                if (acceptsProposals) {
                  iframeRef.current?.contentWindow?.postMessage(
                    { type: "veyndo.studio.host", mode: "merchant" },
                    "*",
                  );
                }
                if (reloadPayload && iframeRef.current?.contentWindow) {
                  iframeRef.current.contentWindow.postMessage(
                    reloadPayload,
                    "*",
                  );
                }
              }}
              className="vy-glass-frame"
            />
            {serverSnapshot !== null && (
              <details className="vy-glass-disclosure" open>
                <summary>{t("rawReceiptLabel")}</summary>
                <pre data-testid="trusted-reloaded-receipt">
                  {JSON.stringify(serverSnapshot, null, 2)}
                </pre>
              </details>
            )}
          </section>
        )}
      </Stack>
    </Card>
  );
}
