/** Every interface pattern against one shop's records: the value each shows, its state without them, and exactly what its controls send. */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { useState } from "react";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  ControlledWorkspaceRenderer,
  derivePatternsFromTasks,
  PATTERN_IDS,
  PatternSurfaceRenderer,
  type ActionOutcome,
  type UniversalPatternId,
} from "../../src/shared/glass";
import type { HeadlessActionEntry } from "../../src/kit/api";
import {
  readQuote,
  readRecords,
  usageTrend,
} from "../../src/shared/glass/pattern-data";
import { resetFallbackQueryCache } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import * as fixture from "./pattern-fixture";

const { KERNEL_ID, ORDER_ID, NOW } = fixture;
let answers: Record<string, unknown>;
const request = vi.fn(async (path: string, body?: unknown, method?: string) => {
  const key = `${method ?? (body ? "POST" : "GET")} ${path}`;
  if (!Object.hasOwn(answers, key)) throw Error(`Not part of the shop: ${key}`);
  const answer = answers[key];
  if (answer instanceof Error) throw answer;
  return typeof answer === "function" ? answer(body) : answer;
});
const refusal = (status: number, message: string) =>
  Object.assign(Error(message), { status });
const onExecute =
  vi.fn<
    (
      action: HeadlessActionEntry,
      args?: Record<string, unknown>,
    ) => Promise<ActionOutcome>
  >();

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"], now: NOW * 1000 });
  resetFallbackQueryCache();
  localStorage.setItem("veyndo-locale", "en-GB");
  answers = { ...fixture.answers };
  request.mockClear();
  onExecute.mockReset();
  onExecute.mockResolvedValue({ state: "done", receipt: {} as never });
});
afterEach(() => vi.useRealTimers());

type Options = {
  agreement?: string;
  quote?: boolean;
  actions?: HeadlessActionEntry[];
  approvals?: typeof fixture.approvals;
  unknown?: string[];
};
function Host({
  patterns,
  agreement = KERNEL_ID,
  quote = true,
  actions = fixture.actions,
  approvals = fixture.approvals,
  unknown,
}: Options & { patterns: readonly UniversalPatternId[] }) {
  const [agreementId, setAgreementId] = useState(agreement);
  return (
    <LocaleProvider>
      <output data-testid="agreement">{agreementId}</output>
      <PatternSurfaceRenderer
        patterns={patterns}
        unknown={unknown}
        request={request as never}
        agreementId={agreementId}
        onChooseAgreement={setAgreementId}
        actions={actions}
        approvals={approvals}
        quote={quote ? readQuote(fixture.quoteReceipt) : null}
        onExecute={onExecute}
      />
    </LocaleProvider>
  );
}
const show = (
  patterns: UniversalPatternId | UniversalPatternId[],
  options: Options = {},
) => render(<Host patterns={[patterns].flat()} {...options} />);
const card = (id: UniversalPatternId) =>
  document.querySelector<HTMLElement>(`[data-pattern-id="${id}"]`)!;
const shows = (id: UniversalPatternId, ...texts: string[]) =>
  waitFor(() => {
    const text = card(id).textContent!.replace(/\s+/g, " ");
    for (const one of texts) expect(text).toContain(one);
  });
const press = (id: UniversalPatternId, name: string | RegExp) =>
  fireEvent.click(within(card(id)).getByRole("button", { name }));
const tick = (id: UniversalPatternId, name: string | RegExp) =>
  fireEvent.click(within(card(id)).getByRole("checkbox", { name }));
const at = (epoch: number) =>
  new Date(epoch * 1000).toLocaleString("en-GB", {
    dateStyle: "short",
    timeStyle: "short",
  });
const hour = (offset: number, hours: number) =>
  new Date(2026, 11, 22 + offset, hours).getTime() / 1000;

