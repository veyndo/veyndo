/** Saved active models, the business views and honest error and withheld states of the business-model workspace. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import ActiveBusinessModels from "../../../components/orders/ui/admin/modular/ActiveBusinessModels";
import BusinessObjectsView from "../../../components/orders/ui/admin/modular/BusinessObjectsView";
import ModularCommerceManager from "../../../components/orders/ui/admin/modular/ModularCommerceManager";
import type { OverviewData } from "../../../components/orders/ui/admin/modular/business-overview";
import type { BusinessViewId } from "../../../components/orders/ui/admin/modular/modular-i18n";

const line = (lineId: string, commitment: string) => ({
  lineId,
  commitment,
  charge: "once",
});
const model = (id: string, version: string, commitment: string) => ({
  id,
  version,
  title: `Title ${id}`,
  source: id === "crane-fleet" ? "custom" : "builtin",
  offerPlan: {
    authority: "declared_model",
    lines: [line(`${id}-line`, commitment)],
  },
});
const overview: OverviewData = {
  models: [
    {
      modelId: "crane-fleet",
      version: "1.0.0",
      compiledDigest: "abcdef123456",
    },
  ],
  agreements: [
    {
      agreementId: "agr-1",
      modelId: "services",
      modelVersion: "1.0.0",
      status: "open",
      openObligations: 2,
    },
  ],
  pools: [{ resourceKey: "crane-1", totalCapacity: 3, unit: "device" }],
  reservations: [
    {
      id: "slot-1",
      resourceKey: "crane-1",
      startsAt: 1_797_000_000,
      endsAt: 1_797_086_400,
      quantity: 1,
    },
  ],
  entitlements: [
    {
      id: "e-1",
      orderId: "o-3",
      subjectId: "gym",
      holderId: "h-1",
      state: "active",
      usedCount: 2,
      maxUses: 5,
    },
  ],
  rentals: [
    {
      id: "r-1",
      orderId: "o-1",
      resourceKey: "crane-1",
      state: "handed_over",
      depositMinor: 0,
    },
  ],
  usagePeriods: [
    { subscriptionId: "meter-7", periodKey: "2026-12", totalUnits: 150 },
  ],
  splits: [
    {
      orderId: "o-2",
      currency: "EUR",
      currencyScale: 2,
      grossMinor: 10000,
      shares: [
        { partyId: "trader-a", role: "executor", shareMinor: 7500 },
        { partyId: "trader-b", role: "service", shareMinor: 2500 },
      ],
      releasedParties: ["trader-b"],
    },
  ],
  periodRatings: [
    {
      subscriptionId: "meter-7",
      periodKey: "2026-12",
      totalUnits: 150,
      totalMinor: 750,
      currency: "EUR",
    },
  ],
  withheld: [],
};
const refused = () =>
  Promise.reject(
    Object.assign(new Error("Your role does not permit this action"), {
      status: 403,
    }),
  );

describe("ActiveBusinessModels", () => {
  const published = [
    model("rental", "1.0.0", "loan_and_return"),
    model("crane-fleet", "2.0.0", "loan_and_return"),
    { id: "draft", version: "1.0.0", offerPlan: { authority: "undeclared" } },
  ];
  const settings = {
    countries: ["DE"],
    activeBusinessModels: [
      { id: "crane-fleet", version: "1.0.0" },
      { id: "gone", version: "3.0.0" },
    ],
  };
  const panel = (request: unknown, canWrite = true, onSaved = () => {}) =>
    render(
      <LocaleProvider>
        <ActiveBusinessModels
          request={request as never}
          published={published}
          canWrite={canWrite}
          onSaved={onSaved}
        />
      </LocaleProvider>,
    );

  it("saves the choice with pinned versions and the read revision, then reloads the navigation", async () => {
    const request = vi.fn(async (_path: string, body?: unknown) =>
      body ? { revision: 8 } : { data: settings, revision: 7 },
    );
    const onSaved = vi.fn();
    panel(request, true, onSaved);
    const fleet = await screen.findByRole("checkbox", {
      name: "Title crane-fleet (1.0.0)",
    });
    expect(fleet).toBeChecked();
    expect(screen.queryByText(/draft/)).toBeNull();
    const gone = screen.getByRole("checkbox", { name: "gone (3.0.0)" });
    expect(screen.getByText("No longer published")).toBeInTheDocument();
    const save = screen.getByRole("button", { name: "Save active models" });
    expect(save).toBeDisabled();
    fireEvent.click(gone);
    fireEvent.click(
      screen.getByRole("checkbox", { name: "Rental & handover (1.0.0)" }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: "Switch to version 2.0.0" }),
    );
    fireEvent.click(save);
    await screen.findByText("Active business models saved.");
    expect(request).toHaveBeenLastCalledWith(
      "/api/merchant/commerce",
      {
        data: {
          countries: ["DE"],
          activeBusinessModels: [
            { id: "crane-fleet", version: "2.0.0" },
            { id: "rental", version: "1.0.0" },
          ],
        },
        revision: 7,
      },
      "PUT",
    );
    expect(onSaved).toHaveBeenCalledOnce();
  });

  it("drops the field with the last model, as a shop without a choice stores it", async () => {
    const request = vi.fn(async (_path: string, body?: unknown) =>
      body
        ? { revision: 2 }
        : {
            data: {
              countries: ["DE"],
              activeBusinessModels: [{ id: "rental", version: "1.0.0" }],
            },
            revision: 1,
          },
    );
    panel(request);
    fireEvent.click(
      await screen.findByRole("checkbox", {
        name: "Rental & handover (1.0.0)",
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Save active models" }));
    await screen.findByText("Active business models saved.");
    expect(request.mock.lastCall![1]).toEqual({
      data: { countries: ["DE"] },
      revision: 1,
    });
  });

  it("keeps the choice after a conflict until the current one is loaded, and is read-only without the right", async () => {
    const request = vi.fn((_path: string, body?: unknown) =>
      body
        ? Promise.reject(new Error("Configuration changed; reload first"))
        : Promise.resolve({ data: settings, revision: 7 }),
    );
    const view = panel(request);
    const rental = await screen.findByRole("checkbox", {
      name: "Rental & handover (1.0.0)",
    });
    fireEvent.click(rental);
    fireEvent.click(screen.getByRole("button", { name: "Save active models" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Configuration changed; reload first",
    );
    expect(rental).toBeChecked();
    fireEvent.click(
      screen.getByRole("button", { name: "Load the current choice" }),
    );
    expect(
      await screen.findByRole("checkbox", {
        name: "Rental & handover (1.0.0)",
      }),
    ).not.toBeChecked();
    view.unmount();

    panel(request, false);
    expect(
      await screen.findByRole("checkbox", {
        name: "Rental & handover (1.0.0)",
      }),
    ).toBeDisabled();
    expect(
      screen.queryByRole("button", { name: "Save active models" }),
    ).toBeNull();
  });
});

describe("BusinessObjectsView", () => {
  const show = (
    view: BusinessViewId,
    answer: () => Promise<unknown> = async () => overview,
    onOpenWorkspace = () => {},
  ) => {
    const request = vi.fn((path: string) =>
      path === "/api/merchant/commerce/models/active"
        ? Promise.resolve({
            models: [
              model("rental", "1.0.0", "loan_and_return"),
              model("usage-billing", "1.0.0", "meter_usage"),
            ],
          })
        : answer(),
    );
    render(
      <LocaleProvider>
        <QueryProvider scope={`${view}:${Math.random()}`}>
          <BusinessObjectsView
            view={view}
            request={request as never}
            onOpenWorkspace={onOpenWorkspace}
          />
        </QueryProvider>
      </LocaleProvider>,
    );
    return request;
  };
  const table = async (name: string) =>
    within(await screen.findByRole("region", { name }))
      .getAllByRole("row")
      .slice(1)
      .map((row) =>
        within(row)
          .getAllByRole("cell")
          .map((cell) => cell.textContent),
      );

  it("lists machines, reservations and handovers of a rental business with its own offer lines", async () => {
    const open = vi.fn();
    show("reservations", undefined, open);
    expect(
      screen.getByRole("heading", {
        level: 1,
        name: "Machines & reservations",
      }),
    ).toBeInTheDocument();
    expect(await table("Machines")).toEqual([["crane-1", "3 device"]]);
    const [slot] = await table("Reservations");
    expect([slot![0], slot![3], slot![4]]).toEqual([
      "crane-1",
      "1",
      "Not ordered yet",
    ]);
    expect(await table("Handovers and returns")).toEqual([
      ["crane-1", "o-1", "Handed over"],
    ]);
    expect(await screen.findByText("rental: rental-line")).toBeInTheDocument();
    expect(screen.queryByText(/usage-billing-line/)).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: "Open the full workspace" }),
    );
    expect(open).toHaveBeenCalledOnce();
  });

  it("lists metered periods, payouts per trader, access rights and contracts", async () => {
    show("metering");
    expect(await table("Metered periods")).toEqual([
      ["meter-7", "2026-12", "150", "€7.50"],
    ]);
    show("settlements");
    expect(await table("Traders and payouts")).toEqual([
      ["trader-a", "o-2", "€75.00", "Open"],
      ["trader-b", "o-2", "€25.00", "Released"],
    ]);
    show("access");
    expect(await table("Access rights")).toEqual([
      ["gym", "o-3", "2 / 5", "Active"],
    ]);
    show("agreements");
    expect(await table("Contracts")).toEqual([
      ["agr-1", "Services & SLA (1.0.0)", "2", "Open"],
    ]);
  });

  it("shows usage without its amounts to a member who may not read payments", async () => {
    show("metering", async () => ({
      ...overview,
      splits: [],
      periodRatings: [],
      withheld: ["splits", "periodRatings"],
    }));
    expect(await table("Metered periods")).toEqual([
      ["meter-7", "2026-12", "150", "Not visible to your role"],
    ]);
  });

  it("shows a refusal with a retry instead of an empty business", async () => {
    let allowed = false;
    show("reservations", () =>
      allowed ? Promise.resolve(overview) : refused(),
    );
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Your role does not permit this action");
    expect(screen.queryByText("No records yet.")).toBeNull();
    expect(await screen.findByText("Not loaded")).toBeInTheDocument();
    allowed = true;
    fireEvent.click(within(alert).getByRole("button", { name: "Try again" }));
    expect(await table("Machines")).toEqual([["crane-1", "3 device"]]);
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("ModularCommerceManager", () => {
  const manager = (
    answer: () => Promise<unknown>,
    selectBusinessModel = () => {},
  ) =>
    render(
      <LocaleProvider>
        <ModularCommerceManager
          request={
            ((path: string) =>
              path === "/api/merchant/commerce/overview"
                ? answer()
                : Promise.resolve({
                    models: [model("rental", "1.0.0", "loan_and_return")],
                  })) as never
          }
          focusedModelId="rental"
          selectBusinessModel={selectBusinessModel}
          activeModels={(published) => <p>{published.length} published</p>}
        />
      </LocaleProvider>,
    );

  it("shows a refused overview instead of counting zero records", async () => {
    let allowed = false;
    manager(() => (allowed ? Promise.resolve(overview) : refused()));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "The business overview could not be loaded",
    );
    expect(alert).toHaveTextContent("Your role does not permit this action");
    const workspace = screen.getByRole("region", {
      name: "Generated model workspace",
    });
    expect(
      await within(workspace).findByText("Not loaded"),
    ).toBeInTheDocument();
    expect(within(workspace).queryByText("0")).toBeNull();
    expect(screen.getByText("1 published")).toBeInTheDocument();
    allowed = true;
    fireEvent.click(within(alert).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
    expect(within(workspace).getByText("1")).toBeInTheDocument();
  });

  it("previews a listed model everywhere in Studio and names lists the role leaves out", async () => {
    const select = vi.fn();
    manager(
      async () => ({ ...overview, splits: [], withheld: ["splits"] }),
      select,
    );
    expect(
      await screen.findByText(/Your role does not include every list/),
    ).toBeInTheDocument();
    const row = screen
      .getAllByRole("listitem")
      .find((item) => item.textContent!.startsWith("crane-fleet@1.0.0"))!;
    fireEvent.click(within(row).getByRole("button"));
    expect(select).toHaveBeenCalledWith("crane-fleet", false);
  });
});
