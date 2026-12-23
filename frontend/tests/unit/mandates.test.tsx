/** Mandates: their terms and state in words, the form with exact amounts, and the comparison a person confirms before anything is saved. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import MandatesRoute from "../../../components/identity/ui/admin/mandates/MandatesRoute";
import {
  changedTerms,
  draftOf,
  leftAfter,
  raisesLimit,
  termsOf,
  type Mandate,
  type MandateList,
} from "../../../components/identity/ui/admin/mandates/mandate-model";

const mandate = (more: Partial<Mandate> = {}): Mandate => ({
  id: "m-lena",
  principalId: "u-lena",
  allowedActions: ["commit_agreement", "request_quote"],
  delegatedFrom: null,
  budgetCeilingMinor: 50_000,
  budgetUnit: "EUR",
  spentMinor: 10_000,
  approvalThresholdMinor: 20_000,
  approvalAboveMinor: 20_000,
  approvers: ["u-omar"],
  expiresAtEpochSecs: null,
  active: true,
  revision: 4,
  ended: null,
  leftMinor: 40_000,
  own: false,
  ...more,
});
const list = (elements: Mandate[], more: object = {}): MandateList => ({
  elements,
  nextCursor: null,
  holders: [
    { principalId: "u-lena", name: "Lena", active: true },
    { principalId: "u-omar", name: "Omar", active: true },
    { principalId: "u-me", name: "Mia", active: true },
    { principalId: "u-old", name: "Olga", active: false },
    { principalId: "operator", name: null, active: true },
  ],
  actions: [
    { verb: "request_quote", bindsMoney: false },
    { verb: "commit_agreement", bindsMoney: true },
    { verb: "approve_mandate_action", bindsMoney: false },
    { verb: "start_experiment", bindsMoney: true },
    { verb: "publish_experiment", bindsMoney: true },
  ],
  you: "u-me",
  ...more,
});
const use = {
  id: "s-1",
  verb: "commit_agreement",
  subject: "quote:q-1",
  unit: "EUR",
  amountMinor: 10_000,
  recordedAtEpochSecs: 1_797_000_000,
  underMandateId: null,
  approverPrincipalId: "u-omar",
};

/** The route with a server that answers from `list`; a write returns or throws what `put` says. */
function open(all: MandateList, view = "", put?: () => unknown) {
  const request = vi.fn(
    async (path: string, _body?: unknown, method?: string) => {
      if (method === "PUT") return put?.() ?? {};
      if (path === "/store-api/currencies")
        return {
          defaultCurrency: "EUR",
          availableCurrencies: [{ code: "EUR" }, { code: "JPY" }],
        };
      if (path === "/api/merchant/commerce/mandates") return all;
      const found = all.elements.find((one) => path.includes(one.id));
      if (!found) throw new Error("Mandate not found");
      return path.includes("after=")
        ? {
            mandate: found,
            uses: [{ ...use, id: "s-2", subject: "quote:q-0" }],
            nextCursor: null,
          }
        : { mandate: found, uses: [use], nextCursor: "s-1" };
    },
  );
  const selectTab = vi.fn();
  localStorage.setItem("rac-locale", "en-GB");
  render(
    <LocaleProvider>
      <QueryProvider scope={`mandates:${Math.random()}`}>
        <StudioContext.Provider
          value={
            {
              liveRequest: request,
              request,
              access: "rights",
              view,
              selectTab,
            } as never
          }
        >
          <MandatesRoute />
        </StudioContext.Provider>
      </QueryProvider>
    </LocaleProvider>,
  );
  const saved = () =>
    request.mock.calls.filter(([, , method]) => method === "PUT");
  return { request, selectTab, saved };
}
afterEach(() => localStorage.clear());

