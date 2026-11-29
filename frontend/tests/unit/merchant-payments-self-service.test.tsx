/** Customer subscription self-service and the POS card-reader panel call only their own endpoints with the shown revision and reader. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import CustomerSubscriptions from "../../../components/customers/ui/storefront/account/CustomerSubscriptions";
import RegisterTerminal from "../../../components/pos/ui/admin/pos/RegisterTerminal";
import { shopApi } from "../../src/shared/api/shop-api";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

vi.mock("../../src/shared/api/shop-api", async (original) => ({
  ...(await original<typeof import("../../src/shared/api/shop-api")>()),
  shopApi: vi.fn(),
}));

it("lists subscriptions, offers the bank link and cancels at period end with the revision", async () => {
  localStorage.setItem("rac-locale", "en-GB");
  const api = vi.mocked(shopApi);
  api.mockImplementation(async (path: string) =>
    path === "/store-api/account/subscriptions"
      ? {
          subscriptions: [
            {
              id: "s1",
              productName: "Coffee box",
              productId: "box",
              status: "active",
              amountMinor: 2000,
              currency: "EUR",
              currencyScale: 2,
              currentPeriodEnd: "2026-12-29T00:00:00Z",
              cancelAtPeriodEnd: false,
              revision: 3,
              cycles: [
                {
                  status: "action_required",
                  actionUrl: "https://provider.example.test/authenticate",
                },
              ],
            },
          ],
        }
      : {},
  );
  render(
    <LocaleProvider>
      <CustomerSubscriptions customerId="c1" />
    </LocaleProvider>,
  );
  expect(await screen.findByText("Coffee box")).toBeTruthy();
  expect(
    screen
      .getByRole("link", { name: "Confirm the payment with your bank" })
      .getAttribute("href"),
  ).toBe("https://provider.example.test/authenticate");
  fireEvent.click(
    screen.getByRole("button", { name: "Cancel at the end of this period" }),
  );
  await waitFor(() =>
    expect(api).toHaveBeenCalledWith(
      "/store-api/account/subscriptions/s1/cancel",
      { revision: 3 },
    ),
  );
});

it("does not load without a signed-in customer", () => {
  const api = vi.mocked(shopApi);
  api.mockClear();
  render(
    <LocaleProvider>
      <CustomerSubscriptions customerId="" />
    </LocaleProvider>,
  );
  expect(api).not.toHaveBeenCalled();
});

it("collects on the chosen reader, cancels and pairs a new reader", async () => {
  localStorage.setItem("rac-locale", "en-GB");
  const register = {
    readers: vi.fn().mockResolvedValue([
      { id: "r1", label: "Front desk", status: "online" },
      { id: "r2", label: "Back", status: "offline" },
    ]),
    terminal: vi.fn().mockResolvedValue({ state: "pending" }),
    pairReader: vi.fn().mockResolvedValue({}),
  };
  render(
    <LocaleProvider>
      <RegisterTerminal register={register as never} canPair />
    </LocaleProvider>,
  );
  expect(await screen.findByText("Back · Offline")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Collect on reader" }));
  await waitFor(() =>
    expect(register.terminal).toHaveBeenCalledWith("terminal_collect", "r1"),
  );
  expect(await screen.findByRole("status")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Cancel on reader" }));
  await waitFor(() =>
    expect(register.terminal).toHaveBeenCalledWith("terminal_cancel", "r1"),
  );
  fireEvent.change(screen.getByLabelText("Pairing code from the reader"), {
    target: { value: "pair-2" },
  });
  fireEvent.change(screen.getByLabelText("Reader name"), {
    target: { value: "Window" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Pair reader" }));
  await waitFor(() =>
    expect(register.pairReader).toHaveBeenCalledWith("pair-2", "Window"),
  );
});