/** What each pattern shows of the fixture shop. The record makes a pattern without an expected value a type error. */
const EXPECTED: Record<UniversalPatternId, string[]> = {
  search_bar: ["2 of 2 offers"],
  facet_filter: ["Rental (1)", "Metered usage (1)"],
  card_grid: ["Excavator hire€169.00", "Excavator 7", "Power by the hour"],
  comparison_table: ["Excavator hire", "€169.00", "No price"],
  alternative_picker: ["Excavator hire€169.00", "Request a quote"],
  diff_summary: [
    "1 × €169.00 = €169.00, incl. €26.98 tax",
    "1 × €159.00 = €159.00, incl. €25.39 tax",
  ],
  variant_selector: [
    "Small · €169.00 · 4 in stock",
    "Part of the offer",
    "Large · €189.00 · 0 in stock",
    "Not part of the offer",
  ],
  option_configurator: ["Capacity", "pool:Crane"],
  quantity_stepper: ["Quantity: 1", "Sent with: Reserve, Request a quote"],
  availability_calendar: ["2 of 3 free", "1 of 3 free", "3 of 3 free"],
  time_slot_picker: [`${at(hour(1, 8))} – ${at(hour(1, 16))}1 of 3 free`],
  occupancy_schedule: ["1 of 3 in use now", `2 × ${at(hour(1, 8))}`],
  price_breakdown: ["Agreed price", "€159.00", "incl. €25.39 tax"],
  tariff_comparison: ["Power by the hour", "€5.00", "100 kWh", "€0.05"],
  discount_preview: [
    "From 1 Applies to your quantity€169.000%",
    "From 5 €152.1010%",
  ],
  quote_review: ["2 × €169.00€338.00", "Total€338.00", "Accept the quote"],
  consent_acceptance: ["I accept the quote over €338.00", "am-1"],
  amendment_editor: ["What should change, and why?"],
  data_table: ["machine-hire@1.0.0", "10042", "usage-plan@1.0.0"],
  detail_drawer: [KERNEL_ID, "machine-hire@1.0.0", ORDER_ID, "customer:7"],
  bulk_action_bar: ["Bill a period", "0 selected"],
  kanban_board: ["Ready (1)", "Waiting (1)", "Finished (1)"],
  lifecycle_timeline: ["Hold the deposit · Deposit held"],
  resource_planner: ["Bagger 7", `2 × ${at(hour(1, 8))}`, "Booked · 10042"],
  kpi_stat_strip: ["Agreements12", "Rentals4", "Usage periods9"],
  trend_chart: ["2026-1160 kWh", "2026-12150 kWh"],
  variance_report: ["100 kWh150 kWh+50 kWh€7.50", "60 kWh-40 kWh–"],
  approval_queue: ["€1,200.00 · Make the agreement · q-9", "buyer-agent"],
  task_checklist: [
    "Hold the deposit",
    "Hand over",
    `due ${at(hour(1, 16))}`,
    "waits for:",
  ],
  progress_stepper: ["1 of 3 done"],
  invoice_ledger: ["Order 10042 receivable€169.00"],
  credit_balance: ["Owed by the customer€169.00", "Owed to partner€90.00"],
  usage_meter: ["meter-1", "150 kWh", "€7.50"],
  comment_thread: ["Bring the trailer", "Ada"],
  audit_history: [
    "Payment → Paid · System / unknown author",
    "Bring the trailer · Ada",
  ],
};

