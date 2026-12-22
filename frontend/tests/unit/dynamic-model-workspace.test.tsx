/** Verifies schema-driven DynamicModelWorkspace renders distinct operator cards per compiled offerPlan without hardcoded model names. */
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { DynamicModelWorkspace } from "../../../components/orders/ui/admin/modular/DynamicModelWorkspace";

describe("DynamicModelWorkspace", () => {
  it("renders tailored commitment cards, live counts, and focus actions per compiled model", () => {
    const onFocus = vi.fn();
    const counts = {
      agreements: 2,
      pools: 4,
      rentals: 7,
      entitlements: 5,
      usagePeriods: 11,
      splits: 3,
    };
    const { rerender } = render(
      <LocaleProvider>
        <DynamicModelWorkspace
          model={{
            id: "energy-fleet",
            source: "custom",
            offerPlan: {
              authority: "declared_model",
              lines: [
                {
                  lineId: "fleet-unit",
                  commitment: "loan_and_return",
                  charge: "once",
                  resourceType: "capacity_window",
                  resourceKey: "crane-alpha",
                  requiresSlot: true,
                },
                {
                  lineId: "kwh-usage",
                  commitment: "meter_usage",
                  charge: "usage",
                  timing: "arrears",
                  resourceType: "meter",
                },
              ],
            },
          }}
          counts={counts}
          onFocusCommitment={onFocus}
        />
      </LocaleProvider>,
    );
    expect(screen.getByText("fleet-unit")).toBeTruthy();
    expect(screen.getByText("kwh-usage")).toBeTruthy();
    expect(screen.getByText("7")).toBeTruthy();
    expect(screen.getByText("11")).toBeTruthy();
    expect(screen.getByText("capacity_window:crane-alpha")).toBeTruthy();
    fireEvent.click(screen.getAllByRole("button")[0]!);
    expect(onFocus).toHaveBeenCalledWith("loan_and_return", "crane-alpha");

    rerender(
      <LocaleProvider>
        <DynamicModelWorkspace
          model={{
            id: "consulting-custom",
            source: "custom",
            offerPlan: {
              authority: "declared_model",
              lines: [
                {
                  lineId: "phase-one",
                  commitment: "provide_service",
                  charge: "milestone",
                  resourceType: "service_milestone",
                },
              ],
            },
          }}
          counts={counts}
          onFocusCommitment={onFocus}
        />
      </LocaleProvider>,
    );
    expect(screen.getByText("phase-one")).toBeTruthy();
    expect(screen.getByText("milestone")).toBeTruthy();
    expect(screen.queryByText("fleet-unit")).toBeNull();
  });

  it("names records the rights leave out or that did not load instead of counting zero", () => {
    render(
      <LocaleProvider>
        <DynamicModelWorkspace
          model={{
            id: "market",
            offerPlan: {
              authority: "declared_model",
              lines: [
                {
                  lineId: "goods",
                  commitment: "deliver",
                  charge: "once",
                },
                {
                  lineId: "shares",
                  commitment: "split_settlement",
                  charge: "once",
                },
              ],
            },
          }}
          counts={{
            agreements: "unavailable",
            pools: 0,
            rentals: 0,
            entitlements: 0,
            usagePeriods: 0,
            splits: "withheld",
          }}
        />
      </LocaleProvider>,
    );
    expect(screen.getByText("Not loaded")).toBeTruthy();
    expect(screen.getByText("Not visible to your role")).toBeTruthy();
    expect(screen.queryByText("0")).toBeNull();
  });

  it("shows honest empty state when offerPlan authority is missing", () => {
    render(
      <LocaleProvider>
        <DynamicModelWorkspace
          model={{
            id: "incomplete",
            offerPlan: { authority: "undeclared", lines: [] },
          }}
          counts={{
            agreements: 0,
            pools: 0,
            rentals: 0,
            entitlements: 0,
            usagePeriods: 0,
            splits: 0,
          }}
        />
      </LocaleProvider>,
    );
    expect(
      screen.getByText(
        "No declared offerPlan lines are available for this model yet.",
      ),
    ).toBeTruthy();
  });
});
