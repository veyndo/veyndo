/** Payment operations without a known result: the list, asking the provider again, the confirmed decision of a person, and the dashboard card that names them. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import UnclearView from "../../../components/payments/ui/admin/payments/UnclearView";
import UnclearCard from "../../../components/payments/ui/admin/payments/UnclearCard";
import OrderPayment from "../../../components/payments/ui/admin/payments/OrderPayment";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { resetFallbackQueryCache } from "../../src/kit/query/hooks";

const operation = {
  id: "job-1",
  paymentId: "pay-1",
  orderId: "order-1",
  provider: "paypal",
  operation: "refund",
  amountMinor: 1250,
  currency: "EUR",
  currencyScale: 2,
  since: "2026-12-20T10:00:00Z",
  checks: 3,
  nextCheckAt: "2026-12-20T10:05:00Z",
  reviewSince: null,
  canDecide: true,
};
const wrap = (node: React.ReactNode, locale = "en-GB") => {
  localStorage.setItem("rac-locale", locale);
  return render(<LocaleProvider>{node}</LocaleProvider>);
};
beforeEach(() => resetFallbackQueryCache());

describe("unclear payment operations", () => {
  it("asks again at once and records only a confirmed decision", async () => {
    const request = vi.fn(async (_path: string, _body?: unknown) => ({
      operations: [
        {
          ...operation,
          reviewSince: "2026-12-21T10:00:00Z",
          nextCheckAt: null,
        },
        { ...operation, id: "job-2", canDecide: false },
      ],
      waiting: 1,
    }));
    const onOrder = vi.fn();
    wrap(
      <UnclearView request={request as never} canManage onOrder={onOrder} />,
    );
    expect(await screen.findByText("Needs your decision")).toBeTruthy();
    expect(screen.getAllByText("Refund")).toHaveLength(2);
    expect(screen.getByText("Asking the provider")).toBeTruthy();
    expect(screen.getByText(/^Next question: /)).toBeTruthy();
    const [first, second] = screen.getAllByRole("button", {
      name: "Did not take place",
    }) as HTMLButtonElement[];
    expect(second.disabled).toBe(true);
    fireEvent.click(
      screen.getAllByRole("button", { name: "Ask the provider now" })[1],
    );
    await screen.findByText("The provider is being asked again.");
    expect(request).toHaveBeenCalledWith("/api/payments/unclear/job-2", {
      decision: "ask",
      approve: true,
    });
    const decisions = () =>
      request.mock.calls.filter(([path]) => path.endsWith("/job-1"));
    fireEvent.click(first);
    expect(
      await screen.findByText(
        /your paypal account does not show it: Refund of €12\.50/,
      ),
    ).toBeTruthy();
    expect(decisions()).toHaveLength(0);
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() =>
      expect(decisions()).toEqual([
        [
          "/api/payments/unclear/job-1",
          { decision: "not_executed", approve: true },
        ],
      ]),
    );
    fireEvent.click(screen.getAllByRole("button", { name: "order-1" })[0]);
    expect(onOrder).toHaveBeenCalledWith("order-1");
  });

  it.each([
    ["de-DE", "Deine Entscheidung nötig"],
    ["es-ES", "Requiere tu decisión"],
    ["fr-FR", "Votre décision est requise"],
  ])("speaks %s and offers readers no decision", async (locale, text) => {
    const request = vi.fn(async () => ({
      operations: [{ ...operation, reviewSince: "2026-12-21T10:00:00Z" }],
      waiting: 1,
    }));
    wrap(
      <UnclearView
        request={request as never}
        canManage={false}
        onOrder={vi.fn()}
      />,
      locale,
    );
    expect(await screen.findByText(text)).toBeTruthy();
    expect(screen.getAllByRole("button")).toHaveLength(2);
  });

  it("names waiting decisions on the dashboard and stays silent without any", async () => {
    const selectTab = vi.fn();
    const studio = (waiting: number) =>
      ({
        request: vi.fn(async () => ({ operations: [], waiting })),
        selectTab,
      }) as never;
    const { unmount } = wrap(
      <StudioContext.Provider value={studio(2)}>
        <UnclearCard />
      </StudioContext.Provider>,
    );
    expect(await screen.findByText(/Waiting: 2/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open payments" }));
    expect(selectTab).toHaveBeenCalledWith("payments");
    unmount();
    resetFallbackQueryCache();
    const { container } = wrap(
      <StudioContext.Provider value={studio(0)}>
        <UnclearCard />
      </StudioContext.Provider>,
    );
    await Promise.resolve();
    expect(container.textContent).toBe("");
  });

  it("shows an unclear operation of an order as being checked, not as failed", async () => {
    const request = vi.fn(async (path: string) =>
      path.startsWith("/api/payments/jobs/")
        ? { id: "job-1", state: "uncertain", asking: true, error: null }
        : { jobId: "job-1", state: "queued" },
    );
    const onChanged = vi.fn(async () => {});
    wrap(
      <StudioContext.Provider
        value={{ request, access: ["payments.manage"] } as never}
      >
        <OrderPayment
          context={{
            payment: { attemptId: "pay-1", state: "captured" } as never,
            currency: "EUR",
            scale: 2,
            onChanged,
          }}
        />
      </StudioContext.Provider>,
    );
    fireEvent.click(screen.getAllByRole("button")[0]);
    await screen.findByText(/keeps asking and sends nothing a second time/);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(
      screen.getByRole("button", { name: "Check operation" }),
    ).toBeTruthy();
    expect(onChanged).toHaveBeenCalled();
  });
});
