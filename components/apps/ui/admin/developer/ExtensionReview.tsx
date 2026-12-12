/** Review example histories, exceptions, dependency order and consent before a private installation. */
import { useState } from "react";
import { Button, Field, TextArea } from "../../../../../frontend/src/kit/ui";
import {
  createApiClient,
  type JsonValue,
} from "../../../../../frontend/src/kit/api";
import { forApps } from "../../../../../frontend/src/shared/api/types";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useBuildingText } from "../../../../../frontend/src/shared/i18n/app-building-i18n";
type Module = {
  id: string;
  port: string;
  version: string;
  origin: { kind: string };
  manifest?: {
    entities: {
      name: string;
      label: Record<string, string>;
      fields: {
        name: string;
        kind: string;
        label: Record<string, string>;
        required: boolean;
      }[];
      workflow: { transitions: { from: string; to: string }[] };
    }[];
  };
  checks: { index: number; passed: boolean }[];
  effects: string[];
};
type Report = {
  format: number;
  goal: string;
  target: { scope: string; locale: string };
  reviewDigest: string;
  permissions: string[];
  ready: boolean;
  ticket?: string;
  independentReviewer: boolean;
  gaps: JsonValue[];
  modules: Module[];
  lock: {
    order: string[];
    bindings: {
      consumer: string;
      provider: string;
      port: string;
      version: string;
    }[];
  };
};
type Props = {
  environment: string;
  request: RequestFn;
  parentRequest: RequestFn;
  provider: string;
  model: string;
};

function PackagePreview({ item, locale }: { item: Module; locale: string }) {
  const t = useBuildingText();
  return (
    <article>
      <strong>
        {item.id} · {item.version}
      </strong>
      <p>
        <code>{item.port}</code> · {item.origin.kind} ·{" "}
        {item.effects.join(", ")}
      </p>
      {item.manifest?.entities.map((e) => (
        <fieldset key={e.name}>
          <legend>{e.label[locale] || e.name}</legend>
          {e.fields.map((f) => (
            <p key={f.name}>
              {f.label[locale] || f.name}
              {f.required ? " *" : ""} · <code>{f.kind}</code>
            </p>
          ))}
          {e.workflow.transitions.map((edge) => (
            <p key={edge.from + "." + edge.to}>
              {edge.from} → {edge.to}
            </p>
          ))}
        </fieldset>
      ))}
      <p>
        {t("businessChecks")}{" "}
        {item.checks.map((c) => (
          <code key={c.index}>
            {" "}
            {c.index + 1} {c.passed ? "✓" : "✗"}{" "}
          </code>
        ))}
      </p>
    </article>
  );
}

