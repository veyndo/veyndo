/** Before a merchant approves a goal the AI workspace prepared, its limits, the amount at risk and the deadline are shown in plain words. */
import { render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import ProposalCard from "../../src/admin/shell/ProposalCard";
import type { Message } from "../../src/admin/shell/studio-types";
import { LocaleScope } from "../../src/shared/i18n/i18n";

const review = (locale: string, value: unknown) =>
  render(
    <LocaleScope locale={locale}>
      <ProposalCard
        message={
          {
            data: {
              taskId: "run",
              preview: {
                proposal: {
                  summary: "",
                  changes: [],
                  operations: [
                    {
                      name: "knowledge.goal.create",
                      label: "More paid orders",
                      arguments_json: JSON.stringify(value),
                    },
                  ],
                },
                catalogBefore: [],
              },
            },
          } as unknown as Message
        }
        onApply={vi.fn()}
        busy={false}
        canApply
      />
    </LocaleScope>,
  );
const goal = {
  title: "More paid orders",
  channel: "default",
  measure: "paidOrders",
  limits: { refundRateMaxBps: 1000, minimumOrders: 20 },
  budget: { totalMinor: 50000, stepMinor: 25000, currency: "EUR" },
  deadline: "2027-03-31",
  watchDays: 7,
};

it("shows what is at risk, every limit and the deadline in the merchant's language", () => {
  const { unmount } = review("en-GB", { goal, approve: true });
  expect(
    screen.getByText(
      "At risk: €500.00. Every start and every publication reserves €250.00 of it.",
    ),
  ).toBeVisible();
  expect(screen.getByText("Refund rate, at most (%): 10%")).toBeVisible();
  expect(screen.getByText(/until 31 Mar 2027/)).toBeVisible();
  unmount();
  review("de-DE", {
    goal: {
      ...goal,
      budget: { totalMinor: 50000, stepMinor: 25000, currency: "JPY" },
    },
  });
  expect(screen.getByText(/Auf dem Spiel: 50\.000.¥/)).toBeVisible();
});
it("keeps the arguments readable when they are no goal", () => {
  review("en-GB", { goal: { title: "Only words" } });
  expect(screen.queryByText(/At risk/)).toBeNull();
  expect(screen.getByText(/Only words/)).toBeInTheDocument();
});
