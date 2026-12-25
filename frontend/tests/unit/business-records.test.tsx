/** Record lists of the business models: exact totals, filters, only the steps the server offers, and every end a step can have. */
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { minorUnitDigits } from "../../src/kit/api";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { offerErrors } from "../../src/shared/i18n/offer-errors-i18n";
import { recordErrors } from "../../src/shared/i18n/record-errors-i18n";
import { clearPinnedView } from "../../src/shared/grid/pinned-view";
import RecordDirectory from "../../../components/orders/ui/admin/modular/RecordDirectory";
import { openRecords } from "../../../components/orders/ui/admin/modular/record-view";
import {
  offerRoute,
  presets,
  recordStates,
  stepArguments,
  type Offer,
  type RecordKind,
} from "../../../components/orders/ui/admin/modular/record-lists";
import { minorAmount } from "../../src/shared/money/typed-values";

const handBack: Offer = {
  id: "return_clean",
  operation: "commerce.rentals.transition",
  arguments: { id: "r-1", revision: 2, action: "return_clean" },
  fields: [],
};
const damaged: Offer = {
  id: "claim_damage",
  operation: "commerce.rentals.transition",
  arguments: { id: "r-1", revision: 2, action: "claim_damage" },
  fields: [
    {
      name: "damageMinor",
      entry: "money",
      required: true,
      min: 1,
      max: 5000,
      currency: "EUR",
    },
  ],
};
const rental = (id: string, actions: Offer[] = []) => ({
  id,
  orderId: `o-${id}`,
  resourceKey: "crane-1",
  state: "handed_over",
  depositMinor: 5000,
  depositCapturedMinor: 0,
  currency: "EUR",
  startsAt: 1_797_000_000,
  dueAt: 1_797_086_400,
  revision: 2,
  model: { id: "rental", version: "1.0.0" },
  actions,
});
const page = (kind: RecordKind, elements: unknown[], more: object = {}) => ({
  kind,
  total: elements.length,
  elements,
  nextCursor: null,
  orderNumbers: { "o-r-1": "10021" },
  create: [],
  withheld: [],
  ...more,
});
const fail = (status: number | undefined, message: string) =>
  Promise.reject(Object.assign(new Error(message), { status }));

function show(
  kind: RecordKind,
  answer: (path: string, body?: unknown) => unknown,
  props: object = {},
) {
  const request = vi.fn(async (path: string, body?: unknown) =>
    answer(path, body),
  );
  render(
    <LocaleProvider>
      <QueryProvider scope={`${kind}:${Math.random()}`}>
        <RecordDirectory
          kind={kind}
          request={request as never}
          models={[{ id: "rental" }, { id: "own-model", title: "Own model" }]}
          {...props}
        />
      </QueryProvider>
    </LocaleProvider>,
  );
  return request;
}
const filters = async () =>
  fireEvent.click(await screen.findByRole("button", { name: /^Filters/ }));
const lists = (request: ReturnType<typeof show>) =>
  request.mock.calls.filter(([, body]) => body === undefined);

afterEach(clearPinnedView);