describe("interface patterns", () => {
  it.each(PATTERN_IDS)("%s shows the records its name promises", async (id) => {
    show(id);
    await shows(id, ...EXPECTED[id]);
    expect(card(id).querySelector("[data-pattern-state]")).toBeNull();
  });

  it("shows no figure where the shop has no records", async () => {
    const none = (body: object) => () => body;
    answers = {
      ...answers,
      "GET /store-api/commerce/models": none({ models: [] }),
      "GET /api/merchant/commerce/records/pools?limit=12": none({
        elements: [],
        total: 0,
      }),
    };
    for (const kind of ["reservations", "agreements", "usage"])
      answers[`GET /api/merchant/commerce/records/${kind}?limit=100`] = {
        elements: [],
        total: 0,
      };
    show([...PATTERN_IDS], {
      agreement: "",
      quote: false,
      actions: [],
      approvals: [],
    });
    const withFigures: UniversalPatternId[] = ["kpi_stat_strip"];
    await waitFor(() => {
      for (const id of PATTERN_IDS)
        if (!withFigures.includes(id))
          expect([
            id,
            card(id)
              .querySelector("[data-pattern-state]")
              ?.getAttribute("data-pattern-state"),
          ]).toEqual([id, expect.stringMatching(/^(empty|unchosen)$/)]);
    });
    expect(card("quote_review").textContent).toContain(
      "No quote has been requested yet.",
    );
    expect(card("credit_balance").textContent).toContain(
      "Choose an agreement first.",
    );
  });

  it("keeps a withheld and a failed source apart from an empty one", async () => {
    answers["GET /api/merchant/commerce/records/usage?limit=100"] = refusal(
      403,
      "Forbidden",
    );
    answers["GET /api/merchant/commerce/overview"] = refusal(
      500,
      "The database does not answer",
    );
    show(["usage_meter", "kpi_stat_strip"]);
    await shows("usage_meter", "Your role does not include these records.");
    await shows("kpi_stat_strip", "The database does not answer");
  });

  it("says that charges are withheld instead of calling a billed period unbilled", async () => {
    const usage = "GET /api/merchant/commerce/records/usage?limit=100";
    const page = answers[usage] as { elements: object[] };
    answers[usage] = {
      ...page,
      withheld: ["amounts"],
      elements: page.elements.map((row) => ({ ...row, totalMinor: null })),
    };
    show(["usage_meter", "variance_report"]);
    await shows("usage_meter", "Your role does not include the amounts.");
    const [billed, open] = card("usage_meter").querySelectorAll("section");
    expect(billed.textContent).toContain("Billed, amount not shown to you");
    expect(open.textContent).toContain("Not billed yet");
    await shows("variance_report", "Your role does not include the amounts.");
  });

  it("reads a trend over every page and names what a list leaves out", async () => {
    const path = "GET /api/merchant/commerce/records/usage?limit=100";
    const row = (periodKey: string, subscriptionId: string) => ({
      subscriptionId,
      periodKey,
      totalUnits: 10,
      meterUnit: "kWh",
      state: "open",
    });
    answers[path] = {
      total: 3,
      nextCursor: "2",
      elements: [row("2026-12", "b"), row("2026-12", "a")],
    };
    answers[`${path}&after=2`] = {
      total: 3,
      nextCursor: null,
      elements: [row("2026-11", "a")],
    };
    show(["trend_chart"]);
    await shows("trend_chart", "2026-1110 kWh", "2026-1220 kWh");
    cleanup();
    show(["usage_meter"]);
    await shows("usage_meter", "The latest 2 of 3.");
  });

  it("leaves the oldest period out of a trend that did not read all of it", () => {
    const row = (periodKey: string, consumed: number) => ({
      subscriptionId: periodKey,
      periodKey,
      unit: "kWh",
      consumed,
      billed: false,
    });
    const rows = [row("2026-12", 5), row("2026-12", 7), row("2026-11", 1)];
    const periods = (total: number) =>
      usageTrend({ rows, total, chargesWithheld: false })[0].periods;
    expect(periods(4)).toEqual([{ period: "2026-12", consumed: 12 }]);
    expect(periods(3)).toHaveLength(2);
  });

  it("says that more pools exist than it shows", async () => {
    const path = "GET /api/merchant/commerce/records/pools?limit=12";
    answers[path] = { ...(answers[path] as object), total: 30 };
    show("availability_calendar");
    await shows("availability_calendar", "The first 1 of 30 by name.");
  });

  it("shows every part of an agreed tariff, and the agreement instead of an offer", async () => {
    const path = `GET /api/merchant/commerce/agreements/${KERNEL_ID}`;
    const answer = structuredClone(answers[path]) as any;
    const tariff = { baseMinor: 500, minorPerUnit: 5, unit: "kWh" };
    const version = (seq: number, change: object) => ({
      seq,
      terms: {
        currency: { code: "EUR", minorDigits: 2 },
        taxBasis: "net",
        positions: [
          { key: "power", taxBps: 1900, tariff: { ...tariff, ...change } },
        ],
      },
    });
    answer.kernelProjection.agreed.terms = [
      version(0, { includedUnits: 100 }),
      version(1, { includedUnits: 50, baseMinor: 900, capMinor: 5000 }),
    ];
    answers[path] = answer;
    show(["diff_summary", "price_breakdown"]);
    await shows("diff_summary", "€5.00", "100", "€9.00", "50", "€50.00", "19%");
    await shows("price_breakdown", "Agreed price", "€9.00");
    expect(card("price_breakdown").textContent).not.toContain("€169.00");
  });

  it("reads only what the shown patterns need", async () => {
    show("kpi_stat_strip");
    await shows("kpi_stat_strip", "Agreements12");
    expect(request.mock.calls.map(([path]) => path)).toEqual([
      "/api/merchant/commerce/overview",
    ]);
  });
});

