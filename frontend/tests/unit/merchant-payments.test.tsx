/** The Studio payments area: exact money display, payouts with fee split and CSV export, dispute evidence drafts and confirmed submission, subscription commands and plans. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import PayoutsView from "../../../components/payments/ui/admin/payments/PayoutsView";
import DisputesView from "../../../components/payments/ui/admin/payments/DisputesView";
import SubscriptionsView from "../../../components/payments/ui/admin/payments/SubscriptionsView";
import {
  formatMinor,
  minorToDecimal,
} from "../../../components/payments/ui/admin/payments/merchant-money";
import { merchantPaymentWords } from "../../../components/payments/ui/admin/payments/merchant-payments-i18n";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const wrap = (node: React.ReactNode) => {
  localStorage.setItem("rac-locale", "en-GB");
  return render(<LocaleProvider>{node}</LocaleProvider>);
};

describe("merchant money", () => {
  it("keeps every currency's scale exact", () => {
    expect(formatMinor("en-GB", 1999, "EUR", 2)).toBe("€19.99");
    expect(formatMinor("en-GB", -500, "JPY", 0)).toBe("-JP¥500");
    expect(formatMinor("en-GB", 7123, "KWD", 3)).toContain("7.123");
    expect(formatMinor("en-GB", 900719925474099, "EUR", 2)).toContain(
      "9,007,199,254,740.99",
    );
    expect(minorToDecimal(5, 2)).toBe("0.05");
    expect(minorToDecimal(-1234, 3)).toBe("-1.234");
    expect(minorToDecimal(42, 0)).toBe("42");
  });

  it("ships every word in four languages and keeps parameters", () => {
    for (const [key, words] of Object.entries(merchantPaymentWords)) {
      expect(words, key).toHaveLength(4);
      const params = (text: string) =>
        (text.match(/\{\w+\}/g) ?? []).sort().join();
      for (const word of words)
        expect(params(word), key).toBe(params(words[0]));
    }
  });
});

describe("payouts", () => {
  it("shows balances, a payout's fee split and exports its CSV", async () => {
    const download = vi.fn().mockResolvedValue(undefined);
    const onOrder = vi.fn();
    const request = vi.fn(async (path: string) => {
      if (path === "/api/payments/balances")
        return {
          accounts: [
            {
              account: {
                provider: "fixture",
                channel: "default",
                environment: "sandbox",
              },
              status: "available",
              balances: [
                {
                  currency: "EUR",
                  currencyScale: 2,
                  availableMinor: 120000,
                  pendingMinor: 3400,
                  reservedMinor: 0,
                },
              ],
            },
          ],
        };
      if (path.startsWith("/api/payments/payouts?"))
        return {
          payouts: [
            {
              id: "po_1",
              amountMinor: 9420,
              currency: "EUR",
              currencyScale: 2,
              status: "paid",
              createdAt: "2026-11-28T00:00:00Z",
              arrivalDate: "2026-11-30",
            },
          ],
          nextCursor: null,
        };
      return {
        payout: {
          id: "po_1",
          amountMinor: 9420,
          currency: "EUR",
          currencyScale: 2,
          status: "paid",
          createdAt: "2026-11-28T00:00:00Z",
          arrivalDate: "2026-11-30",
        },
        transactions: [
          {
            id: "txn_1",
            type: "charge",
            amountMinor: 10000,
            feeMinor: 290,
            netMinor: 9710,
            currency: "EUR",
            createdAt: "2026-11-27T10:00:00Z",
            orderId: "o1",
            orderNumber: "RAC-1",
          },
        ],
        totals: {
          grossMinor: 10000,
          feeMinor: 290,
          netMinor: 9710,
          providerFeeMinor: 250,
          platformFeeMinor: 40,
        },
      };
    });
    wrap(
      <PayoutsView
        request={request as never}
        download={download}
        onOrder={onOrder}
      />,
    );
    expect(await screen.findByText("€1,200.00")).toBeTruthy();
    expect(screen.getByText("€34.00")).toBeTruthy();
    fireEvent.click(await screen.findByRole("button", { name: "Open" }));
    expect(await screen.findByText("€2.50")).toBeTruthy();
    expect(screen.getByText("€0.40")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "RAC-1" }));
    expect(onOrder).toHaveBeenCalledWith("o1");
    fireEvent.click(
      screen.getByRole("button", { name: "Export CSV for accounting" }),
    );
    expect(download).toHaveBeenCalledWith(
      "/api/payments/payouts/po_1/export?channel=default",
    );
    expect(request).toHaveBeenCalledWith(
      "/api/payments/payouts/po_1?channel=default",
    );
  });

  it("explains when no account offers payouts", async () => {
    wrap(
      <PayoutsView
        request={vi.fn().mockResolvedValue({ accounts: [] }) as never}
        download={vi.fn()}
        onOrder={vi.fn()}
      />,
    );
    expect(
      await screen.findByText(merchantPaymentWords.noAccount[0]),
    ).toBeTruthy();
  });
});

describe("disputes", () => {
  const dispute = {
    id: "d1",
    orderId: "o1",
    orderNumber: "RAC-1",
    status: "needs_response",
    reason: "product_not_received",
    amountMinor: 1999,
    currency: "EUR",
    currencyScale: 2,
    heldMinor: 1999,
    evidenceDueBy: "2026-12-12T23:59:59Z",
    evidenceRevision: 0,
    canRespond: true,
  };

  it("prefills evidence, saves the draft under its revision and submits only after confirmation", async () => {
    const calls: [string, unknown, unknown][] = [];
    const request = vi.fn(
      async (path: string, body?: unknown, method?: string) => {
        calls.push([path, body, method]);
        if (path === "/api/payments/disputes")
          return {
            disputes: [dispute],
            totals: [
              { currency: "EUR", heldMinor: 1999, chargebackMinor: 0, open: 1 },
            ],
          };
        if (path === "/api/payments/disputes/d1")
          return {
            ...dispute,
            evidence: {},
            suggestedEvidence: {
              productDescription: "Order RAC-1\n1 × Notebook",
              shipping: { carrier: "DHL", trackingNumber: "T1" },
            },
          };
        if (path.endsWith("/evidence"))
          return {
            evidenceRevision: (body as { revision: number }).revision + 1,
          };
        return { jobId: "j", queued: true };
      },
    );
    wrap(<DisputesView request={request as never} onOrder={vi.fn()} />);
    expect(await screen.findByText("Not received")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    const description = (await screen.findByLabelText(
      "What was sold",
    )) as HTMLTextAreaElement;
    expect(description.value).toContain("Notebook");
    expect(
      (screen.getByLabelText("Tracking number") as HTMLInputElement).value,
    ).toBe("T1");
    fireEvent.change(screen.getByLabelText("Customer communication"), {
      target: { value: "Confirmed by email" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save draft" }));
    expect(await screen.findByText("Draft saved.")).toBeTruthy();
    const saved = calls.find(([p]) => p.endsWith("/evidence"));
    expect(saved?.[2]).toBe("PUT");
    expect(saved?.[1]).toMatchObject({
      revision: 0,
      evidence: {
        customerCommunication: "Confirmed by email",
        shipping: { carrier: "DHL", trackingNumber: "T1" },
      },
    });
    fireEvent.click(screen.getByRole("button", { name: "Submit evidence" }));
    expect(calls.some(([p]) => p.endsWith("/submit"))).toBe(false);
    fireEvent.click(await screen.findByRole("button", { name: "Confirm" }));
    await waitFor(() =>
      expect(calls.some(([p]) => p.endsWith("/submit"))).toBe(true),
    );
    const submit = calls.find(([p]) => p.endsWith("/submit"));
    expect(submit?.[1]).toMatchObject({ approve: true, revision: 2 });
    expect(
      await screen.findByText(merchantPaymentWords.queued[0]),
    ).toBeTruthy();
  });

  it("shows an empty state without disputes", async () => {
    wrap(
      <DisputesView
        request={
          vi.fn().mockResolvedValue({ disputes: [], totals: [] }) as never
        }
        onOrder={vi.fn()}
      />,
    );
    expect(
      await screen.findByText(merchantPaymentWords.noDisputes[0]),
    ).toBeTruthy();
  });
});

describe("subscriptions", () => {
  it("pauses with the current revision, confirms cancellation and saves a plan", async () => {
    const calls: [string, unknown, unknown][] = [];
    const subscription = {
      id: "s1",
      customerEmail: "sub@example.test",
      productId: "box",
      productName: "Coffee box",
      status: "active",
      amountMinor: 2000,
      currency: "EUR",
      currencyScale: 2,
      intervalUnit: "month",
      intervalCount: 1,
      currentPeriodEnd: "2026-12-29T00:00:00Z",
      cancelAtPeriodEnd: false,
      instrumentActive: false,
      revision: 4,
      cycles: [
        {
          sequence: 2,
          periodStart: "2026-11-29T00:00:00Z",
          periodEnd: "2026-12-29T00:00:00Z",
          status: "retrying",
          attempts: 1,
          nextRetryAt: "2026-11-30T00:00:00Z",
          declineCode: "insufficient_funds",
          orderId: "o2",
        },
      ],
    };
    const request = vi.fn(
      async (path: string, body?: unknown, method?: string) => {
        calls.push([path, body, method]);
        if (path === "/api/payments/subscriptions")
          return { subscriptions: [subscription] };
        if (path === "/api/payments/subscription-plans") return { plans: [] };
        return {};
      },
    );
    wrap(<SubscriptionsView request={request as never} onOrder={vi.fn()} />);
    expect(await screen.findByText("sub@example.test")).toBeTruthy();
    expect(
      screen.getByText(merchantPaymentWords.methodRevoked[0]),
    ).toBeTruthy();
    expect(screen.getByText(/Declined: insufficient_funds/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    await waitFor(() =>
      expect(calls.some(([p]) => p.endsWith("/pause"))).toBe(true),
    );
    expect(calls.find(([p]) => p.endsWith("/pause"))?.[1]).toMatchObject({
      approve: true,
      revision: 4,
    });
    fireEvent.click(screen.getByRole("button", { name: "Cancel now" }));
    expect(calls.some(([p]) => p.endsWith("/cancel"))).toBe(false);
    fireEvent.click(await screen.findByRole("button", { name: "Confirm" }));
    await waitFor(() =>
      expect(calls.some(([p]) => p.endsWith("/cancel"))).toBe(true),
    );
    fireEvent.click(screen.getByRole("button", { name: "New plan" }));
    fireEvent.change(screen.getByLabelText("Product ID"), {
      target: { value: "box" },
    });
    fireEvent.change(
      screen.getByLabelText("Retry after days (comma separated)"),
      { target: { value: "2, 4" } },
    );
    fireEvent.click(screen.getByRole("button", { name: "Save plan" }));
    await waitFor(() =>
      expect(
        calls.some(([p]) => p === "/api/payments/subscription-plans/box"),
      ).toBe(true),
    );
    const plan = calls.find(
      ([p]) => p === "/api/payments/subscription-plans/box",
    );
    expect(plan?.[2]).toBe("PUT");
    expect(plan?.[1]).toMatchObject({
      revision: 0,
      plan: { intervalUnit: "month", retryDays: [2, 4] },
    });
  });
});
