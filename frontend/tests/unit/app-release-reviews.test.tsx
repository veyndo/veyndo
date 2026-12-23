/** The Studio shows the five separate reviews of a build with their judge, findings and evidence, reads the browser review again until it ends, and has a sentence for every rule of the server. */
import { readFileSync } from "node:fs";
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import AppReleaseReviews from "../../../components/apps/ui/admin/developer/AppReleaseReviews";
import { knownFindings } from "../../../components/apps/ui/admin/developer/release-reviews-i18n";
import type {
  ReviewAnswer,
  ReviewRole,
  ReviewState,
} from "../../../components/apps/ui/admin/developer/release-reviews-model";
import type { Build } from "../../../components/apps/ui/admin/developer/useAppStudio";
import type { RequestFn } from "../../src/admin/shell/studio-types";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

afterEach(() => {
  localStorage.setItem("rac-locale", "en-GB");
  vi.useRealTimers();
});
const build = { id: "b1", digest: "d".repeat(64) } as Build;
const roles: ReviewRole[] = [
  "architecture",
  "security",
  "behaviour",
  "interface",
  "economics",
];
function answer(
  states: Partial<Record<ReviewRole, ReviewState>>,
  findings: ReviewAnswer["overview"]["reviews"][number]["review"] = null,
): ReviewAnswer {
  return {
    overview: {
      build: "b1",
      digest: build.digest,
      author: "model:ollama/qwen",
      releasable: roles.every((role) => states[role] === "passed"),
      reviews: roles.map((role) => ({
        role,
        state: states[role] ?? "missing",
        instruction: `app-review-${role}@1`,
        review: states[role] === "failed" ? findings : null,
        error: null,
      })),
    },
    unfinished: [],
  };
}
function show(request: unknown) {
  return render(
    <LocaleProvider>
      <AppReleaseReviews
        build={build}
        request={request as RequestFn}
        disabled={false}
      />
    </LocaleProvider>,
  );
}
const row = (name: string) => screen.getByText(name).closest("li")!;

it("shows where each role stands, who judged it and what stops the release", async () => {
  const passed = Object.fromEntries(roles.map((role) => [role, "passed"]));
  const request = vi.fn(async (_path: string, body?: unknown) =>
    body
      ? answer(passed)
      : answer(
          { ...passed, economics: "failed", interface: "missing" },
          {
            judgedBy: "rules",
            reviewer: "rules:app-review-economics@1",
            instruction: "app-review-economics@1",
            findings: [
              {
                rule: "decision_refused",
                subject: "discount case:free_delivery",
                detail: "above_goods",
                blocking: true,
              },
            ],
            evidence: { decisions: 30 },
            createdAt: "",
          },
        ),
  );
  show(request);
  await screen.findByText("This version cannot go live yet.");
  expect(request).toHaveBeenCalledWith(
    "/api/developer/builds/b1/reviews",
    undefined,
  );
  expect(within(row("Architecture")).getByText("Passed")).toBeTruthy();
  expect(within(row("Interface")).getByText("Missing")).toBeTruthy();
  const money = within(row("Money"));
  expect(money.getByText("Not passed")).toBeTruthy();
  expect(money.getByText("Checkout would refuse this decision")).toBeTruthy();
  expect(
    money.getByText("Decided by fixed rules · instruction version 1"),
  ).toBeVisible();
  // The recorded names stand with the evidence.
  expect(money.getByText(/rules:app-review-economics@1/)).not.toBeVisible();
  expect(money.getByText(/"decisions": 30/)).toBeTruthy();
  fireEvent.click(money.getByRole("button", { name: "Repeat Money" }));
  await screen.findByText("All five reviews allow the release.");
  expect(request).toHaveBeenLastCalledWith("/api/developer/builds/b1/reviews", {
    digest: build.digest,
    role: "economics",
  });
});

it("names the author and the judge in words", async () => {
  const review = {
    judgedBy: "browser" as const,
    reviewer: "browser:page-runner",
    instruction: "app-review-interface@2",
    findings: [],
    evidence: {},
    createdAt: "",
  };
  const written = async (author: string, over = {}) => {
    const read = answer({ interface: "failed" }, { ...review, ...over });
    read.overview.author = author;
    const { unmount } = show(async () => read);
    const line = await screen.findByText(/^Written by/);
    const judged = screen.getByText(/instruction version/);
    const text = [line.textContent, judged.textContent];
    unmount();
    return text;
  };
  expect(await written("agent:external-agent")).toEqual([
    "Written by an external agent",
    "Measured in Chromium · instruction version 2",
  ]);
  expect(
    await written("model:ollama/qwen3.6:35b", {
      judgedBy: "model",
      reviewer: "model:ollama/library/second",
    }),
  ).toEqual([
    "Written by the model qwen3.6:35b (ollama)",
    "Fixed rules and a model · library/second (ollama) · instruction version 2",
  ]);
  const authors = { person: "a person", shared: "another shop" };
  for (const [author, name] of Object.entries(authors))
    expect((await written(author))[0]).toBe(`Written by ${name}`);
  expect((await written("agent:codex"))[0]).toBe("Written by the agent codex");
});

it("reads the browser review again until the runner has measured", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const passed = Object.fromEntries(roles.map((role) => [role, "passed"]));
  const answers = [
    answer({ ...passed, interface: "running" }),
    answer({ ...passed, interface: "running" }),
    answer(passed),
  ];
  const request = vi.fn(async () => answers.shift()!);
  show(request);
  await screen.findByText("Running");
  expect(
    (
      screen.getByRole("button", {
        name: "Run the reviews",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
  for (const _again of [1, 2])
    await act(() => vi.advanceTimersByTimeAsync(2100));
  await screen.findByText("All five reviews allow the release.");
  await act(() => vi.advanceTimersByTimeAsync(10_000));
  expect(request).toHaveBeenCalledTimes(3);
});

it("tells why a role could not conclude and keeps the other results", async () => {
  const open = answer({ architecture: "passed" });
  open.unfinished = [{ role: "behaviour", reason: "The build was archived" }];
  const request = vi.fn(async () => open);
  show(request);
  await waitFor(() =>
    expect(within(row("Behaviour")).getByRole("alert").textContent).toBe(
      "The build was archived",
    ),
  );
  expect(within(row("Architecture")).getByText("Passed")).toBeTruthy();
});

it("has a sentence for every rule the server can report", () => {
  const source = readFileSync(
    "../components/apps/src/domain/release_review.rs",
    "utf8",
  );
  const list = source.slice(source.indexOf("pub const RULES"));
  const rules = [
    ...list.slice(0, list.indexOf("];")).matchAll(/"([a-z_]+)"/g),
  ].map((match) => match[1]);
  expect(rules.length).toBeGreaterThan(30);
  expect([...knownFindings].sort()).toEqual([...rules].sort());
});

it("says that repeating the fixed rules does not lift the objection of a model", async () => {
  const review = {
    judgedBy: "model" as const,
    reviewer: "model:ollama/second",
    instruction: "app-review-economics@1",
    findings: [],
    evidence: {},
    createdAt: "",
  };
  const { unmount } = show(async () => answer({ economics: "failed" }, review));
  await screen.findByText(/A model raised this objection/);
  unmount();
  show(async () =>
    answer({ economics: "failed" }, { ...review, judgedBy: "rules" }),
  );
  await screen.findByText(/Decided by fixed rules/);
  expect(screen.queryByText(/A model raised this objection/)).toBeNull();
});
