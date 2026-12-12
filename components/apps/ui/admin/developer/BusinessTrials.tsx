/** Review and follow a durable buyer test without exposing private carts or reissuing a write. */
import { useEffect, useMemo, useState } from "react";
import { Button } from "../../../../../frontend/src/kit/ui";
import { createApiClient } from "../../../../../frontend/src/kit/api";
import { forApps } from "../../../../../frontend/src/shared/api/types";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useBuildingText } from "../../../../../frontend/src/shared/i18n/app-building-i18n";

type Preview = {
  digest: string;
  requestId: string;
  calls: number;
  scope: string;
  queued: boolean;
  storageReady: boolean;
};
type Report = {
  scope: string;
  digest: string;
  passed: boolean;
  checks: {
    expected: { product: string; currency: string; grossMinor: string };
    actual: { grossMinor: string; currency: string };
    passed: boolean;
  }[];
};
type Status = {
  state: string;
  taskId: string;
  revision: number;
  commerce?: { total: number; completed: number; digest: string };
  preview?: Report;
};
export default function BusinessTrials({
  request,
  draft,
  scope,
}: {
  request: RequestFn;
  draft: string;
  scope: string;
}) {
  const t = useBuildingText();
  const api = useMemo(() => createApiClient(forApps(request)), [request]);
  const [requestId] = useState(() => crypto.randomUUID());
  const [preview, setPreview] = useState<Preview>();
  const [run, setRun] = useState<Status>();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(false);
  const [retry, setRetry] = useState(0);
  const waiting = run && ["queued", "running"].includes(run.state);
  const complete = run?.state === "ready";
  useEffect(() => {
    if (!run || !preview || !waiting || error) return;
    let current = true;
    const timer = setTimeout(
      async () => {
        try {
          const status = (await api.call("merchant.run.status", {
            id: run.taskId,
          })) as unknown as Status;
          if (
            status.taskId !== run.taskId ||
            status.commerce?.digest !== preview.digest ||
            (status.state === "ready" &&
              (status.preview?.digest !== preview.digest ||
                status.preview?.scope !== scope))
          )
            throw Error();
          if (current) setRun(status);
        } catch {
          if (current) setError(true);
        }
      },
      retry ? 400 : 1000,
    );
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [api, run, preview, waiting, error, retry, scope]);
  async function act() {
    if (busy) return;
    if (run) {
      setRetry(retry + 1);
      setError(false);
      return;
    }
    setBusy(true);
    setError(false);
    try {
      const source = JSON.parse(draft);
      if (!preview) {
        const p = (await api.call("merchant.operations.run", {
          source,
          requestId,
        })) as Preview;
        if (
          !p.digest ||
          p.scope !== scope ||
          p.queued !== false ||
          p.requestId !== requestId ||
          p.calls !== source.offers.length * 3
        )
          throw Error();
        setPreview(p);
      } else {
        const r = (await api.call("merchant.operations.run", {
          source,
          requestId,
          approve: true,
          digest: preview.digest,
        })) as Status;
        if (!r.taskId || (r.commerce && r.commerce.digest !== preview.digest))
          throw Error();
        setRun({ ...r, state: "queued" });
      }
    } catch {
      setError(true);
      setPreview(undefined);
    } finally {
      setBusy(false);
    }
  }
  return (
    <section aria-live="polite">
      <h4>{t("trialTitle")}</h4>
      <p>{t("trialHelp")}</p>
      {preview && (
        <p>
          {t("trialSteps")} {preview.calls} · <code>{preview.scope}</code>
        </p>
      )}
      {preview && !preview.storageReady && (
        <p role="alert">{t("trialStorage")}</p>
      )}
      {run && (
        <p>
          <code>{run.taskId}</code> · {run.state} ·{" "}
          {run.commerce?.completed ?? 0} / {preview?.calls}
        </p>
      )}
      {error && <p role="alert">{t("trialError")}</p>}
      {(!run || error) && (
        <Button
          disabled={busy || preview?.storageReady === false}
          type="button"
          onClick={act}
        >
          {run
            ? t("trialRefresh")
            : preview
              ? t("trialStart")
              : t("trialPreview")}
        </Button>
      )}
      {complete && run.preview && (
        <>
          <strong>
            {run.preview.passed ? t("trialPass") : t("trialFail")}
          </strong>
          <p>{t("trialAmounts")}</p>
          {run.preview.checks.map(({ expected, actual, passed }) => (
            <p key={expected.product}>
              {expected.product} · {expected.grossMinor} {expected.currency} →{" "}
              {actual.grossMinor} {actual.currency} ·{" "}
              {passed ? t("trialPass") : t("trialFail")}
            </p>
          ))}
        </>
      )}
      {run && !waiting && !complete && <p role="alert">{t("trialStopped")}</p>}
    </section>
  );
}