export default function ExtensionReview({
  environment,
  request,
  parentRequest,
  provider,
  model,
}: Props) {
  const t = useBuildingText();
  const [brief, setBrief] = useState(""),
    [source, setSource] = useState(""),
    [busy, setBusy] = useState(false),
    [done, setDone] = useState(false),
    [error, setError] = useState("");
  const [report, setReport] = useState<Report>();
  const api = createApiClient(forApps(request));
  function edit(value: string) {
    setSource(value);
    setReport(undefined);
    setError("");
    setDone(false);
  }
  const ready =
    !!report?.ready &&
    report.target.scope === environment &&
    !report.gaps.length &&
    !!report.lock.order.length;
  async function act(step: "draft" | "check" | "install") {
    if (
      busy ||
      (step === "install" && (!ready || !report?.independentReviewer || done))
    )
      return;
    setBusy(true);
    setError("");
    try {
      if (step === "draft") {
        const result = await parentRequest("/api/developer/generate", {
          mode: "extension",
          environment,
          prompt: brief,
          inference: { provider, model },
        });
        if (
          result?.environment !== environment ||
          result.extensionSource?.format !== 4 ||
          result.extensionSource.checks?.length !== 0
        )
          throw Error();
        edit(JSON.stringify(result.extensionSource, null, 2));
        return;
      }
      const input = JSON.parse(source);
      if (input?.format !== 4) throw Error();
      if (step === "check") {
        const result = (await api.call("merchant.operations.package", {
          source: input,
        })) as Report;
        if (
          result?.format !== 4 ||
          !result.reviewDigest ||
          result.target?.scope !== environment ||
          !Array.isArray(result.modules) ||
          !Array.isArray(result.lock?.order) ||
          !Array.isArray(result.gaps)
        )
          throw Error();
        setReport(result);
      } else if (report && input.ticket) {
        const receipt = (await api.call("merchant.operations.launch", {
          source: input,
          permissions: report.permissions,
          digest: report.reviewDigest,
          approve: true,
        })) as {
          scope: string;
          published: boolean;
          digest: string;
          installations: { app: string }[];
        };
        if (
          receipt?.scope !== environment ||
          receipt.published !== false ||
          receipt.digest !== report.reviewDigest ||
          JSON.stringify(receipt.installations.map((row) => row.app)) !==
            JSON.stringify(report.lock.order)
        )
          throw Error();
        setDone(true);
      }
    } catch {
      setError(t("extensionError"));
      setReport(undefined);
    } finally {
      setBusy(false);
    }
  }
  return (
    <details className="app-model-card">
      <summary>{t("extensionTitle")}</summary>
      <p>
        {t("extensionHelp")} <code>{environment}</code>
      </p>
      {!!model && (
        <>
          <Field label={t("extensionBrief")}>
            <TextArea
              disabled={busy}
              rows={3}
              value={brief}
              onChange={(e) => setBrief(e.target.value)}
            />
          </Field>
          <Button
            type="button"
            disabled={busy || !brief.trim() || !!source}
            onClick={() => act("draft")}
          >
            {t("extensionDraft")} · {model}
          </Button>
        </>
      )}
      <Field label={t("extensionSource")}>
        <TextArea
          rows={12}
          disabled={busy}
          value={source}
          onChange={(e) => edit(e.target.value)}
        />
      </Field>
      <Button
        type="button"
        disabled={busy || !source.trim() || done}
        onClick={() => act("check")}
      >
        {t("extensionCheck")}
      </Button>
      {error && <p role="alert">{error}</p>}
      {report && (
        <section aria-live="polite">
          <h4>{report.goal}</h4>
          <p>
            {t("extensionOrder")}{" "}
            <code>{report.lock.order.join(" → ") || "∅"}</code>
          </p>
          {report.lock.bindings.map((b) => (
            <p key={b.consumer + "." + b.port}>
              {b.consumer} → {b.provider} · {b.port} {b.version}
            </p>
          ))}
          {report.modules.map((item) => (
            <PackagePreview
              item={item}
              locale={report.target.locale}
              key={item.port}
            />
          ))}
          <p>
            {t("businessPermissions")}{" "}
            <code>{report.permissions.join(", ") || "∅"}</code>
          </p>
          {!!report.gaps.length && (
            <div role="alert">
              <strong>{t("businessGaps")}</strong>
              <pre>{JSON.stringify(report.gaps, null, 2)}</pre>
            </div>
          )}
          <details>
            <summary>{t("businessReview")}</summary>
            <pre>
              {JSON.stringify({ ...report, ticket: undefined }, null, 2)}
            </pre>
          </details>
          {done ? (
            <p role="status">{t("extensionDone")}</p>
          ) : (
            ready &&
            (report.ticket ? (
              <Field label={t("extensionHandoff")}>
                <TextArea
                  rows={6}
                  readOnly
                  onFocus={(e) => e.target.select()}
                  value={JSON.stringify(
                    { ...JSON.parse(source), ticket: report.ticket },
                    null,
                    2,
                  )}
                />
              </Field>
            ) : report.independentReviewer && JSON.parse(source).ticket ? (
              <Button
                type="button"
                disabled={busy}
                onClick={() => act("install")}
              >
                {t("extensionInstall")}
              </Button>
            ) : (
              <p>{t("extensionOther")}</p>
            ))
          )}
        </section>
      )}
    </details>
  );
}