describe("the terms of a mandate", () => {
  it("keeps exact amounts and the second a mandate ends", () => {
    const saved = mandate({ expiresAtEpochSecs: 1_800_000_042 });
    const draft = draftOf(saved, "EUR");
    expect([draft.limit, draft.approvalAbove]).toEqual(["500.00", "200.00"]);
    const { terms } = termsOf({ ...draft, limit: "0.29" }, saved);
    expect(terms).toMatchObject({
      budgetCeilingMinor: 29,
      budgetUnit: "EUR",
      expiresAtEpochSecs: 1_800_000_042,
    });
    expect(changedTerms(saved, terms!)).toEqual(["limit"]);
    // The yen has no minor unit, so a fraction is no amount.
    expect(
      termsOf({ ...draft, currency: "JPY", limit: "5.5", approvalAbove: "" })
        .missing,
    ).toEqual(["limit"]);
    expect(
      termsOf({ ...draft, limit: "", approvalAbove: "" }).terms,
    ).toMatchObject({ budgetCeilingMinor: null, budgetUnit: null });
    expect(
      termsOf({ ...draft, principalId: "", allowedActions: [] }).missing,
    ).toEqual(["holder", "actions"]);
  });

  it("knows what a limit leaves and when it rises", () => {
    const saved = mandate();
    const limit = (budgetCeilingMinor: number | null, budgetUnit = "EUR") => ({
      ...saved,
      budgetCeilingMinor,
      budgetUnit,
    });
    expect(leftAfter(saved, limit(80_000))).toEqual({
      spent: 10_000,
      left: 70_000,
    });
    // Lower than what is used leaves nothing, and another currency starts anew.
    expect(leftAfter(saved, limit(5_000))?.left).toBe(0);
    expect(leftAfter(saved, limit(5_000, "CHF"))).toEqual({
      spent: 0,
      left: 5_000,
    });
    expect(leftAfter(saved, limit(null))).toBeNull();
    expect(
      [limit(50_001), limit(null), limit(1, "CHF")].map((next) =>
        raisesLimit(saved, next),
      ),
    ).toEqual([true, true, true]);
    expect(raisesLimit(saved, limit(50_000))).toBe(false);
    expect(raisesLimit(undefined, limit(1))).toBe(false);
  });
});

describe("the list", () => {
  it("says who holds a mandate, what is left, who approves and why one is paused", async () => {
    open(
      list([
        mandate({ leftMinor: 15_000 }),
        mandate({
          id: "m-op",
          principalId: "operator",
          allowedActions: ["*"],
          budgetCeilingMinor: null,
          leftMinor: null,
          approvers: [],
        }),
        mandate({
          id: "m-old",
          principalId: "u-old",
          ended: "holder",
          approvers: [],
        }),
        mandate({ id: "m-ext", principalId: "principal:42", own: true }),
      ]),
    );
    const lena = (await screen.findByText("Lena")).closest("section")!;
    expect(lena).toHaveTextContent(
      "Used €100.00 of €500.00, €400.00 left · €150.00 left under the mandate it rests on",
    );
    expect(lena).toHaveTextContent("Above €200.00: Omar");
    expect(lena).toHaveTextContent("Make a quote binding, Ask for a quote");
    const machine = screen
      .getByText("Access without a person")
      .closest("section")!;
    expect(machine).toHaveTextContent("Used €100.00, no limit of its own");
    expect(machine).toHaveTextContent("Everything, also what a later version");
    expect(machine).toHaveTextContent(
      "Nobody can approve right now. Give another person a mandate for approvals; their role also needs the right “Manage companies and purchasing policies”.",
    );
    const old = screen.getByText("Olga (inactive)").closest("section")!;
    expect(old).toHaveTextContent(
      "Paused: this person may not act in the shop",
    );
    expect(old).not.toHaveTextContent("Nobody can approve");
    const other = screen.getByText("principal:42").closest("section")!;
    expect(other).toHaveTextContent("Your own rights rest on this mandate");
  });

  it("explains what holds while nobody has a mandate", async () => {
    const { selectTab } = open(list([]));
    expect(await screen.findByText("Nobody holds a mandate yet")).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Give a mandate" }));
    expect(selectTab).toHaveBeenCalledWith("mandates", "new");
  });
});

