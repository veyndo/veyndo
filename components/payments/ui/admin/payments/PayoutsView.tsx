/** Payouts: balances per connected account and currency, the payout list, one payout's transactions with their fee split, and the accounting CSV. Read-only. */
import { useCallback, useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Notice,
  Spinner,
  Stack,
  VisuallyHidden,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMerchantPaymentText, wordOr } from "./merchant-payments-i18n";
import { formatMinor } from "./merchant-money";

type Account = { provider: string; channel: string; environment: string };
type Balance = {
  currency: string;
  currencyScale: number;
  availableMinor: number;
  pendingMinor: number;
  reservedMinor: number;
};
type Payout = {
  id: string;
  amountMinor: number;
  currency: string;
  currencyScale: number;
  status: string;
  createdAt: string;
  arrivalDate: string;
};
type Transaction = {
  id: string;
  type: string;
  amountMinor: number;
  feeMinor: number;
  netMinor: number;
  currency: string;
  createdAt: string;
  orderId?: string | null;
  orderNumber?: string | null;
};
type Totals = {
  grossMinor: number;
  feeMinor: number;
  netMinor: number;
  providerFeeMinor: number;
  platformFeeMinor: number;
};

const tone = (status: string) =>
  status === "paid" ? "positive" : status === "failed" ? "danger" : "neutral";