describe("controls of the interface patterns", () => {
  it("search and filter leave the matching offers", async () => {
    show(["search_bar", "facet_filter", "card_grid"]);
    await shows("search_bar", "2 of 2 offers");
    tick("facet_filter", "Metered usage (1)");
    await shows("search_bar", "1 of 2 offers");
    expect(card("card_grid").textContent).not.toContain("Excavator hire");
    tick("facet_filter", "Metered usage (1)");
    fireEvent.change(within(card("search_bar")).getByRole("searchbox"), {
      target: { value: "excavator 7" },
    });
    await shows("search_bar", "1 of 2 offers");
    expect(card("card_grid").textContent).not.toContain("Power by the hour");
  });

  it("requests a quote at the published price and the chosen quantity", async () => {
    show(["alternative_picker", "quantity_stepper"]);
    await shows("alternative_picker", "Request a quote");
    press("quantity_stepper", "One more");
    press("alternative_picker", "Request a quote");
    await waitFor(() => expect(onExecute).toHaveBeenCalledOnce());
    expect(onExecute.mock.calls[0][1]).toEqual({
      // The price contains 19 percent of tax, and the agreement says so.
      valuationPortId: "veyndo.order.valuation@1.0.0",
      valuationInput: {
        currency: "EUR",
        quantity: 2,
        selectionKey: "offer:machine-hire@1.0.0",
        taxBps: 1900,
        unitMinor: 16900,
        usageUnits: 0,
      },
    });
    expect(
      await screen.findByText("Request a quote: carried out."),
    ).toBeInTheDocument();
  });

  it.each([
    ["This offer has no price yet.", { products: [] }],
    [
      "The products of this offer do not share one tax rate",
      { products: [{ tax_rate: 19 }, { tax_rate: 7 }] },
    ],
    [
      "This offer is priced by a rule of its own.",
      { products: [{ tax_rate: 19 }], rule: "app.surcharge@1.0.0" },
    ],
  ])("asks for no quote it cannot state: %s", async (reason, given) => {
    const { products, rule }: { products: object[]; rule?: string } = given;
    answers["POST /store-api/product"] = {
      elements: products.map((product, i) => ({
        id: `p-${i}`,
        name: `Product ${i}`,
        price: 100,
        currency: "EUR",
        ...product,
      })),
    };
    answers["GET /store-api/commerce/models"] = {
      models: [
        {
          id: "machine-hire",
          version: "1.0.0",
          title: "Set",
          source: "custom",
          parameters: {
            composedOf: ["a"],
            priceProducts: { "line-0": "p-0", "line-1": "p-1" },
          },
          offerPlan: {
            authority: "declared_model",
            lines: (products.length ? products : [{}]).map((_, i) => ({
              lineId: `line-${i}`,
              commitment: "provide_service",
              charge: "once",
            })),
          },
        },
      ],
    };
    show(["alternative_picker", "bulk_action_bar"], {
      agreement: "",
      actions: fixture.actions.map((action) =>
        action.verb === "request_quote" && rule
          ? {
              ...action,
              defaults: { ...action.defaults, valuationPortId: rule },
            }
          : action,
      ),
    });
    await shows("alternative_picker", reason);
    expect(within(card("alternative_picker")).queryByRole("button")).toBeNull();
    // Without a price in its input the action is not one that runs as it is either.
    expect(card("bulk_action_bar").textContent).not.toContain("quote");
  });

  it("prices an offer that leaves the product open by the product somebody picks", async () => {
    answers["GET /store-api/commerce/models"] = {
      models: [
        {
          id: "retail",
          version: "1.0.0",
          title: "Any product",
          source: "custom",
          offerPlan: {
            authority: "declared_model",
            lines: [
              {
                lineId: "goods",
                commitment: "deliver",
                charge: "once",
                resourceType: "catalog_product",
              },
            ],
          },
        },
      ],
    };
    show(["variant_selector", "price_breakdown", "discount_preview"], {
      agreement: "",
    });
    await shows("variant_selector", "The shopper chooses the product.");
    await shows("price_breakdown", "This offer has no price yet.");
    fireEvent.change(
      await within(card("variant_selector")).findByRole("combobox"),
      { target: { value: "bag" } },
    );
    await shows("price_breakdown", "Total€169.00");
    await shows("discount_preview", "€152.10");
    await shows("variant_selector", "Large · €189.00 · 0 in stock Choose");
    answers["GET /store-api/product/bag-l"] =
      answers["GET /store-api/product/bag"];
    press("variant_selector", "Choose");
    await shows("price_breakdown", "Total€189.00");
  });

  it("reserves the chosen time in the chosen pool", async () => {
    show("time_slot_picker");
    await shows("time_slot_picker", "1 of 3 free");
    const reserve = within(card("time_slot_picker")).getByRole("button", {
      name: "Reserve",
    });
    expect(reserve).toBeDisabled();
    fireEvent.click(within(card("time_slot_picker")).getAllByRole("radio")[1]);
    fireEvent.click(reserve);
    await waitFor(() =>
      expect(onExecute.mock.calls).toEqual([
        [
          fixture.actions[1],
          {
            poolId: "pool:Bagger 7",
            slotStartSecs: hour(3, 8),
            slotEndSecs: hour(3, 16),
            quantity: 1,
          },
        ],
      ]),
    );
  });

  it("sends the chosen option with its action", async () => {
    show("option_configurator");
    fireEvent.change(
      within(card("option_configurator")).getByLabelText("Capacity"),
      { target: { value: "pool:Crane" } },
    );
    press("option_configurator", "Run");
    await waitFor(() =>
      expect(onExecute.mock.calls[0]?.[1]).toEqual({ poolId: "pool:Crane" }),
    );
  });

  it("accepts a quote and a change only after consent to exactly that", async () => {
    show(["quote_review", "consent_acceptance"]);
    const accept = within(card("quote_review")).getByRole("button", {
      name: "Accept the quote",
    });
    expect(accept).toBeDisabled();
    tick("consent_acceptance", /I accept the quote over €338.00/);
    fireEvent.click(accept);
    await waitFor(() =>
      expect(onExecute).toHaveBeenCalledWith(
        expect.objectContaining({ verb: "commit_agreement" }),
        { quoteId: "q-1" },
      ),
    );
    const change = within(card("consent_acceptance")).getByRole("button", {
      name: "Accept the change",
    });
    expect(change).toBeDisabled();
    tick("consent_acceptance", /am-1/);
    fireEvent.click(change);
    await waitFor(() =>
      expect(onExecute).toHaveBeenLastCalledWith(
        expect.objectContaining({ actionId: "accept_amendment:am-1" }),
        undefined,
      ),
    );
  });

  it("sends the text of a proposed change", async () => {
    show("amendment_editor");
    await shows("amendment_editor", "What should change, and why?");
    fireEvent.change(within(card("amendment_editor")).getByRole("textbox"), {
      target: { value: " One week longer " },
    });
    press("amendment_editor", "Propose the change");
    await waitFor(() =>
      expect(onExecute.mock.calls[0]?.[1]).toEqual({
        reason: "One week longer",
      }),
    );
  });

  it("confirms the ticked obligations with what was checked and its digest", async () => {
    show("task_checklist");
    await shows("task_checklist", "Hand over");
    // Only the obligation the shop lets this person confirm has a box.
    expect(
      within(card("task_checklist")).getAllByRole("checkbox"),
    ).toHaveLength(1);
    fireEvent.click(within(card("task_checklist")).getByRole("checkbox"));
    fireEvent.change(within(card("task_checklist")).getByRole("textbox"), {
      target: { value: "Keys handed over" },
    });
    press("task_checklist", "Confirm the ticked steps");
    await waitFor(() => expect(onExecute).toHaveBeenCalledOnce());
    expect(onExecute.mock.calls[0][1]).toEqual({
      evidence: {
        note: "Keys handed over",
        obligationId: "ob-2",
        source: "studio",
      },
      // SHA-256 of the JSON with sorted keys, as the server digests JSON.
      proofDigest:
        "94770b6d328a67f8ca014f3db471c4c465ace25c14dae693e1892ec33ba4d810",
    });
  });

  it("runs the selected actions one after another and counts the refused ones", async () => {
    let running = 0;
    onExecute.mockImplementation(async (action) => {
      expect(++running).toBe(1);
      await Promise.resolve();
      running--;
      return action.verb === "close_billing_period"
        ? { state: "refused", reason: "The period is still open" }
        : { state: "done", receipt: {} as never };
    });
    show("bulk_action_bar");
    // An action that needs more than it carries is not offered.
    expect(card("bulk_action_bar").textContent).not.toContain(
      "Make the agreement",
    );
    tick("bulk_action_bar", "Reserve");
    tick("bulk_action_bar", /Bill a period/);
    press("bulk_action_bar", "Run the selected actions");
    expect(await screen.findByText("1 of 2 carried out.")).toBeInTheDocument();
    expect(
      screen.getByText(
        "Bill a period: not carried out. The period is still open",
      ),
    ).toBeInTheDocument();
  });

  it("approves exactly the waiting request", async () => {
    show("approval_queue");
    press("approval_queue", "Approve once");
    await waitFor(() =>
      expect(onExecute).toHaveBeenCalledWith(
        expect.objectContaining({
          actionId: "approve_mandate_action:digest-1",
        }),
        undefined,
      ),
    );
  });

  it("stores a comment in the order and keeps it when the shop refuses", async () => {
    const path = `POST /api/merchant/orders/${ORDER_ID}/notes`;
    answers[path] = refusal(409, "The order changed");
    show("comment_thread");
    await shows("comment_thread", "Bring the trailer");
    const field = () => within(card("comment_thread")).getByRole("textbox");
    fireEvent.change(field(), { target: { value: "Call before delivery" } });
    press("comment_thread", "Add the comment");
    await shows(
      "comment_thread",
      "The comment was not saved. The order changed",
    );
    expect(field()).toHaveValue("Call before delivery");
    const saved = vi.fn().mockReturnValue({});
    answers[path] = saved;
    press("comment_thread", "Add the comment");
    await waitFor(() => expect(field()).toHaveValue(""));
    expect(saved).toHaveBeenCalledWith({
      revision: 6,
      text: "Call before delivery",
    });
  });

  it("opens an agreement of the list under the ID its ledger uses", async () => {
    answers[`GET /api/merchant/commerce/agreements/agr_${ORDER_ID}`] =
      answers[`GET /api/merchant/commerce/agreements/${KERNEL_ID}`];
    show(["data_table", "credit_balance"], { agreement: "" });
    await shows("credit_balance", "Choose an agreement first.");
    await shows("data_table", "machine-hire@1.0.0");
    press("data_table", "machine-hire@1.0.0");
    await waitFor(() =>
      expect(screen.getByTestId("agreement")).toHaveTextContent(KERNEL_ID),
    );
    await shows("credit_balance", "€169.00");
    fireEvent.change(within(card("data_table")).getByRole("combobox"), {
      target: { value: "rentals" },
    });
    await shows("data_table", "Handed over", "€250.00");
  });

  it("names an agreement by the published version, whatever parts the buyer took", () => {
    const bound = { modelId: "hire", modelVersion: "1.0.0+parts.1.0123abcd" };
    const model = { id: "hire", version: "1.0.0" };
    const elements = [
      { agreementId: "a", ...bound, model },
      {
        agreementId: "b",
        modelId: "legacy",
        modelVersion: "2.0.0",
        model: null,
      },
    ];
    const { rows } = readRecords("agreements", { elements, total: 2 });
    expect(rows.map((row) => row.name)).toEqual(["hire@1.0.0", "legacy@2.0.0"]);
  });

  it("says that nothing was carried out when the shop refuses", async () => {
    onExecute.mockResolvedValue({ state: "refused", reason: "No mandate" });
    show("quote_review");
    press("quote_review", "Accept the quote");
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Make the agreement: not carried out. No mandate",
    );
    expect(screen.queryByText(/: carried out/)).toBeNull();
  });
});