describe("the form", () => {
  it("shows the new limit with what is used before it saves", async () => {
    const { saved } = open(list([mandate()]), "m-lena");
    fireEvent.click(await screen.findByRole("button", { name: "Change" }));
    const amount = screen.getByRole("textbox", { name: "Limit in total" });
    fireEvent.change(amount, { target: { value: "800,005" } });
    fireEvent.click(screen.getByRole("button", { name: "Check the change" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(amount).toBeInvalid();
    fireEvent.change(amount, { target: { value: "800" } });
    fireEvent.click(screen.getByRole("button", { name: "Check the change" }));
    const dialog = screen.getByRole("dialog");
    const row = within(dialog)
      .getByRole("rowheader", { name: "Limit in total" })
      .closest("tr")!;
    expect(row).toHaveTextContent("€500.00€800.00");
    expect(within(dialog).getAllByRole("rowheader")).toHaveLength(1);
    expect(dialog).toHaveTextContent(
      "Used so far: €100.00. After the change €700.00 are left.",
    );
    expect(dialog).toHaveTextContent("This raises what Lena can spend.");
    expect(saved()).toHaveLength(0);
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saved()).toHaveLength(1));
    expect(saved()[0].slice(0, 2)).toEqual([
      "/api/merchant/commerce/mandates/m-lena",
      {
        revision: 4,
        principalId: "u-lena",
        allowedActions: ["commit_agreement", "request_quote"],
        budgetCeilingMinor: 80_000,
        budgetUnit: "EUR",
        approvalThresholdMinor: 20_000,
        delegatedFrom: null,
        expiresAtEpochSecs: null,
        active: true,
      },
    ]);
  });

  it("offers a new mandate to active people, never to its own reader", async () => {
    const { saved } = open(list([mandate()]), "new");
    const who = await screen.findByRole("combobox", { name: /^Who/ });
    expect(
      within(who)
        .getAllByRole("option")
        .map((option) => option.textContent),
    ).toEqual(["Choose a person", "Lena", "Omar", "Access without a person"]);
    fireEvent.click(screen.getByRole("button", { name: "Check the mandate" }));
    expect(screen.getByText("Choose who gets the mandate.")).toBeVisible();
    expect(screen.getByText("Choose at least one action.")).toBeVisible();
    fireEvent.change(who, { target: { value: "u-omar" } });
    fireEvent.click(
      screen.getByRole("checkbox", { name: "Make a quote binding" }),
    );
    fireEvent.change(
      screen.getByRole("combobox", { name: "Within the mandate of" }),
      { target: { value: "m-lena" } },
    );
    fireEvent.click(screen.getByRole("button", { name: "Check the mandate" }));
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveTextContent("After the change nothing limits");
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saved()).toHaveLength(1));
    expect(saved()[0][0]).toMatch(/\/mandates\/m-[0-9a-f-]{36}$/);
    expect(saved()[0][1]).toMatchObject({
      revision: 0,
      principalId: "u-omar",
      allowedActions: ["commit_agreement"],
      budgetCeilingMinor: null,
      delegatedFrom: "m-lena",
    });
  });

  it("names the steps of an experiment without giving everything", async () => {
    const { saved } = open(list([mandate()]), "m-lena");
    fireEvent.click(await screen.findByRole("button", { name: "Change" }));
    const money = screen
      .getByRole("checkbox", { name: "Make a quote binding" })
      .closest("fieldset")!;
    for (const name of [
      "Start an experiment",
      "Publish what an experiment proved",
    ])
      fireEvent.click(within(money).getByRole("checkbox", { name }));
    fireEvent.click(screen.getByRole("button", { name: "Check the change" }));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saved()).toHaveLength(1));
    expect(saved()[0][1]).toMatchObject({
      allowedActions: [
        "commit_agreement",
        "request_quote",
        "start_experiment",
        "publish_experiment",
      ],
    });
  });

  it.each([
    [403, "This would give you more rights than you have."],
    [409, "Somebody changed this mandate meanwhile."],
  ])("says why the server refused it with %i", async (status, words) => {
    open(list([mandate({ own: true })]), "m-lena", () => {
      throw Object.assign(new Error("refused"), { status });
    });
    fireEvent.click(await screen.findByRole("button", { name: "Change" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Limit in total" }), {
      target: { value: "900" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Check the change" }));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText(new RegExp(words))).toBeVisible();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("textbox", { name: "Limit in total" })).toHaveValue(
      "900",
    );
  });
});

it("lists what a mandate was used for, page by page", async () => {
  open(list([mandate()]), "m-lena");
  expect(await screen.findByText("quote:q-1")).toBeVisible();
  expect(screen.getByText(/Approved by: Omar/)).toBeVisible();
  fireEvent.click(screen.getByRole("button", { name: "Show more" }));
  expect(await screen.findByText("quote:q-0")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Show more" })).toBeNull();
});
