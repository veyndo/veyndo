/** Goals and native experiments preserve preregistration, current revisions, the kernel's budget and one honest result. */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import ExperimentStudio from "../../../components/intelligence/ui/admin/intelligence/ExperimentStudio";
const permissions = vi.hoisted(() => ({ access: ["settings.write"] }));
vi.mock("../../src/admin/shell/StudioContext", () => ({
  useStudio: () => permissions,
}));
afterEach(() => {
  cleanup();
  permissions.access = ["settings.write"];
});
const row = {
  id: "fixed",
  revision: 2,
  state: "running",
  endsAt: "2099-01-01",
  design: {
    title: "Fixture",
    control: "discovery",
    currency: "JPY",
    channel: "fashion",
    durationHours: 168,
    settlementDays: 30,
  },
};
const goal = {
  id: "goal-1",
  revision: 1,
  state: "open",
  over: false,
  goal: {
    title: "Mehr Umsatz",
    channel: "fashion",
    measure: "netRevenue",
    limits: { refundRateMaxBps: 800, minimumOrders: 20 },
    budget: { totalMinor: 90000, stepMinor: 45000, currency: "JPY" },
    deadline: "2099-01-01",
    watchDays: 7,
  },
  budget: {
    totalMinor: 90000,
    reservedMinor: 45000,
    stepMinor: 45000,
    currency: "JPY",
    currencyScale: 0,
    usable: true,
  },
};
type Answers = Record<string, unknown>;
function transport(answers: Answers = {}) {
  return vi.fn(async (path: string, body?: unknown) => {
    if (path in answers) {
      const answer = answers[path];
      if (answer instanceof Error) throw answer;
      return answer;
    }
    if (path === "/api/intelligence/goals") return { goals: [goal] };
    if (path === "/api/automation") return { channels: [{ id: "fashion" }] };
    if (path === "/api/merchant/commerce")
      return {
        data: {
          currencies: {
            defaultCurrency: "JPY",
            enabled: ["JPY"],
            definitions: [
              { code: "JPY", scale: 0 },
              { code: "EUR", scale: 2 },
            ],
          },
        },
      };
    if (path === "/api/intelligence/experiments") return { experiments: [row] };
    if (path === "/api/intelligence/experiment.report")
      return {
        outcome: null,
        phase: "running",
        unitsPerArm: [1, 1],
        currency: "JPY",
        netCollectedMinor: "1200",
      };
    if (path === "/api/intelligence/experiment.stop")
      throw new Error("Stale revision");
    return { saved: true, body };
  });
}
it("prevents premature finish, displays no unearned uplift and sends the exact current transition revision", async () => {
  const request = transport();
  render(<ExperimentStudio request={request} />);
  const read = await screen.findByRole("button", {
    name: "Aktuellen Stand auswerten",
  });
  expect(
    screen.getByRole("button", { name: "Nach fester Laufzeit beenden" }),
  ).toBeDisabled();
  fireEvent.click(read);
  expect(
    await screen.findByText("Läuft noch: noch kein Ergebnis"),
  ).toBeVisible();
  expect(screen.queryByText("Verbessert")).toBeNull();
  fireEvent.click(
    screen.getByRole("button", {
      name: "Vorzeitig abbrechen; Wirkungsauswertung ungültig",
    }),
  );
  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent("Stale revision"),
  );
  expect(request).toHaveBeenCalledWith(
    "/api/intelligence/experiment.stop",
    { id: "fixed", revision: 2, approve: true },
    "POST",
  );
});
it("read-only merchants inspect but cannot create or change experiments", async () => {
  permissions.access = ["knowledge.read", "settings.read"];
  render(<ExperimentStudio request={transport()} />);
  await screen.findByText("Fixture");
  expect(
    screen.getByRole("button", { name: "Experiment registrieren" }),
  ).toBeDisabled();
  expect(
    screen.getByRole("button", {
      name: "Vorzeitig abbrechen; Wirkungsauswertung ungültig",
    }),
  ).toBeDisabled();
  expect(
    screen.getByRole("button", { name: "Aktuellen Stand auswerten" }),
  ).toBeEnabled();
});
it("states a goal in minor units and basis points and shows what the kernel counted", async () => {
  const request = transport();
  render(<ExperimentStudio request={request} />);
  expect(await screen.findByText(/45\.000.* von .*90\.000/)).toBeVisible();
  fireEvent.click(screen.getByText("Neues Ziel"));
  const save = screen.getByRole("button", {
    name: "Ziel und Budget freigeben",
  });
  const fill = (label: string, value: string) =>
    fireEvent.change(screen.getByLabelText(label), { target: { value } });
  fill("Das Ziel in deinen Worten", "Umsatz halten");
  fill("Budget, das du riskierst", "50000");
  fill("Frist", "2099-02-01");
  expect(save).toBeDisabled();
  fill("Erstattungsquote, höchstens (%)", "8.5");
  expect(save).toBeEnabled();
  fireEvent.click(save);
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/intelligence/goal.create",
      {
        id: expect.stringMatching(/^[0-9a-f-]{36}$/),
        goal: {
          title: "Umsatz halten",
          channel: "fashion",
          measure: "netRevenue",
          limits: { refundRateMaxBps: 850 },
          budget: { totalMinor: 50000, currency: "JPY" },
          deadline: "2099-02-01",
          watchDays: 7,
        },
        approve: true,
      },
      "POST",
    ),
  );
});
it("sends the same goal again under the same id after a lost answer, and a changed one under another", async () => {
  const answers: Answers = {
    "/api/intelligence/goal.create": new Error("Connection lost"),
  };
  const request = transport(answers);
  render(<ExperimentStudio request={request} />);
  fireEvent.click(await screen.findByText("Neues Ziel"));
  const fill = (label: string, value: string) =>
    fireEvent.change(screen.getByLabelText(label), { target: { value } });
  fill("Das Ziel in deinen Worten", "Umsatz halten");
  fill("Budget, das du riskierst", "50000");
  fill("Frist", "2099-02-01");
  fill("Erstattungsquote, höchstens (%)", "8");
  const save = screen.getByRole("button", {
    name: "Ziel und Budget freigeben",
  });
  const ids = () =>
    request.mock.calls
      .filter(([path]) => path === "/api/intelligence/goal.create")
      .map(([, body]) => (body as { id: string }).id);
  for (const times of [1, 2, 3]) {
    if (times === 3) fill("Budget, das du riskierst", "60000");
    fireEvent.click(save);
    await waitFor(() => expect(ids()).toHaveLength(times));
    await waitFor(() => expect(save).toBeEnabled());
  }
  const [first, second, third] = ids();
  expect(second).toBe(first);
  expect(third).not.toBe(first);
});
it("names the approval of another person when a refused step is repeated", async () => {
  const draft = { ...row, state: "draft", goalId: "goal-1", endsAt: null };
  const answers: Answers = {
    "/api/intelligence/experiments": { experiments: [draft] },
    "/api/intelligence/experiment.start": Object.assign(
      new Error("amount exceeds mandate approval threshold"),
      { approval: { approvalDigest: "digest-1", state: "requested" } },
    ),
  };
  const request = transport(answers);
  render(<ExperimentStudio request={request} />);
  const start = await screen.findByRole("button", {
    name: "Zufällige Zuweisung starten",
  });
  fireEvent.click(start);
  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Freigabe einer weiteren Person",
    ),
  );
  delete answers["/api/intelligence/experiment.start"];
  await waitFor(() => expect(start).toBeEnabled());
  fireEvent.click(start);
  await waitFor(() =>
    expect(request).toHaveBeenLastCalledWith(
      "/api/intelligence/goals",
      {},
      "POST",
    ),
  );
  const starts = request.mock.calls.filter(
    ([path]) => path === "/api/intelligence/experiment.start",
  );
  expect(starts.map(([, body]) => body)).toEqual([
    { id: "fixed", revision: 2, approve: true },
    { id: "fixed", revision: 2, approve: true, approvalDigest: "digest-1" },
  ]);
});
it("registers an experiment of a goal in the goal's channel and currency", async () => {
  const request = transport();
  render(<ExperimentStudio request={request} />);
  await screen.findByRole("option", { name: "Mehr Umsatz" });
  fireEvent.change(screen.getByLabelText("Zum Ziel"), {
    target: { value: "goal-1" },
  });
  expect(screen.getByLabelText("Währung der Teilnehmer")).toBeDisabled();
  fireEvent.change(screen.getByLabelText("Name des Experiments"), {
    target: { value: "Vergleich" },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Experiment registrieren" }),
  );
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/intelligence/experiment.create",
      expect.objectContaining({
        goalId: "goal-1",
        approve: true,
        design: expect.objectContaining({
          channel: "fashion",
          currency: "JPY",
        }),
      }),
      "POST",
    ),
  );
});
const proved = {
  outcome: { result: "improved", reason: "proved" },
  unitsPerArm: [120, 130],
  currency: "EUR",
  currencyScale: 2,
  measure: "netRevenue",
  netCollectedMinor: "120000",
  interval95: [0.05, 0.4],
  conditions: {
    from: "2026-01-01T00:00:00Z",
    until: "2026-01-08T00:00:00Z",
    outcomeCapMinor: 10000,
  },
  assumptions: ["independentVisitors", "cappedAmounts", "future"],
  checks: [
    {
      limit: "refundRate",
      allowed: 800,
      observed: 250,
      base: 40,
      judged: true,
      broken: false,
    },
  ],
};
it("names the proved result with visitors, interval, assumptions and limits, offers its publication and shows why it was refused", async () => {
  const finished = { ...row, state: "completed", goalId: "goal-1" };
  const refused = {
    ...finished,
    course: { refused: { reason: "budget", at: "2026-02-01T00:00:00Z" } },
  };
  const answers: Answers = {
    "/api/intelligence/experiments": { experiments: [finished] },
    "/api/intelligence/experiment.report": proved,
    "/api/intelligence/experiment.publish": new Error("over the ceiling"),
  };
  const request = transport(answers);
  render(<ExperimentStudio request={request} />);
  await screen.findByText("Fixture");
  expect(
    screen.queryByRole("button", { name: "Getestetes Layout veröffentlichen" }),
  ).toBeNull();
  fireEvent.click(
    screen.getByRole("button", { name: "Aktuellen Stand auswerten" }),
  );
  expect(await screen.findByText("Verbessert")).toBeVisible();
  expect(
    screen.getByText("Besucher: 120 Kontrolle, 130 getestet"),
  ).toBeVisible();
  expect(screen.getByText(/95-%-Intervall: 5,00.* bis 40,00/)).toBeVisible();
  expect(screen.getByText(/höchstens mit 100,00.* zählt/)).toBeVisible();
  expect(
    screen.getByText(/Erstattungsquote: 2,5.*höchstens 8.*40 Bestellungen/),
  ).toBeVisible();
  answers["/api/intelligence/experiments"] = { experiments: [refused] };
  fireEvent.click(
    screen.getByRole("button", { name: "Getestetes Layout veröffentlichen" }),
  );
  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent("over the ceiling"),
  );
  expect(
    screen.getByText(/Das Budget des Ziels deckt diesen Schritt nicht/),
  ).toBeVisible();
});
it("never offers to publish a simulated or taken back result", async () => {
  for (const [outcome, text] of [
    [
      { result: "notProvable", reason: "simulated" },
      /Ein simulierter Gewinn ist kein Ergebnis/,
    ],
    [
      { result: "takenBack", reason: "limitBroken" },
      /Alle sehen wieder das Kontroll-Layout/,
    ],
  ] as const) {
    const request = transport({
      "/api/intelligence/experiments": {
        experiments: [{ ...row, state: "completed", goalId: "goal-1" }],
      },
      "/api/intelligence/experiment.report": {
        ...proved,
        outcome,
        interval95: null,
      },
    });
    const view = render(<ExperimentStudio request={request} />);
    fireEvent.click(
      await screen.findByRole("button", { name: "Aktuellen Stand auswerten" }),
    );
    expect(await screen.findByText(text)).toBeVisible();
    expect(screen.getByText(/Kein Intervall/)).toBeVisible();
    expect(
      screen.queryByRole("button", {
        name: "Getestetes Layout veröffentlichen",
      }),
    ).toBeNull();
    view.unmount();
  }
});
it("reports that a later manual change stayed and that a broken limit restored the layout before", async () => {
  const published = {
    before: "discovery",
    after: "comparison",
    at: "2026-02-01T00:00:00Z",
    until: "2026-02-08T00:00:00Z",
  };
  const with_ = (id: string, watched?: object) => ({
    ...row,
    id,
    state: "completed",
    course: { published, watched },
  });
  const at = "2026-02-03T00:00:00Z";
  render(
    <ExperimentStudio
      request={transport({
        "/api/intelligence/experiments": {
          experiments: [
            with_("a"),
            with_("b", { at, restored: true, changedSince: false }),
            with_("c", { at, restored: false, changedSince: true }),
            with_("d", { at, restored: false, changedSince: false }),
          ],
        },
      })}
    />,
  );
  for (const text of [
    /Die Grenzen werden bis .* beobachtet/,
    /Das vorherige Layout wurde am .* wiederhergestellt/,
    /Deine Änderung bleibt, wie sie ist/,
    /Alle Grenzen haben bis zum Ende/,
  ])
    expect(await screen.findByText(text)).toBeVisible();
});
