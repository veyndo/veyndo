/** What an order still owes on the order page: every state of a step, who owes it, the next action, and an honest failure. */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import { studioRegistry } from "../../src/admin/shell/registry/first-party";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import OrderObligationsPanel, {
  type OrderObligations,
} from "../../../components/orders/ui/admin/modular/OrderObligationsPanel";

const handBack = {
  id: "return_clean",
  operation: "commerce.rentals.transition",
  arguments: { id: "r-1", action: "return_clean", revision: 2 },
  fields: [],
};
const step = (
  nodeKey: string,
  type: string,
  state: string,
  more: object = {},
) => ({
  nodeKey,
  type,
  state,
  debtor: "merchant",
  creditor: "buyer",
  waitsFor: [],
  dueAt: null,
  overdueAt: null,
  record: null,
  actions: [],
  ...more,
});
const owed = (more: Partial<OrderObligations> = {}) =>
  ({
    orderId: "o-1",
    agreed: true,
    model: { id: "rental", version: "1.0.0" },
    open: 3,
    obligations: [
      step("pay", "veyndo:effect:psp.capture", "satisfied", {
        debtor: "psp",
      }),
      step("back", "veyndo:rental:return", "ready", {
        debtor: "buyer",
        creditor: "merchant",
        dueAt: 1_797_086_400,
        overdueAt: 1_797_090_000,
        record: {
          kind: "rentals",
          id: "r-1",
          name: "crane-1",
          state: "handed_over",
        },
        actions: [handBack],
      }),
      step("deposit", "veyndo:rental:deposit.settle", "pending", {
        waitsFor: ["back"],
      }),
      step("ship", "veyndo:obligation:shipment", "ready"),
      step("gone", "veyndo:rental:handover", "cancelled"),
    ],
    create: [],
    withheld: [],
    ...more,
  }) as OrderObligations;

function show(answer: (path: string, body?: unknown) => unknown) {
  const request = vi.fn(async (path: string, body?: unknown) =>
    answer(path, body),
  );
  render(
    <LocaleProvider>
      <QueryProvider scope={String(Math.random())}>
        <StudioContext.Provider value={{ request } as never}>
          <OrderObligationsPanel context={{ orderId: "o-1" }} />
        </StudioContext.Provider>
      </QueryProvider>
    </LocaleProvider>,
  );
  return request;
}
const line = (text: string) =>
  screen.getAllByRole("row").find((row) => within(row).queryByText(text))!;

