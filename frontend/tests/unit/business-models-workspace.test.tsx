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
import BusinessObjectsView, {
  type RecordsViewId,
} from "../../../components/orders/ui/admin/modular/BusinessObjectsView";
import ModularCommerceManager from "../../../components/orders/ui/admin/modular/ModularCommerceManager";
import type { OverviewData } from "../../../components/orders/ui/admin/modular/business-overview";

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
  totals: {
    rentals: 30,
    reservations: 4,
    pools: 1,
    entitlements: 0,
    usage: 2,
    agreements: 7,
  },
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
    // The shop sells 1.0.0 and has published 2.0.0.
    {
      ...model("crane-fleet", "1.0.0", "loan_and_return"),
      latestVersion: "2.0.0",
    },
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

  it("says that customers do not see a ticked model nobody can buy, and what is missing", async () => {
    const lacking = [
      { lineId: "rental-line", lacks: "product" as const, named: "rental" },
      { lineId: "rental-line", lacks: "place" as const, named: "rental" },
    ];
    const show = (buyable: boolean) =>
      render(
        <LocaleProvider>
          <ActiveBusinessModels
            request={
              vi.fn(async () => ({
                data: {
                  activeBusinessModels: [{ id: "rental", version: "1.0.0" }],
                },
                revision: 7,
              })) as never
            }
            published={[
              { ...published[0]!, buyable, missing: buyable ? [] : lacking },
              // Not ticked, so nothing is missing for a customer.
              {
                ...model("services", "1.0.0", "provide_service"),
                buyable: false,
              },
            ]}
            canWrite
            onSaved={() => {}}
          />
        </LocaleProvider>,
      );
    const view = show(false);
    expect(
      await screen.findByText("Customers do not see this yet. Still missing:"),
    ).toBeInTheDocument();
    expect(
      screen.getAllByRole("listitem").map((item) => item.textContent),
    ).toEqual([
      "a product that sets the price (Lend and take back)",
      "“rental” in the list “To lend and to book”, with how many there are",
    ]);
    view.unmount();
    show(true);
    await screen.findByRole("checkbox", { name: /Rental & handover/ });
    expect(screen.queryByText(/Customers do not see this yet/)).toBeNull();
  });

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
  const models = {
    models: [
      model("rental", "1.0.0", "loan_and_return"),
      model("usage-billing", "1.0.0", "meter_usage"),
    ],
  };
  const show = (
    view: RecordsViewId,
    answer: (path: string, body?: unknown) => unknown = () => models,
    props: object = {},
  ) => {
    const request = vi.fn(async (path: string, body?: unknown) => {
      const kind = /\/records\/(\w+)/.exec(path)?.[1];
      return kind
        ? {
            kind,
            total: 0,
            elements: [],
            nextCursor: null,
            orderNumbers: {},
            create: [],
            withheld: [],
          }
        : answer(path, body);
    });
    render(
      <LocaleProvider>
        <QueryProvider scope={`${view}:${Math.random()}`}>
          <BusinessObjectsView
            view={view}
            request={request as never}
            onOpenWorkspace={() => {}}
            {...props}
          />
        </QueryProvider>
      </LocaleProvider>,
    );
    return request;
  };
  const headings = () =>
    screen
      .getAllByRole("heading", { level: 2 })
      .map((heading) => heading.textContent);

  it.each([
    [
      "reservations",
      ["To lend and to book", "Reservations", "Handovers and returns"],
    ],
    ["metering", ["Usage and bills"]],
    ["access", ["Who has access"]],
    ["agreements", ["Contracts"]],
    ["settlements", ["Partners and payouts"]],
  ] as [RecordsViewId, string[]][])(
    "lists the records of the %s view",
    async (view, expected) => {
      show(view, () => ({ models: [] }));
      await waitFor(() =>
        expect(screen.getAllByText("0 of 0")).toHaveLength(expected.length),
      );
      expect(headings()).toEqual(expected);
    },
  );

  it("shows the promises of its own models and opens their records", async () => {
    const open = vi.fn();
    const request = show("reservations", undefined, { onOpenWorkspace: open });
    expect(
      screen.getByRole("heading", {
        level: 1,
        name: "Lent & reserved",
      }),
    ).toBeInTheDocument();
    expect(await screen.findByText(/Lend and take back/)).toBeInTheDocument();
    expect(screen.queryByText(/Enter and bill the usage/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open the list" }));
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/records/rentals?limit=30&model=rental",
      ),
    );
    fireEvent.click(
      screen.getByRole("button", { name: "Open the full workspace" }),
    );
    expect(open).toHaveBeenCalledOnce();
  });

  it("calls the models by the names of their offers", async () => {
    const lent = ["crane-fleet", "tool-fleet"].map((id) => {
      const { title: _, ...rest } = model(id, "1.0.0", "loan_and_return");
      return rest;
    });
    show("reservations", (path) => ({
      models:
        path === "/store-api/commerce/models"
          ? [{ ...lent[0], title: "Cranes by the day" }]
          : lent,
    }));
    const line = "Lend and take back";
    const offer = await screen.findByText(`Cranes by the day: ${line}`);
    expect(offer.closest("li")).not.toHaveTextContent("crane-fleet");
    // Without a name of its own an offer goes by the ID of its model.
    expect(screen.getByText(`tool-fleet: ${line}`)).toBeInTheDocument();
  });

  it("counts the shop's own offers and leaves out a switched-on model nobody can buy", async () => {
    const own = model("crane-fleet", "1.0.0", "loan_and_return");
    const builtin = model("rental", "1.0.0", "loan_and_return");
    const request = show("reservations", (path) => ({
      models:
        path === "/store-api/commerce/models"
          ? [
              { ...own, title: "Cranes by the day" },
              { ...builtin, buyable: false },
            ]
          : path === "/api/merchant/commerce/models/active"
            ? [builtin]
            : [],
    }));
    expect(await screen.findAllByText(/Lend and take back/)).toHaveLength(1);
    const counted = request.mock.calls
      .map(([path]) => new URLSearchParams(path.split("?")[1]).get("model"))
      .filter(Boolean);
    expect([...new Set(counted)]).toEqual(["crane-fleet"]);
  });

  it("names a failure to load the models with a retry and keeps the records", async () => {
    let allowed = false;
    show("reservations", () => (allowed ? models : refused()));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "The active business models could not be loaded",
    );
    expect(alert).toHaveTextContent("Your role does not permit this action");
    await waitFor(() => expect(screen.getAllByText("0 of 0")).toHaveLength(3));
    allowed = true;
    fireEvent.click(within(alert).getByRole("button", { name: "Try again" }));
    expect(await screen.findByText(/Lend and take back/)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("ModularCommerceManager", () => {
  const manager = (answer: () => Promise<unknown>, props: object = {}) => {
    const request = vi.fn((path: string, _body?: unknown) =>
      path === "/api/merchant/commerce/overview"
        ? answer()
        : path.includes("/records/")
          ? Promise.resolve({ total: 12, elements: [] })
          : Promise.resolve({
              models: [model("rental", "1.0.0", "loan_and_return")],
            }),
    );
    render(
      <LocaleProvider>
        <QueryProvider scope={String(Math.random())}>
          <ModularCommerceManager
            request={request as never}
            focusedModelId="rental"
            activeModels={(published) => <p>{published.length} published</p>}
            {...props}
          />
        </QueryProvider>
      </LocaleProvider>,
    );
    return request;
  };

  it("shows a refused overview instead of counting zero records", async () => {
    let allowed = false;
    manager(() => (allowed ? Promise.resolve(overview) : refused()));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "The business overview could not be loaded",
    );
    expect(alert).toHaveTextContent("Your role does not permit this action");
    expect(
      screen.queryByRole("region", { name: "Records of your shop" }),
    ).toBeNull();
    const workspace = screen.getByRole("region", {
      name: "What is in this offer",
    });
    expect(await within(workspace).findByText("12")).toBeInTheDocument();
    expect(screen.getByText("1 published")).toBeInTheDocument();
    allowed = true;
    fireEvent.click(within(alert).getByRole("button", { name: "Try again" }));
    expect(
      await screen.findByRole("region", { name: "Records of your shop" }),
    ).toHaveTextContent("Handovers and returns: 30");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("counts the shop's records, opens their lists and names the ones the role leaves out", async () => {
    const onOpenRecords = vi.fn();
    manager(async () => overview, { onOpenRecords });
    const records = await screen.findByRole("region", {
      name: "Records of your shop",
    });
    const row = (heading: string) =>
      within(records)
        .getAllByRole("listitem")
        .find((item) => item.textContent!.startsWith(heading))!;
    expect(row("Handovers and returns")).toHaveTextContent("30");
    expect(row("Who has access")).toHaveTextContent("0");
    expect(row("Partners and payouts")).toHaveTextContent(
      "Not visible to your role",
    );
    expect(
      within(row("Partners and payouts")).queryByRole("button"),
    ).toBeNull();
    fireEvent.click(
      screen.getByRole("button", {
        name: "Open the list: Handovers and returns",
      }),
    );
    expect(onOpenRecords).toHaveBeenLastCalledWith("rentals");
    fireEvent.click(
      within(
        screen.getByRole("region", { name: "What is in this offer" }),
      ).getByRole("button"),
    );
    expect(onOpenRecords).toHaveBeenLastCalledWith("rentals", "rental");
  });

  it("previews a published model everywhere in Studio", async () => {
    const select = vi.fn();
    manager(async () => overview, { selectBusinessModel: select });
    const row = (await screen.findAllByRole("listitem")).find((item) =>
      item.textContent!.startsWith("crane-fleet@1.0.0"),
    )!;
    fireEvent.click(within(row).getByRole("button"));
    expect(select).toHaveBeenCalledWith("crane-fleet", false);
  });

  it("starts without any sample value and sends nothing the member did not enter", async () => {
    const request = manager(async () => overview);
    await screen.findByRole("region", { name: "Records of your shop" });
    // The version a new model starts with, and the member's own identity and design in the agent preview below.
    expect(
      screen
        .getAllByRole<HTMLInputElement>("textbox")
        .flatMap((field) => field.value || []),
    ).toEqual(["1.0.0", "@self", "editorial"]);
    for (const name of [
      "Generate 3 brand directions",
      "Compile & persist custom JSON",
    ])
      expect(screen.getByRole("button", { name })).toBeDisabled();
    expect(request.mock.calls.filter(([, body]) => body)).toEqual([]);
  });
});
