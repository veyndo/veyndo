/** Experiment suggestion, automation switches and decision note: nothing is saved by a suggestion and applying needs finishing. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import {
  AutomationFields,
  AutomationNote,
  ExperimentSuggestion,
} from "../../../components/intelligence/ui/admin/intelligence/ExperimentAutomation";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import type { RequestFn } from "../../src/admin/shell/studio-types";
const basis = {
  livePayments30Days: 0,
  p95PaymentMinor: 0,
  currentMode: "balanced",
  currency: "EUR",
  scale: 2,
};
const views = { kind: "viewsWithoutCart", count: 700, base: 1000, days: 30 };
const failed = { kind: "failedCheckouts", count: 40, base: 50, days: 30 };
function suggest(answer: object, goalId?: string) {
  const onUse = vi.fn();
  const request = vi.fn(async () => answer);
  render(
    <LocaleProvider>
      <ExperimentSuggestion
        request={request as unknown as RequestFn}
        disabled={false}
        goalId={goalId}
        onUse={onUse}
      />
    </LocaleProvider>,
  );
  fireEvent.click(screen.getByRole("button"));
  return { onUse, request };
}
it("prefills the form from the suggestion, names the signal with count, base and period, and warns when no live payments exist", async () => {
  const { onUse, request } = suggest({
    design: {
      title: "discovery vs comparison",
      control: "discovery",
      durationHours: 336,
      automation: { finish: true, apply: false },
    },
    fit: "fits",
    signal: views,
    signals: [views, failed],
    earlier: {
      result: "notProvable",
      reason: "noDifference",
      until: "2027-01-01T00:00:00Z",
    },
    basis,
    warnings: ["no_live_payments", "future_code"],
  });
  await waitFor(() => expect(onUse).toHaveBeenCalledTimes(1));
  expect(request).toHaveBeenCalledWith(
    "/api/intelligence/experiment.suggest",
    {},
    "POST",
  );
  expect(onUse.mock.calls[0][0]).toMatchObject({
    durationHours: 336,
    automation: { finish: true, apply: false },
  });
  expect(onUse.mock.calls[0][0].title).not.toBe("discovery vs comparison");
  expect(document.querySelectorAll(".experiment-warning")).toHaveLength(1);
  const said = screen.getByRole("status").textContent;
  expect(said).toContain("balanced");
  expect(said).toContain(
    "Last 30 days: 700 of 1000 visitors looked at a product",
  );
  expect(said).toContain("Not provable. The interval includes zero.");
});
it("says that nothing fits for the goal and leaves the form as it is", async () => {
  const { onUse, request } = suggest(
    {
      design: null,
      fit: "notLayout",
      signal: null,
      signals: [failed],
      earlier: null,
      basis,
      warnings: ["goal_budget_spent"],
    },
    "goal-1",
  );
  expect(
    await screen.findByText(/Nothing fits: another layout does not change/),
  ).toBeVisible();
  expect(request).toHaveBeenCalledWith(
    "/api/intelligence/experiment.suggest",
    { goalId: "goal-1" },
    "POST",
  );
  expect(onUse).not.toHaveBeenCalled();
  expect(document.querySelectorAll(".experiment-warning")).toHaveLength(1);
});
it("only allows adopting a proved layout for a goal and together with finishing by itself", () => {
  const onChange = vi.fn();
  const view = render(
    <LocaleProvider>
      <AutomationFields value={undefined} canApply onChange={onChange} />
    </LocaleProvider>,
  );
  const [finish, apply] = screen.getAllByRole("checkbox") as HTMLInputElement[];
  expect(apply.disabled).toBe(true);
  fireEvent.click(finish);
  expect(onChange).toHaveBeenLastCalledWith({ finish: true, apply: false });
  view.rerender(
    <LocaleProvider>
      <AutomationFields
        value={{ finish: true, apply: true }}
        canApply
        onChange={onChange}
      />
    </LocaleProvider>,
  );
  fireEvent.click(screen.getAllByRole("checkbox")[0]);
  expect(onChange).toHaveBeenLastCalledWith({ finish: false, apply: false });
  view.rerender(
    <LocaleProvider>
      <AutomationFields
        value={{ finish: true, apply: true }}
        canApply={false}
        onChange={onChange}
      />
    </LocaleProvider>,
  );
  const without = screen.getAllByRole("checkbox")[1] as HTMLInputElement;
  expect([without.checked, without.disabled]).toEqual([false, true]);
});
it("shows the automation badges and the decision, and nothing for a manual experiment", () => {
  const view = render(
    <LocaleProvider>
      <AutomationNote automation={undefined} decision={undefined} />
    </LocaleProvider>,
  );
  expect(document.querySelector(".experiment-automation-note")).toBeNull();
  view.rerender(
    <LocaleProvider>
      <AutomationNote
        automation={{ finish: true, apply: true }}
        decision="published"
      />
    </LocaleProvider>,
  );
  expect(
    document.querySelectorAll(".experiment-automation-note span"),
  ).toHaveLength(2);
  expect(
    document.querySelector(".experiment-automation-note strong"),
  ).toBeTruthy();
});