describe("what an order still owes", () => {
  it("says that it is loading before it says anything about the order", () => {
    show(() => new Promise(() => {}));
    expect(screen.getByText("Open steps are loading …")).toBeInTheDocument();
    expect(screen.queryByText(/is done/)).toBeNull();
  });

  it("shows each open step with its state, party, date and next action", async () => {
    const request = show(() => owed());
    expect(await screen.findByText("Open steps: 3 of 5.")).toBeInTheDocument();
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/orders/o-1/obligations",
    );
    const back = line("Bring it back");
    expect(back).toHaveTextContent("Due now");
    expect(back).toHaveTextContent("Customer");
    expect(back).toHaveTextContent("crane-1 · Handed over");
    expect(back).not.toHaveTextContent("No date");
    expect(back).toHaveTextContent(
      /Overdue; the shop noted it on Sat, 12 December 2026/,
    );
    expect(within(back).getByRole("button")).toHaveAccessibleName(
      "Take back: crane-1",
    );
    const deposit = line("Settle the deposit");
    expect(deposit).toHaveTextContent("Waiting");
    expect(deposit).toHaveTextContent("Waits for: Bring it back");
    expect(deposit).toHaveTextContent("Your business");
    expect(deposit).toHaveTextContent("No date");
    expect(deposit).not.toHaveTextContent("Overdue");
    expect(within(deposit).queryByRole("button")).toBeNull();
    // A step of the delivery is taken with the order's own controls.
    expect(
      screen.getByText("This step is taken in the order below."),
    ).toBeInTheDocument();
    const closed = screen.getByText("Completed steps (2)").closest("details")!;
    expect(closed).toHaveTextContent("Done");
    expect(closed).toHaveTextContent("Cancelled");
    expect(closed).toHaveTextContent("Payment provider");
  });

  it("names the partner who does a step for the shop, and only says that it is one where the member may not read companies", async () => {
    const work = () =>
      owed({
        obligations: [
          step("work", "veyndo:commitment:provide_service", "ready", {
            partners: ["c-1"],
          }),
          step("ship", "veyndo:obligation:shipment", "ready"),
        ],
      });
    const companies = [{ id: "c-1", data: { name: { en: "Rosa Keller" } } }];
    show((path) => (path === "/api/b2b/companies" ? { companies } : work()));
    await screen.findByText("Rosa Keller");
    const mine = () => screen.getAllByRole("row").slice(1);
    expect(mine()[0]).toHaveTextContent(
      "Rosa Kelleron behalf of your business",
    );
    expect(mine()[1]).toHaveTextContent("Your business");
    cleanup();
    show((path) =>
      path === "/api/b2b/companies"
        ? Promise.reject(new Error("Not allowed"))
        : work(),
    );
    await screen.findByText("A partner");
    expect(mine()[0]).not.toHaveTextContent("c-1");
  });

  it("lends in one step and takes back in the other, which waits until then", async () => {
    const loan = "rental:asset-loan";
    show(() =>
      owed({
        obligations: [
          step(loan, "veyndo:commitment:loan_and_return", "ready", {
            waitsFor: [`${loan}:hand_over`],
            dueAt: 1_797_172_800,
          }),
          step(`${loan}:hand_over`, "veyndo:rental:handover", "ready", {
            dueAt: 1_797_086_400,
          }),
        ],
      }),
    );
    await screen.findByText("Take it back");
    expect(screen.queryByText("Lend and take back")).toBeNull();
    const [first, then] = screen.getAllByRole("row").slice(1);
    expect(first).toHaveTextContent("Hand over");
    expect(first).toHaveTextContent("Due now");
    expect(then).toHaveTextContent("Waiting");
    expect(then).toHaveTextContent("Waits for: Hand over");
    // Every day says its weekday and its year.
    expect(first).toHaveTextContent(/Sat, 12 December 2026/);
    expect(then).toHaveTextContent(/Sun, 13 December 2026/);
  });

  it("shows the day a step is promised for, in whatever zone the reader sits", async () => {
    // The last second of 25 December in UTC is the 26th in Berlin.
    const dueAt = Date.UTC(2026, 11, 25, 23, 59, 59) / 1000;
    show(() =>
      owed({
        obligations: [
          step("ship", "veyndo:obligation:shipment", "ready", {
            dueAt,
            dueOn: "2026-12-25",
          }),
        ],
      }),
    );
    await screen.findByText("Ship the goods");
    const ship = line("Ship the goods");
    expect(ship).toHaveTextContent("Fri, 25 December 2026");
    expect(ship).not.toHaveTextContent("26 Dec");
    expect(ship).not.toHaveTextContent(/\d:\d\d/);
  });

  it("puts what can be done now first, the earliest due date on top", async () => {
    const at = (nodeKey: string, state: string, dueAt: number | null) =>
      step(nodeKey, "veyndo:rental:return", state, {
        dueAt,
        record: { kind: "rentals", id: nodeKey, name: nodeKey, state: null },
      });
    show(() =>
      owed({
        obligations: [
          at("waiting", "pending", 1),
          at("undated", "ready", null),
          at("later", "ready", 1_797_086_400),
          at("late", "ready", 1_797_000_000),
        ],
      }),
    );
    await screen.findByText("late");
    expect(
      screen
        .getAllByRole("row")
        .slice(1)
        .map((row) => row.querySelector("small")?.textContent),
    ).toEqual(["late", "later", "undated", "waiting"]);
  });

  it("takes a step on its record and reads the order again", async () => {
    let returned = false;
    const request = show((_path, body) => {
      if (body) {
        returned = true;
        return {};
      }
      return returned
        ? owed({
            open: 0,
            obligations: owed().obligations.map((one) => ({
              ...one,
              state: "satisfied",
              actions: [],
            })),
          })
        : owed();
    });
    fireEvent.click(await screen.findByRole("button", { name: /^Take back:/ }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    expect(
      await screen.findByText("Everything agreed for this order is done."),
    ).toBeInTheDocument();
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/rentals/transition",
      { id: "r-1", action: "return_clean", revision: 2 },
    );
    expect(screen.queryByRole("button", { name: /^Take back/ })).toBeNull();
  });

  it("shows a failed request as an error with a retry, never as nothing owed", async () => {
    let allowed = false;
    show(() =>
      allowed
        ? owed()
        : Promise.reject(
            Object.assign(new Error("The server is not reachable"), {
              status: 503,
            }),
          ),
    );
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "The open steps could not be loaded. This does not mean that nothing is owed.",
    );
    expect(alert).toHaveTextContent("The server is not reachable");
    expect(screen.queryByRole("table")).toBeNull();
    expect(screen.queryByText(/is done|Open steps/)).toBeNull();
    allowed = true;
    fireEvent.click(within(alert).getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("Open steps: 3 of 5.")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("tells an order without an agreement from one with nothing left", async () => {
    show(() => owed({ agreed: false, model: null, open: 0, obligations: [] }));
    expect(
      await screen.findByText(/No agreement is recorded for this order/),
    ).toBeInTheDocument();
    expect(screen.queryByText(/is done/)).toBeNull();
  });

  it("offers to add a missing record and names withheld payouts", async () => {
    show(() =>
      owed({
        obligations: [step("split", "veyndo:settlement:payout", "ready")],
        open: 1,
        withheld: ["splits"],
        create: [
          {
            id: "createRental",
            operation: "commerce.rentals.create",
            arguments: {},
            fields: [],
          },
        ],
      }),
    );
    expect(
      await screen.findByRole("button", { name: /^Lend something/ }),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Payouts to partners are not visible to your role."),
    ).toBeInTheDocument();
  });

  const ending = {
    id: "endPart",
    operation: "commerce.parts.end",
    arguments: { orderId: "o-1", part: "machine", revision: 4 },
    fields: [],
  };
  const composed = (machine = "Digger") =>
    owed({
      parts: [
        {
          part: "machine",
          title: machine,
          lines: ["back", "deposit"],
          state: "running",
          since: "2026-12-10T08:00:00Z",
          actions: [ending],
        },
        {
          part: "briefing",
          title: "Briefing",
          lines: ["ship"],
          state: "withdrawn",
          since: "2026-12-11T08:00:00Z",
          because: "machine",
          actions: [],
        },
      ],
    });
  const PARTS_END = "/api/merchant/commerce/agreements/end-part";

  it("shows a partner who owes money back although the payout is done, with the step that records it", async () => {
    const share = {
      partyId: "c-1",
      role: "executor",
      shareMinor: 8000,
      refundedMinor: 4000,
      released: true,
      currency: "EUR",
      actions: [],
    };
    const companies = [{ id: "c-1", data: { name: { en: "North Service" } } }];
    show((path) =>
      path === "/api/b2b/companies"
        ? { companies }
        : owed({
            afterPayout: [
              {
                ...share,
                state: "to_recover",
                owedBackMinor: 4000,
                actions: [
                  {
                    id: "recover",
                    operation: "commerce.splits.recover",
                    arguments: {},
                    fields: [],
                  },
                ],
              },
              {
                ...share,
                state: "open",
                periodKey: "2026-12",
                waitsMinor: 300,
                repaidMinor: 300,
              },
              {
                ...share,
                state: "released",
                periodKey: "2027-01",
                setOffMinor: 500,
              },
            ],
          }),
    );
    const list = await screen.findByRole("region", {
      name: "Partners after the payout",
    });
    await within(list).findAllByText("North Service");
    const [debt, again, deducted] = within(list).getAllByRole("listitem");
    expect(debt).toHaveTextContent("€40.00 to be paid back");
    expect(
      within(debt!).getByRole("button", {
        name: "Record repayment: North Service",
      }),
    ).toBeInTheDocument();
    expect(again).toHaveTextContent("€3.00 to be paid out again");
    expect(deducted).toHaveTextContent("€5.00 of it set off");
    expect(within(deducted!).queryByRole("button")).toBeNull();
  });

  it("shows where each part of the offer stands and which part a step belongs to", async () => {
    show(() => composed());
    const parts = await screen.findByRole("table", {
      name: "Parts of the offer",
    });
    expect(parts).toHaveTextContent(/DiggerRunningsince Thu, 10 December 2026/);
    expect(parts).toHaveTextContent(
      /BriefingWithdrawnsince Fri, 11 December 2026.*with Digger/,
    );
    // What was already taken out cannot be taken out again.
    expect(within(parts).getAllByRole("button")).toHaveLength(1);
    // The part says what was sold, the record which thing of the shop is meant.
    expect(line("Bring it back")).toHaveTextContent(
      "Digger · crane-1 · Handed over",
    );
  });

  it("names a thing once where the part already carries its name", async () => {
    show(() => composed("Crane-1 for a day"));
    await screen.findByRole("table", { name: "Parts of the offer" });
    const step = line("Bring it back");
    expect(step).toHaveTextContent("Crane-1 for a day · Handed over");
    expect(step).not.toHaveTextContent("crane-1 ·");
    expect(
      within(step).getByRole("button", {
        name: "Take back: Crane-1 for a day",
      }),
    ).toBeInTheDocument();
  });

  it("ends a part only after its consequences could be read", async () => {
    let answer: (value: unknown) => void = () => {};
    const companies = [{ id: "c-1", data: { name: { en: "North Service" } } }];
    const request = show((path, body: any) => {
      if (!body) return composed();
      if (path === "/api/b2b/companies") return { companies };
      return body.preview ? new Promise((done) => (answer = done)) : {};
    });
    fireEvent.click(
      await screen.findByRole("button", {
        name: "Take out of the order: Digger",
      }),
    );
    const confirm = screen.getByRole("button", { name: "Confirm" });
    expect(confirm).toBeDisabled();
    const read = {
      orderId: "o-1",
      part: "machine",
      revision: 4,
      preview: true,
    };
    await waitFor(() =>
      expect(
        request.mock.calls.map(([path, body]) => [path, body]),
      ).toContainEqual([PARTS_END, read]),
    );
    answer({
      parts: [
        {
          part: "machine",
          effect: "withdrawn",
          because: null,
          amountMinor: 15_000,
        },
        {
          part: "briefing",
          effect: "ended",
          because: "machine",
          amountMinor: 0,
        },
      ],
      stays: ["access", "briefing-room"],
      partners: [
        { partyId: "c-1", lessMinor: 2_475, owesMinor: 0 },
        { partyId: "c-2", lessMinor: 900, owesMinor: 900 },
      ],
      refundMinor: 16_500,
      creditMinor: 0,
      currency: "EUR",
      whole: false,
      renews: false,
      coming: [],
    });
    const dialog = await screen.findByRole("dialog");
    await within(dialog).findByText(
      "Digger is withdrawn; its price is €150.00.",
    );
    expect(dialog).toHaveTextContent(
      "Briefing ends now; what was paid for it stays paid. It belongs to Digger.",
    );
    expect(dialog).toHaveTextContent("You owe the customer €165.00.");
    expect(dialog).toHaveTextContent("What stays: access, briefing-room.");
    await waitFor(() =>
      expect(dialog).toHaveTextContent(
        "North Service gets €24.75 less once you have refunded the customer.",
      ),
    );
    expect(dialog).toHaveTextContent(
      "c-2 has been paid already and owes you €9.00 once you have refunded the customer.",
    );
    expect(dialog).not.toHaveTextContent("Nothing is left of the order");
    expect(dialog).not.toHaveTextContent("subscription");
    const sent = () =>
      request.mock.calls.flatMap(([path, body]: any) =>
        path === PARTS_END && !body.preview ? [body] : [],
      );
    expect(sent()).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() =>
      expect(sent()).toEqual([
        { orderId: "o-1", part: "machine", revision: 4 },
      ]),
    );
  });

  it.each([
    ["en-GB", "charges every part again with its next period."],
    ["de-DE", "berechnet mit dem nächsten Zeitraum wieder jeden Teil."],
    ["fr-FR", "facture de nouveau chaque partie à la prochaine période."],
    ["es-ES", "vuelve a cobrar cada parte en el próximo periodo."],
  ])(
    "says in %s that the subscription of the order charges the part again",
    async (locale, says) => {
      localStorage.setItem("rac-locale", locale);
      try {
        show((_path, body: any) =>
          body
            ? {
                parts: [
                  {
                    part: "machine",
                    effect: "withdrawn",
                    because: null,
                    amountMinor: 2_500,
                  },
                ],
                stays: ["access"],
                partners: [],
                refundMinor: 2_500,
                creditMinor: 0,
                currency: "EUR",
                whole: false,
                renews: true,
                coming: [],
              }
            : composed(),
        );
        fireEvent.click(
          await screen.findByRole("button", {
            name: /^(Take out of the order|Aus der Bestellung nehmen|Retirer de la commande|Quitar del pedido)\s?: Digger/,
          }),
        );
        expect(
          await screen.findByText((text) => text.includes(says)),
        ).toBeInTheDocument();
      } finally {
        localStorage.setItem("rac-locale", "en-GB");
      }
    },
  );

  it("says why a part cannot be ended and leaves nothing to confirm", async () => {
    show((_path, body) =>
      body
        ? Promise.reject(
            Object.assign(new Error("Conflict"), {
              status: 409,
              diagnostic: "returnFirst",
            }),
          )
        : composed(),
    );
    fireEvent.click(
      await screen.findByRole("button", {
        name: "Take out of the order: Digger",
      }),
    );
    expect(
      await screen.findByText("The customer still has it. Take it back first."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Confirm" })).toBeDisabled();
  });

  it("is on the order page of members who may read orders", async () => {
    const at = (...rights: string[]) =>
      studioRegistry
        .contributions("admin.order", rights)
        .map(({ id }) => id)
        .includes("modularCommerce.owed");
    expect(at("orders.read")).toBe(true);
    expect(at("overview.read", "payments.read")).toBe(false);
    await waitFor(() => expect(at()).toBe(false));
  });
});
