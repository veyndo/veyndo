/** Every verdict shows its reason, entries, cost and one next step in all interface languages; development starts only on a click with the right and a private workspace, and its result can be taken back. */
import {
  act,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { LocaleScope, type Locale } from "../../src/shared/i18n/i18n";
import AgentRunCard from "../../src/admin/shell/AgentRunCard";
import ProposalCard from "../../src/admin/shell/ProposalCard";
import {
  useChatTurns,
  type SavedRun,
} from "../../src/admin/shell/useChatTurns";
import type { Message, Preview } from "../../src/admin/shell/studio-types";
import NeedVerdict, {
  type NeedSteps,
} from "../../../components/intelligence/ui/admin/assistant/NeedVerdict";
import {
  rememberTarget,
  type TakenBack,
  type Verdict,
} from "../../../components/intelligence/ui/admin/assistant/need-verdict-model";
import { needVerdictWords } from "../../../components/intelligence/ui/admin/assistant/need-verdict-i18n";

const cost = {
  modelCalls: 2,
  inputTokens: 1234,
  outputTokens: 56,
  models: ["synthetic"],
};
const verdict = (patch: Partial<Verdict> = {}): Verdict => ({
  kind: "use",
  reason: "The flows of the shop notify the team.",
  entries: [{ id: "automation", availability: "native", view: "automation" }],
  nextStep: { kind: "open", view: "automation" },
  derived: false,
  ...patch,
});
const build = verdict({
  kind: "build",
  reason: "No entry wraps gifts.",
  entries: [{ id: "orders", availability: "native" }],
  work: { app: "gift_wrap", brief: "Wrap gifts per order line" },
  nextStep: { kind: "develop", app: "gift_wrap" },
});
const show = (
  value: Verdict,
  steps?: NeedSteps,
  locale: Locale = "en-GB",
  started = false,
) =>
  render(
    <LocaleScope locale={locale}>
      <NeedVerdict
        verdict={value}
        cost={cost}
        steps={steps}
        started={started}
      />
    </LocaleScope>,
  );

it.each([
  [
    "en-GB",
    "Use what exists",
    "Open Rules & flows",
    "Cost so far: 2 model calls, 1,234 input and 56 output tokens",
  ],
  [
    "de-DE",
    "Vorhandenes verwenden",
    "Regeln & Flows öffnen",
    "Bisherige Kosten: 2 Modellaufrufe, 1.234 Eingabe- und 56 Ausgabe-Token",
  ],
  [
    "fr-FR",
    "Utiliser l’existant",
    "Ouvrir Règles et flux",
    "Coût à ce stade : 2 appels de modèle",
  ],
  [
    "es-ES",
    "Usar lo existente",
    "Abrir Reglas y flujos",
    "Coste hasta ahora: 2 llamadas al modelo",
  ],
] as const)(
  "shows a verdict with its step and cost in %s",
  (locale, kind, step, spent) => {
    const open = vi.fn();
    const { container } = show(verdict(), { open }, locale);
    expect(screen.getByText(kind)).toBeInTheDocument();
    expect(
      screen.getByText("The flows of the shop notify the team."),
    ).toBeInTheDocument();
    expect(container.querySelector('[data-entry="automation"]')).not.toBeNull();
    expect(container.textContent).toContain(spent);
    fireEvent.click(screen.getByRole("button", { name: step }));
    expect(open).toHaveBeenCalledWith({ kind: "open", view: "automation" });
  },
);

it("leads every verdict to its own place and offers nothing for a refusal", () => {
  const open = vi.fn();
  const cases: [Partial<Verdict>, string | undefined][] = [
    [
      {
        kind: "install",
        entries: [
          { id: "app.slack", availability: "installable", app: "slack" },
        ],
        nextStep: { kind: "install", app: "slack" },
      },
      "Review the installation of slack",
    ],
    [
      { kind: "install", nextStep: { kind: "activate", app: "slack" } },
      "Switch on slack",
    ],
    [
      { nextStep: { kind: "workspace" } },
      "Repeat this in a private workspace, where the draft can be prepared",
    ],
    [
      {
        kind: "reuse",
        entries: [
          {
            id: "shared.offer1",
            availability: "shared",
            title: "Gift checklist",
          },
        ],
        nextStep: { kind: "reuse", capability: "offer1" },
      },
      "Look at the offer and take over a private copy",
    ],
    [{ kind: "combine", nextStep: { kind: "review" } }, undefined],
    [
      { kind: "refuse", refusal: "missingRight", nextStep: { kind: "none" } },
      undefined,
    ],
  ];
  for (const [patch, name] of cases) {
    const { unmount } = show(verdict(patch), { open });
    if (name) {
      fireEvent.click(screen.getByRole("button", { name }));
      expect(open).toHaveBeenLastCalledWith(patch.nextStep);
    } else expect(screen.queryByRole("button")).toBeNull();
    // The offer is named by its words, not by an id nobody knows.
    if (patch.kind === "reuse") {
      expect(screen.getByText("Gift checklist")).toBeInTheDocument();
      expect(screen.getByText("Offered by another shop")).toBeInTheDocument();
      expect(screen.queryByText("shared.offer1")).toBeNull();
    }
    if (patch.refusal)
      expect(
        screen.getByText(
          "Your account lacks a right this needs. Ask an administrator.",
        ),
      ).toBeInTheDocument();
    unmount();
  }
  expect(open).toHaveBeenCalledTimes(4);
});

it("builds only with the right, in a chosen private workspace and once", async () => {
  const open = vi.fn(),
    develop = vi.fn(async () => {});
  const first = show(build, { open, workspaces: [] });
  expect(
    screen.getByText("Building needs the right to manage extensions."),
  ).toBeInTheDocument();
  expect(screen.queryByRole("button")).toBeNull();
  first.unmount();
  const none = show(build, { open, develop, workspaces: [] });
  fireEvent.click(
    screen.getByRole("button", { name: "Open private workspaces" }),
  );
  expect(open).toHaveBeenCalledWith({ kind: "workspace" });
  expect(develop).not.toHaveBeenCalled();
  none.unmount();
  const live = show(build, {
    open,
    develop,
    workspaces: [
      { id: "stage-1", name: "Spring" },
      { id: "stage-2", name: "Autumn" },
    ],
  });
  expect(screen.getByText("Wrap gifts per order line")).toBeInTheDocument();
  fireEvent.change(screen.getByLabelText("Private workspace"), {
    target: { value: "stage-2" },
  });
  fireEvent.click(
    screen.getByRole("button", {
      name: "Build gift_wrap in a private workspace",
    }),
  );
  await waitFor(() => expect(develop).toHaveBeenCalledWith("stage-2"));
  live.unmount();
  // Inside a private workspace the server builds for that workspace; an approved need is not approved twice.
  const stage = show(build, { open, develop });
  expect(screen.queryByLabelText("Private workspace")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /Build gift_wrap/ }));
  await waitFor(() => expect(develop).toHaveBeenLastCalledWith(undefined));
  stage.unmount();
  show(build, { open, develop }, "en-GB", true);
  expect(
    screen.getByRole("button", { name: /Build gift_wrap/ }),
  ).toBeDisabled();
});