export default function PayoutsView({
  request,
  download,
  onOrder,
}: {
  request: RequestFn;
  download: (path: string) => Promise<void>;
  onOrder: (id: string) => void;
}) {
  const t = useMerchantPaymentText();
  const { locale } = useLocale();
  const [accounts, setAccounts] =
    useState<{ account: Account; status: string; balances: Balance[] }[]>();
  const [channel, setChannel] = useState<string>();
  const [payouts, setPayouts] = useState<Payout[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [open, setOpen] = useState<{
    payout: Payout;
    transactions: Transaction[];
    totals: Totals;
  }>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const money = (minor: number, currency: string, scale: number) =>
    formatMinor(locale, minor, currency, scale);

  const loadPayouts = useCallback(
    async (target: string, after?: string | null) => {
      const query = new URLSearchParams({ channel: target, limit: "25" });
      if (after) query.set("cursor", after);
      const page: { payouts: Payout[]; nextCursor: string | null } =
        await request(`/api/payments/payouts?${query}`);
      setPayouts((current) =>
        after ? [...current, ...page.payouts] : page.payouts,
      );
      setCursor(page.nextCursor);
    },
    [request],
  );

  const load = useCallback(async () => {
    setBusy(true);
    setError("");
    try {
      const v: {
        accounts: { account: Account; status: string; balances: Balance[] }[];
      } = await request("/api/payments/balances");
      setAccounts(v.accounts);
      const first = v.accounts[0]?.account.channel;
      setChannel(first);
      if (first) await loadPayouts(first);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }, [request, loadPayouts]);

  useEffect(() => {
    void load();
  }, [load]);

  const show = async (p: Payout) => {
    setError("");
    try {
      setOpen(
        await request(
          `/api/payments/payouts/${encodeURIComponent(p.id)}?${new URLSearchParams({ channel: channel ?? "default" })}`,
        ),
      );
    } catch (e) {
      setError((e as Error).message);
    }
  };

  if (!accounts)
    return busy ? (
      <Spinner label={t("loading")} />
    ) : error ? (
      <Notice tone="danger">{error}</Notice>
    ) : null;
  if (!accounts.length) return <EmptyState title={t("noAccount")} />;

  if (open) {
    const p = open.payout;
    return (
      <Stack gap="4">
        <Stack direction="row" gap="2" align="center" wrap>
          <Button tone="ghost" onClick={() => setOpen(undefined)}>
            {t("back")}
          </Button>
          <Button
            tone="secondary"
            onClick={() =>
              void download(
                `/api/payments/payouts/${encodeURIComponent(p.id)}/export?${new URLSearchParams({ channel: channel ?? "default" })}`,
              ).catch((e: Error) => setError(e.message))
            }
          >
            {t("export")}
          </Button>
        </Stack>
        {error && <Notice tone="danger">{error}</Notice>}
        <Card title={`${t("payout")} ${p.id}`}>
          <dl className="merchant-payments-facts">
            <dt>{t("amount")}</dt>
            <dd>{money(p.amountMinor, p.currency, p.currencyScale)}</dd>
            <dt>{t("status")}</dt>
            <dd>
              <Badge tone={tone(p.status)}>{wordOr(t, p.status)}</Badge>
            </dd>
            <dt>{t("arrival")}</dt>
            <dd>{new Date(p.arrivalDate).toLocaleDateString(locale)}</dd>
            <dt>{t("gross")}</dt>
            <dd>
              {money(open.totals.grossMinor, p.currency, p.currencyScale)}
            </dd>
            <dt>{t("providerFee")}</dt>
            <dd>
              {money(open.totals.providerFeeMinor, p.currency, p.currencyScale)}
            </dd>
            <dt>{t("platformFee")}</dt>
            <dd>
              {money(open.totals.platformFeeMinor, p.currency, p.currencyScale)}
            </dd>
            <dt>{t("net")}</dt>
            <dd>{money(open.totals.netMinor, p.currency, p.currencyScale)}</dd>
          </dl>
        </Card>
        <Card title={t("transactions")}>
          <div
            className="merchant-payments-table"
            role="region"
            aria-label={t("transactions")}
            tabIndex={0}
          >
            <table>
              <thead>
                <tr>
                  <th scope="col">{t("type")}</th>
                  <th scope="col">{t("created")}</th>
                  <th scope="col">{t("order")}</th>
                  <th scope="col">{t("gross")}</th>
                  <th scope="col">{t("fee")}</th>
                  <th scope="col">{t("net")}</th>
                </tr>
              </thead>
              <tbody>
                {open.transactions.map((r) => (
                  <tr key={r.id}>
                    <td>{wordOr(t, r.type)}</td>
                    <td>{new Date(r.createdAt).toLocaleString(locale)}</td>
                    <td>
                      {r.orderId ? (
                        <Button
                          tone="ghost"
                          onClick={() => onOrder(r.orderId ?? "")}
                        >
                          {r.orderNumber ?? r.orderId}
                        </Button>
                      ) : (
                        t("none")
                      )}
                    </td>
                    <td>{money(r.amountMinor, r.currency, p.currencyScale)}</td>
                    <td>{money(r.feeMinor, r.currency, p.currencyScale)}</td>
                    <td>{money(r.netMinor, r.currency, p.currencyScale)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>
      </Stack>
    );
  }

  return (
    <Stack gap="4">
      <Stack direction="row" gap="2" align="center" wrap>
        <Button tone="secondary" onClick={() => void load()} disabled={busy}>
          {t("refresh")}
        </Button>
      </Stack>
      {error && <Notice tone="danger">{error}</Notice>}
      <Card title={t("balances")}>
        <Stack gap="3">
          {accounts.map((a) => (
            <div
              key={`${a.account.provider}:${a.account.channel}`}
              className="merchant-payments-balance"
            >
              <Button
                tone={channel === a.account.channel ? "primary" : "ghost"}
                aria-pressed={channel === a.account.channel}
                onClick={() => {
                  setChannel(a.account.channel);
                  void loadPayouts(a.account.channel).catch((e: Error) =>
                    setError(e.message),
                  );
                }}
              >
                {`${a.account.provider} · ${a.account.channel}`}
              </Button>
              {a.status !== "available" ? (
                <Notice tone="warning">{t("unavailable")}</Notice>
              ) : (
                <dl className="merchant-payments-facts">
                  {a.balances.map((b) => (
                    <div
                      key={b.currency}
                      className="merchant-payments-currency"
                    >
                      <dt>{`${t("available")} ${b.currency}`}</dt>
                      <dd>
                        {money(b.availableMinor, b.currency, b.currencyScale)}
                      </dd>
                      <dt>{`${t("pending")} ${b.currency}`}</dt>
                      <dd>
                        {money(b.pendingMinor, b.currency, b.currencyScale)}
                      </dd>
                    </div>
                  ))}
                </dl>
              )}
            </div>
          ))}
        </Stack>
      </Card>
      <Card title={t("payouts")}>
        {payouts.length === 0 ? (
          <EmptyState title={t("noPayouts")} />
        ) : (
          <div
            className="merchant-payments-table"
            role="region"
            aria-label={t("payouts")}
            tabIndex={0}
          >
            <table>
              <thead>
                <tr>
                  <th scope="col">{t("arrival")}</th>
                  <th scope="col">{t("amount")}</th>
                  <th scope="col">{t("status")}</th>
                  <th scope="col">
                    <VisuallyHidden>{t("open")}</VisuallyHidden>
                  </th>
                </tr>
              </thead>
              <tbody>
                {payouts.map((p) => (
                  <tr key={p.id}>
                    <td>
                      {new Date(p.arrivalDate).toLocaleDateString(locale)}
                    </td>
                    <td>{money(p.amountMinor, p.currency, p.currencyScale)}</td>
                    <td>
                      <Badge tone={tone(p.status)}>{wordOr(t, p.status)}</Badge>
                    </td>
                    <td>
                      <Button tone="ghost" onClick={() => void show(p)}>
                        {t("open")}
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {cursor && channel && (
          <Button
            tone="ghost"
            onClick={() =>
              void loadPayouts(channel, cursor).catch((e: Error) =>
                setError(e.message),
              )
            }
          >
            {t("more")}
          </Button>
        )}
      </Card>
    </Stack>
  );
}