describe("record lists", () => {
  it("shows the exact total beside a page and asks the server for the next one", async () => {
    const first = Array.from({ length: 2 }, (_, n) => rental(`r-${n + 1}`));
    const request = show("rentals", (path) =>
      path.includes("after=")
        ? page("rentals", [rental("r-30")], { total: 30 })
        : page("rentals", first, { total: 30, nextCursor: "c1" }),
    );
    expect(await screen.findByText("2 of 30")).toBeInTheDocument();
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/records/rentals?limit=30",
    );
    fireEvent.click(screen.getByRole("button", { name: "Next page" }));
    expect(await screen.findByText("1 of 30")).toBeInTheDocument();
    expect(request).toHaveBeenLastCalledWith(
      "/api/merchant/commerce/records/rentals?limit=30&after=c1",
    );
  });

  it("filters by model and state on the server", async () => {
    const request = show("rentals", () => page("rentals", []));
    await filters();
    fireEvent.change(screen.getByLabelText("Offer"), {
      target: { value: "own-model" },
    });
    await waitFor(() =>
      expect(request).toHaveBeenLastCalledWith(
        "/api/merchant/commerce/records/rentals?limit=30&model=own-model",
      ),
    );
    fireEvent.change(screen.getByLabelText("Status"), {
      target: { value: "damaged" },
    });
    await waitFor(() =>
      expect(request).toHaveBeenLastCalledWith(
        "/api/merchant/commerce/records/rentals?limit=30&model=own-model&state=damaged",
      ),
    );
  });

  it("starts with the filters it was opened with", async () => {
    const select = vi.fn();
    openRecords(select, "rentals", {
      model: "active",
      state: "handed_over",
      endsBefore: "1797086400",
    });
    expect(select).toHaveBeenCalledWith("modularCommerce", "reservations");
    const request = show("rentals", () => page("rentals", []));
    await waitFor(() =>
      expect(request).toHaveBeenLastCalledWith(
        "/api/merchant/commerce/records/rentals?limit=30&model=active&state=handed_over&endsBefore=1797086400",
      ),
    );
    if (!screen.queryByLabelText("Agreed end")) await filters();
    expect(screen.getByLabelText<HTMLSelectElement>("Agreed end").value).toBe(
      "1797086400",
    );
  });

  it("shows a refused list as an error, never as an empty one", async () => {
    let allowed = false;
    show("rentals", () =>
      allowed
        ? page("rentals", [rental("r-1")])
        : fail(403, "Your role does not permit this action"),
    );
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Your role does not permit this action",
    );
    expect(screen.queryByText("0 of 0")).toBeNull();
    expect(screen.queryByText("No matching entries")).toBeNull();
    allowed = true;
    fireEvent.click(
      screen.getAllByRole("button", { name: /Try again|Refresh/ })[0]!,
    );
    expect(await screen.findByText("1 of 1")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("offers exactly the steps the server names and opens the order by its number", async () => {
    const onOrder = vi.fn();
    show(
      "rentals",
      () => page("rentals", [rental("r-1", [handBack]), rental("r-2")]),
      { onOrder },
    );
    await screen.findByText("2 of 2");
    expect(
      screen.getAllByRole("group", { name: /^Next steps/ }).flatMap((group) =>
        within(group)
          .getAllByRole("button")
          .map((button) => button.getAttribute("aria-label")),
      ),
    ).toEqual(["Take back: crane-1, 10021"]);
    // An order the answer does not name is no link.
    expect(screen.getByText("o-r-2").closest("button")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open order 10021" }));
    expect(onOrder).toHaveBeenCalledWith("o-r-1");
  });
});

describe("a step on a record", () => {
  const button = (name: string | RegExp) =>
    screen.getByRole("button", { name });
  const open = async (label: string | RegExp) => {
    fireEvent.click(await screen.findByRole("button", { name: label }));
    return screen.getByRole("dialog");
  };

  it("runs with the arguments of the chosen record only after the member confirms", async () => {
    let returned = false;
    const request = show("rentals", (_path, body) => {
      if (body) {
        returned = true;
        return { rental: {} };
      }
      return page("rentals", [
        rental("r-1", returned ? [] : [handBack]),
        rental("r-2"),
      ]);
    });
    const dialog = await open("Take back: crane-1, 10021");
    expect(within(dialog).getByRole("heading")).toHaveTextContent(
      "Take back: crane-1, 10021",
    );
    expect(lists(request)).toHaveLength(request.mock.calls.length);
    fireEvent.click(button("Confirm"));
    expect(
      await screen.findByText("Done: Take back (crane-1, 10021)"),
    ).toBeInTheDocument();
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/rentals/transition",
      { id: "r-1", revision: 2, action: "return_clean" },
    );
    expect(screen.queryByRole("dialog")).toBeNull();
    await waitFor(() =>
      expect(
        screen.queryByRole("button", {
          name: "Take back: crane-1, 10021",
        }),
      ).toBeNull(),
    );
  });

  it("leaves everything alone when the member cancels", async () => {
    const request = show("rentals", () =>
      page("rentals", [rental("r-1", [handBack])]),
    );
    await open("Take back: crane-1, 10021");
    fireEvent.click(button("Cancel"));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(lists(request)).toHaveLength(request.mock.calls.length);
  });

  it("asks for an exact amount within the bounds the server names", async () => {
    const request = show("rentals", (_path, body) =>
      body ? {} : page("rentals", [rental("r-1", [damaged])]),
    );
    await open(/^Report damage/);
    const amount = screen.getByLabelText(/\(EUR\)/);
    fireEvent.click(button("Confirm"));
    expect(amount).toHaveAttribute("aria-invalid", "true");
    for (const wrong of ["60", "0", "1.234", "ten"]) {
      fireEvent.change(amount, { target: { value: wrong } });
      fireEvent.click(button("Confirm"));
      expect(amount).toHaveAttribute("aria-invalid", "true");
    }
    expect(lists(request)).toHaveLength(request.mock.calls.length);
    fireEvent.change(amount, { target: { value: "12,50" } });
    fireEvent.click(button("Confirm"));
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/rentals/transition",
        {
          id: "r-1",
          revision: 2,
          action: "claim_damage",
          damageMinor: 1250,
        },
      ),
    );
  });

  it.each([
    ["en-GB", "Report damage", "Confirm"],
    ["de-DE", "Schaden erfassen", "Bestätigen"],
    ["es-ES", "Registrar daño", "Confirmar"],
    ["fr-FR", "Signaler un dommage", "Confirmer"],
  ])(
    "records damage without a deposit in %s and asks for no amount",
    async (locale, step, confirm) => {
      localStorage.setItem("rac-locale", locale);
      const request = show("rentals", (_path, body) =>
        body
          ? {}
          : page("rentals", [
              {
                ...rental("r-1", [{ ...damaged, fields: [] }]),
                depositMinor: 0,
              },
            ]),
      );
      const dialog = await open(new RegExp(`^${step}`));
      expect(within(dialog).queryByRole("textbox")).toBeNull();
      fireEvent.click(button(confirm));
      await waitFor(() =>
        expect(request).toHaveBeenCalledWith(
          "/api/merchant/commerce/rentals/transition",
          { id: "r-1", revision: 2, action: "claim_damage" },
        ),
      );
    },
  );

  it.each([
    [409, "Nothing was recorded", true],
    [400, "Nothing was recorded", false],
    [500, "The answer did not arrive. The step may have been recorded.", false],
    [
      undefined,
      "The answer did not arrive. The step may have been recorded.",
      false,
    ],
  ])(
    "says what a refusal with status %s means",
    async (status, title, blocked) => {
      show("rentals", (_path, body) =>
        body
          ? fail(status, "What the server said")
          : page("rentals", [rental("r-1", [handBack])]),
      );
      await open("Take back: crane-1, 10021");
      fireEvent.click(button("Confirm"));
      const alert = await screen.findByRole("alert");
      expect(alert).toHaveTextContent(title);
      expect(alert).toHaveTextContent("What the server said");
      expect(screen.queryByText(/^Done:/)).toBeNull();
      expect(button("Confirm").hasAttribute("disabled")).toBe(blocked);
      const reload = screen.queryByRole("button", {
        name: "Load the current record",
      });
      if (status === 400) return expect(reload).toBeNull();
      fireEvent.click(reload!);
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(await screen.findByText("1 of 1")).toBeInTheDocument();
    },
  );

  it("cannot take a step this Studio does not know", async () => {
    const request = show("rentals", () =>
      page("rentals", [
        rental("r-1", [
          { ...handBack, id: "teleport", operation: "commerce.rentals.beam" },
        ]),
      ]),
    );
    await open(/^teleport/);
    expect(screen.getByRole("alert")).toHaveTextContent(
      "This Studio does not know this step yet",
    );
    expect(button("Confirm")).toBeDisabled();
    expect(lists(request)).toHaveLength(request.mock.calls.length);
  });
});

