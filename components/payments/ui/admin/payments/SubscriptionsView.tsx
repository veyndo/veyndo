/** Subscriptions: the shop's subscribers with their billing cycles and dunning state, merchant pause/resume/cancel, and the plan terms of products. */
import { useCallback, useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Dialog,
  EmptyState,
  Field,
  Notice,
  Select,
  Spinner,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMerchantPaymentText, wordOr } from "./merchant-payments-i18n";
import { formatMinor } from "./merchant-money";

type Cycle = {
  sequence: number;
  periodStart: string;
  periodEnd: string;
  status: string;
  attempts: number;
  nextRetryAt?: string | null;
  declineCode?: string | null;
  orderId?: string | null;
};
type Subscription = {
  id: string;
  customerEmail?: string | null;
  productName?: string | null;
  productId: string;
  status: string;
  amountMinor: number;
  currency: string;
  currencyScale: number;
  intervalUnit: string;
  intervalCount: number;
  currentPeriodEnd: string;
  cancelAtPeriodEnd: boolean;
  instrumentActive: boolean;
  revision: number;
  cycles: Cycle[];
};
type Plan = {
  intervalUnit: string;
  intervalCount: number;
  trialDays: number;
  retryDays: number[];
  finalStatus: string;
  active: boolean;
};
type PlanRow = {
  productId: string;
  productName?: string | null;
  plan: Plan;
  revision: number;
};

const tone = (status: string) =>
  status === "active" || status === "paid"
    ? "positive"
    : ["past_due", "action_required", "retrying"].includes(status)
      ? "warning"
      : ["cancelled", "unpaid", "failed"].includes(status)
        ? "danger"
        : "neutral";

const emptyPlan: Plan = {
  intervalUnit: "month",
  intervalCount: 1,
  trialDays: 0,
  retryDays: [1, 3, 5, 7],
  finalStatus: "cancelled",
  active: true,
};