it("shows the verdict of an answer that proposes no changes", () => {
  const preview: Preview = {
    model: "synthetic",
    inference: "ollama",
    catalogBefore: [],
    proposal: { summary: "Not possible", changes: [] },
    verdict: verdict({
      kind: "refuse",
      refusal: "notPossible",
      nextStep: { kind: "none" },
    }),
    cost,
  };
  const message: Message = {
    id: 1,
    role: "assistant",
    content: "",
    applied: false,
    data: { taskId: "task-1", preview },
  };
  const card = (value: Message) => (
    <LocaleScope locale="en-GB">
      <ProposalCard message={value} onApply={vi.fn()} busy={false} canApply />
    </LocaleScope>
  );
  const { rerender, container } = render(card(message));
  expect(screen.getByText("Not done")).toBeInTheDocument();
  expect(screen.queryByRole("button")).toBeNull();
  rerender(
    card({
      ...message,
      data: { preview: { ...preview, verdict: null } },
    }),
  );
  expect(container.textContent).toBe("");
});

it("follows a development run and takes its released version back", async () => {
  const takeBack = vi.fn(async (): Promise<TakenBack | undefined> => ({
    reverted: [],
    skipped: [{ app: "gift_wrap", reason: "changed_since" }],
  }));
  const actions = { openBuild: vi.fn(), openApps: vi.fn(), takeBack };
  const work = { app: "gift_wrap", environment: "stage", failedAttempts: 0 };
  const card = (value: Partial<SavedRun>) => (
    <LocaleScope locale="en-GB">
      <AgentRunCard
        value={{
          taskId: "task-1",
          state: "running",
          revision: 3,
          cost,
          ...value,
        }}
        control={vi.fn()}
        development={actions}
      />
    </LocaleScope>
  );
  const { rerender, container } = render(card({ development: work }));
  expect(
    screen.getByText("Building gift_wrap · progress is saved"),
  ).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Pause run" })).toBeEnabled();
  rerender(
    card({
      state: "failed",
      development: { ...work, failedAttempts: 2 },
      error: { code: "agent_step_failed" },
    }),
  );
  expect(
    screen.getByText("gift_wrap has not been built yet"),
  ).toBeInTheDocument();
  expect(screen.getByText("Attempts without a version: 2")).toBeInTheDocument();
  rerender(
    card({
      state: "ready",
      development: { ...work, outcome: "exists", entry: "app.gift_wrap" },
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Open apps" }));
  expect(actions.openApps).toHaveBeenCalledWith("gift_wrap");
  rerender(
    card({
      state: "ready",
      development: {
        ...work,
        outcome: "notPossible",
        reason: "No printer port.",
      },
    }),
  );
  expect(screen.getByText("No printer port.")).toBeInTheDocument();
  const built = {
    ...work,
    outcome: "build" as const,
    buildId: "build-1",
    version: "0.1.0",
  };
  rerender(card({ state: "ready", development: built }));
  expect(
    screen.getByText("gift_wrap 0.1.0 is ready for review"),
  ).toBeInTheDocument();
  expect(container.textContent).toContain("1,234 input");
  fireEvent.click(screen.getByRole("button", { name: "Review in App Studio" }));
  expect(actions.openBuild).toHaveBeenCalledWith("build-1");
  fireEvent.click(
    screen.getByRole("button", { name: "Take back the released version" }),
  );
  expect(
    await screen.findByText("Another version was released since. It stays."),
  ).toBeInTheDocument();
  // A request the server refused is explained by the conversation; the card stays as it was.
  takeBack.mockResolvedValueOnce(undefined);
  const again = screen.getByRole("button", {
    name: "Take back the released version",
  });
  fireEvent.click(again);
  await waitFor(() => expect(again).toBeEnabled());
  expect(
    screen.queryByText("Another version was released since. It stays."),
  ).toBeNull();
  takeBack.mockResolvedValueOnce({
    reverted: ["app.gift_wrap"],
    skipped: [],
    restoredVersion: "0.0.9",
  });
  fireEvent.click(again);
  expect(
    await screen.findByText("Version 0.0.9 runs again, as before this one."),
  ).toBeInTheDocument();
  rerender(
    card({
      state: "ready",
      development: { ...built, revertedAt: "2027-01-01" },
    }),
  );
  expect(
    screen.getByText("gift_wrap was taken back out of the live shop"),
  ).toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "Take back the released version" }),
  ).toBeNull();
});

