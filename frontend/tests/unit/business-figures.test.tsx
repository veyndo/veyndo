/** Dashboard figures of the active business models: exact values, their lists, withheld figures and an honest failure. */
import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import {
  clearPinnedView,
  consumePinnedView,
} from "../../src/shared/grid/pinned-view";
import BusinessFigures, {
  type BusinessFigureData,
} from "../../../components/studio/ui/admin/reports/BusinessFigures";

const all: BusinessFigureData = {
  returnsDue: {
    due: 3,
    overdue: 1,
    out: 30,
    dueBefore: 1_797_086_400,
    elsewhere: 0,
  },
  openUsage: {
    periods: 2,
    units: [
      { meterUnit: "kWh", units: 1500 },
      { meterUnit: "call", units: 12 },
    ],
    elsewhere: 4,
  },
  activeAccess: { count: 7, elsewhere: 0 },
  duePayouts: {
    shares: 3,
    amounts: [
      { currency: "EUR", shares: 2, amountMinor: 9000 },
      { currency: "JPY", shares: 1, amountMinor: 500 },
    ],
    payoutProvider: false,
    elsewhere: 0,
  },
  owedBack: {
    shares: 2,
    amounts: [{ currency: "EUR", shares: 2, amountMinor: 4550 }],
    elsewhere: 1,
  },
  withheld: [],
};
const selectTab = vi.fn();
function show(answer: (path: string) => unknown) {
  const request = vi.fn(async (path: string) => answer(path));
  render(
    <LocaleProvider>
      <QueryProvider scope={String(Math.random())}>
        <StudioContext.Provider value={{ selectTab } as never}>
          <BusinessFigures request={request as never} version="a" />
        </StudioContext.Provider>
      </QueryProvider>
    </LocaleProvider>,
  );
  return request;
}
const figure = (name: string) => screen.findByRole("region", { name });
afterEach(() => {
  clearPinnedView();
  selectTab.mockReset();
});

describe("BusinessFigures", () => {
  it("shows the server's figures with their currencies and units", async () => {
    const request = show(() => all);
    const returns = await figure("Returns due");
    expect(within(returns).getByText("3")).toBeInTheDocument();
    expect(returns).toHaveTextContent("1 overdue.");
    expect(returns).toHaveTextContent("30 with customers in total.");
    const usage = await figure("Usage not billed yet");
    expect(usage).toHaveTextContent("1,500 kWh · 12 calls");
    // A number never loses its unit at the end of a line.
    expect(usage.textContent).toContain("1,500\u00a0kWh · 12\u00a0calls");
    expect(usage).toHaveTextContent(
      "4 more belong to models that are no longer active.",
    );
    const access = await figure("Active access rights");
    expect(within(access).getByText("7")).toBeInTheDocument();
    expect(access).not.toHaveTextContent("no longer active");
    const payouts = await figure("Payouts due to partners");
    expect(payouts).toHaveTextContent("€90.00 · JP¥500");
    expect(payouts).toHaveTextContent(
      "No connected payment provider can pay them out.",
    );
    const owed = await figure("Money partners owe back");
    expect(owed).toHaveTextContent("€45.50");
    expect(owed).toHaveTextContent("Open shares: 2.");
    expect(owed).toHaveTextContent("1 more belong");
    expect(request).toHaveBeenCalledWith("/api/merchant/reports/business");
  });

  it.each([
    [
      "Returns due",
      "reservations",
      "rentals",
      { state: "handed_over", endsBefore: "1797086400" },
    ],
    ["Usage not billed yet", "metering", "usage", { state: "open" }],
    ["Active access rights", "access", "entitlements", { state: "active" }],
    ["Payouts due to partners", "settlements", "splits", { state: "open" }],
    [
      "Money partners owe back",
      "settlements",
      "splits",
      { state: "to_recover" },
    ],
  ])(
    "opens the records behind %s with the same limits",
    async (name, view, kind, criteria) => {
      show(() => all);
      fireEvent.click(within(await figure(name)).getByRole("button"));
      expect(selectTab).toHaveBeenCalledWith("modularCommerce", view);
      expect(consumePinnedView(`modularCommerce:${kind}`)).toEqual({
        model: "active",
        ...criteria,
      });
    },
  );

  it("reads every unit of the open periods page by page", async () => {
    const page = (path: string) =>
      path.includes("after=")
        ? { elements: [{ meterUnit: "m³", units: 9 }], nextCursor: null }
        : {
            elements: [{ meterUnit: "kWh", units: 1500 }],
            nextCursor: "unit:kWh",
          };
    const request = show((path) =>
      path.includes("/usage/units")
        ? page(path)
        : { ...all, openUsage: { ...all.openUsage, moreUnits: true } },
    );
    fireEvent.click(
      within(await figure("Usage not billed yet")).getByRole("button", {
        name: "All units of the open periods",
      }),
    );
    const dialog = await screen.findByRole("dialog");
    expect(await within(dialog).findByText("1,500 kWh")).toBeInTheDocument();
    fireEvent.click(
      within(dialog).getByRole("button", { name: "Show further units" }),
    );
    expect(await within(dialog).findByText("9 m³")).toBeInTheDocument();
    expect(within(dialog).getByText("1,500 kWh")).toBeInTheDocument();
    expect(request).toHaveBeenLastCalledWith(
      "/api/merchant/commerce/usage/units?after=unit%3AkWh",
    );
    expect(
      within(dialog).queryByRole("button", { name: "Show further units" }),
    ).toBeNull();
  });

  it("shows no figure the role leaves out and names it", async () => {
    show(() => ({
      returnsDue: all.returnsDue,
      withheld: ["duePayouts"],
    }));
    await figure("Returns due");
    expect(
      screen.queryByRole("region", { name: "Payouts due to partners" }),
    ).toBeNull();
    expect(
      screen.getByText("Not visible to your role: Payouts due to partners."),
    ).toBeInTheDocument();
  });

  it("is absent for a shop whose models have none of the figures", async () => {
    const request = show(() => ({ withheld: [] }));
    await vi.waitFor(() => expect(request).toHaveBeenCalled());
    await vi.waitFor(() => expect(screen.queryByText(/loading/i)).toBeNull());
    expect(
      screen.queryByRole("region", { name: "Your business models" }),
    ).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows a failure with a retry instead of zeros", async () => {
    let allowed = false;
    show(() => {
      if (!allowed) throw new Error("The server is not reachable");
      return all;
    });
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "The figures of your business models could not be loaded.",
    );
    expect(alert).toHaveTextContent("The server is not reachable");
    expect(screen.queryByText("0")).toBeNull();
    allowed = true;
    fireEvent.click(within(alert).getByRole("button"));
    await figure("Returns due");
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
