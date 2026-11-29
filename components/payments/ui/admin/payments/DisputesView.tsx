/** Disputes: open cases by deadline with the funds they hold, and the evidence editor (prefilled from the order, saved as a draft under its revision, submitted or accepted through a confirmed provider job). */
import { useCallback, useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Dialog,
  EmptyState,
  Field,
  Notice,
  Spinner,
  Stack,
  TextArea,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMerchantPaymentText, wordOr } from "./merchant-payments-i18n";
import { formatMinor } from "./merchant-money";

type Dispute = {
  id: string;
  orderId: string;
  orderNumber?: string | null;
  status: string;
  reason: string;
  amountMinor: number;
  currency: string;
  currencyScale: number;
  heldMinor: number;
  evidenceDueBy?: string | null;
  evidenceRevision: number;
  evidenceSubmittedAt?: string | null;
  canRespond: boolean;
};
type Shipping = {
  carrier?: string;
  trackingNumber?: string;
  shippedAt?: string;
  documentation?: string;
};
type Evidence = {
  productDescription?: string;
  customerCommunication?: string;
  refundPolicy?: string;
  cancellationPolicy?: string;
  serviceDate?: string;
  shipping?: Shipping;
  uncategorizedText?: string;
  documents?: {
    kind: string;
    name: string;
    contentType: string;
    text: string;
  }[];
};
type Detail = Dispute & { evidence: Evidence; suggestedEvidence: Evidence };
type Totals = {
  currency: string;
  heldMinor: number;
  chargebackMinor: number;
  open: number;
};

const tone = (status: string) =>
  status === "won"
    ? "positive"
    : status === "lost"
      ? "danger"
      : status.includes("needs_response")
        ? "warning"
        : "neutral";

/** Empty strings are not sent; the server keeps absent fields absent. */
function compact(e: Evidence): Evidence {
  const text = (v?: string) => (v && v.trim() ? v : undefined);
  const shipping = e.shipping && {
    carrier: text(e.shipping.carrier),
    trackingNumber: text(e.shipping.trackingNumber),
    shippedAt: text(e.shipping.shippedAt),
    documentation: text(e.shipping.documentation),
  };
  const hasShipping = shipping && Object.values(shipping).some(Boolean);
  return JSON.parse(
    JSON.stringify({
      productDescription: text(e.productDescription),
      customerCommunication: text(e.customerCommunication),
      refundPolicy: text(e.refundPolicy),
      cancellationPolicy: text(e.cancellationPolicy),
      serviceDate: text(e.serviceDate),
      shipping: hasShipping ? shipping : undefined,
      uncategorizedText: text(e.uncategorizedText),
      documents: e.documents?.length ? e.documents : undefined,
    }),
  );
}

