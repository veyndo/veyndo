/** Customer self-service for subscriptions: status, next charge, the bank confirmation link of a renewal that needs it, pause, resume and cancel at period end. */
import { useEffect, useState } from "react";
import { shopApi } from "../../../../../frontend/src/shared/api/shop-api";
import { useCheckoutText } from "../../../../../frontend/src/shared/i18n/checkout-i18n";
import "../../../../../frontend/src/storefront/styles/saved-payments.css";

type Subscription = {
  id: string;
  productName?: string | null;
  productId: string;
  status: string;
  amountMinor: number;
  currency: string;
  currencyScale: number;
  currentPeriodEnd: string;
  cancelAtPeriodEnd: boolean;
  revision: number;
  cycles: { status: string; actionUrl?: string | null }[];
};

const statusKey = {
  active: "subscriptionStatusActive",
  trialing: "subscriptionStatusTrialing",
  paused: "subscriptionStatusPaused",
  past_due: "subscriptionStatusPastDue",
  action_required: "subscriptionStatusActionRequired",
  cancelled: "subscriptionStatusCancelled",
  unpaid: "subscriptionStatusUnpaid",
} as const;

export default function CustomerSubscriptions({
  customerId,
}: {
  customerId: string;
}) {
  const { x, locale } = useCheckoutText();
  const [items, setItems] = useState<Subscription[]>();
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [refresh, setRefresh] = useState(0);
  useEffect(() => {
    let current = true;
    setFailed(false);
    setItems(undefined);
    if (!customerId) return;
    shopApi<{ subscriptions: Subscription[] }>(
      "/store-api/account/subscriptions",
    )
      .then((v) => current && setItems(v.subscriptions))
      .catch(() => current && setFailed(true));
    return () => {
      current = false;
    };
  }, [customerId, refresh]);
  const command = async (
    s: Subscription,
    op: "pause" | "resume" | "cancel",
  ) => {
    setBusy(true);
    try {
      await shopApi(
        `/store-api/account/subscriptions/${encodeURIComponent(s.id)}/${op}`,
        { revision: s.revision },
      );
      setRefresh((v) => v + 1);
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  };
  const money = (s: Subscription) =>
    new Intl.NumberFormat(locale, {
      style: "currency",
      currency: s.currency,
      minimumFractionDigits: s.currencyScale,
      maximumFractionDigits: s.currencyScale,
    }).format(s.amountMinor / 10 ** s.currencyScale);
  if (!items?.length && !failed) {
    return items ? (
      <section className="saved-payment-account">
        <h3>{x("subscriptions")}</h3>
        <p>{x("noSubscriptions")}</p>
      </section>
    ) : null;
  }
  return (
    <section className="saved-payment-account">
      <h3>{x("subscriptions")}</h3>
      {failed && <p role="alert">{x("subscriptionError")}</p>}
      {items?.map((s) => {
        const date = new Date(s.currentPeriodEnd).toLocaleDateString(locale);
        const action = s.cycles.find(
          (c) => c.status === "action_required",
        )?.actionUrl;
        const active = s.status === "active" || s.status === "trialing";
        return (
          <div className="saved-payment-row" key={s.id}>
            <span>
              <strong>{s.productName ?? s.productId}</strong>
              <small>{`${money(s)} · ${x(statusKey[s.status as keyof typeof statusKey] ?? "subscriptionStatusActive")}`}</small>
              {s.status !== "cancelled" && s.status !== "unpaid" && (
                <small>
                  {s.cancelAtPeriodEnd
                    ? x("subscriptionEnds", { date })
                    : x("subscriptionNext", { date })}
                </small>
              )}
            </span>
            <span className="saved-payment-actions">
              {action && (
                <a
                  className="shop-secondary"
                  href={action}
                  rel="noopener noreferrer"
                >
                  {x("subscriptionAuthenticate")}
                </a>
              )}
              {active && (
                <button
                  type="button"
                  className="shop-secondary"
                  disabled={busy}
                  onClick={() => void command(s, "pause")}
                >
                  {x("subscriptionPause")}
                </button>
              )}
              {s.status === "paused" && (
                <button
                  type="button"
                  className="shop-secondary"
                  disabled={busy}
                  onClick={() => void command(s, "resume")}
                >
                  {x("subscriptionResume")}
                </button>
              )}
              {active && !s.cancelAtPeriodEnd && (
                <button
                  type="button"
                  className="shop-secondary"
                  disabled={busy}
                  onClick={() => void command(s, "cancel")}
                >
                  {x("subscriptionCancel")}
                </button>
              )}
            </span>
          </div>
        );
      })}
    </section>
  );
}
