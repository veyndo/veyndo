/** Merchant goals share the versioned Manifest, content-language inheritance and existing visual/coding round trip. */
import { useState } from "react";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { responseError } from "../../src/shared/i18n/errors-i18n";
import { it, expect, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { ContentLanguage } from "../../src/shared/i18n/ContentLanguage";
import ContentLanguagePicker from "../../src/shared/i18n/ContentLanguagePicker";
import AppCapabilityEditor from "../../../components/apps/ui/admin/developer/AppCapabilityEditor";
import {
  compile,
  template,
} from "../../../components/apps/ui/admin/developer/app-model";
import type { Manifest } from "../../src/shared/apps/native/types";
it("edits a goal in a fifth language without copying translations or discarding executable examples", () => {
  const example = {
    id: "one_percent",
    label: { en: "One percent" },
    hook: "price" as const,
    snapshot: { subtotal: { minor: 10000, currency: "EUR", scale: 2 } },
    context: {},
    expected: {
      adjustment: { minor: 100, currency: "EUR", scale: 2 },
      accepted: true,
      reasonCode: "snapshot_price",
    },
  };
  let current: Manifest;
  function Harness() {
    const [m, set] = useState<Manifest>({
      ...template(),
      capability: {
        version: 1,
        intent: { en: "Apply a surcharge" },
        assumptions: [],
        examples: [example],
      },
    });
    current = m;
    return (
      <LocaleProvider>
        <ContentLanguage locales={["en-GB", "sv-SE"]} mainLocale="en-GB">
          <ContentLanguagePicker />
          <AppCapabilityEditor manifest={m} onChange={set} />
        </ContentLanguage>
      </LocaleProvider>
    );
  }
  render(<Harness />);
  fireEvent.change(screen.getByLabelText("What should the app do?"), {
    target: { value: "Apply one percent" },
  });
  expect(current!.capability!.intent).toEqual({ en: "Apply one percent" });
  expect(compile(current!).capability!.examples).toEqual([example]);
  fireEvent.click(screen.getByText("Optional automatic rule checks"));
  expect(screen.getByText("One percent")).toBeTruthy();
  expect(screen.queryByText(/No executable examples/)).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Add a requirement" }));
  fireEvent.change(screen.getByLabelText("Requirement 1"), {
    target: { value: "Native checkout owns tax" },
  });
  expect(current!.capability!.assumptions[0]).toEqual({
    "en-GB": "Native checkout owns tax",
  });
  const locale = screen.getByLabelText("Content language");
  fireEvent.change(locale, { target: { value: "sv-SE" } });
  fireEvent.change(screen.getByLabelText("What should the app do?"), {
    target: { value: "Lägg till en procent" },
  });
  expect(current!.capability!.intent).toEqual({
    en: "Apply one percent",
    "sv-SE": "Lägg till en procent",
  });
  expect(compile(current!).capability!.examples).toEqual([example]);
});

it("uses structured case pointers for actionable errors without parsing server prose", () => {
  const error = responseError("Private original diagnostic", 400, {
    kind: "validation_error",
    pointer: "/capability/examples/1/expected",
  });
  expect(error.message).toContain("Business example 2 failed");
  expect(
    responseError("Private guest details", 400, {
      kind: "validation_error",
      pointer: "/configuration/inputs/examples/1/expectedFeeMinor",
    }).message,
  ).toContain("Business example 2 failed");
  expect(
    responseError("Source price currency is not configured", 400).message,
  ).toContain("exchange rate");
  expect(error.message).not.toContain("Private original diagnostic");
  expect(error).toMatchObject({
    pointer: "/capability/examples/1/expected",
    diagnostic: "Private original diagnostic",
  });
  expect(responseError("Business example 2 failed", 400).message).not.toContain(
    "Business example 2 failed",
  );
});

it("loads capability contract inventory and projects a contract action into the draft manifest", async () => {
  let latest: Manifest | undefined;
  let failNext = false;
  const request = vi.fn(async (path: string, body?: unknown) => {
    if (failNext) {
      failNext = false;
      throw new Error("inventory offline");
    }
    if (path === "/api/apps/capability-inventory") {
      return {
        apps: [
          {
            appId: "erp_handoff",
            version: "0.2.0",
            runtime: "service",
            substrate: "service",
            ring: "verticals",
            active: false,
            contracts: [
              {
                id: "app.erp_handoff.export_order",
                version: "0.2.0",
                providerId: "erp_handoff",
                runtime: "external_adapter",
                ring: "verticals",
                function: "Export order to ERP",
              },
            ],
            unmappedGaps: ["missing_executable_examples"],
          },
        ],
        duplicateCapabilities: {
          "app.dup.action": ["alpha", "beta"],
        },
        totalContracts: 1,
        totalGaps: 1,
      };
    }
    if (path === "/api/apps/capability-contracts/to-manifest-action") {
      expect(body).toMatchObject({ id: "app.erp_handoff.export_order" });
      return {
        action: {
          name: "export_order",
          description: "Export order to ERP",
          handler: "service",
          public: false,
          inputSchema: { type: "object" },
          mcp: true,
        },
      };
    }
    if (path === "/api/apps/capability-contracts/merge-action") {
      expect(body).toMatchObject({
        contract: { id: "app.erp_handoff.export_order" },
        existingAction: {
          name: "export_order",
          description: "Export order to ERP",
        },
      });
      return {
        action: {
          name: "export_order",
          description: "Export order to ERP",
          handler: "service",
          public: false,
          inputSchema: { type: "object" },
          mcp: true,
        },
        preservedFields: ["description"],
      };
    }
    throw new Error(`unexpected ${path}`);
  });

  function Harness() {
    const [m, set] = useState<Manifest>({
      ...template(),
      id: "erp_handoff",
      actions: [],
    });
    latest = m;
    return (
      <LocaleProvider>
        <ContentLanguage locales={["en-GB"]} mainLocale="en-GB">
          <AppCapabilityEditor manifest={m} onChange={set} request={request} />
        </ContentLanguage>
      </LocaleProvider>
    );
  }

  render(<Harness />);
  fireEvent.click(screen.getByText("Capability contract inventory"));
  fireEvent.click(
    screen.getByRole("button", { name: "Load contract inventory" }),
  );
  await waitFor(() =>
    expect(screen.getByText("app.erp_handoff.export_order")).toBeTruthy(),
  );
  expect(screen.getByText("Inactive")).toBeTruthy();
  expect(screen.getByText(/Duplicate capabilities detected/)).toBeTruthy();
  expect(screen.getByText(/missing_executable_examples/)).toBeTruthy();

  fireEvent.click(
    screen.getByRole("button", { name: "Add as manifest action" }),
  );
  await waitFor(() =>
    expect(
      screen.getByText(/Projected contract action export_order/),
    ).toBeTruthy(),
  );
  expect(latest?.actions?.map((a) => a.name)).toEqual(["export_order"]);

  fireEvent.click(
    screen.getByRole("button", { name: "Add as manifest action" }),
  );
  await waitFor(() =>
    expect(screen.getByText(/preserving 1 customized fields/)).toBeTruthy(),
  );

  failNext = true;
  fireEvent.click(
    screen.getByRole("button", { name: "Load contract inventory" }),
  );
  await waitFor(() =>
    expect(screen.getByText(/inventory offline/)).toBeTruthy(),
  );
});
