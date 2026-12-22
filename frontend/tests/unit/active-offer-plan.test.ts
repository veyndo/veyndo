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
          id: "goods",
          source: "builtin",
          offerPlan: {
            authority: "declared_model",
            lines: [{ lineId: "std", commitment: "deliver" }],
          },
        },
        {
          id: "draft",
          source: "custom",
          offerPlan: {
            authority: "undeclared",
            lines: [{ lineId: "bad", commitment: "deliver" }],
          },
        },
        {
          id: "cranes",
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
    const model = { modelId: "cranes" };
    expect(lines).toEqual([
      {
        lineId: "lease",
        commitment: "loan_and_return",
        resourceKey: "crane-1",
        modelLineId: "lease",
        ...model,
      },
      {
        lineId: "meter",
        commitment: "meter_usage",
        modelLineId: "meter",
        ...model,
      },
      {
        lineId: "lease-2",
        commitment: "loan_and_return",
        modelLineId: "lease-2",
        ...model,
      },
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
          id: "goods",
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
      {
        lineId: "std",
        commitment: "deliver",
        modelId: "goods",
        modelLineId: "std",
      },
    ]);
    expect(extractActiveOfferPlanLines(null)).toEqual([]);
  });
});

it("keeps portfolio identity across reloads and never substitutes another focused model", () => {
  const models = ["b", "a"].map((id) => ({
    id,
    version: "2.0.0",
    source: "custom",
    offerPlan: {
      authority: "declared_model",
      lines: [
        { lineId: "slot", commitment: "reserve_window", resourceKey: id },
      ],
    },
  }));
  expect(extractActiveOfferPlanLines({ models }).map((l) => l.lineId)).toEqual([
    "a@2.0.0:slot",
    "b@2.0.0:slot",
  ]);
  // The list ID is prefixed; the reference keeps the line as its model declares it.
  expect(
    extractActiveOfferPlanLines({ models }).map((l) => [
      l.modelId,
      l.modelLineId,
    ]),
  ).toEqual([
    ["a", "slot"],
    ["b", "slot"],
  ]);
  expect(
    extractActiveOfferPlanLines({ models }, { modelId: "b" }).map(
      (l) => l.resourceKey,
    ),
  ).toEqual(["b"]);
  expect(extractActiveOfferPlanLines({ models }, { modelId: "gone" })).toEqual(
    [],
  );
});
