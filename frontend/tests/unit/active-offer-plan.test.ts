/** Unit checks for shared active `offerPlan.lines` extraction driving Admin navigation and Experience Designer. */
import { describe, expect, it } from "vitest";
import {
  extractActiveCommitments,
  extractActiveOfferPlanLines,
} from "../../src/shared/commerce/activeOfferPlan";

describe("activeOfferPlan", () => {
  it("prefers custom compiled models and ignores undeclared offer plans", () => {
    const payload = {
      models: [
        {
          source: "builtin",
          offerPlan: {
            authority: "declared_model",
            lines: [{ lineId: "std", commitment: "deliver" }],
          },
        },
        {
          source: "custom",
          offerPlan: {
            authority: "undeclared",
            lines: [{ lineId: "bad", commitment: "deliver" }],
          },
        },
        {
          source: "custom",
          offerPlan: {
            authority: "declared_model",
            lines: [
              {
                lineId: "lease",
                commitment: "loan_and_return",
                resourceKey: "crane-1",
              },
              { lineId: "meter", commitment: "meter_usage" },
              { lineId: "lease-2", commitment: "loan_and_return" },
            ],
          },
        },
      ],
    };
    const lines = extractActiveOfferPlanLines(payload);
    expect(lines).toEqual([
      {
        lineId: "lease",
        commitment: "loan_and_return",
        resourceKey: "crane-1",
      },
      { lineId: "meter", commitment: "meter_usage" },
      { lineId: "lease-2", commitment: "loan_and_return" },
    ]);
    expect(extractActiveCommitments(lines)).toEqual([
      "loan_and_return",
      "meter_usage",
    ]);
  });

  it("supports customOnly mode without reordering Admin tabs from builtin defaults", () => {
    const builtinsOnly = {
      models: [
        {
          source: "builtin",
          offerPlan: {
            authority: "declared_model",
            lines: [{ lineId: "std", commitment: "deliver" }],
          },
        },
      ],
    };
    expect(
      extractActiveOfferPlanLines(builtinsOnly, { customOnly: true }),
    ).toEqual([]);
    expect(extractActiveOfferPlanLines(builtinsOnly)).toEqual([
      { lineId: "std", commitment: "deliver" },
    ]);
    expect(extractActiveOfferPlanLines(null)).toEqual([]);
  });
});