describe("tokens of the server", () => {
  const root = resolve(__dirname, "../../..");

  it("answers every pattern a component declares", () => {
    const { components } = JSON.parse(
      readFileSync(resolve(root, "components.json"), "utf8"),
    ) as { components: object };
    const tokens = [
      ...JSON.stringify(components).matchAll(/"pattern":"([^"]+)"/g),
    ].map(([, token]) => ({ pattern: token }));
    expect(tokens.length).toBeGreaterThan(8);
    const { patterns, unknown } = derivePatternsFromTasks(tokens);
    expect(unknown).toEqual([]);
    expect(patterns.length).toBeGreaterThan(20);
  });

  it("carries the same patterns as the generator of the server", () => {
    const source = readFileSync(
      resolve(root, "crates/host/src/ui_generator.rs"),
      "utf8",
    );
    const table = source.slice(
      source.indexOf("UNIVERSAL_PATTERNS"),
      source.indexOf("];", source.indexOf("UNIVERSAL_PATTERNS")),
    );
    const ids = [...table.matchAll(/pat\(\s*"([a-z_]+)"/g)].map(([, id]) => id);
    expect([...ids].sort()).toEqual([...PATTERN_IDS].sort());
  });

  it("names a token without a pattern on the surface", async () => {
    const derived = derivePatternsFromTasks([
      { pattern: "metering" },
      { pattern: "teleport" },
    ]);
    expect(derived).toEqual({
      patterns: ["usage_meter", "trend_chart", "variance_report"],
      unknown: ["teleport"],
    });
    show(derived.patterns, { unknown: derived.unknown });
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "No view exists for these kinds of task: teleport.",
    );
  });
});