describe("payouts", () => {
  const release: Offer = {
    id: "release",
    operation: "commerce.splits.release",
    arguments: { orderId: "o-1", partyId: "trader-a", revision: 1 },
    fields: [],
  };
  const split = {
    orderId: "o-1",
    currency: "EUR",
    currencyScale: 2,
    grossMinor: 10000,
    refundedMinor: 0,
    state: "open",
    revision: 1,
    model: { id: "marketplace", version: "1.0.0" },
    actions: [],
    shares: [
      {
        partyId: "trader-a",
        role: "executor",
        shareMinor: 7500,
        refundedMinor: 0,
        released: false,
        state: "open",
        actions: [release],
      },
      {
        partyId: "platform",
        role: "platform",
        shareMinor: 2500,
        refundedMinor: 0,
        released: false,
        state: "own",
        actions: [],
      },
    ],
  };

  it("releases the share of one partner and sends no claim about the provider", async () => {
    const request = show("splits", (_path, body) =>
      body
        ? { released: true }
        : page("splits", [split], {
            payoutProvider: true,
            orderNumbers: { "o-1": "10022" },
          }),
    );
    fireEvent.click(
      await screen.findByRole("button", { name: /^Release.*trader-a$/ }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/splits/release",
        { orderId: "o-1", partyId: "trader-a", revision: 1 },
      ),
    );
    const row = screen.getAllByRole("row").at(-1)!;
    expect(row).toHaveTextContent("€75.00");
    expect(row).toHaveTextContent("€25.00");
  });

  it("names the companies and the shop itself, and keeps a reference nobody has a name for", async () => {
    const shares = ["trader-a", "own-shop", "someone"].map((partyId) => ({
      ...split.shares[1],
      partyId,
      actions: [{ ...release, arguments: { ...release.arguments, partyId } }],
    }));
    const request = vi.fn(async (path: string, _body?: unknown) =>
      path === "/api/b2b/companies"
        ? {
            companies: [
              { id: "trader-a", data: { name: { "en-GB": "Trader Ltd" } } },
            ],
          }
        : page("splits", [{ ...split, shares }], { payoutProvider: true }),
    );
    const list = (
      <LocaleProvider>
        <QueryProvider scope={String(Math.random())}>
          <StudioContext.Provider
            value={
              { workspace: "own-shop", workspaceName: "Our own shop" } as never
            }
          >
            <RecordDirectory kind="splits" request={request as never} />
          </StudioContext.Provider>
        </QueryProvider>
      </LocaleProvider>
    );
    render(list);
    await screen.findByText("Trader Ltd");
    expect(
      screen
        .getAllByRole("listitem")
        .map((part) => part.querySelector("strong")!.textContent),
    ).toEqual(["Trader Ltd", "Our own shop", "someone"]);
    expect(
      screen.getByRole("button", { name: /^Release.*Trader Ltd$/ }),
    ).toBeInTheDocument();
    expect(screen.queryByText(/trader-a/)).toBeNull();
  });

  it("shows what refunds took from each share, also when a partner has two", async () => {
    const [seller] = split.shares;
    const shares = [
      { ...seller, shareMinor: 6000, refundedMinor: 3000 },
      { ...seller, shareMinor: 4000, refundedMinor: 2000, actions: [] },
    ];
    show("splits", () =>
      page("splits", [
        { ...split, refundedMinor: 5000, shares },
        {
          ...split,
          orderId: "o-2",
          state: "refunded",
          refundedMinor: 10000,
          shares: [
            {
              ...seller,
              shareMinor: 10000,
              refundedMinor: 10000,
              state: "refunded",
              actions: [],
            },
          ],
        },
      ]),
    );
    const parts = await screen.findAllByRole("listitem");
    expect(parts.map((part) => part.textContent)).toEqual([
      expect.stringMatching(/€60\.00.*€30\.00 refunded.*Open.*Release/),
      expect.stringMatching(/€40\.00.*€20\.00 refunded.*Open$/),
      expect.stringMatching(/€100\.00.*€100\.00 refunded.*Refunded$/),
    ]);
    expect(screen.getAllByRole("button", { name: /^Release/ })).toHaveLength(1);
  });

  it("says of the shop's own share that it stays, of others that they wait or were paid, and what has to come back", async () => {
    const [seller, own] = split.shares;
    show("splits", () =>
      page("splits", [
        {
          ...split,
          state: "released",
          shares: [
            { ...seller, released: true, state: "released", actions: [] },
            own,
          ],
        },
        {
          ...split,
          orderId: "o-2",
          shares: [{ ...seller, actions: [] }, own],
        },
        // Refunds after the payout took the whole amount: nothing of it stays, and the partner owes the share back.
        {
          ...split,
          orderId: "o-3",
          state: "to_recover",
          refundedMinor: split.grossMinor,
          shares: [
            {
              ...seller,
              released: true,
              state: "to_recover",
              refundedMinor: 7500,
              owedBackMinor: 7500,
              actions: [],
            },
            { ...own, refundedMinor: own.shareMinor },
          ],
        },
      ]),
    );
    const parts = await screen.findAllByRole("listitem");
    expect(parts.map((part) => part.textContent)).toEqual([
      expect.stringMatching(/Released$/),
      expect.stringMatching(/Stays with you$/),
      expect.stringMatching(/Open$/),
      expect.stringMatching(/Stays with you$/),
      expect.stringMatching(
        /Paid out, refund to recover.*€75\.00 to be paid back$/,
      ),
      expect.stringMatching(/Refunded$/),
    ]);
  });

  const recover: Offer = {
    id: "recover",
    operation: "commerce.splits.recover",
    arguments: { id: "r-1", orderId: "o-1", partyId: "trader-a", revision: 4 },
    fields: [
      {
        name: "amountMinor",
        entry: "money",
        required: true,
        min: 1,
        max: 2500,
        currency: "EUR",
        value: 2500,
      },
      { name: "reference", entry: "text", required: false },
    ],
  };

  it("records what a partner paid back, at most what is owed, and says who recorded the amounts before", async () => {
    const [seller, own] = split.shares;
    const request = show("splits", (_path, body) =>
      body
        ? { recorded: true }
        : page("splits", [
            {
              ...split,
              state: "to_recover",
              shares: [
                {
                  ...seller,
                  released: true,
                  state: "to_recover",
                  refundedMinor: 5000,
                  owedBackMinor: 2500,
                  repaidMinor: 2500,
                  repayments: [
                    {
                      amountMinor: 1500,
                      recordedAt: 1_797_000_000,
                      reference: "Bank 12",
                      recordedBy: "u-1",
                      recordedByName: "Mia Berg",
                    },
                    {
                      amountMinor: 1000,
                      recordedAt: 1_796_900_000,
                      setOffAgainst: "o-9",
                      setOffNumber: "10031",
                      recordedBy: "operator",
                    },
                  ],
                  actions: [recover],
                },
                own,
              ],
            },
          ]),
    );
    const [share] = await screen.findAllByRole("listitem");
    expect(share).toHaveTextContent("€25.00 to be paid back");
    expect(share).toHaveTextContent("€25.00 came back");
    expect(share).toHaveTextContent(
      /€15\.00 on .*, recorded by Mia Berg\. Reference: Bank 12/,
    );
    expect(share).toHaveTextContent(
      /€10\.00 on .*, recorded by System \/ unknown author\. Set off against the payout for order 10031\./,
    );
    fireEvent.click(
      screen.getByRole("button", { name: /^Record repayment.*trader-a$/ }),
    );
    const amount = screen.getByRole("textbox", { name: /^Amount/ });
    expect(amount).toHaveValue("25.00");
    fireEvent.change(amount, { target: { value: "25.01" } });
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    expect(
      await screen.findByText(/Allowed: €0\.01 to €25\.00/),
    ).toBeInTheDocument();
    fireEvent.change(amount, { target: { value: "10.50" } });
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/splits/recover",
        { ...recover.arguments, amountMinor: 1050 },
      ),
    );
  });

  it("names the share, the set-off and what is left to pay before a set-off can be confirmed", async () => {
    const [seller, own] = split.shares;
    const setOff: Offer = {
      ...release,
      id: "setOff",
      arguments: { ...release.arguments, setOffMinor: 3000 },
    };
    let answer: (value: unknown) => void = () => {};
    const request = show("splits", (_path, body) => {
      if (!body)
        return page("splits", [
          {
            ...split,
            shares: [{ ...seller, actions: [release, setOff] }, own],
          },
        ]);
      return (body as { preview?: boolean }).preview
        ? new Promise((done) => (answer = done))
        : { released: true };
    });
    fireEvent.click(
      await screen.findByRole("button", {
        name: /^Pay out and set off.*trader-a$/,
      }),
    );
    expect(screen.getByRole("button", { name: "Confirm" })).toBeDisabled();
    const route = "/api/merchant/commerce/splits/release";
    await waitFor(() =>
      expect(
        request.mock.calls.map(([path, body]) => [path, body]),
      ).toContainEqual([route, { ...setOff.arguments, preview: true }]),
    );
    answer({
      currency: "EUR",
      shareMinor: 7500,
      setOffMinor: 3000,
      releasedMinor: 4500,
      setOff: [
        {
          orderId: "o-7",
          orderNumber: "10007",
          amountMinor: 2000,
          owedMinor: 0,
        },
        {
          orderId: "o-8",
          orderNumber: null,
          amountMinor: 1000,
          owedMinor: 400,
        },
      ],
    });
    const dialog = await screen.findByRole("dialog");
    await within(dialog).findByText("Share of the partner: €75.00.");
    expect(dialog).toHaveTextContent(
      "€20.00 is deducted for order 10007. That settles the debt.",
    );
    expect(dialog).toHaveTextContent(
      "€10.00 is deducted for order o-8. €4.00 stays owed.",
    );
    expect(dialog).toHaveTextContent("You pay the partner €45.00.");
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(route, setOff.arguments),
    );
  });

  it("names an agreement as its offer was called when it was sold", async () => {
    const agreement = (id: string, title?: string) => ({
      agreementId: id,
      orderId: null,
      status: "active",
      openObligations: 0,
      createdAt: 1_797_000_000,
      model: { id: "rental", version: "1.0.0", title },
      actions: [],
    });
    show("agreements", () =>
      page("agreements", [agreement("a-1", "Workshop day"), agreement("a-2")]),
    );
    await screen.findByText(/^Workshop day/);
    const [, named, plain] = screen.getAllByRole("row");
    expect(named).toHaveTextContent("Workshop day (1.0.0)");
    expect(plain).toHaveTextContent("Rental & handover (1.0.0)");
  });

  it("explains missing payouts when the server names no provider", async () => {
    show("splits", () =>
      page(
        "splits",
        [{ ...split, shares: [{ ...split.shares[0], actions: [] }] }],
        { payoutProvider: false },
      ),
    );
    expect(
      await screen.findByText(/no connected payment provider can pay partners/),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Release/ })).toBeNull();
  });
});