const chat = (request: unknown): Parameters<typeof useChatTurns>[0] => ({
  scope: "shop",
  request: request as never,
  connected: false,
  busy: false,
  id: "chat",
  setId: vi.fn(),
  messages: [],
  setMessages: vi.fn(),
  draft: "",
  setDraft: vi.fn(),
  setPendingText: vi.fn(),
  provider: "ollama",
  model: "",
  run: async (work) => work(),
  refresh: async () => {},
  onOpen: vi.fn(),
  onNew: vi.fn(),
});
it("approves development at the run's revision and reads the run after taking it back", async () => {
  const request = vi.fn(async (path: string, body?: unknown) => {
    if (path === "/api/agent/runs/task-1/develop")
      return {
        taskId: "task-1",
        state: "failed",
        revision: 8,
        replayed: false,
      };
    if (path === "/api/intelligence/autonomy.revert")
      return { reverted: ["app.gift_wrap"], skipped: [], body };
    return { taskId: "task-1", state: "failed", revision: 7 };
  });
  const hook = renderHook(() => useChatTurns(chat(request)));
  await act(() => hook.result.current.developNeed("task-1", "stage"));
  expect(request).toHaveBeenLastCalledWith("/api/agent/runs/task-1/develop", {
    revision: 7,
    approve: true,
    environment: "stage",
  });
  expect(hook.result.current.savedRun?.revision).toBe(8);
  await act(() => hook.result.current.developNeed("task-1"));
  expect(request).toHaveBeenLastCalledWith(
    "/api/agent/runs/task-1/develop",
    expect.objectContaining({ revision: 8 }),
  );
  await act(() => hook.result.current.takeBack("task-1"));
  expect(request).toHaveBeenCalledWith(
    "/api/intelligence/autonomy.revert",
    { approve: true, taskId: "task-1" },
    "POST",
  );
  expect(hook.result.current.savedRun?.revision).toBe(7);
});

it("shows an earlier need that was approved before instead of approving it again", async () => {
  const development = { app: "gift_wrap", environment: "stage" };
  const request = vi.fn(async (path: string) => ({
    taskId: path.split("/").at(-1),
    state: "ready",
    revision: 9,
    development: { ...development, failedAttempts: 0, outcome: "build" },
  }));
  const hook = renderHook(() => useChatTurns(chat(request)));
  await act(() => hook.result.current.developNeed("task-0", "stage"));
  expect(request).toHaveBeenCalledTimes(1);
  expect(request).toHaveBeenCalledWith("/api/agent/runs/task-0");
  expect(hook.result.current.savedRun?.development?.outcome).toBe("build");
});

it("addresses a build by its ID and has every word in four languages", () => {
  history.replaceState(null, "", "?studio=assistant");
  rememberTarget("build", "build-1");
  expect(location.search).toBe("?studio=assistant&build=build-1");
  for (const [key, words] of Object.entries(needVerdictWords)) {
    expect(words, key).toHaveLength(4);
    const names = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();
    for (const text of words) expect(names(text), key).toEqual(names(words[0]));
  }
});
