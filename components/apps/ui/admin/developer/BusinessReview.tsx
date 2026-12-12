/** Review the actual target shop's compiled business before creating any products or public guides. */
import MissionBuilder from "./MissionBuilder";
import BusinessTrials from "./BusinessTrials";
import { useState } from "react";
import { Button, Field, TextArea } from "../../../../../frontend/src/kit/ui";
import {
  createApiClient,
  type JsonValue,
} from "../../../../../frontend/src/kit/api";
import { forApps } from "../../../../../frontend/src/shared/api/types";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useBuildingText } from "../../../../../frontend/src/shared/i18n/app-building-i18n";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Offer = {
  priceProbe: { quantity: number; scale: number; grossMinor: number };
  product: {
    id: string;
    catalog: { productNumber: string };
    commerce: {
      price: number;
      stock: number;
      minPurchase: number;
      purchaseSteps: number;
      taxRate: number;
      deliveryDays: number;
    };
  };
  guide: {
    fields: { title: Record<string, string>; body: Record<string, string> };
  };
};
type Report = {
  reviewDigest: string;
  target: {
    scope: string;
    compatible: boolean;
    currency: string;
    locale: string;
  };
  manifest: {
    id: string;
    permissions: string[];
    intelligence: { tools: string[] };
    entities: {
      name: string;
      label: Record<string, string>;
      workflow?: {
        initial: string;
        transitions: { from: string; to: string }[];
        immutableFields: string[];
      };
    }[];
  };
  business: {
    offers: Offer[];
    currency: string;
    locale: string;
    shopWideReviews: string[];
    gaps: string[];
    lifecycleChecks: number;
    privateAgentReads: string[];
  };
};
export default function BusinessReview({
  source,
  parentRequest,
  environment,
  request,
  provider,
  model,
}: {
  provider?: string;
  model?: string;
  parentRequest?: RequestFn;
  source: JsonValue;
  environment: string;
  request: RequestFn;
}) {
  const t = useBuildingText(),
    { locale } = useLocale();
  const [draft, setDraft] = useState(() => JSON.stringify(source, null, 2));
  const [report, setReport] = useState<Report>();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [done, setDone] = useState(false);
  const api = createApiClient(forApps(request));
  const b = report?.business;
  const approved =
    !!report &&
    report.target.scope === environment &&
    report.target.compatible &&
    !report.business.gaps.length;
  async function check() {
    setReport(undefined);
    setError("");
    setBusy(true);
    try {
      const r = (await api.call("merchant.operations.package", {
        source: JSON.parse(draft),
      })) as Report;
      if (
        !r?.reviewDigest ||
        r.target?.scope !== environment ||
        !r.business?.offers?.length
      )
        throw Error();
      setReport(r);
    } catch {
      setError(t("businessInvalid"));
    } finally {
      setBusy(false);
    }
  }
  async function launch() {
    if (!report || !approved || busy || done) return;
    setBusy(true);
    setError("");
    try {
      const response = (await api.call("merchant.operations.launch", {
        source: JSON.parse(draft),
        approve: true,
        digest: report.reviewDigest,
        permissions: report.manifest.permissions,
      })) as { scope: string; published: boolean; digest: string };
      if (
        response.scope !== environment ||
        response.published !== false ||
        response.digest !== report.reviewDigest
      )
        throw Error();
      setDone(true);
    } catch {
      setReport(undefined);
      setError(t("businessError"));
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="app-model-card" aria-live="polite">
      <h3>{t("businessMode")}</h3>
      <p>
        {t("businessHint")} <code>{environment}</code>
      </p>
      <details>
        <summary>{t("businessSource")}</summary>
        <Field label={t("businessSource")}>
          <TextArea
            disabled={busy || done}
            rows={14}
            value={draft}
            onChange={(event) => {
              setDraft(event.target.value);
              setReport(undefined);
              setError("");
            }}
          />
        </Field>
      </details>
      {!done && (
        <Button type="button" disabled={busy} onClick={check}>
          {t("businessCheck")}
        </Button>
      )}
      {error && <p role="alert">{error}</p>}
      {report && b && (
        <>
          <h4>{t("businessOffers")}</h4>
          {b.offers.map(({ product, guide, priceProbe }) => (
            <article key={product.id}>
              <strong>
                {guide.fields.title[b.locale]} ·{" "}
                {new Intl.NumberFormat(locale, {
                  style: "currency",
                  currency: b.currency,
                }).format(product.commerce.price)}
              </strong>
              <p>
                {t("businessBasket")} · {priceProbe.quantity} ×{" "}
                {product.catalog.productNumber} ={" "}
                {new Intl.NumberFormat(locale, {
                  style: "currency",
                  currency: b.currency,
                }).format(priceProbe.grossMinor / 10 ** priceProbe.scale)}
              </p>
              <p>{guide.fields.body[b.locale]}</p>
              <small>
                {product.catalog.productNumber} · {t("businessStock")}{" "}
                {product.commerce.stock} · {t("businessMinimum")}{" "}
                {product.commerce.minPurchase} /{" "}
                {product.commerce.purchaseSteps} · {t("businessTax")}{" "}
                {product.commerce.taxRate}%
              </small>
            </article>
          ))}
          <h4>{t("businessProcesses")}</h4>
          {report.manifest.entities.map(
            ({ name, label, workflow }) =>
              workflow && (
                <article key={name}>
                  <strong>
                    {label[b.locale] || name} · {workflow.initial}
                  </strong>
                  <ul>
                    {workflow.transitions.map(({ from, to }) => (
                      <li key={from + ":" + to}>
                        {from} → {to}
                      </li>
                    ))}
                  </ul>
                  {!!workflow.immutableFields.length && (
                    <small>
                      {t("businessImmutable")}{" "}
                      {workflow.immutableFields.join(", ")}
                    </small>
                  )}
                </article>
              ),
          )}
          <p>
            {t("businessChecks")} {b.lifecycleChecks}
          </p>
          <p>
            {t("businessPermissions")}{" "}
            <code>{report.manifest.permissions.join(", ")}</code>
          </p>
          <p>
            {t("businessAgents")}{" "}
            <code>{report.manifest.intelligence.tools.join(", ") || "∅"}</code>
          </p>
          {b.privateAgentReads.length > 0 && (
            <p>
              <strong>{t("businessPrivate")}</strong>{" "}
              {b.privateAgentReads.join(", ")}
            </p>
          )}
          {b.shopWideReviews.length > 0 && (
            <p>
              <strong>{t("businessWide")}</strong>{" "}
              {b.shopWideReviews.join(", ")}
            </p>
          )}
          {!report.target.compatible && (
            <p role="alert">
              {t("businessTarget")} {report.target.locale} ·{" "}
              {report.target.currency}
            </p>
          )}
          {b.gaps.length > 0 && (
            <>
              <strong>{t("businessGaps")}</strong>
              <ul>
                {b.gaps.map((gap, i) => (
                  <li key={i}>{gap}</li>
                ))}
              </ul>
            </>
          )}
          <details>
            <summary>{t("businessReview")}</summary>
            <pre>{JSON.stringify(report, null, 2)}</pre>
          </details>
          {done ? (
            <>
              <strong>{t("businessDone")}</strong>
              <MissionBuilder
                businessDraft={draft}
                parentRequest={parentRequest}
                scope={environment}
                request={request}
                provider={provider}
                model={model}
                offers={b.offers.map(({ product, guide, priceProbe }) => ({
                  id: product.id,
                  title: guide.fields.title[b.locale] ?? product.id,
                  currency: b.currency,
                  ...priceProbe,
                }))}
              />
              <BusinessTrials
                draft={draft}
                scope={environment}
                request={request}
              />
            </>
          ) : (
            <Button
              type="button"
              tone="primary"
              disabled={!approved || busy}
              onClick={launch}
            >
              {t("businessApprove")}
            </Button>
          )}
        </>
      )}
    </section>
  );
}