export default function DisputesView({
  request,
  onOrder,
}: {
  request: RequestFn;
  onOrder: (id: string) => void;
}) {
  const t = useMerchantPaymentText();
  const { locale } = useLocale();
  const [list, setList] = useState<{ disputes: Dispute[]; totals: Totals[] }>();
  const [open, setOpen] = useState<Detail>();
  const [draft, setDraft] = useState<Evidence>({});
  const [revision, setRevision] = useState(0);
  const [confirm, setConfirm] = useState<"submit" | "accept">();
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const money = (
    minor: number,
    d: { currency: string; currencyScale: number },
  ) => formatMinor(locale, minor, d.currency, d.currencyScale);

  const load = useCallback(async () => {
    setError("");
    try {
      setList(await request("/api/payments/disputes"));
    } catch (e) {
      setError((e as Error).message);
    }
  }, [request]);

  useEffect(() => {
    void load();
  }, [load]);

  const show = async (id: string) => {
    setError("");
    setMessage("");
    try {
      const d: Detail = await request(
        `/api/payments/disputes/${encodeURIComponent(id)}`,
      );
      setOpen(d);
      setRevision(d.evidenceRevision);
      setDraft(
        Object.keys(d.evidence ?? {}).length ? d.evidence : d.suggestedEvidence,
      );
    } catch (e) {
      setError((e as Error).message);
    }
  };

  /** Saves the draft and answers with the new evidence revision. */
  const store = async (id: string) => {
    const v: { evidenceRevision: number } = await request(
      `/api/payments/disputes/${encodeURIComponent(id)}/evidence`,
      { revision, evidence: compact(draft) },
      "PUT",
    );
    setRevision(v.evidenceRevision);
    return v.evidenceRevision;
  };

  const save = async () => {
    if (!open) return;
    setBusy(true);
    setError("");
    try {
      await store(open.id);
      setMessage(t("saved"));
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const run = async (operation: "submit" | "accept") => {
    if (!open) return;
    setBusy(true);
    setError("");
    setConfirm(undefined);
    try {
      const current = operation === "submit" ? await store(open.id) : undefined;
      await request(
        `/api/payments/disputes/${encodeURIComponent(open.id)}/${operation}`,
        { approve: true, requestKey: crypto.randomUUID(), revision: current },
        "POST",
      );
      setMessage(t("queued"));
      await load();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  if (!list)
    return error ? (
      <Notice tone="danger">{error}</Notice>
    ) : (
      <Spinner label={t("loading")} />
    );

  if (open) {
    const field = (
      key: keyof Evidence,
      label: Parameters<typeof t>[0],
      rows = 4,
    ) => (
      <Field label={t(label)}>
        <TextArea
          rows={rows}
          value={(draft[key] as string | undefined) ?? ""}
          disabled={!open.canRespond}
          onChange={(e) => setDraft({ ...draft, [key]: e.target.value })}
        />
      </Field>
    );
    const shipping = draft.shipping ?? {};
    const ship = (
      key: keyof Shipping,
      label: Parameters<typeof t>[0],
      type = "text",
    ) => (
      <Field label={t(label)}>
        <TextInput
          type={type}
          value={shipping[key] ?? ""}
          disabled={!open.canRespond}
          onChange={(e) =>
            setDraft({
              ...draft,
              shipping: { ...shipping, [key]: e.target.value },
            })
          }
        />
      </Field>
    );
    return (
      <Stack gap="4">
        <Stack direction="row" gap="2" wrap>
          <Button tone="ghost" onClick={() => setOpen(undefined)}>
            {t("back")}
          </Button>
          <Button tone="ghost" onClick={() => onOrder(open.orderId)}>
            {`${t("order")} ${open.orderNumber ?? open.orderId}`}
          </Button>
        </Stack>
        {error && <Notice tone="danger">{error}</Notice>}
        {message && <Notice tone="positive">{message}</Notice>}
        <Card title={`${t("dispute")} · ${wordOr(t, open.reason)}`}>
          <dl className="merchant-payments-facts">
            <dt>{t("status")}</dt>
            <dd>
              <Badge tone={tone(open.status)}>{wordOr(t, open.status)}</Badge>
            </dd>
            <dt>{t("amount")}</dt>
            <dd>{money(open.amountMinor, open)}</dd>
            <dt>{t("held")}</dt>
            <dd>{money(open.heldMinor, open)}</dd>
            <dt>{t("due")}</dt>
            <dd>
              {open.evidenceDueBy
                ? new Date(open.evidenceDueBy).toLocaleString(locale)
                : t("none")}
            </dd>
            {open.evidenceSubmittedAt && (
              <>
                <dt>{t("submitted")}</dt>
                <dd>
                  {new Date(open.evidenceSubmittedAt).toLocaleString(locale)}
                </dd>
              </>
            )}
          </dl>
        </Card>
        <Card
          title={t("evidence")}
          actions={
            open.canRespond && (
              <Button
                tone="ghost"
                onClick={() => setDraft(open.suggestedEvidence)}
              >
                {t("useSuggestion")}
              </Button>
            )
          }
        >
          <Stack gap="3">
            <Notice>{t("evidenceHint")}</Notice>
            {field("productDescription", "productDescription")}
            {field("customerCommunication", "customerCommunication", 6)}
            {field("refundPolicy", "refundPolicy", 6)}
            {field("cancellationPolicy", "cancellationPolicy")}
            <Field label={t("serviceDate")}>
              <TextInput
                type="date"
                value={draft.serviceDate ?? ""}
                disabled={!open.canRespond}
                onChange={(e) =>
                  setDraft({ ...draft, serviceDate: e.target.value })
                }
              />
            </Field>
            {ship("carrier", "carrier")}
            {ship("trackingNumber", "tracking")}
            {ship("shippedAt", "shippedAt", "date")}
            {field("uncategorizedText", "uncategorized")}
            {draft.documents?.length ? (
              <Field label={t("documents")}>
                <ul className="merchant-payments-documents">
                  {draft.documents.map((d) => (
                    <li key={d.name}>{d.name}</li>
                  ))}
                </ul>
              </Field>
            ) : null}
            {open.canRespond && (
              <Stack direction="row" gap="2" wrap>
                <Button
                  tone="secondary"
                  onClick={() => void save()}
                  disabled={busy}
                >
                  {t("save")}
                </Button>
                <Button
                  tone="primary"
                  onClick={() => setConfirm("submit")}
                  disabled={busy}
                >
                  {t("submit")}
                </Button>
                <Button
                  tone="danger"
                  onClick={() => setConfirm("accept")}
                  disabled={busy}
                >
                  {t("accept")}
                </Button>
              </Stack>
            )}
          </Stack>
        </Card>
        {confirm && (
          <Dialog
            title={confirm === "accept" ? t("accept") : t("submit")}
            onClose={() => setConfirm(undefined)}
            footer={
              <Stack direction="row" gap="2">
                <Button tone="ghost" onClick={() => setConfirm(undefined)}>
                  {t("dismiss")}
                </Button>
                <Button
                  tone={confirm === "accept" ? "danger" : "primary"}
                  onClick={() => void run(confirm)}
                >
                  {t("confirm")}
                </Button>
              </Stack>
            }
          >
            {confirm === "accept" ? t("acceptConfirm") : t("submitConfirm")}
          </Dialog>
        )}
      </Stack>
    );
  }

  return (
    <Stack gap="4">
      <Stack direction="row" gap="2">
        <Button tone="secondary" onClick={() => void load()}>
          {t("refresh")}
        </Button>
      </Stack>
      {error && <Notice tone="danger">{error}</Notice>}
      {list.totals.length > 0 && (
        <dl className="merchant-payments-facts">
          {list.totals.map((x) => (
            <div key={x.currency} className="merchant-payments-currency">
              <dt>{`${t("heldTotal")} (${x.open})`}</dt>
              <dd>
                {formatMinor(
                  locale,
                  x.heldMinor,
                  x.currency,
                  list.disputes.find((d) => d.currency === x.currency)
                    ?.currencyScale ?? 2,
                )}
              </dd>
              <dt>{t("chargebacks")}</dt>
              <dd>
                {formatMinor(
                  locale,
                  x.chargebackMinor,
                  x.currency,
                  list.disputes.find((d) => d.currency === x.currency)
                    ?.currencyScale ?? 2,
                )}
              </dd>
            </div>
          ))}
        </dl>
      )}
      {list.disputes.length === 0 ? (
        <EmptyState title={t("noDisputes")} />
      ) : (
        <div
          className="merchant-payments-table"
          role="region"
          aria-label={t("disputes")}
          tabIndex={0}
        >
          <table>
            <thead>
              <tr>
                <th scope="col">{t("order")}</th>
                <th scope="col">{t("reason")}</th>
                <th scope="col">{t("amount")}</th>
                <th scope="col">{t("status")}</th>
                <th scope="col">{t("due")}</th>
                <th scope="col">{t("open")}</th>
              </tr>
            </thead>
            <tbody>
              {list.disputes.map((d) => (
                <tr key={d.id}>
                  <td>{d.orderNumber ?? d.orderId}</td>
                  <td>{wordOr(t, d.reason)}</td>
                  <td>{money(d.amountMinor, d)}</td>
                  <td>
                    <Badge tone={tone(d.status)}>{wordOr(t, d.status)}</Badge>
                  </td>
                  <td>
                    {d.evidenceDueBy
                      ? new Date(d.evidenceDueBy).toLocaleDateString(locale)
                      : t("none")}
                  </td>
                  <td>
                    <Button tone="ghost" onClick={() => void show(d.id)}>
                      {t("open")}
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Stack>
  );
}
