/** Payment operations nobody knows the result of: what the shop asks the provider about, and the decision of a person when the provider did not say. */
import { useState } from "react";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import {
  Badge,
  Button,
  Dialog,
  EmptyState,
  Notice,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { usePaymentDetailsText } from "../../../../../frontend/src/shared/i18n/payment-details-i18n";
import { useMerchantPaymentText } from "./merchant-payments-i18n";
import { formatMinor } from "./merchant-money";

export type UnclearOperation = {
  id: string;
  paymentId: string;
  orderId: string;
  provider: string;
  operation: string;
  amountMinor: number;
  currency: string;
  currencyScale: number;
  since: string;
  checks: number;
  nextCheckAt?: string | null;
  reviewSince?: string | null;
  canDecide: boolean;
};
export type UnclearList = { operations: UnclearOperation[]; waiting: number };

/** The unclear operations of the shop; shared by the tab, its counter and the dashboard card. */
export const useUnclear = (request: RequestFn) =>
  useRead<UnclearList>(request, "/api/payments/unclear");

const operations = {
  create: "create",
  authorize: "authorize",
  capture: "capture",
  refund: "refund",
  void: "void",
  cancel: "cancel",
  terminal_collect: "terminalCollect",
} as const;

export default function UnclearView({
  request,
  canManage,
  onOrder,
}: {
  request: RequestFn;
  canManage: boolean;
  onOrder: (id: string) => void;
}) {
  const t = useMerchantPaymentText();
  const details = usePaymentDetailsText();
  const { locale } = useLocale();
  const [deciding, setDeciding] = useState<UnclearOperation>();
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const query = useUnclear(request);
  const load = () => query.refetch();
  const date = (value: string) => new Date(value).toLocaleString(locale);
  const money = (x: UnclearOperation) =>
    formatMinor(locale, x.amountMinor, x.currency, x.currencyScale);
  const label = (operation: string) =>
    operation in operations
      ? details(operations[operation as keyof typeof operations])
      : operation;

  const decide = async (id: string, decision: "ask" | "not_executed") => {
    setBusy(true);
    setError("");
    setMessage("");
    try {
      await request(`/api/payments/unclear/${encodeURIComponent(id)}`, {
        decision,
        approve: true,
      });
      setMessage(t(decision === "ask" ? "asked" : "recordedNotExecuted"));
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setDeciding(undefined);
      setBusy(false);
      await load();
    }
  };

  const list = query.data;
  if (query.status === "error" && !list)
    return (
      <Notice
        tone="danger"
        action={
          <Button tone="secondary" onClick={() => void load()}>
            {t("refresh")}
          </Button>
        }
      >
        {(query.error as Error | undefined)?.message}
      </Notice>
    );
  if (!list) return <Spinner label={t("loading")} />;
  return (
    <Stack gap="4">
      <Notice>{t("unclearHint")}</Notice>
      <Stack direction="row" gap="2">
        <Button tone="secondary" onClick={() => void load()}>
          {t("refresh")}
        </Button>
      </Stack>
      {error && <Notice tone="danger">{error}</Notice>}
      {message && <Notice tone="positive">{message}</Notice>}
      {list.operations.length === 0 ? (
        <EmptyState title={t("noUnclear")} />
      ) : (
        <div
          className="assistant-markdown-table"
          role="region"
          aria-label={t("unclear")}
          tabIndex={0}
        >
          <table>
            <thead>
              <tr>
                <th scope="col">{t("order")}</th>
                <th scope="col">{t("operation")}</th>
                <th scope="col">{t("amount")}</th>
                <th scope="col">{t("since")}</th>
                <th scope="col">{t("status")}</th>
                {canManage && <th scope="col">{t("decision")}</th>}
              </tr>
            </thead>
            <tbody>
              {list.operations.map((x) => (
                <tr key={x.id}>
                  <td>
                    <Button tone="ghost" onClick={() => onOrder(x.orderId)}>
                      {x.orderId}
                    </Button>
                  </td>
                  <td>{label(x.operation)}</td>
                  <td>{money(x)}</td>
                  <td>{date(x.since)}</td>
                  <td>
                    {x.reviewSince ? (
                      <Badge tone="warning">{t("needsDecision")}</Badge>
                    ) : (
                      <>
                        <Badge>{t("askingProvider")}</Badge>
                        {x.nextCheckAt && (
                          <small>
                            {t("nextCheck", { time: date(x.nextCheckAt) })}
                          </small>
                        )}
                      </>
                    )}
                  </td>
                  {canManage && (
                    <td>
                      <Stack direction="row" gap="2" wrap>
                        <Button
                          tone="secondary"
                          disabled={busy}
                          onClick={() => void decide(x.id, "ask")}
                        >
                          {t("askNow")}
                        </Button>
                        <Button
                          tone="danger"
                          disabled={busy || !x.canDecide}
                          onClick={() => setDeciding(x)}
                        >
                          {t("notExecuted")}
                        </Button>
                      </Stack>
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {deciding && (
        <Dialog
          title={t("notExecuted")}
          onClose={() => setDeciding(undefined)}
          footer={
            <Stack direction="row" gap="2">
              <Button tone="ghost" onClick={() => setDeciding(undefined)}>
                {t("dismiss")}
              </Button>
              <Button
                tone="danger"
                disabled={busy}
                onClick={() => void decide(deciding.id, "not_executed")}
              >
                {t("confirm")}
              </Button>
            </Stack>
          }
        >
          {t("notExecutedConfirm", {
            operation: label(deciding.operation),
            amount: money(deciding),
            provider: deciding.provider,
          })}
        </Dialog>
      )}
    </Stack>
  );
}
