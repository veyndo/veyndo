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
      {
        lineId: "member",
        commitment: "grant_access",
        charge: "once",
        resourceType: "entitlement",
        resourceKey: "member_tier",
      },
    ],
  },
};
const totals: Record<string, number> = {
  rentals: 30,
  usage: 2,
  agreements: 0,
  entitlements: 7,
};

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
const [loan, usage, care] = [
  "Lend and take back",
  "Enter and bill the usage",
  "Do the work",
];
const card = (line: string) =>
  screen
    .getAllByRole("listitem")
    .find((item) => within(item).queryByText(line))!;

describe("DynamicModelWorkspace", () => {
  it("counts the records of each line for this model and opens them", async () => {
    const onOpen = vi.fn();
    const request = show([fleet], undefined, { onOpen });
    expect(await screen.findByText("30")).toBeInTheDocument();
    expect(card(loan)).toHaveTextContent("30");
    expect(card(loan)).toHaveTextContent("Billing: Once");
    expect(card(loan)).toHaveTextContent(
      "What it is about: Booked time: crane-alpha",
    );
    expect(card(usage)).toHaveTextContent(
      "Billing: By usage, monthly, after the period",
    );
    expect(card(care)).toHaveTextContent("Contracts: 0");
    // What the shop named is shown; the key of an access right is internal.
    expect(screen.getByText("Access right")).toBeInTheDocument();
    expect(screen.queryByText(/member_tier/)).toBeNull();
    expect(request.mock.calls.map(([path]) => path).sort()).toEqual([
      "/api/merchant/commerce/records/agreements?model=energy-fleet&limit=1",
      "/api/merchant/commerce/records/entitlements?model=energy-fleet&limit=1",
      "/api/merchant/commerce/records/rentals?model=energy-fleet&limit=1",
      "/api/merchant/commerce/records/usage?model=energy-fleet&limit=1",
    ]);
    fireEvent.click(within(card(loan)).getByRole("button"));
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
    expect(card(usage)).toHaveTextContent("Not visible to your role");
    expect(card(loan)).toHaveTextContent("Not loaded");
    expect(card(care)).toHaveTextContent("4");
    expect(screen.queryByText("0")).toBeNull();
  });

  it("keeps the lines of the wanted promises and names the model when there are several", async () => {
    show(
      [
        fleet,
        { ...fleet, id: "second", title: "Second fleet" },
        { ...fleet, id: "third", title: "Boats" },
        { ...fleet, id: "fourth", title: "Boats" },
      ],
      undefined,
      {
        commitments: ["meter_usage"],
      },
    );
    expect(
      await screen.findByText(`energy-fleet: ${usage}`),
    ).toBeInTheDocument();
    expect(screen.getByText(`Second fleet: ${usage}`)).toBeInTheDocument();
    // The ID of a model stands beside its name only where two offers have the same one.
    expect(card(`Second fleet: ${usage}`)).not.toHaveTextContent("second");
    expect(screen.getByText("third")).toBeInTheDocument();
    expect(screen.getByText("fourth")).toBeInTheDocument();
    expect(screen.getAllByText("energy-fleet", { exact: false })).toHaveLength(
      1,
    );
    expect(screen.queryByText(loan)).toBeNull();
  });

  it("adds the ID of a line only where two lines promise the same", () => {
    const lines = fleet.offerPlan!.lines!;
    show([
      {
        ...fleet,
        offerPlan: {
          ...fleet.offerPlan,
          lines: [...lines, { ...lines[2]!, lineId: "training" }],
        },
      },
    ]);
    expect(screen.getByText(`${care} (care)`)).toBeInTheDocument();
    expect(screen.getByText(`${care} (training)`)).toBeInTheDocument();
    expect(screen.getByText(loan)).toBeInTheDocument();
  });

  it("says that a model without a declared offer has none", () => {
    show([{ id: "draft", offerPlan: { authority: "undeclared", lines: [] } }]);
    expect(
      screen.getByText("There is no published offer here yet."),
    ).toBeInTheDocument();
  });
});
