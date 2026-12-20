/** Immutable Trusted Host Shell: keeps auth, tenant switching, mandate approvals, CAS artifact promotion/rollback, and scoped postMessage bridge outside untrusted generated Glass iframes. */
import { useCallback, useEffect, useRef, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Stack,
  TextInput,
} from "../../kit/ui";
import { createHeadlessEisBridge, type HeadlessRequest } from "../../kit/api";
import { useGlassText } from "../i18n/glass-i18n";

type DeploymentState = {
  active: boolean;
  activeDigest?: string | null;
  frameUrl?: string | null;
  html?: string | null;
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
    sourceFiles?: Record<string, string>;
  } | null;
};

export function TrustedHostShell({
  request,
  tenant,
  surface = "storefront",
  mode = "merchant",
}: {
  request: HeadlessRequest;
  tenant: string;
  surface?: "storefront" | "admin" | "embed";
  mode?: "merchant" | "storefront";
}) {
  const t = useGlassText();
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const [modelId, setModelId] = useState("");
  const [directionId, setDirectionId] = useState("editorial");
  const [activeState, setActiveState] = useState<DeploymentState | null>(null);
  const [candidateDigest, setCandidateDigest] = useState("");
  const [serverSnapshot, setServerSnapshot] = useState<unknown>(null);
  const [reloadPayload, setReloadPayload] = useState<Record<
    string,
    unknown
  > | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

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
    setError("");
    try {
      const path =
        mode === "storefront"
          ? `/store-api/commerce/glass/active?surface=${encodeURIComponent(surface)}`
          : `/api/merchant/commerce/glass/active?surface=${encodeURIComponent(surface)}`;
      const res = (await request(path, undefined, "GET")) as DeploymentState;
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
      };
      if (!msg || !msg.requestId) return;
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
  }, [request, eisBasePath, saveServerRef]);

  const buildExperience = async () => {
    setBusy(true);
    setError("");
    try {
      const res = (await request(
        "/api/merchant/commerce/glass/runs",
        {
          role: "builder",
          modelLockId: modelId.trim(),
          directionId: directionId.trim() || "editorial",
          surface,
          sandboxDriver: "e2b-compatible",
        },
        "POST",
      )) as { artifact?: { digest?: string } };
      if (res.artifact?.digest) {
        setCandidateDigest(res.artifact.digest);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const promoteCas = async () => {
    setBusy(true);
    setError("");
    try {
      const expected =
        activeState?.deployment?.activeDigest ??
        activeState?.activeDigest ??
        null;
      await request(
        "/api/merchant/commerce/glass/promote",
        {
          role: "operator",
          surface,
          expectedActiveDigest: expected,
          candidateDigest,
        },
        "POST",
      );
      await loadActive();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const rollbackUi = async () => {
    setBusy(true);
    setError("");
    try {
      await request(
        "/api/merchant/commerce/glass/rollback",
        { role: "operator", surface },
        "POST",
      );
      await loadActive();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const activeFrameUrl = activeState?.frameUrl ?? null;
  const activeHtml =
    activeState?.html ??
    activeState?.artifact?.sourceFiles?.["dist/index.html"] ??
    null;
  const activeDigest =
    activeState?.deployment?.activeDigest ?? activeState?.activeDigest ?? "";

  return (
    <Card data-testid="trusted-host-shell">
      <Stack gap="3">
        <div>
          <h2>{t("trustedShellTitle")}</h2>
          <p>{t("trustedShellSubtitle")}</p>
          <Badge tone="neutral">
            {t("tenantBoundaryBadge")}: {tenant}
          </Badge>
        </div>

        {error && <Notice tone="danger">{error}</Notice>}

        {mode === "merchant" && (
          <Stack gap="2">
            <Stack direction="row" gap="2">
              <Field label={t("modelIdLabel")}>
                <TextInput
                  value={modelId}
                  onChange={(e) => setModelId(e.target.value)}
                />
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
            </Stack>

            <Stack direction="row" gap="2">
              <Button
                type="button"
                tone="secondary"
                disabled={busy || !candidateDigest}
                data-testid="trusted-promote-btn"
                onClick={() => void promoteCas()}
              >
                {t("promoteButton")}
              </Button>
              <Button
                type="button"
                tone="secondary"
                disabled={busy || !activeDigest}
                data-testid="trusted-rollback-btn"
                onClick={() => void rollbackUi()}
              >
                {t("rollbackButton")}
              </Button>
            </Stack>
          </Stack>
        )}

        {activeDigest && (
          <div>
            <code>{activeDigest}</code>
          </div>
        )}

        {(activeFrameUrl || activeHtml) && (
          <section aria-label={t("isolatedPreviewHeading")}>
            <h3>{t("isolatedPreviewHeading")}</h3>
            <iframe
              ref={iframeRef}
              title={t("iframeTitle")}
              sandbox="allow-scripts allow-forms"
              src={activeFrameUrl ?? undefined}
              srcDoc={activeFrameUrl ? undefined : (activeHtml ?? undefined)}
              data-testid="isolated-glass-iframe"
              onLoad={() => {
                if (reloadPayload && iframeRef.current?.contentWindow) {
                  iframeRef.current.contentWindow.postMessage(
                    reloadPayload,
                    "*",
                  );
                }
              }}
              style={{
                width: "100%",
                minHeight: "360px",
                border: "1px solid currentColor",
              }}
            />
            {serverSnapshot !== null && (
              <pre data-testid="trusted-reloaded-receipt">
                {JSON.stringify(serverSnapshot, null, 2)}
              </pre>
            )}
          </section>
        )}
      </Stack>
    </Card>
  );
}
