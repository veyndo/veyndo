/** The simulated year: a merchant states assumptions, starts, follows and stops a run, opens every calculated figure and lays two variants beside each other. */
import {
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import ScenarioStudio from "../../../components/intelligence/ui/admin/scenarios/ScenarioStudio";
import { useYearName } from "../../../components/intelligence/ui/admin/scenarios/year/year-i18n";
import type {
  Assumption,
  Booking,
  Comparison,
  YearPlan,
  YearReport,
} from "../../../components/intelligence/ui/admin/scenarios/year/year-types";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
const studio = vi.hoisted(() => ({
  environment: "sandbox",
  access: [
    "assistant.use",
    "catalog.read",
    "channels.read",
    "environments.manage",
    "orders.write",
    "orders.read",
    "knowledge.read",
  ],
  selectTab: vi.fn(),
}));
vi.mock("../../src/admin/shell/StudioContext", () => ({
  useStudio: () => studio,
}));
const YEARS = "/api/agent/scenario-years";
const at = (day: string, hour = 0) =>
  Date.parse(`${day}T00:00:00Z`) / 1000 + hour * 3600;
const line = (
  name: string,
  value: number,
  unit: string,
  low: number,
  high: number,
): Assumption => ({
  name,
  value,
  unit,
  low,
  high,
  source: { kind: "example", note: "" },
});
const assumptions = [
  line("customers", 100, "people", 60, 150),
  line("bookingsPerCustomer", 3, "bookings", 2, 4),
  line("usagePerDay", 6, "unitsPerDay", 4, 8),
  line("lateReturns", 8, "percent", 3, 15),
];
const offer = {
  offer: "offer:machine-rental@1.0.0",
  version: 1,
  model: "machine-rental@1.0.0",
  loan: { capacity: 6, priceMinor: 9000, resource: "machines" },
  usage: { unit: "hour", baseMinor: 500, includedUnits: 20, minorPerUnit: 150 },
};
const plan: YearPlan = {
  clock: null,
  offers: [{ offer, earliest: "2031-01-20" }],
  others: [{ model: "marketplace@1.0.0", reason: "noSingleLoan" }],
  assumptions,
  bounds: [
    { name: "customers", min: 1, max: 1000 },
    { name: "bookingsPerCustomer", min: 1, max: 12 },
    { name: "usagePerDay", min: 0, max: 1000 },
    { name: "lateReturns", min: 0, max: 100 },
  ],
  days: 366,
  bookings: 5000,
  years: [
    {
      shop: "stage-b",
      shopName: "Three machines",
      id: "y9",
      title: "Few",
      startDate: "2031-01-20",
      days: 30,
      seed: 1,
      variantDigest: "b".repeat(64),
      resultDigest: "c".repeat(64),
    },
  ],
};
const settings = {
  title: "Many",
  group: "y1",
  offer,
  calendar: { start: at("2031-01-20"), days: 30 },
  seed: 7,
  assumptions: assumptions.map((entry) =>
    entry.name === "customers"
      ? {
          ...entry,
          value: 120,
          source: { kind: "stated" as const, note: "Orders of last year" },
        }
      : entry,
  ),
  currency: "EUR",
  scale: 2,
};
const finished: YearReport = {
  id: "y1",
  runs: [
    {
      taskId: "t1",
      state: "ready",
      revision: 9,
      preview: {
        scenario: {
          ...settings,
          figures: [
            {
              name: "refused",
              value: 1,
              unit: "records",
              at: null,
              bookings: 1,
            },
            {
              name: "lateReturns",
              value: 1,
              unit: "records",
              at: null,
              bookings: 1,
            },
            {
              name: "orderedMinor",
              value: 9000,
              unit: "minor",
              at: null,
              bookings: 1,
            },
            {
              name: "mostOut",
              value: 5,
              unit: "records",
              at: at("2031-02-03", 8),
              bookings: 5,
            },
            {
              name: "usedPermille",
              value: 657,
              unit: "permille",
              at: null,
              bookings: 5,
            },
            {
              name: "missing",
              value: 0,
              unit: "records",
              at: null,
              bookings: 0,
            },
          ],
          variantDigest: "a1b2c3d4e5f60718",
          resultDigest: "0f1e2d3c4b5a6978",
          requests: 499,
          elapsedSeconds: 71,
        },
      },
    },
  ],
};
const running: YearReport = {
  id: "y2",
  runs: [
    {
      taskId: "t2",
      state: "running",
      revision: 2,
      scenario: {
        ...settings,
        progress: {
          at: at("2031-01-25"),
          days: 5,
          arrivals: 6,
          ordered: 4,
          refused: 2,
        },
      },
    },
  ],
};
const booked: Booking = {
  arrival: {
    number: 4,
    customer: 2,
    at: at("2031-01-21", 9),
    startsAt: at("2031-01-24", 8),
    endsAt: at("2031-01-31", 8),
  },
  outcome: "ordered",
  refusal: null,
  order: { id: "65f0ad669c5a4748", totalMinor: 9000 },
  paidAt: at("2031-01-27", 9),
  handedOverAt: at("2031-01-24", 8),
  dueAt: at("2031-01-31", 8),
  missing: false,
  returnedAt: at("2031-02-03", 8),
  bills: [{ period: "2031-01", units: 48, totalMinor: 4700 }],
  obligations: [
    { node: "machine_month", state: "satisfied", overdueAt: at("2031-02-01") },
  ],
};
const turnedAway: Booking = {
  ...booked,
  arrival: { ...booked.arrival, number: 5, customer: 3 },
  outcome: "refused",
  refusal: { status: 409, detail: "Insufficient capacity" },
  order: null,
  paidAt: null,
  handedOverAt: null,
  dueAt: null,
  returnedAt: null,
  bills: [],
  obligations: [],
};
const side = { ...settings, startDate: "2031-01-20", days: 30 };
const compared: Comparison = {
  left: { ...side, shop: "stage-a", shopName: "Six machines", id: "y1" },
  right: {
    ...side,
    shop: "stage-b",
    shopName: "Three machines",
    id: "y9",
    title: "Few",
    offer: { ...offer, loan: { ...offer.loan, capacity: 3 } },
  },
  sameVariant: false,
  samePeople: true,
  sameResult: false,
  assumptions: [],
  figures: [
    { name: "refused", unit: "records", left: 2, right: 9, difference: 7 },
    {
      name: "orderedMinor",
      unit: "minor",
      left: 18000,
      right: 9000,
      difference: -9000,
    },
    {
      name: "usedPermille",
      unit: "permille",
      left: 250,
      right: 261,
      difference: 11,
    },
  ],
  changedBookings: [3, 8, 9],
};
let report = finished;
let planned = plan;
const request = vi.fn(async (path: string, body?: unknown, method?: string) => {
  if (path === YEARS && method === "POST") {
    report = { ...running, id: (body as { requestId: string }).requestId };
    return { id: report.id, runs: [] };
  }
  if (path === YEARS) return planned;
  if (path === "/api/agent/scenario-clock") {
    planned = { ...plan, clock: (body as { at: number }).at };
    return { clock: planned.clock, steps: 0 };
  }
  if (path.includes("/comparison?")) return compared;
  if (path.includes("/evidence")) {
    const query = new URLSearchParams(path.split("?")[1]);
    const chosen = query.get("figure") === "refused" ? turnedAway : booked;
    return {
      figures: finished.runs[0].preview!.scenario.figures.slice(0, 1),
      figure: query.get("figure"),
      total: 1,
      bookings: [chosen],
      next: null,
      currency: "EUR",
      scale: 2,
    };
  }
  if (method === "POST" && path.endsWith("/stop")) {
    report = {
      id: report.id,
      runs: [{ ...running.runs[0], state: "cancelled", revision: 3 }],
    };
    return report;
  }
  if (path.startsWith("/api/agent/scenarios/"))
    return { ...report, id: path.split("/").at(-1) };
  return {
    scenarios: [
      { id: "y1", kind: "year", title: "Many", members: 1 },
      { id: "c1", kind: "customers", title: "Group test", members: 3 },
    ],
    businesses: [],
    configuration: {
      channel: "default",
      mainLocale: "en-GB",
      locales: ["en-GB"],
      countries: ["DE"],
      currency: "EUR",
      scale: 2,
    },
  };
});
beforeEach(() => {
  report = finished;
  planned = plan;
  localStorage.setItem("rac-locale", "en-GB");
  history.replaceState({}, "", "/?shop=unit-shop&studio=knowledge#merchant");
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});
const show = async (tab = "A year") => {
  render(
    <LocaleProvider>
      <ScenarioStudio request={request} />
    </LocaleProvider>,
  );
  const user = userEvent.setup();
  await user.click(await screen.findByRole("tab", { name: tab }));
  return user;
};
const open = async () => {
  const user = await show();
  await user.selectOptions(await screen.findByLabelText("Earlier years"), "y1");
  await screen.findByText("Calculated from the records of the shop");
  return user;
};
const sent = (wanted: string) =>
  request.mock.calls
    .filter(([path, , method]) => path === wanted && method === "POST")
    .map(([, body]) => body as Record<string, any>);

it("starts a year with the assumptions a person stated and shows how far it is until it is stopped", async () => {
  const user = await show();
  const customers = await screen.findByLabelText("Customers: Value");
  const start = screen.getByRole("button", { name: "Start the year" });
  // A value outside its own range is not a complete claim.
  await user.clear(customers);
  await user.type(customers, "200");
  expect(screen.getByRole("alert")).toHaveTextContent("Between 1 and 1000");
  expect(start).toBeDisabled();
  await user.clear(screen.getByLabelText("Customers: High"));
  await user.type(screen.getByLabelText("Customers: High"), "250");
  expect(screen.queryByRole("alert")).toBeNull();
  // Whoever changes an example answers for it.
  expect(screen.getByLabelText("Customers: Source")).toHaveValue("stated");
  await user.selectOptions(
    screen.getByLabelText("Customers: Source"),
    "measured",
  );
  expect(screen.getByRole("alert")).toHaveTextContent("where it was measured");
  expect(start).toBeDisabled();
  await user.type(screen.getByLabelText("Customers: Note"), "Till, 2030");
  await user.clear(screen.getByLabelText("Days"));
  await user.type(screen.getByLabelText("Days"), "30");
  await user.click(start);
  const [body] = sent(YEARS);
  expect(body).toMatchObject({
    title: "A year 2031-01-20",
    offer: offer.offer,
    startDate: "2031-01-20",
    days: 30,
    seed: 1,
  });
  expect(body.assumptions).toHaveLength(assumptions.length);
  expect(body.assumptions[0]).toEqual({
    name: "customers",
    value: 200,
    unit: "people",
    low: 60,
    high: 250,
    source: { kind: "measured", note: "Till, 2030" },
  });
  expect(body.assumptions[1]).toEqual(assumptions[1]);
  expect(
    await screen.findByText(/day 5\. Customers: 6, orders: 4, refused: 2/),
  ).toBeVisible();
  await user.click(screen.getByRole("button", { name: "Stop" }));
  expect(await screen.findByText("Stopped")).toBeVisible();
  expect(await screen.findByText(/did not run to its end/)).toBeVisible();
});

it.each([
  [
    "en-GB",
    "A year",
    "1 piece at €90.00",
    "€5.00 a month for use with 1 hour, then €1.50 each",
    "hours a day",
  ],
  [
    "de-DE",
    "Ein Jahr",
    "1 Stück zu 90,00 €",
    "5,00 € im Monat für Nutzung mit 1 Stunde, danach je 1,50 €",
    "Stunden am Tag",
  ],
  [
    "fr-FR",
    "Une année",
    "1 pièce à 90,00 €",
    "5,00 € par mois pour l’usage avec 1 heure, puis 1,50 € l’unité",
    "heures par jour",
  ],
  [
    "es-ES",
    "Un año",
    "1 unidad a 90,00 €",
    "5,00 € al mes por el uso con 1 hora, después 1,50 € por unidad",
    "horas al día",
  ],
])(
  "counts one piece and one hour as one in %s",
  async (locale, tab, pieces, use, measured) => {
    localStorage.setItem("rac-locale", locale);
    const single = {
      ...offer,
      loan: { ...offer.loan, capacity: 1 },
      usage: { ...offer.usage, includedUnits: 1 },
    };
    planned = { ...plan, offers: [{ ...plan.offers[0]!, offer: single }] };
    await show(tab);
    const shown = () => document.body.textContent!.replace(/\s/g, " ");
    await waitFor(() => expect(shown()).toContain(pieces));
    expect(shown()).toContain(use);
    expect(shown()).toContain(measured);
  },
);

it("keeps the word of the merchant for a unit no language spells out", async () => {
  planned = {
    ...plan,
    offers: [
      {
        ...plan.offers[0]!,
        offer: { ...offer, usage: { ...offer.usage, unit: "kWh" } },
      },
    ],
  };
  await show();
  expect(await screen.findByText(/for use with 20 kWh, then/)).toBeVisible();
  expect(screen.getByText(/6 pieces at €90\.00 each/)).toBeVisible();
});

it("asks for fewer bookings than a year can hold", async () => {
  const user = await show();
  const each = await screen.findByLabelText("Bookings per customer: Value");
  await user.clear(each);
  await user.type(each, "12");
  await user.clear(screen.getByLabelText("Bookings per customer: High"));
  await user.type(screen.getByLabelText("Bookings per customer: High"), "12");
  await user.clear(screen.getByLabelText("Customers: High"));
  await user.type(screen.getByLabelText("Customers: High"), "900");
  await user.clear(screen.getByLabelText("Customers: Value"));
  await user.type(screen.getByLabelText("Customers: Value"), "900");
  expect(screen.getByRole("alert")).toHaveTextContent("10,800 bookings");
  expect(screen.getByRole("button", { name: "Start the year" })).toBeDisabled();
});

it("keeps calculated figures and assumptions apart, and every figure opens its records", async () => {
  const user = await open();
  const card = (title: string) =>
    screen.getByRole("heading", { name: title }).closest("section")!;
  const calculated = card("Calculated from the records of the shop");
  const assumed = card("Assumed for this run");
  expect(within(calculated).queryByText("Customers")).toBeNull();
  expect(within(assumed).queryByText("Orders")).toBeNull();
  expect(assumed).toHaveTextContent("Stated");
  expect(assumed).toHaveTextContent("Orders of last year");
  expect(assumed.querySelector("input")).toBeNull();
  expect(calculated).toHaveTextContent("5 of 6 on 3 Feb 2031");
  expect(calculated).toHaveTextContent("65.7%");
  expect(
    within(calculated).getByRole("button", {
      name: "Handovers without a free piece: Show 0",
    }),
  ).toBeDisabled();
  await user.click(
    within(calculated).getByRole("button", {
      name: "Refused because nothing was free: Show 1",
    }),
  );
  expect(
    await screen.findByText("The shop answered: Insufficient capacity (409)"),
  ).toBeVisible();
  await user.click(
    within(calculated).getByRole("button", { name: "Late returns: Show 1" }),
  );
  const booking = (await screen.findByText("Booking 4, customer 2")).closest(
    "li",
  )!;
  expect(booking).toHaveTextContent("Order 65f0ad66, €90.00");
  expect(booking).toHaveTextContent(
    "Due back 31 Jan 2031, came back 3 Feb 2031",
  );
  expect(booking).toHaveTextContent("Marked as late on 1 Feb 2031");
  expect(booking).toHaveTextContent("2031-01: 48 hours, €47.00");
  expect(screen.queryByText(/Insufficient capacity/)).toBeNull();
  // The settings of a run can be started again.
  await user.click(
    screen.getByRole("button", { name: "Use these settings again" }),
  );
  expect(screen.getByLabelText("Start value")).toHaveValue(7);
  expect(screen.getByLabelText("Customers: Value")).toHaveValue(120);
});

it("lays the years of two sandboxes beside each other", async () => {
  const user = await open();
  await user.selectOptions(
    screen.getAllByLabelText("Earlier years").at(-1)!,
    "stage-b/y9",
  );
  const refused = await screen.findByRole("row", {
    name: "Refused because nothing was free 2 9 +7",
  });
  expect(refused).toBeVisible();
  expect(
    screen.getByRole("row", {
      name: /^Total of the orders €180.00 €90.00 -€90.00$/,
    }),
  ).toBeVisible();
  expect(
    screen.getByRole("row", {
      name: "Share of days pieces were out 25% 26.1% +1.1 points",
    }),
  ).toBeVisible();
  expect(screen.getByRole("row", { name: /^Pieces 6 3/ })).toBeVisible();
  expect(
    screen.getByText(
      "The sandboxes are set up differently. The same customers came to both. Bookings that went differently: 3.",
    ),
  ).toBeVisible();
  expect(
    request.mock.calls.some(
      ([path]) => path === `${YEARS}/y1/comparison?shop=stage-b&year=y9`,
    ),
  ).toBe(true);
});

it("sets the clock of the sandbox only after a question, because there is no way back", async () => {
  const user = await show();
  const day = await screen.findByLabelText("Set it to");
  const set = screen.getByRole("button", { name: "Set the clock" });
  await user.type(day, "2020-01-01");
  expect(set).toBeDisabled();
  await user.clear(day);
  await user.type(day, "2031-05-01");
  await user.click(set);
  expect(sent("/api/agent/scenario-clock")).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Yes, set it" }));
  expect(sent("/api/agent/scenario-clock")).toEqual([{ at: at("2031-05-01") }]);
  expect(await screen.findByText(/It stands at 1 May 2031/)).toBeVisible();
});

const vocabulary = readFileSync(
  "../components/intelligence/ui/admin/scenarios/year/year-i18n.ts",
  "utf8",
);
const names = (path: string, start: string) => {
  const source = readFileSync(`../components/intelligence/src/${path}`, "utf8");
  const body = source.slice(source.indexOf(start)).split("\n}")[0];
  return [...body.matchAll(/^ {4}([A-Z]\w+),$/gm)].map(
    ([, name]) => name[0].toLowerCase() + name.slice(1),
  );
};

it("has a word for every figure, assumption, source, outcome and reason the server knows", () => {
  const known = [
    ...names("domain/year/figures.rs", "pub enum Name {").map((name) => [
      name,
      "figure_",
    ]),
    ...names("domain/year/sheet.rs", "pub enum Topic {").map((name) => [
      name,
      "",
    ]),
    ...names("domain/year/sheet.rs", "pub enum Origin {").map((name) => [
      name,
      "source_",
    ]),
    ...names("domain/year/evidence.rs", "pub enum Outcome {").map((name) => [
      name,
      "outcome_",
    ]),
    ...names("ports.rs", "pub enum Unplayable {").map((name) => [name, ""]),
  ];
  expect(known.length).toBeGreaterThan(30);
  const seen: string[] = [];
  function Words() {
    const word = useYearName();
    for (const [name, prefix] of known)
      if (word(name, prefix) === name) seen.push(`${prefix}${name}`);
    return null;
  }
  render(
    <LocaleProvider>
      <Words />
    </LocaleProvider>,
  );
  expect(seen).toEqual([]);
});

it("calls no result a forecast, in any language", () => {
  expect(vocabulary).not.toMatch(
    /forecast|predict|prognos|vorhersag|hochrechn|prévision|prédi|pronóstic|predic|previsi/i,
  );
});

it.each([
  ["de-DE", "Ein Jahr", "Abgelehnt, weil nichts frei war"],
  ["es-ES", "Un año", "Rechazados por falta de disponibilidad"],
  ["fr-FR", "Une année", "Refusés faute de disponibilité"],
])("tells the figures in %s", async (locale, tab, refused) => {
  localStorage.setItem("rac-locale", locale);
  const user = await show(tab);
  await waitFor(() =>
    expect(screen.getByRole("option", { name: /Many/ })).toBeInTheDocument(),
  );
  await user.selectOptions(
    screen.getByRole("option", { name: /Many/ }).closest("select")!,
    "y1",
  );
  expect(await screen.findByRole("rowheader", { name: refused })).toBeVisible();
});
