/** The simulator of a whole business: a merchant chooses roles, decision, start value and limits, follows the steps by role, stops the run and reads the books. */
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
import {
  useBusinessName,
  type BusinessWord,
} from "../../../components/intelligence/ui/admin/scenarios/business/business-i18n";
import type { BusinessReport } from "../../../components/intelligence/ui/admin/scenarios/business/business-types";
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
const role = (name: string, required = false, allowed = true) => ({
  name,
  required,
  allowed,
});
const businesses = [
  {
    name: "rental",
    roles: [
      role("merchant", true),
      role("customer", true),
      role("employee"),
      role("accounting"),
    ],
  },
  {
    name: "marketplace",
    roles: [
      role("merchant", true),
      role("customer", true),
      role("partner"),
      role("accounting", false, false),
    ],
  },
];
const settings = {
  title: "Rental 7",
  business: "rental",
  roles: ["merchant", "customer", "accounting"],
  decision: "rules" as const,
  seed: 7,
  stepLimit: 40,
  seconds: 300,
  aiCallLimit: 0,
  currency: "EUR",
  scale: 2,
};
const step = (index: number, more: object) => ({
  index,
  role: "customer",
  check: false,
  operation: "order.place",
  input: { target: "order-1", amountMinor: 3100 },
  decision: { by: "rules" },
  result: "done",
  calls: [{ via: "http", name: "POST /store-api/checkout", status: 200 }],
  changes: [
    { record: "order", name: "order-1", id: "o1", from: null, to: "placed" },
  ],
  ...more,
});
const steps = [
  step(0, {}),
  step(1, {
    check: true,
    operation: "offer.create",
    input: { target: "boundary" },
    decision: { by: "check" },
    result: "refused",
    problem: { status: 403, detail: "Role does not permit this action" },
    changes: [],
  }),
  step(2, {
    role: "accounting",
    operation: "payment.settle",
    input: { target: "order-1" },
    changes: [
      {
        record: "obligation",
        name: "order-1/capacity_1_provide",
        id: "x",
        from: "pending",
        to: "ready",
      },
      {
        record: "account",
        name: "acct:receivable:order-1:EUR",
        id: "acct:receivable:o1:EUR",
        from: 0,
        to: 3100,
      },
    ],
  }),
];
const finished = {
  id: "g1",
  runs: [
    {
      taskId: "t1",
      state: "ready",
      revision: 4,
      preview: {
        scenario: {
          ...settings,
          steps,
          outcome: "completed",
          aiCalls: 0,
          ledgerBalanced: true,
          sequenceDigest: "abcdef0123456789",
          orders: [
            {
              name: "order-1",
              id: "o1",
              totalMinor: 3100,
              openObligations: 0,
              obligations: {},
            },
          ],
          accounts: {
            "acct:receivable:o1:EUR": 3100,
            "acct:revenue:o1:EUR": -3100,
          },
          summary: [],
        },
      },
    },
  ],
} as unknown as BusinessReport;
const running = {
  id: "g2",
  runs: [
    {
      taskId: "t2",
      state: "running",
      revision: 2,
      scenario: { ...settings, steps: steps.slice(0, 1) },
    },
  ],
} as unknown as BusinessReport;
let report = finished;
const request = vi.fn(async (path: string, body?: unknown, method?: string) => {
  if (path === "/api/agent/providers")
    return {
      providers: [
        { id: "openai", name: "OpenAI", model: "", configured: true },
        { id: "anthropic", name: "Anthropic", model: "", configured: false },
      ],
    };
  if (method === "POST" && path.endsWith("/stop")) {
    report = {
      id: "g2",
      runs: [{ ...running.runs[0], state: "cancelled", revision: 3 }],
    };
    return { id: "g2", runs: [{ taskId: "t2", state: "cancelled" }] };
  }
  if (method === "POST") {
    report = { ...running, id: (body as { requestId: string }).requestId };
    return { id: report.id, runs: [] };
  }
  if (path.startsWith("/api/agent/scenarios/"))
    return { ...report, id: path.split("/").at(-1) };
  return {
    scenarios: [
      { id: "g1", kind: "business", title: "Rental 7", members: 1 },
      { id: "c1", kind: "customers", title: "Group test", members: 3 },
    ],
    businesses,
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
  localStorage.setItem("rac-locale", "en-GB");
  history.replaceState({}, "", "/?shop=unit-shop&studio=knowledge#merchant");
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});
const show = async () => {
  render(
    <LocaleProvider>
      <ScenarioStudio request={request} />
    </LocaleProvider>,
  );
  const user = userEvent.setup();
  await user.click(await screen.findByRole("tab", { name: "Whole business" }));
  return user;
};
const started = () =>
  request.mock.calls.find(
    ([path, , method]) =>
      path === "/api/agent/scenario-businesses" && method === "POST",
  )?.[1] as Record<string, unknown> | undefined;

it("starts exactly the chosen roles, start value and limits, without a model", async () => {
  const user = await show();
  expect(screen.getByLabelText("Merchant (needed)")).toBeDisabled();
  await user.click(screen.getByLabelText("Employee"));
  const steps = screen.getByLabelText("Steps at most");
  await user.clear(steps);
  await user.type(steps, "25");
  await user.click(screen.getByRole("button", { name: "Start simulation" }));
  expect(started()).toMatchObject({
    title: "Rental 1",
    business: "rental",
    roles: ["merchant", "customer", "accounting"],
    decision: "rules",
    seed: 1,
    stepLimit: 25,
    seconds: 600,
  });
  expect(started()).not.toHaveProperty("aiCallLimit");
  expect(started()).not.toHaveProperty("inference");
  // The run that just began is on screen and can be stopped.
  await user.click(await screen.findByRole("button", { name: "Stop" }));
  expect(await screen.findByText("Stopped")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
});

it("offers a role only to somebody who holds its rights", async () => {
  const user = await show();
  await user.selectOptions(screen.getByLabelText("Business"), "marketplace");
  const locked = screen.getByLabelText(
    "Accounting (you do not hold its rights)",
  );
  expect(locked).toBeDisabled();
  expect(locked).not.toBeChecked();
  await user.click(screen.getByRole("button", { name: "Start simulation" }));
  expect(started()).toMatchObject({
    business: "marketplace",
    roles: ["merchant", "customer", "partner"],
  });
});

it("asks a configured provider within a limit of calls when a model decides", async () => {
  const user = await show();
  await user.selectOptions(
    screen.getByLabelText("How the roles decide"),
    "model",
  );
  expect(await screen.findByRole("option", { name: "OpenAI" })).toBeVisible();
  expect(screen.queryByRole("option", { name: "Anthropic" })).toBeNull();
  await user.selectOptions(screen.getByLabelText("AI provider"), "openai");
  await user.type(screen.getByLabelText("Model"), "small-1");
  const calls = screen.getByLabelText("AI calls at most");
  await user.clear(calls);
  await user.type(calls, "12");
  await user.click(screen.getByRole("button", { name: "Start simulation" }));
  expect(started()).toMatchObject({
    decision: "model",
    aiCallLimit: 12,
    inference: { provider: "openai", model: "small-1" },
  });
  // Going back to rules leaves nothing of the model behind.
  await user.selectOptions(
    screen.getByLabelText("How the roles decide"),
    "rules",
  );
  expect(screen.queryByLabelText("AI calls at most")).toBeNull();
});

it("shows what each role did, what was refused, what changed and what is left in the books", async () => {
  const user = await show();
  const history = screen.getByLabelText("Earlier simulations");
  expect(within(history).queryByText(/Group test/)).toBeNull();
  await user.selectOptions(history, "g1");
  expect(
    await screen.findByText("Finished: nobody has anything left to do."),
  ).toBeVisible();
  const list = () => screen.getByRole("list", { name: "Steps" });
  const lines = () => list().querySelectorAll(":scope > li");
  expect(lines()).toHaveLength(3);
  await user.click(screen.getByRole("tab", { name: "Customer (2)" }));
  expect(lines()).toHaveLength(2);
  expect(screen.getByText("Done: 1, refused: 1, not done: 0")).toBeVisible();
  expect(list()).toHaveTextContent("Order 1 · €31.00");
  expect(list()).toHaveTextContent(
    "The shop answered: Role does not permit this action (403)",
  );
  await user.click(screen.getByRole("tab", { name: "Accounting (1)" }));
  await user.click(screen.getByText("Changed records: 2, requests: 1"));
  expect(list()).toHaveTextContent(
    "Order 1 · Provide the period: not yet due → due",
  );
  expect(list()).toHaveTextContent("Claim · Order 1: €0.00 → €31.00");
  expect(
    screen.getByText("Order 1: €31.00, all obligations met"),
  ).toBeVisible();
  expect(screen.getByText(/All balances add up to zero\./)).toBeVisible();
  expect(
    screen.getByText("Start value 7, sequence abcdef012345"),
  ).toBeVisible();
  // The settings of a run can be started again.
  await user.click(
    screen.getByRole("button", { name: "Use these settings again" }),
  );
  expect(screen.getByLabelText("Start value")).toHaveValue(7);
  expect(screen.getByLabelText("Employee")).not.toBeChecked();
});

it("starts a run with a model again with the same provider and the same limit of calls", async () => {
  const { scenario } = finished.runs[0].preview!;
  const chosen = {
    ...scenario,
    decision: "model" as const,
    aiCalls: 9,
    aiCallLimit: 12,
    inference: { provider: "openai", model: "small-1" },
  };
  report = {
    id: "g1",
    runs: [{ ...finished.runs[0], preview: { scenario: chosen } }],
  };
  const user = await show();
  await user.selectOptions(screen.getByLabelText("Earlier simulations"), "g1");
  await user.click(
    await screen.findByRole("button", { name: "Use these settings again" }),
  );
  await user.click(screen.getByRole("button", { name: "Start simulation" }));
  expect(started()).toMatchObject({
    decision: "model",
    stepLimit: 40,
    aiCallLimit: 12,
    inference: { provider: "openai", model: "small-1" },
  });
});

it("says when the shop was asked afterwards what had come of a step", async () => {
  const { scenario } = finished.runs[0].preview!;
  const found = [{ ...scenario.steps[0], lookedUp: true }, scenario.steps[1]];
  report = {
    id: "g1",
    runs: [
      {
        ...finished.runs[0],
        preview: { scenario: { ...scenario, steps: found } },
      },
    ],
  };
  const user = await show();
  await user.selectOptions(screen.getByLabelText("Earlier simulations"), "g1");
  const said = await screen.findAllByText(/No clear answer came to this step/);
  expect(said).toHaveLength(1);
  expect(said[0].closest("li")).toHaveTextContent("Order 1");
});

it.each([
  ["de-DE", "Bestellt", "Kunde"],
  ["es-ES", "Hace un pedido", "Cliente"],
  ["fr-FR", "Commande", "Client"],
])("tells the steps in %s", async (locale, operation, customer) => {
  localStorage.setItem("rac-locale", locale);
  render(
    <LocaleProvider>
      <ScenarioStudio request={request} />
    </LocaleProvider>,
  );
  const user = userEvent.setup();
  await waitFor(() => expect(screen.getAllByRole("tab")).toHaveLength(3));
  await user.click(screen.getAllByRole("tab")[1]);
  await user.selectOptions(screen.getAllByRole("combobox").at(-1)!, "g1");
  const line = (await screen.findAllByText(operation))[0].closest("li")!;
  expect(line).toHaveTextContent(customer);
});

it("has a word for every role, business and operation the server knows", () => {
  const source = readFileSync(
    "../components/intelligence/src/domain/actors/roles.rs",
    "utf8",
  );
  const names = [...source.matchAll(/Self::\w+ => "([a-z_.]+)",/g)].map(
    ([, name]) => name,
  );
  expect(names.length).toBeGreaterThan(30);
  const seen: Record<string, string> = {};
  function Words() {
    const word = useBusinessName();
    for (const name of names) seen[name] = word(name as BusinessWord);
    return null;
  }
  render(
    <LocaleProvider>
      <Words />
    </LocaleProvider>,
  );
  expect(names.filter((name) => seen[name] === name)).toEqual([]);
});
