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
  preflight?: {
    requireAll: boolean;
    paths: number;
    passed: number;
    failed: number;
    admissible: boolean;
    allPassed: boolean;
    counterexample?: {
      choices: Record<string, { choice: string }>;
      unmet: string[][];
      tasks: NonNullable<Report["tasks"]>;
    };
  };
  mission?: {
    objective: string;
    expiresAt: number;
    maxCalls: number;
    maxDecisions: number;
    agents: {
      id: string;
      maxCalls: number;
      maxDecisions: number;
      inference?: { provider: string; model: string };
    }[];
    tasks: unknown[];
    success: string[][];
  };
};
type Report = {
  scope: string;
  digest: string;
  passed: boolean;
  decisions?: number;
  tasks?: {
    task: string;
    agent: string;
    state: string;
    passed?: boolean;
    attempts?: {
      option: string;
      passed: boolean;
      evidence: { totalMinor?: string; currency?: string; scale?: number };
    }[];
  }[];
  checks?: {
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
  mission = false,
  businessDraft,
  onStarted,
}: {
  request: RequestFn;
  draft: string;
  scope: string;
  mission?: boolean;
  businessDraft?: string;
  onStarted?: (locked: boolean) => void;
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
      const body = mission
        ? {
            program: source,
            ...(businessDraft
              ? {
                  preflight: {
                    business: JSON.parse(businessDraft),
                    requireAll: true,
                  },
                }
              : {}),
          }
        : { source };
      if (!preview) {
        const p = (await api.call("merchant.operations.run", {
          ...body,
          requestId,
        })) as Preview;
        if (
          !p.digest ||
          p.scope !== scope ||
          p.queued !== false ||
          p.requestId !== requestId ||
          (mission
            ? !p.mission ||
              p.mission.objective !== source.objective ||
              p.mission.expiresAt !== source.expiresAt ||
              p.calls !== source.agents[0].maxCalls ||
              p.mission.maxCalls !== p.calls
            : p.calls !== source.offers.length * 3)
        )
          throw Error();
        if (businessDraft) {
          const check = p.preflight;
          if (
            !check ||
            check.requireAll !== true ||
            !Number.isInteger(check.paths) ||
            !Number.isInteger(check.passed) ||
            check.paths < 1 ||
            check.paths > 128 ||
            check.passed < 0 ||
            check.passed > check.paths ||
            check.failed !== check.paths - check.passed ||
            check.admissible !== (check.failed === 0) ||
            check.allPassed !== check.admissible ||
            (check.failed > 0 && !check.counterexample)
          )
            throw Error();
        }
        setPreview(p);
      } else {
        onStarted?.(true);
        const r = (await api.call("merchant.operations.run", {
          ...body,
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
      onStarted?.(false);
      setPreview(undefined);
    } finally {
      setBusy(false);
    }
  }
  async function stop() {
    if (!run || busy || !waiting || !run.revision) return;
    setBusy(true);
    try {
      const updated = (await api.call("merchant.run.cancel", {
        id: run.taskId,
        revision: run.revision,
        approve: true,
      })) as unknown as Status;
      if (updated.taskId !== run.taskId || updated.state !== "cancelled")
        throw Error();
      setRun(updated);
      setError(false);
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  }
  return (
    <section aria-live="polite">
      {!mission && (
        <>
          <h4>{t("trialTitle")}</h4>
          <p>{t("trialHelp")}</p>
        </>
      )}
      {preview?.mission && (
        <article>
          <strong>{preview.mission.objective}</strong>
          <p>
            {t("missionUntil")}{" "}
            {new Date(preview.mission.expiresAt * 1000).toLocaleString()}
          </p>
          <ul>
            {preview.mission.agents.map((agent) => (
              <li key={agent.id}>
                {agent.id} · {t("missionCalls")} {agent.maxCalls} ·{" "}
                {t("missionChoices")} {agent.maxDecisions}{" "}
                {agent.inference && (
                  <code>
                    {agent.inference.provider} / {agent.inference.model}
                  </code>
                )}
              </li>
            ))}
          </ul>
          <details>
            <summary>{t("missionReview")}</summary>
            <pre>{JSON.stringify(preview.mission, null, 2)}</pre>
          </details>
          {preview.mission.maxDecisions > 0 && <p>{t("missionCosts")}</p>}
        </article>
      )}
      {preview && (
        <p>
          {mission ? t("missionCalls") : t("trialSteps")} {preview.calls} ·{" "}
          <code>{preview.scope}</code>
        </p>
      )}
      {preview?.preflight && (
        <article>
          <strong>
            {t("missionPaths")} {preview.preflight.passed} /{" "}
            {preview.preflight.paths}
          </strong>
          <p>{t("missionSimulated")}</p>
          {preview.preflight.counterexample && (
            <>
              <p role="alert">{t("missionCounterexample")}</p>
              {preview.preflight.counterexample.tasks
                .filter((task) => task.state === "checked")
                .map((task) => (
                  <p key={task.task}>
                    {task.agent} · {task.task} ·{" "}
                    {task.attempts?.map((a) => a.option).join(", ")} ·{" "}
                    {task.passed ? t("trialPass") : t("trialFail")}
                  </p>
                ))}
              <details>
                <summary>{t("missionEvidence")}</summary>
                <pre>
                  {JSON.stringify(preview.preflight.counterexample, null, 2)}
                </pre>
              </details>
            </>
          )}
        </article>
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
      {mission && waiting && run?.revision && (
        <Button disabled={busy} type="button" onClick={stop}>
          {t("missionCancel")}
        </Button>
      )}
      {error && <p role="alert">{t("trialError")}</p>}
      {(!run || error) && (
        <Button
          disabled={
            busy ||
            preview?.storageReady === false ||
            preview?.preflight?.admissible === false
          }
          type="button"
          onClick={act}
        >
          {run
            ? t("trialRefresh")
            : preview
              ? mission
                ? t("missionApprove")
                : t("trialStart")
              : mission
                ? t("missionPreview")
                : t("trialPreview")}
        </Button>
      )}
      {complete && run.preview && (
        <>
          <strong>
            {run.preview.passed ? t("trialPass") : t("trialFail")}
          </strong>
          {mission &&
            run.preview.tasks?.map((row) => (
              <article key={row.task}>
                <strong>
                  {row.agent} · {row.task} ·{" "}
                  {row.state === "skipped"
                    ? t("missionSkip")
                    : row.passed
                      ? t("trialPass")
                      : t("trialFail")}
                </strong>
                {row.attempts?.map(({ option, evidence, passed }) => (
                  <p key={option}>
                    {option} ·{" "}
                    {evidence.totalMinor && (
                      <>
                        {evidence.totalMinor} {evidence.currency} ·{" "}
                        {t("trialAmounts")} ·{" "}
                      </>
                    )}
                    {passed ? t("trialPass") : t("trialFail")}
                  </p>
                ))}
              </article>
            ))}
          {!mission && <p>{t("trialAmounts")}</p>}
          {run.preview.checks?.map(({ expected, actual, passed }) => (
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