describe("workspace", () => {
  it("hands an issued quote to its review and forgets it once accepted", async () => {
    answers = {
      ...answers,
      "GET /api/merchant/commerce/eis/action-space?principalId=%40self&role=merchant":
        { actions: fixture.actions, blockedActions: [], approvals: [] },
      "POST /api/merchant/commerce/eis/execute": ({
        verb,
      }: {
        verb: string;
      }) =>
        verb === "request_quote"
          ? { operation: verb, result: fixture.quoteReceipt }
          : { operation: verb, result: {} },
    };
    render(
      <LocaleProvider>
        <ControlledWorkspaceRenderer
          request={request as never}
          patterns={{
            patterns: ["alternative_picker", "quote_review"],
            unknown: [],
          }}
        />
      </LocaleProvider>,
    );
    await waitFor(() => expect(card("quote_review")).toBeTruthy());
    await shows("quote_review", "No quote has been requested yet.");
    await shows("alternative_picker", "Request a quote");
    press("alternative_picker", "Request a quote");
    await shows("quote_review", "Total€338.00");
    press("quote_review", "Accept the quote");
    await shows("quote_review", "No quote has been requested yet.");
    expect(
      request.mock.calls
        .filter(([path]) => path.endsWith("/eis/execute"))
        .map(([, body]) => body),
    ).toMatchObject([
      { verb: "request_quote", args: { valuationInput: { unitMinor: 16900 } } },
      { verb: "commit_agreement", args: { quoteId: "q-1" } },
    ]);
  });
});
