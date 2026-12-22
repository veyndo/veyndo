/** The promises of a model's published offer: one card per line, with the server's own count of its records and the way to them. */
import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import {
  DynamicModelWorkspace,
  type DynamicModelSummary,
} from "../../../components/orders/ui/admin/modular/DynamicModelWorkspace";

const fleet: DynamicModelSummary = {
  id: "energy-fleet",
  source: "custom",
  offerPlan: {
    authority: "declared_model",
    lines: [
      {
        lineId: "fleet-unit",
        commitment: "loan_and_return",
        charge: "once",
        resourceType: "capacity_window",
        resourceKey: "crane-alpha",
        requiresSlot: true,
      },
      {
        lineId: "kwh-usage",
        commitment: "meter_usage",
        charge: "usage",
        period: "month",
        timing: "arrears",
        resourceType: "meter",
      },
      { lineId: "care", commitment: "provide_service", charge: "recurring" },
    ],
  },
};
const totals: Record<string, number> = { rentals: 30, usage: 2, agreements: 0 };

function show(
  models: DynamicModelSummary[],
  answer: (path: string) => unknown = (path) => ({
    total: totals[path.split("?")[0]!.split("/").at(-1)!],
    elements: [],
  }),
  props: object = {},
) {
  const request = vi.fn(async (path: string) => answer(path));
  render(
    <LocaleProvider>
      <QueryProvider scope={String(Math.random())}>
        <DynamicModelWorkspace
          models={models}
          request={request as never}
          {...props}
        />
      </QueryProvider>
    </LocaleProvider>,
  );
  return request;
}
const card = (line: string) =>
  screen
    .getAllByRole("listitem")
    .find((item) => within(item).queryByText(line))!;

describe("DynamicModelWorkspace", () => {
  it("counts the records of each line for this model and opens them", async () => {
    const onOpen = vi.fn();
    const request = show([fleet], undefined, { onOpen });
    expect(await screen.findByText("30")).toBeInTheDocument();
    expect(card("fleet-unit")).toHaveTextContent("30");
    expect(card("fleet-unit")).toHaveTextContent("capacity_window:crane-alpha");
    expect(card("kwh-usage")).toHaveTextContent("usage · month · arrears");
    expect(card("care")).toHaveTextContent("Contracts: 0");
    expect(request.mock.calls.map(([path]) => path).sort()).toEqual([
      "/api/merchant/commerce/records/agreements?model=energy-fleet&limit=1",
      "/api/merchant/commerce/records/rentals?model=energy-fleet&limit=1",
      "/api/merchant/commerce/records/usage?model=energy-fleet&limit=1",
    ]);
    fireEvent.click(within(card("fleet-unit")).getByRole("button"));
    expect(onOpen).toHaveBeenCalledWith("rentals", "energy-fleet");
  });

  it("names a refusal and a failure instead of counting zero", async () => {
    show([fleet], (path) => {
      if (path.includes("/agreements")) return { total: 4 };
      throw Object.assign(new Error("no"), {
        status: path.includes("/usage") ? 403 : 500,
      });
    });
    expect(
      await screen.findByText("Not visible to your role"),
    ).toBeInTheDocument();
    expect(card("kwh-usage")).toHaveTextContent("Not visible to your role");
    expect(card("fleet-unit")).toHaveTextContent("Not loaded");
    expect(card("care")).toHaveTextContent("4");
    expect(screen.queryByText("0")).toBeNull();
  });

  it("keeps the lines of the wanted promises and names the model when there are several", async () => {
    show(
      [fleet, { ...fleet, id: "second", title: "Second fleet" }],
      undefined,
      {
        commitments: ["meter_usage"],
      },
    );
    expect(
      await screen.findByText("energy-fleet: kwh-usage"),
    ).toBeInTheDocument();
    expect(screen.getByText("Second fleet: kwh-usage")).toBeInTheDocument();
    expect(screen.queryByText(/fleet-unit/)).toBeNull();
  });

  it("says that a model without a declared offer has none", () => {
    show([{ id: "draft", offerPlan: { authority: "undeclared", lines: [] } }]);
    expect(
      screen.getByText("This model has no published offer yet."),
    ).toBeInTheDocument();
  });
});