export default function SubscriptionsView({
  request,
  onOrder,
}: {
  request: RequestFn;
  onOrder: (id: string) => void;
}) {
  const t = useMerchantPaymentText();
  const { locale } = useLocale();
  const [subscriptions, setSubscriptions] = useState<Subscription[]>();
  const [plans, setPlans] = useState<PlanRow[]>([]);
  const [editing, setEditing] = useState<{
    productId: string;
    plan: Plan;
    revision: number;
    retry: string;
  }>();
  const [confirm, setConfirm] = useState<Subscription>();
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");

  const load = useCallback(async () => {
    setError("");
    try {
      const [s, p]: [{ subscriptions: Subscription[] }, { plans: PlanRow[] }] =
        await Promise.all([
          request("/api/payments/subscriptions"),
          request("/api/payments/subscription-plans"),
        ]);
      setSubscriptions(s.subscriptions);
      setPlans(p.plans);
    } catch (e) {
      setError((e as Error).message);
    }
  }, [request]);

  useEffect(() => {
    void load();
  }, [load]);

  const command = async (
    s: Subscription,
    op: "pause" | "resume" | "cancel",
    atPeriodEnd = false,
  ) => {
    setError("");
    setConfirm(undefined);
    try {
      await request(
        `/api/payments/subscriptions/${encodeURIComponent(s.id)}/${op}`,
        { approve: true, revision: s.revision, atPeriodEnd },
        "POST",
      );
      await load();
    } catch (e) {
      setError((e as Error).message);
    }
  };

  const savePlan = async () => {
    if (!editing) return;
    setError("");
    try {
      const retryDays = editing.retry
        .split(",")
        .map((v) => v.trim())
        .filter(Boolean)
        .map(Number);
      await request(
        `/api/payments/subscription-plans/${encodeURIComponent(editing.productId)}`,
        { revision: editing.revision, plan: { ...editing.plan, retryDays } },
        "PUT",
      );
      setEditing(undefined);
      setMessage(t("planSaved"));
      await load();
    } catch (e) {
      setError((e as Error).message);
    }
  };

  if (!subscriptions)
    return error ? (
      <Notice tone="danger">{error}</Notice>
    ) : (
      <Spinner label={t("loading")} />
    );
  const interval = (unit: string, count: number) =>
    count === 1
      ? t(unit as "month")
      : t("every", { count, unit: t(unit as "month") });

  return (
    <Stack gap="4">
      {error && <Notice tone="danger">{error}</Notice>}
      {message && <Notice tone="positive">{message}</Notice>}
      <Card
        title={t("subscriptions")}
        actions={
          <Button tone="secondary" onClick={() => void load()}>
            {t("refresh")}
          </Button>
        }
      >
        {subscriptions.length === 0 ? (
          <EmptyState title={t("noSubscriptions")} />
        ) : (
          <Stack gap="3">
            {subscriptions.map((s) => (
              <details key={s.id} className="merchant-payments-subscription">
                <summary>
                  <span>{s.customerEmail ?? s.id}</span>
                  <span>{s.productName ?? s.productId}</span>
                  <span>{`${formatMinor(locale, s.amountMinor, s.currency, s.currencyScale)} · ${interval(s.intervalUnit, s.intervalCount)}`}</span>
                  <Badge tone={tone(s.status)}>{wordOr(t, s.status)}</Badge>
                </summary>
                <Stack gap="3">
                  {!s.instrumentActive && (
                    <Notice tone="warning">{t("methodRevoked")}</Notice>
                  )}
                  <dl className="merchant-payments-facts">
                    <dt>
                      {s.cancelAtPeriodEnd ? t("endsAt") : t("nextCharge")}
                    </dt>
                    <dd>
                      {new Date(s.currentPeriodEnd).toLocaleDateString(locale)}
                    </dd>
                  </dl>
                  <Stack direction="row" gap="2" wrap>
                    {(s.status === "active" || s.status === "trialing") && (
                      <Button
                        tone="secondary"
                        onClick={() => void command(s, "pause")}
                      >
                        {t("pause")}
                      </Button>
                    )}
                    {s.status === "paused" && (
                      <Button
                        tone="secondary"
                        onClick={() => void command(s, "resume")}
                      >
                        {t("resume")}
                      </Button>
                    )}
                    {(s.status === "active" || s.status === "trialing") &&
                      !s.cancelAtPeriodEnd && (
                        <Button
                          tone="ghost"
                          onClick={() => void command(s, "cancel", true)}
                        >
                          {t("cancelEnd")}
                        </Button>
                      )}
                    {s.status !== "cancelled" && (
                      <Button tone="danger" onClick={() => setConfirm(s)}>
                        {t("cancel")}
                      </Button>
                    )}
                  </Stack>
                  <div
                    className="merchant-payments-table"
                    role="region"
                    aria-label={t("cycles")}
                    tabIndex={0}
                  >
                    <table>
                      <caption>{t("cycles")}</caption>
                      <thead>
                        <tr>
                          <th scope="col">{t("created")}</th>
                          <th scope="col">{t("status")}</th>
                          <th scope="col">{t("order")}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {s.cycles.map((c) => (
                          <tr key={c.sequence}>
                            <td>{`${new Date(c.periodStart).toLocaleDateString(locale)} – ${new Date(c.periodEnd).toLocaleDateString(locale)}`}</td>
                            <td>
                              <Badge tone={tone(c.status)}>
                                {wordOr(t, c.status)}
                              </Badge>
                              {c.declineCode && (
                                <span>{` ${t("declined", { code: c.declineCode })}`}</span>
                              )}
                              {c.nextRetryAt && (
                                <span>{` ${new Date(c.nextRetryAt).toLocaleString(locale)}`}</span>
                              )}
                            </td>
                            <td>
                              {c.orderId ? (
                                <Button
                                  tone="ghost"
                                  onClick={() => onOrder(c.orderId ?? "")}
                                >
                                  {t("open")}
                                </Button>
                              ) : (
                                t("none")
                              )}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </Stack>
              </details>
            ))}
          </Stack>
        )}
      </Card>
      <Card
        title={t("plans")}
        actions={
          <Button
            tone="secondary"
            onClick={() =>
              setEditing({
                productId: "",
                plan: emptyPlan,
                revision: 0,
                retry: emptyPlan.retryDays.join(", "),
              })
            }
          >
            {t("newPlan")}
          </Button>
        }
      >
        <Stack gap="3">
          <Notice>{t("plansHint")}</Notice>
          {plans.map((p) => (
            <Stack
              key={p.productId}
              direction="row"
              gap="2"
              align="center"
              wrap
            >
              <span>{p.productName ?? p.productId}</span>
              <span>{interval(p.plan.intervalUnit, p.plan.intervalCount)}</span>
              <Badge tone={p.plan.active ? "positive" : "neutral"}>
                {p.plan.active ? t("planActive") : t("paused")}
              </Badge>
              <Button
                tone="ghost"
                onClick={() =>
                  setEditing({
                    productId: p.productId,
                    plan: p.plan,
                    revision: p.revision,
                    retry: p.plan.retryDays.join(", "),
                  })
                }
              >
                {t("open")}
              </Button>
            </Stack>
          ))}
          {editing && (
            <Stack gap="3" className="merchant-payments-plan">
              <Field label={t("productId")}>
                <TextInput
                  value={editing.productId}
                  disabled={editing.revision > 0}
                  onChange={(e) =>
                    setEditing({ ...editing, productId: e.target.value })
                  }
                />
              </Field>
              <Field label={t("interval")}>
                <Select
                  value={editing.plan.intervalUnit}
                  onChange={(e) =>
                    setEditing({
                      ...editing,
                      plan: { ...editing.plan, intervalUnit: e.target.value },
                    })
                  }
                >
                  {(["day", "week", "month", "year"] as const).map((u) => (
                    <option key={u} value={u}>
                      {t(u)}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={t("intervalCount")}>
                <TextInput
                  type="number"
                  min={1}
                  max={36}
                  value={editing.plan.intervalCount}
                  onChange={(e) =>
                    setEditing({
                      ...editing,
                      plan: {
                        ...editing.plan,
                        intervalCount: Number(e.target.value),
                      },
                    })
                  }
                />
              </Field>
              <Field label={t("trialDays")}>
                <TextInput
                  type="number"
                  min={0}
                  max={365}
                  value={editing.plan.trialDays}
                  onChange={(e) =>
                    setEditing({
                      ...editing,
                      plan: {
                        ...editing.plan,
                        trialDays: Number(e.target.value),
                      },
                    })
                  }
                />
              </Field>
              <Field label={t("retryDays")}>
                <TextInput
                  value={editing.retry}
                  onChange={(e) =>
                    setEditing({ ...editing, retry: e.target.value })
                  }
                />
              </Field>
              <Field label={t("finalStatus")}>
                <Select
                  value={editing.plan.finalStatus}
                  onChange={(e) =>
                    setEditing({
                      ...editing,
                      plan: { ...editing.plan, finalStatus: e.target.value },
                    })
                  }
                >
                  {(["cancelled", "unpaid"] as const).map((u) => (
                    <option key={u} value={u}>
                      {t(u)}
                    </option>
                  ))}
                </Select>
              </Field>
              <Checkbox
                label={t("planActive")}
                checked={editing.plan.active}
                onChange={(e) =>
                  setEditing({
                    ...editing,
                    plan: { ...editing.plan, active: e.target.checked },
                  })
                }
              />
              <Stack direction="row" gap="2">
                <Button tone="ghost" onClick={() => setEditing(undefined)}>
                  {t("dismiss")}
                </Button>
                <Button
                  tone="primary"
                  onClick={() => void savePlan()}
                  disabled={!editing.productId}
                >
                  {t("savePlan")}
                </Button>
              </Stack>
            </Stack>
          )}
        </Stack>
      </Card>
      {confirm && (
        <Dialog
          title={t("cancel")}
          onClose={() => setConfirm(undefined)}
          footer={
            <Stack direction="row" gap="2">
              <Button tone="ghost" onClick={() => setConfirm(undefined)}>
                {t("dismiss")}
              </Button>
              <Button
                tone="danger"
                onClick={() => void command(confirm, "cancel")}
              >
                {t("confirm")}
              </Button>
            </Stack>
          }
        >
          {t("cancelConfirm")}
        </Dialog>
      )}
    </Stack>
  );
}