describe("the other lists", () => {
  it("withholds amounts of metered periods and shows what is not billed yet", async () => {
    const usage = (
      periodKey: string,
      state: string,
      priced = true,
      closedBy: string | null = null,
    ) => ({
      subscriptionId: "meter-7",
      periodKey,
      state,
      totalUnits: 150,
      meterUnit: "kWh",
      meters: [{ source: "main", unit: "kWh", units: 150 }],
      positions: null,
      priced,
      closedBy,
      totalMinor: null,
      currency: null,
      model: null,
      actions: [],
    });
    show("usage", () =>
      page(
        "usage",
        [
          usage("2026-11", "rated", true, "shop"),
          usage("2026-12", "open"),
          usage("2026-10", "open", false),
          usage("2026-09", "rated", true, "member"),
        ],
        { withheld: ["amounts"] },
      ),
    );
    await waitFor(() => expect(screen.getAllByText("150 kWh")).toHaveLength(4));
    const [rated, open, unpriced, byHand] = screen.getAllByRole("row").slice(1);
    expect(rated).toHaveTextContent("Closed by the shop itself");
    expect(byHand).toHaveTextContent("Closed by a member");
    expect(open).not.toHaveTextContent("Closed by");
    expect(rated).toHaveTextContent("Not visible to your role");
    expect(open).toHaveTextContent("Not billed yet");
    expect(unpriced).toHaveTextContent("No tariff agreed");
  });

  it("names the order a metered period belongs to by its number and opens it", async () => {
    const period = (subscriptionId: string) => ({
      subscriptionId,
      periodKey: "2026-12",
      state: "open",
      totalUnits: 31,
      meterUnit: "hour",
      meters: [],
      positions: null,
      priced: true,
      closedBy: null,
      totalMinor: null,
      currency: null,
      model: null,
      actions: [
        {
          id: "rate",
          operation: "commerce.metering.rate",
          arguments: {},
          fields: [],
        },
      ],
    });
    const onOrder = vi.fn();
    const request = show(
      "usage",
      () =>
        page("usage", [period("8798cac518564c24"), period("Workshop unit 7")], {
          orderNumbers: { "8798cac518564c24": "10044" },
        }),
      { onOrder },
    );
    fireEvent.click(await screen.findByRole("button", { name: /10044$/ }));
    expect(onOrder).toHaveBeenCalledWith("8798cac518564c24");
    expect(screen.getByText("Workshop unit 7")).toBeInTheDocument();
    // The unit follows its number and agrees with it.
    expect(screen.getAllByText("31 hours")).toHaveLength(2);
    expect(
      screen.getByRole("button", {
        name: /^Bill the period.*10044, December 2026$/,
      }),
    ).toBeInTheDocument();
    expect(screen.queryByText(/8798cac518564c24/)).toBeNull();
    // Only a list with shares asks for the companies.
    expect(request.mock.calls.map(([path]) => path)).not.toContain(
      "/api/b2b/companies",
    );
  });

  it("shows each meter of a period by itself and what each tariff line charged", async () => {
    show("usage", () =>
      page("usage", [
        {
          subscriptionId: "meter-7",
          periodKey: "2026-11",
          state: "rated",
          totalUnits: 152,
          meterUnit: null,
          meters: [
            { source: "main", unit: "kWh", units: 150 },
            { source: "cooling", unit: "m³", units: 2 },
          ],
          positions: [
            { key: "power", unit: "kWh", units: 150, totalMinor: 4500 },
            { key: "water", unit: "m³", units: 2, totalMinor: 900 },
          ],
          priced: true,
          totalMinor: 5400,
          currency: "EUR",
          model: null,
          actions: [],
        },
      ]),
    );
    const meters = await screen.findAllByRole("listitem");
    expect(meters.map((one) => one.textContent)).toEqual([
      "150\u00a0kWhmain",
      "2\u00a0m³cooling",
    ]);
    const [period] = screen.getAllByRole("row").slice(1);
    expect(period).toHaveTextContent("€54.00");
    expect(period).toHaveTextContent("150 kWh: €45.00");
    expect(period).toHaveTextContent("2 m³: €9.00");
    expect(period).not.toHaveTextContent("152");
  });

  it("says why a rental needs attention and narrows the list to one reason", async () => {
    const request = show("rentals", () =>
      page("rentals", [
        { ...rental("r-1"), risk: "needed", neededAt: 1_797_090_000 },
        { ...rental("r-2"), risk: null, neededAt: null },
      ]),
    );
    const cell = await screen.findByText("Needed for the next booking");
    expect(cell.parentElement).toHaveTextContent(/Next booking: /);
    expect(screen.getByText("Nothing")).toBeInTheDocument();
    await filters();
    fireEvent.change(screen.getByLabelText("To watch"), {
      target: { value: "overdue" },
    });
    await waitFor(() =>
      expect(request).toHaveBeenLastCalledWith(
        "/api/merchant/commerce/records/rentals?limit=30&risk=overdue",
      ),
    );
  });

  it.each([
    [
      "entitlements",
      {
        id: "e-1",
        orderId: "o-r-1",
        subjectId: "gym",
        holderId: "h-1",
        state: "active",
        usedCount: 2,
        maxUses: 5,
        validUntil: null,
      },
      ["gym", "h-1", "10021", "2 / 5", "Active", "Open-ended"],
    ],
    [
      "reservations",
      {
        id: "s-1",
        orderId: null,
        resourceKey: "crane-1",
        startsAt: 1_797_000_000,
        endsAt: 1_797_086_400,
        quantity: 1,
        state: "tentative",
        heldUntil: Date.UTC(2099, 5, 15, 9) / 1000,
      },
      ["crane-1", "Not ordered yet", "Held", "until Mon, 15 June 2099"],
    ],
    [
      "pools",
      { resourceKey: "crane-1", totalCapacity: 3, unit: "device" },
      ["crane-1", "3 device"],
    ],
    [
      "agreements",
      {
        agreementId: "agr-1",
        modelId: "services",
        modelVersion: "1.0.0",
        orderId: "o-r-1",
        openObligations: 2,
        status: "open",
      },
      ["10021", "2", "Open"],
    ],
    [
      // A right is named by its readable end, a guest as one, and a date in another year with its year.
      "entitlements",
      {
        id: "e-2",
        orderId: "o-r-1",
        subjectId: "orders:entitlement:member_tier",
        holderId: "cart:7ab48c",
        state: "active",
        usedCount: 0,
        maxUses: null,
        validUntil: Date.UTC(2099, 5, 15) / 1000,
      },
      ["member_tier", "Ordered as a guest", "15 June 2099"],
    ],
    [
      // The product and the person have names; the references behind them say nothing to anybody.
      "entitlements",
      {
        id: "e-3",
        orderId: "o-r-1",
        subjectId: "orders:entitlement:member_tier",
        title: "Hall pass",
        holderId: "0c37ac1f0c37ac1f0c37ac1f0c37ac1f",
        holderName: "Rosa Keller",
        state: "active",
        usedCount: 0,
        maxUses: null,
        validUntil: null,
      },
      ["Hall pass", "Rosa Keller"],
    ],
    [
      // Who may not read customers learns that there is one, not a number for it.
      "entitlements",
      {
        id: "e-4",
        orderId: "o-r-1",
        subjectId: "gym",
        holderId: "0c37ac1f0c37ac1f0c37ac1f0c37ac1f",
        state: "active",
        usedCount: 0,
        maxUses: null,
        validUntil: null,
      },
      ["gym", "Customer"],
    ],
  ] as [RecordKind, object, string[]][])(
    "lists %s with the words of the shop",
    async (kind, record, words) => {
      show(kind, () => page(kind, [{ ...record, model: null, actions: [] }]));
      await screen.findByText("1 of 1");
      const row = screen.getAllByRole("row")[1]!;
      for (const word of words) expect(row).toHaveTextContent(word);
      expect(row).not.toHaveTextContent("0c37ac1f");
    },
  );

  it("adds a record from the form the server offers", async () => {
    const reserve: Offer = {
      id: "reserve",
      operation: "commerce.capacity.reserve",
      arguments: { id: "new-1", resourceKey: "crane-1" },
      fields: [
        { name: "startsAt", entry: "moment", required: true },
        { name: "endsAt", entry: "moment", required: true },
        { name: "quantity", entry: "count", required: true, min: 1, value: 1 },
      ],
    };
    const onChange = vi.fn();
    const request = show(
      "reservations",
      (_path, body) =>
        body ? {} : page("reservations", [], { create: [reserve] }),
      { onChange },
    );
    fireEvent.click(
      await screen.findByRole("button", { name: /: Reservations/ }),
    );
    fireEvent.change(screen.getByLabelText(/^Start/), {
      target: { value: "2026-12-24T10:00" },
    });
    fireEvent.change(screen.getByLabelText(/^End/), {
      target: { value: "2026-12-25T10:00" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(onChange).toHaveBeenCalledOnce());
    const start = new Date("2026-12-24T10:00").getTime() / 1000;
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/capacity/reserve",
      {
        id: "new-1",
        resourceKey: "crane-1",
        startsAt: start,
        endsAt: start + 86_400,
        quantity: 1,
      },
    );
  });
});

describe("the arguments of a step", () => {
  it("keeps amounts exact in the digits of their currency", () => {
    expect(["EUR", "JPY", "KWD"].map(minorUnitDigits)).toEqual([2, 0, 3]);
    expect(minorAmount("0.29", 2)).toBe(29);
    expect(minorAmount("1234567.89", 2)).toBe(123456789);
    expect(minorAmount("5", 0)).toBe(5);
    expect(minorAmount("5.5", 0)).toBeUndefined();
    expect(minorAmount("1.005", 2)).toBeUndefined();
    expect(minorAmount("-1", 2)).toBeUndefined();
  });

  it("places values where the server expects them and leaves an empty optional one out", () => {
    const offer: Offer = {
      id: "record",
      operation: "commerce.splits.record",
      arguments: { split: { orderId: "o-1" } },
      fields: [
        {
          name: "split.shares",
          entry: "shares",
          required: true,
          max: 10000,
          currency: "EUR",
        },
        { name: "note", entry: "text", required: false },
      ],
    };
    const entered = presets(offer);
    expect(stepArguments(offer, entered).problems).toEqual({
      "split.shares": "required",
    });
    const share = (partyId: string, amount: string) => ({
      partyId,
      role: "executor",
      amount,
    });
    const problem = (...shares: ReturnType<typeof share>[]) =>
      stepArguments(offer, { ...entered, "split.shares": shares }).problems?.[
        "split.shares"
      ];
    expect(problem(share("a", "75"), share("b", "24.99"))).toBe("sharesSum");
    expect(problem(share("a", "75"), share("a", "25"))).toBe("invalid");
    expect(problem(share("", "100"))).toBe("invalid");
    expect(
      stepArguments(offer, {
        ...entered,
        "split.shares": [share("a", "75"), share("b", "25")],
      }).body,
    ).toEqual({
      split: {
        orderId: "o-1",
        shares: [
          {
            partyId: "a",
            role: "executor",
            obligationId: "a",
            shareMinor: 7500,
          },
          {
            partyId: "b",
            role: "executor",
            obligationId: "b",
            shareMinor: 2500,
          },
        ],
      },
    });
    // The offer itself stays as the server sent it.
    expect(offer.arguments).toEqual({ split: { orderId: "o-1" } });
  });

  it("names a route only for operations of records", () => {
    expect(offerRoute(handBack)).toBe(
      "/api/merchant/commerce/rentals/transition",
    );
    expect(
      offerRoute({ ...handBack, operation: "orders.delete" }),
    ).toBeUndefined();
  });
});

describe("words", () => {
  it("knows every refusal it explains from the server's own source", () => {
    const root = resolve(process.cwd(), "..");
    const server = [
      "src/modular_commerce.rs",
      ...[
        "src/modular_commerce",
        "crates/kernel/src",
        ...[
          "checkout",
          "orders",
          "inventory",
          "pricing",
          "payments",
          "shop",
        ].map((name) => `components/${name}/src`),
      ].flatMap((folder) =>
        readdirSync(resolve(root, folder), { recursive: true })
          .filter((file) => String(file).endsWith(".rs"))
          .map((file) => `${folder}/${String(file)}`),
      ),
    ]
      .map((file) => readFileSync(resolve(root, file), "utf8"))
      .join("\n");
    // How much a cart may hold is filled into one sentence.
    const written = (refusal: string) =>
      refusal
        .replace(/^One (cart or buyer|visitor) can hold/, "{} can hold")
        .replace(/\b\d+ (reservations|places)/g, "{} $1");
    for (const refusal of Object.keys({ ...recordErrors, ...offerErrors }))
      expect(server, refusal).toContain(`"${written(refusal)}"`);
    // And every reason for which a published offer is not sold has its words.
    const sale = readFileSync(
      resolve(root, "src/modular_commerce/sale.rs"),
      "utf8",
    );
    const reasons = [...sale.matchAll(/const \w+: &str =\s*"([^"]+)";/g)].map(
      ([, reason]) => reason,
    );
    expect(reasons.length).toBeGreaterThan(10);
    expect(reasons.filter((reason) => !(reason! in offerErrors))).toEqual([]);
  });

  it.each(["en", "de", "fr", "es"])(
    "names every state a list can be narrowed to in %s",
    async (locale) => {
      localStorage.setItem("rac-locale", locale);
      try {
        for (const kind of Object.keys(recordStates) as RecordKind[]) {
          const { unmount } = render(
            <LocaleProvider>
              <QueryProvider scope={`${kind}:${locale}`}>
                <RecordDirectory
                  kind={kind}
                  request={(async () => page(kind, [])) as never}
                />
              </QueryProvider>
            </LocaleProvider>,
          );
          if (recordStates[kind].length)
            fireEvent.click(
              document.querySelector(".agent-grid-tools > button")!,
            );
          for (const state of recordStates[kind]) {
            const option = document.querySelector(`option[value="${state}"]`);
            expect(
              option?.textContent,
              `${locale} ${kind} ${state}`,
            ).toBeTruthy();
            expect(option!.textContent).not.toBe(state);
          }
          unmount();
        }
      } finally {
        localStorage.removeItem("rac-locale");
      }
    },
  );
});
