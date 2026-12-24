/** Unit checks for shared active `offerPlan.lines` extraction driving Admin navigation and Experience Designer. */
import { describe, expect, it } from "vitest";
import {
  activeBusinessLines,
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

  it("reads every activated model, built-in ones included, and falls back to the only published one", () => {
    const builtin = (id: string, commitment: string) => ({
      id,
      version: "1.0.0",
      source: "builtin",
      offerPlan: {
        authority: "declared_model",
        lines: [{ lineId: "std", commitment }],
      },
    });
    expect(
      activeBusinessLines({
        models: [
          builtin("usage-billing", "meter_usage"),
          builtin("rental", "loan_and_return"),
        ],
      }),
    ).toEqual([
      {
        lineId: "rental@1.0.0:std",
        commitment: "loan_and_return",
        modelId: "rental",
        modelLineId: "std",
      },
      {
        lineId: "usage-billing@1.0.0:std",
        commitment: "meter_usage",
        modelId: "usage-billing",
        modelLineId: "std",
      },
    ]);
    const single = { models: [builtin("rental", "loan_and_return")] };
    expect(activeBusinessLines(single)).toEqual([
      {
        lineId: "std",
        commitment: "loan_and_return",
        modelId: "rental",
        modelLineId: "std",
      },
    ]);
    expect(extractActiveOfferPlanLines(single)).toEqual(
      activeBusinessLines(single),
    );
    for (const nothing of [null, undefined, {}, { models: [] }]) {
      expect(activeBusinessLines(nothing)).toEqual([]);
      expect(extractActiveOfferPlanLines(nothing)).toEqual([]);
    }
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
